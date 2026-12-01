//! Discord rich presence (`Settings.discord_presence` + `Settings.discord_rpc`):
//! UnknownALT's activity, customizable text, artwork and buttons.
//!
//! Spoken to the Discord app on this PC over its local IPC pipe `\\.\pipe\discord-ipc-N`: each
//! frame is an opcode and a length (u32 LE each), then JSON. Every read and write uses overlapped
//! I/O with a 3 s timeout so a stalled Discord client can never hang this thread. Nothing goes
//! over the network from UnknownAlt, and nothing happens while Discord isn't running.

use std::borrow::Cow;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, WriteFile};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use crate::App;
use crate::commands::{cached_game, now_ms};
use crate::model::{DiscordRpc, Instance, InstanceState, RpcActivity, RpcImage, RpcPreview, RpcStatusText};

/// Public Application ID from UnknownALT's Discord Developer Portal.
const APPLICATION_ID: Option<&str> = Some("1577411686770413640");
const APP_NAME: &str = "UnknownALT";
const LOGO_PREVIEW: &str = "unknownalt";
const LOGO_ASSET: &str = "coffee_guy";
const REGISTERED_APP_ICON: &str = "https://cdn.discordapp.com/app-icons/1577411686770413640/7889a2ef73a4ecaee93d568acc6f97f4.png";
// Used only to reject old Discord artwork URLs restored from settings or backups.
const LEGACY_ART_APPLICATION_ID: &str = "1565066775752741165";
const RELEASES: &str = "https://github.com/Unknown69511/UnknownAlt/releases";
const INVITE: &str = "https://discord.gg/rPA9Z4H5aB";
const WEBSITE_BUTTON: &str = "Visit website";
const DISCORD_BUTTON: &str = "Join The Discord";
/// Discord allows about 5 activity updates per 20 s; one is sent only when it changed.
const TICK: Duration = Duration::from_secs(5);
/// Per-operation timeout on the local Discord IPC pipe (ms).
const IO_TIMEOUT_MS: u32 = 3_000;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;

/// One IPC frame (pure).
fn frame(op: u32, body: &Value) -> Vec<u8> {
    let json = body.to_string();
    let mut b = Vec::with_capacity(8 + json.len());
    b.extend(op.to_le_bytes());
    b.extend((json.len() as u32).to_le_bytes());
    b.extend(json.as_bytes());
    b
}

/// Runs one overlapped pipe read or write with `IO_TIMEOUT_MS`, cancelling it on timeout so the
/// stack buffer is never touched after returning.
fn overlapped_io(pipe: &File, op: impl FnOnce(HANDLE, *mut OVERLAPPED) -> windows::core::Result<()>) -> io::Result<usize> {
    let h = HANDLE(pipe.as_raw_handle());
    // SAFETY: manual-reset event closed before returning; `CancelIoEx` + `GetOverlappedResult(wait=true)`
    // ensures the kernel is done with `ov` and the caller's buffer before this stack frame unwinds.
    unsafe {
        let ev = CreateEventW(None, true, false, None).map_err(|e| io::Error::other(e.to_string()))?;
        let mut ov = OVERLAPPED { hEvent: ev, ..Default::default() };
        let res = op(h, &mut ov);
        let out = match res {
            Ok(()) => {
                let mut n = 0u32;
                GetOverlappedResult(h, &ov, &mut n, false).map(|()| n as usize).map_err(|e| io::Error::other(e.to_string()))
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                if WaitForSingleObject(ev, IO_TIMEOUT_MS) == WAIT_OBJECT_0 {
                    let mut n = 0u32;
                    GetOverlappedResult(h, &ov, &mut n, false).map(|()| n as usize).map_err(|e| io::Error::other(e.to_string()))
                } else {
                    let _ = CancelIoEx(h, Some(&ov));
                    let mut n = 0u32;
                    let _ = GetOverlappedResult(h, &ov, &mut n, true);
                    Err(io::Error::new(io::ErrorKind::TimedOut, "Discord pipe timed out"))
                }
            }
            Err(e) => Err(io::Error::other(e.to_string())),
        };
        let _ = CloseHandle(ev);
        out
    }
}

fn write_all_timeout(pipe: &File, mut buf: &[u8]) -> io::Result<()> {
    while !buf.is_empty() {
        let n = overlapped_io(pipe, |h, ov| unsafe { WriteFile(h, Some(buf), None, Some(ov)) })?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "Discord pipe closed"));
        }
        buf = &buf[n..];
    }
    Ok(())
}

fn read_exact_timeout(pipe: &File, mut buf: &mut [u8]) -> io::Result<()> {
    while !buf.is_empty() {
        let n = overlapped_io(pipe, |h, ov| unsafe { ReadFile(h, Some(buf), None, Some(ov)) })?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Discord pipe closed"));
        }
        buf = &mut buf[n..];
    }
    Ok(())
}

/// Reads one frame's opcode and JSON; a CLOSE (or anything unreadable) is an error.
fn read_frame(pipe: &File) -> io::Result<(u32, Value)> {
    let mut head = [0u8; 8];
    read_exact_timeout(pipe, &mut head)?;
    let op = u32::from_le_bytes(head[..4].try_into().unwrap());
    let len = u32::from_le_bytes(head[4..].try_into().unwrap()) as usize;
    if len > 64 * 1024 {
        return Err(io::Error::other("frame too large"));
    }
    let mut body = vec![0; len];
    read_exact_timeout(pipe, &mut body)?;
    let v = serde_json::from_slice(&body).unwrap_or_else(|e| {
        log::debug!("discord presence: unreadable frame: {e}");
        Value::Null
    });
    if op == CLOSE {
        return Err(io::Error::other(format!("closed: {v}")));
    }
    Ok((op, v))
}

fn owned_id(id: Option<&str>) -> Option<&str> {
    id.filter(|id| {
        *id != LEGACY_ART_APPLICATION_ID
            && (17..=20).contains(&id.len())
            && !id.starts_with('0')
            && id.bytes().all(|byte| byte.is_ascii_digit())
            && id.parse::<u64>().is_ok()
    })
}

/// The first Discord pipe that accepts the configured public application ID.
fn connect(application_id: &str) -> Option<File> {
    (0..10).find_map(|n| {
        let pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OVERLAPPED.0)
            .open(format!(r"\\.\pipe\discord-ipc-{n}"))
            .ok()?;
        let ready = write_all_timeout(&pipe, &frame(HANDSHAKE, &json!({ "v": 1, "client_id": application_id })))
            .and_then(|()| read_frame(&pipe))
            .is_ok_and(|(op, reply)| op == FRAME && reply["evt"] == "READY");
        if !ready {
            log::debug!("discord presence: handshake on pipe {n} did not receive READY");
            return None;
        }
        Some(pipe)
    })
}

/// Sets (or, with `Value::Null`, clears) the activity and reads Discord's answer.
fn send(pipe: &File, activity: &Value, nonce: u64) -> io::Result<Value> {
    let cmd = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": std::process::id(), "activity": activity },
        "nonce": nonce.to_string(),
    });
    write_all_timeout(pipe, &frame(FRAME, &cmd))?;
    let (_, answer) = read_frame(pipe)?;
    if answer["evt"] == "ERROR" {
        return Err(io::Error::other("Discord refused a Rich Presence update"));
    }
    Ok(answer)
}

/// What a custom line can say: `{game}`, `{count}` (clients open), `{ingame}` (clients in a game)
/// and `{games}` (games being played).
struct Vars<'a> {
    game: &'a str,
    count: usize,
    in_game: usize,
    games: usize,
}

/// A custom line with its placeholders filled, capped at Discord's 128 chars (pure).
fn render(template: &str, v: &Vars) -> String {
    branded_text(template.trim())
        .replace("{game}", v.game)
        .replace("{count}", &v.count.to_string())
        .replace("{ingame}", &v.in_game.to_string())
        .replace("{games}", &v.games.to_string())
        .chars()
        .take(128)
        .collect()
}

/// Clean the inherited product name in saved templates before substituting actual game data.
fn branded_text(text: &str) -> Cow<'_, str> {
    let delimiter = |c: char| !c.is_alphanumeric() && c != '_';
    let mut output = None;
    let mut offset = 0;
    for part in text.split_inclusive(delimiter) {
        let word = part.trim_end_matches(delimiter);
        if word.eq_ignore_ascii_case("roalt") {
            let branded = output.get_or_insert_with(|| text[..offset].to_owned());
            branded.push_str(APP_NAME);
            branded.push_str(&part[word.len()..]);
        } else if let Some(branded) = &mut output {
            branded.push_str(part);
        }
        offset += part.len();
    }
    output.map_or(Cow::Borrowed(text), Cow::Owned)
}

/// A public HTTPS link Discord takes for a picture or a button (pure).
fn parse_link(raw: &str) -> Option<url::Url> {
    if raw.len() > 512 || !raw.starts_with("https://") || raw.contains(char::is_whitespace) {
        return None;
    }
    let url = url::Url::parse(raw).ok()?;
    let domain = url.domain()?.trim_end_matches('.');
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && domain.contains('.')
        && !domain.ends_with(".localhost")
        && !domain.ends_with(".local")
        && !domain.ends_with(".internal"))
        .then_some(url)
}

pub fn is_link(url: &str) -> bool {
    parse_link(url).is_some()
}

fn upstream_repository(url: &url::Url) -> bool {
    let mut path = url.path_segments().into_iter().flatten();
    matches!(url.host_str().map(|host| host.trim_end_matches('.')), Some("github.com" | "raw.githubusercontent.com"))
        && path.next().is_some_and(|owner| owner.eq_ignore_ascii_case("inspectsoftware"))
        && path.next().is_some_and(|repo| repo.eq_ignore_ascii_case("roalt"))
}

fn custom_image(raw: &str) -> Option<&str> {
    let url = parse_link(raw)?;
    let mut path = url.path_segments().into_iter().flatten();
    let old_discord_art = matches!(url.host_str().map(|host| host.trim_end_matches('.')),
        Some("cdn.discordapp.com" | "media.discordapp.net"))
        && matches!(path.next(), Some("app-assets" | "app-icons"))
        && path.next() == Some(LEGACY_ART_APPLICATION_ID);
    (!old_discord_art && !upstream_repository(&url)).then_some(raw)
}

fn button_url(raw: &str) -> Option<&str> {
    let url = parse_link(raw)?;
    let host = url.host_str()?.trim_end_matches('.');
    let path = url.path().trim_end_matches('/');
    if upstream_repository(&url) {
        Some(RELEASES)
    } else if (host == "discord.gg" && path.eq_ignore_ascii_case("/roaltdev"))
        || (matches!(host, "discord.com" | "discordapp.com") && path.eq_ignore_ascii_case("/invite/roaltdev"))
    {
        Some(INVITE)
    } else {
        Some(raw)
    }
}

/// What the profile shows (pure), respecting `DiscordRpc` options.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Presence {
    activity: RpcActivity,
    status_text: RpcStatusText,
    details: String,
    state: Option<String>,
    /// The bundled logo marker or a link; None when the picture is hidden.
    image: Option<String>,
    image_text: String,
    show_elapsed: bool,
    buttons: Vec<(String, String)>,
}

/// The presence for `instances`, None when nothing is to show (`only_in_game` while idling).
/// `game`: a place's cached name and icon link.
fn status(instances: &[Instance], cfg: &DiscordRpc, game: impl Fn(i64) -> Option<(String, Option<String>)>) -> Option<Presence> {
    let live: Vec<&Instance> = instances.iter().filter(|i| i.state != InstanceState::Exited).collect();
    let mut games: Vec<(i64, usize, i64)> = Vec::new(); // place, clients, first start
    for i in live.iter().filter(|i| i.state == InstanceState::InGame) {
        let Some(p) = i.place_id else { continue };
        match games.iter_mut().find(|g| g.0 == p) {
            Some(g) => {
                g.1 += 1;
                g.2 = g.2.min(i.started_at);
            }
            None => games.push((p, 1, i.started_at)),
        }
    }
    let top = games.iter().max_by(|a, b| a.1.cmp(&b.1).then(b.2.cmp(&a.2)));
    if cfg.only_in_game && top.is_none() {
        return None;
    }
    let game_meta = if cfg.show_game { top.and_then(|t| game(t.0)) } else { None };
    let (resolved_game, icon) = game_meta.map_or((None, None), |(name, icon)| (Some(name), icon.filter(|url| is_link(url))));
    let vars = Vars {
        game: resolved_game.as_deref().unwrap_or("Roblox"),
        count: live.len(),
        in_game: games.iter().map(|g| g.1).sum(),
        games: games.len(),
    };

    let auto_details = match top {
        None => tr!("Idling"),
        Some(_) if !cfg.show_game => tr!("Playing a Roblox game"),
        Some(_) => match &resolved_game {
            Some(name) => tr!("Playing {game}", game = name),
            None => tr!("Playing a Roblox game"),
        },
    };
    let auto_state = if !cfg.show_count {
        None
    } else if top.is_none() {
        Some(if live.is_empty() {
            tr!("Managing Roblox alts")
        } else {
            trn!(live.len(), "{n} alt open", "{n} alts open")
        })
    } else {
        Some(match games.len() {
            1 => trn!(live.len(), "Running {n} alt", "Running {n} alts"),
            n => trn!(live.len(), "{n} alt · {games} games", "{n} alts · {games} games", games = n),
        })
    };

    // While idling the idle lines win, else the custom ones; blank ones leave the automatic text.
    let line = |idle: &str, custom: &str| {
        let t = if top.is_none() && !idle.trim().is_empty() { idle } else { custom };
        (!t.trim().is_empty()).then(|| render(t, &vars))
    };
    let details = line(&cfg.idle_details, &cfg.custom_details).unwrap_or(auto_details);
    let state = line(&cfg.idle_state, &cfg.custom_state).or(auto_state);

    let logo = || LOGO_PREVIEW.to_owned();
    let image = match cfg.image {
        RpcImage::Logo => Some(logo()),
        RpcImage::Game => Some(icon.unwrap_or_else(logo)),
        RpcImage::Custom => Some(custom_image(&cfg.image_url).map_or_else(logo, str::to_owned)),
        RpcImage::None => None,
    };
    let image_text = if cfg.image_text.trim().is_empty() {
        APP_NAME.to_owned()
    } else {
        render(&cfg.image_text, &vars)
    };
    let own: Vec<(String, String)> = [(&cfg.button1_label, &cfg.button1_url), (&cfg.button2_label, &cfg.button2_url)]
        .into_iter()
        .filter(|(label, _)| !label.trim().is_empty())
        .filter_map(|(label, url)| Some((branded_text(label.trim()).chars().take(32).collect(), button_url(url)?.to_owned())))
        .collect();
    let buttons = match (cfg.show_buttons, own.is_empty()) {
        (false, _) => Vec::new(),
        (true, false) => own,
        (true, true) => vec![(WEBSITE_BUTTON.into(), RELEASES.into()), (DISCORD_BUTTON.into(), INVITE.into())],
    };
    Some(Presence { activity: cfg.activity, status_text: cfg.status_text, details, state, image, image_text, show_elapsed: cfg.show_elapsed, buttons })
}

/// The full activity for `Presence`, with the time that status began. The type and the status
/// display only when not Discord's defaults, so a Discord that doesn't know them shows the rest.
fn activity(p: &Presence, since_ms: i64) -> Value {
    let mut obj = json!({ "details": p.details });
    if let Some(image) = p.image.as_deref() {
        let image = if image == LOGO_PREVIEW { LOGO_ASSET } else { image };
        obj["assets"] = json!({ "large_image": image, "large_text": p.image_text });
    }
    if let Some(state) = &p.state {
        obj["state"] = json!(state);
    }
    if p.show_elapsed {
        obj["timestamps"] = json!({ "start": since_ms / 1000 });
    }
    if !p.buttons.is_empty() {
        obj["buttons"] = p.buttons.iter().map(|(label, url)| json!({ "label": label, "url": url })).collect();
    }
    let kind = match p.activity {
        RpcActivity::Playing => 0,
        RpcActivity::Listening => 2,
        RpcActivity::Watching => 3,
        RpcActivity::Competing => 5,
    };
    if kind != 0 {
        obj["type"] = json!(kind);
    }
    let shows = match p.status_text {
        RpcStatusText::App => 0,
        RpcStatusText::State => 1,
        RpcStatusText::Details => 2,
    };
    if shows != 0 {
        obj["status_display_type"] = json!(shows);
    }
    obj
}

/// Prefer the uploaded Rich Presence asset. If Discord's reply drops that key, use the
/// same app's registered icon for this connection. Custom and Roblox images pass through.
fn send_presence(
    pipe: &File,
    presence: Option<&Presence>,
    since: i64,
    nonce: &mut u64,
    use_app_icon: &mut bool,
) -> io::Result<Value> {
    let mut payload = presence.map_or(Value::Null, |p| activity(p, since));
    let default_logo = payload["assets"]["large_image"].as_str() == Some(LOGO_ASSET);
    if default_logo && *use_app_icon {
        payload["assets"]["large_image"] = json!(REGISTERED_APP_ICON);
    }

    *nonce += 1;
    let answer = send(pipe, &payload, *nonce)?;
    if default_logo && !*use_app_icon
        && answer["data"]["assets"]["large_image"].as_str().is_none_or(str::is_empty)
    {
        *use_app_icon = true;
        payload["assets"]["large_image"] = json!(REGISTERED_APP_ICON);
        *nonce += 1;
        return send(pipe, &payload, *nonce);
    }
    Ok(answer)
}

/// What Discord shows now for the saved settings and the running clients (the Discord page's preview).
pub fn preview(s: &App) -> crate::error::Result<RpcPreview> {
    let v = s.db.settings()?;
    let cfg = &v.discord_rpc;
    let p = v.discord_presence.then(|| status(&s.tracker.list(), cfg, |p| game_of(s, p))).flatten();
    let empty = RpcPreview {
        shown: false,
        activity: cfg.activity,
        status_text: cfg.status_text,
        details: String::new(),
        state: None,
        image: None,
        image_text: String::new(),
        elapsed: false,
        buttons: Vec::new(),
    };
    Ok(p.map_or(empty, |p| RpcPreview {
        shown: true,
        activity: p.activity,
        status_text: p.status_text,
        details: p.details,
        state: p.state,
        image: p.image,
        image_text: p.image_text,
        elapsed: p.show_elapsed,
        buttons: p.buttons.into_iter().map(|b| b.0).collect(),
    }))
}

/// A place's cached name and icon link (`commands::cached_game`).
fn game_of(s: &App, place_id: i64) -> Option<(String, Option<String>)> {
    cached_game(s, place_id).map(|g| (g.name, g.icon_url))
}

/// Keeps the presence in step on its own thread (pipe I/O is bounded by `IO_TIMEOUT_MS`).
pub fn spawn(app: AppHandle) {
    let Some(application_id) = owned_id(APPLICATION_ID) else {
        log::debug!("discord presence is waiting for the UnknownALT application ID");
        return;
    };
    std::thread::spawn(move || {
        let mut pipe: Option<File> = None;
        // What Discord shows now: None when cleared or not connected.
        let mut shown: Option<Presence> = None;
        let mut since = now_ms();
        let mut nonce = 0u64;
        let mut use_app_icon = false;
        let mut settings_failed = false;
        let mut retry_at = Instant::now();
        loop {
            let s = app.state::<App>();
            let settings = s.db.settings();
            match (&settings, settings_failed) {
                (Err(e), false) => log::debug!("discord presence: settings unreadable, presence off: {e}"),
                (Ok(_), true) => log::debug!("discord presence: settings readable again"),
                _ => {}
            }
            settings_failed = settings.is_err();
            let (on, cfg) = settings.map(|v| (v.discord_presence, v.discord_rpc)).unwrap_or_default();
            let want = on.then(|| status(&s.tracker.list(), &cfg, |p| game_of(&s, p))).flatten();
            if want.as_ref().map(|w| &w.details) != shown.as_ref().map(|w| &w.details) {
                since = now_ms();
            }
            if want != shown || (want.is_some() && pipe.is_none()) {
                if pipe.is_none() && want.is_some() && Instant::now() >= retry_at {
                    pipe = connect(application_id);
                    use_app_icon = false;
                    retry_at = Instant::now() + Duration::from_secs(20);
                }
                if let Some(p) = pipe.as_ref() {
                    match send_presence(p, want.as_ref(), since, &mut nonce, &mut use_app_icon) {
                        Ok(_) => shown = want.clone(),
                        Err(e) => {
                            log::info!("discord presence: {e}");
                            pipe = None;
                            shown = None;
                        }
                    }
                }
                if want.is_none() {
                    // Off: cleared above, then let go of Discord.
                    pipe = None;
                    shown = None;
                }
            }
            std::thread::sleep(TICK);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LaunchTarget, Limits};

    fn inst(state: InstanceState, place: Option<i64>, started_at: i64) -> Instance {
        Instance {
            id: started_at.to_string(),
            account_id: 1,
            pid: 1,
            state,
            target: LaunchTarget::Place { place_id: place.unwrap_or(1), launch_data: None },
            place_id: place,
            job_id: None,
            started_at,
            ended_at: None,
            via_bootstrapper: false,
            note: None,
            rejoins: 0,
            limits: Limits::default(),
            anti_afk: true,
            afk_at: None,
            afk_status: Default::default(),
            throttled: false,
            micro: false,
            fps_cap: None,
            relaunching: false,
            relaunch_problem: None,
            sign_in_problem: false,
            micro_size: None,
            applied_limits: Limits::default(),
            held: false,
            launch_stalled: false,
        }
    }

    const ICON: &str = "https://tr.rbxcdn.com/blox-fruits.png";

    fn name(p: i64) -> Option<(String, Option<String>)> {
        (p == 10).then(|| ("Blox Fruits".into(), Some(ICON.into())))
    }

    fn automatic_text() -> DiscordRpc {
        DiscordRpc {
            custom_details: String::new(),
            custom_state: String::new(),
            ..Default::default()
        }
    }

    #[test]
    fn idles_until_a_client_is_in_a_game() {
        let def = automatic_text();
        let p = status(&[], &def, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Idling", Some("Managing Roblox alts")));
        let joining = [inst(InstanceState::Joining, None, 1), inst(InstanceState::Exited, Some(10), 2)];
        let p = status(&joining, &def, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Idling", Some("1 alt open")));
    }

    #[test]
    fn shows_the_game_and_the_alt_count() {
        let def = automatic_text();
        let one = [inst(InstanceState::InGame, Some(10), 1)];
        let p = status(&one, &def, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Playing Blox Fruits", Some("Running 1 alt")));
        let three = [inst(InstanceState::InGame, Some(10), 1), inst(InstanceState::InGame, Some(10), 2), inst(InstanceState::Starting, None, 3)];
        let p = status(&three, &def, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Playing Blox Fruits", Some("Running 3 alts")));
    }

    #[test]
    fn picks_the_busiest_game_then_the_first_launched() {
        let def = automatic_text();
        let mixed = [inst(InstanceState::InGame, Some(20), 1), inst(InstanceState::InGame, Some(10), 2), inst(InstanceState::InGame, Some(10), 3)];
        let p = status(&mixed, &def, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Playing Blox Fruits", Some("3 alts · 2 games")));
        let tie = [inst(InstanceState::InGame, Some(10), 5), inst(InstanceState::InGame, Some(20), 1)];
        assert_eq!(status(&tie, &def, name).unwrap().details, "Playing a Roblox game", "place 20 started first; its name isn't cached");
    }

    #[test]
    fn respects_custom_rpc_settings() {
        let one = [inst(InstanceState::InGame, Some(10), 1), inst(InstanceState::InGame, Some(10), 2)];
        let hidden = DiscordRpc { show_game: false, show_count: false, show_elapsed: false, show_buttons: false, ..automatic_text() };
        let p = status(&one, &hidden, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Playing a Roblox game", None));
        let a = activity(&p, 5_000);
        assert!(a.get("state").is_none() && a.get("timestamps").is_none() && a.get("buttons").is_none());

        let custom = DiscordRpc {
            custom_details: "Grinding {game}".into(),
            custom_state: "{count} accounts active".into(),
            ..Default::default()
        };
        let p = status(&one, &custom, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Grinding Blox Fruits", Some("2 accounts active")));
    }

    #[test]
    #[ignore = "requires a signed-in Discord desktop client and briefly sets this test's idle activity"]
    fn live_desktop_accepts_unknownalt() {
        let id = owned_id(APPLICATION_ID).expect("UnknownALT's public application ID");
        let pipe = connect(id).expect("Discord desktop accepted the application handshake");
        let presence = status(&[], &DiscordRpc::default(), name).unwrap();
        let mut nonce = 0;
        let mut use_app_icon = false;
        let reply = send_presence(&pipe, Some(&presence), now_ms(), &mut nonce, &mut use_app_icon);
        let cleared = send_presence(&pipe, None, 0, &mut nonce, &mut use_app_icon);
        let answer = reply.expect("Discord accepted UnknownALT's idle activity");
        let data = &answer["data"];
        assert_eq!(answer["cmd"], "SET_ACTIVITY");
        assert_eq!(data["name"].as_str(), Some(APP_NAME), "Discord supplied its registered app name");
        assert_eq!(data["application_id"].as_str(), Some(id), "Discord used the configured app");
        assert_eq!(data["type"], 5);
        assert_eq!(data["details"], "Managing ALTS");
        assert_eq!(data["state"], "On an Adventure");
        assert_eq!(data["buttons"], json!([WEBSITE_BUTTON, DISCORD_BUTTON]));
        assert!(!use_app_icon, "Discord resolved the uploaded Rich Presence image");
        assert!(data["assets"]["large_image"].as_str().is_some_and(|key| !key.is_empty()), "Discord returned the uploaded artwork");
        assert_eq!(data["assets"]["large_text"].as_str(), Some(APP_NAME));
        cleared.expect("the test activity was cleared");
    }

    #[test]
    fn frames_are_opcode_length_json() {
        let f = frame(FRAME, &json!({ "a": 1 }));
        assert_eq!(&f[..4], &1u32.to_le_bytes());
        assert_eq!(&f[4..8], &7u32.to_le_bytes());
        assert_eq!(&f[8..], br#"{"a":1}"#);
    }

    #[test]
    fn activity_has_both_buttons() {
        let p = status(&[], &DiscordRpc::default(), name).unwrap();
        let a = activity(&p, 5_000);
        assert_eq!(a["timestamps"]["start"], 5);
        assert_eq!(a["assets"]["large_image"], LOGO_ASSET);
        assert_eq!(a["assets"]["large_text"], APP_NAME);
        assert_eq!(a["type"], 5);
        assert_eq!(a["details"], "Managing ALTS");
        assert_eq!(a["state"], "On an Adventure");
        assert_eq!(a["buttons"], json!([
            { "label": "Visit website", "url": "https://github.com/Unknown69511/UnknownAlt/releases" },
            { "label": "Join The Discord", "url": "https://discord.gg/rPA9Z4H5aB" },
        ]));
    }

    #[test]
    fn old_backups_cannot_choose_the_application_or_restore_upstream_branding() {
        // The public ID belongs to the application build and is never read from a user setting.
        assert_eq!(owned_id(None), None);
        assert_eq!(owned_id(Some(LEGACY_ART_APPLICATION_ID)), None);
        for invalid in ["", "0", "1", "12345678901234567 ", "1234567890123456x", "18446744073709551616"] {
            assert_eq!(owned_id(Some(invalid)), None);
        }
        assert_eq!(owned_id(Some("1234567890123456789")), Some("1234567890123456789"));
        let cfg: DiscordRpc = serde_json::from_value(json!({
            "clientId": LEGACY_ART_APPLICATION_ID,
            "applicationId": LEGACY_ART_APPLICATION_ID,
            "idleDetails": "Using RoAlt",
            "customDetails": "RoALT · {game}",
            "customState": "{count} active",
            "image": "custom",
            "imageUrl": format!("https://cdn.discordapp.com/app-assets/{LEGACY_ART_APPLICATION_ID}/123.png"),
            "imageText": "roalt logo",
            "button1Label": "Get RoALT",
            "button1Url": "https://github.com/InspectSoftware/RoALT/releases/latest",
            "button2Label": "RoALT community",
            "button2Url": "https://discord.com/invite/roaltdev"
        })).unwrap();
        let p = status(&[], &cfg, name).unwrap();
        assert_eq!(p.details, "Using UnknownALT");
        assert_eq!(p.image.as_deref(), Some(LOGO_PREVIEW));
        assert_eq!(p.image_text, "UnknownALT logo");
        assert_eq!(p.buttons, [("Get UnknownALT".into(), RELEASES.into()), ("UnknownALT community".into(), INVITE.into())]);
        let p = status(&[inst(InstanceState::InGame, Some(10), 1)], &cfg, name).unwrap();
        assert_eq!(p.details, "UnknownALT · Blox Fruits");
        assert_eq!(p.state.as_deref(), Some("1 active"));
    }

    #[test]
    fn custom_art_and_unrelated_text_are_preserved() {
        let custom = "https://cdn.discordapp.com/attachments/1/2/logo.png";
        let cfg = DiscordRpc {
            image: RpcImage::Custom,
            image_url: custom.into(),
            custom_details: "RoAlternative · {game}".into(),
            button1_label: "My group".into(),
            button1_url: "https://discord.gg/example".into(),
            ..Default::default()
        };
        let p = status(&[inst(InstanceState::InGame, Some(10), 1)], &cfg, |_| Some(("RoALT game".into(), Some(ICON.into())))).unwrap();
        assert_eq!(p.details, "RoAlternative · RoALT game");
        assert_eq!(p.image.as_deref(), Some(custom));
        assert_eq!(p.buttons, [("My group".into(), "https://discord.gg/example".into())]);
    }

    #[test]
    fn idle_lines_placeholders_and_hiding_while_idle() {
        let cfg = DiscordRpc {
            custom_details: "{ingame}/{count} in {game}".into(),
            idle_details: "Idling".into(),
            idle_state: "{count} open".into(),
            ..automatic_text()
        };
        let idle = [inst(InstanceState::Joining, None, 1)];
        let p = status(&idle, &cfg, name).unwrap();
        assert_eq!((p.details.as_str(), p.state.as_deref()), ("Idling", Some("1 open")));
        let playing = [inst(InstanceState::InGame, Some(10), 1), inst(InstanceState::Joining, None, 2)];
        let p = status(&playing, &cfg, name).unwrap();
        assert_eq!(p.details, "1/2 in Blox Fruits", "the custom line while in a game");
        assert_eq!(p.state.as_deref(), Some("Running 2 alts"), "no custom second line: automatic");
        let hidden = DiscordRpc { only_in_game: true, ..Default::default() };
        assert_eq!(status(&idle, &hidden, name), None, "nothing while idling");
        assert!(status(&playing, &hidden, name).is_some());
    }

    #[test]
    fn picture_verb_status_and_own_buttons() {
        let playing = [inst(InstanceState::InGame, Some(10), 1)];
        let cfg = DiscordRpc {
            activity: RpcActivity::Watching,
            status_text: RpcStatusText::Details,
            image: RpcImage::Game,
            image_text: "{games} game".into(),
            button1_label: "My server".into(),
            button1_url: "https://discord.gg/mine".into(),
            button2_label: "Broken".into(),
            button2_url: "http://insecure".into(),
            ..Default::default()
        };
        let a = activity(&status(&playing, &cfg, name).unwrap(), 5_000);
        assert_eq!((a["type"].as_i64(), a["status_display_type"].as_i64()), (Some(3), Some(2)));
        assert_eq!((a["assets"]["large_image"].as_str(), a["assets"]["large_text"].as_str()), (Some(ICON), Some("1 game")));
        assert_eq!(a["buttons"].as_array().map(Vec::len), Some(1), "a button without an https link is left out");
        assert_eq!(a["buttons"][0]["url"], "https://discord.gg/mine");

        let idle = DiscordRpc { image: RpcImage::Game, ..Default::default() };
        assert_eq!(activity(&status(&[], &idle, name).unwrap(), 0)["assets"]["large_image"], LOGO_ASSET, "no game: the uploaded logo");
        let none = DiscordRpc { image: RpcImage::None, activity: RpcActivity::Playing, ..Default::default() };
        let a = activity(&status(&[], &none, name).unwrap(), 0);
        assert!(a.get("assets").is_none() && a.get("type").is_none() && a.get("status_display_type").is_none());
        assert!(is_link("https://x.y/a.png") && !is_link("https://x.y/a b.png") && !is_link("javascript:alert(1)"));
    }
}

