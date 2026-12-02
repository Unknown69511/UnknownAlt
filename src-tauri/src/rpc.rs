//! Discord rich presence (`Settings.discord_presence` + `Settings.discord_rpc`):
//! UnknownALT's automatically selected Roblox session and presentation.
//!
//! Spoken to the Discord app on this PC over its local IPC pipe `\\.\pipe\discord-ipc-N`: each
//! frame is an opcode and a length (u32 LE each), then JSON. Every read and write uses overlapped
//! I/O with a 3 s timeout so a stalled Discord client can never hang this thread. Nothing goes
//! over the network from UnknownAlt, and nothing happens while Discord isn't running.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Listener, Manager};
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, WriteFile};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::PeekNamedPipe;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

use crate::App;
use crate::commands::{cached_game, get_game_info};
use crate::model::{DiscordRpc, GameInfo, RpcImage, RpcLook};

/// Public Application ID from UnknownALT's Discord Developer Portal.
const APPLICATION_ID: Option<&str> = Some("1577411686770413640");
const APP_NAME: &str = "UnknownALT";
const LOGO_ASSET: &str = "coffee_guy";
const REGISTERED_APP_ICON: &str = "https://cdn.discordapp.com/app-icons/1577411686770413640/7889a2ef73a4ecaee93d568acc6f97f4.png";
const WEBSITE: &str = "https://multiblox-studio.pages.dev/tools";
const INVITE: &str = "https://discord.gg/rPA9Z4H5aB";
const BUTTONS: [(&str, &str); 2] = [("Visit Website", WEBSITE), ("Join Discord", INVITE)];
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
        (17..=20).contains(&id.len())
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

#[derive(Debug, PartialEq, Eq)]
struct Presence {
    details: String,
    state: Option<String>,
    game_icon: Option<String>,
    since: Option<i64>,
    playing: bool,
}

fn game_icon(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    (parsed.scheme() == "https" && parsed.username().is_empty() && parsed.password().is_none()
        && (host == "rbxcdn.com" || host.ends_with(".rbxcdn.com"))).then(|| url.to_owned())
}

fn status(cfg: &DiscordRpc, alts: usize, session: Option<(Option<i64>, i64)>, game: Option<&GameInfo>) -> Option<Presence> {
    let playing = session.is_some();
    if cfg.look == RpcLook::Minimal && !playing {
        return None;
    }
    let show_session = playing && cfg.look != RpcLook::Idle;
    let name = game.map(|g| g.name.as_str()).filter(|name| !name.trim().is_empty());
    let details = match (show_session, name, cfg.look) {
        (false, _, _) => tr!("Idling"),
        (true, Some(name), RpcLook::Minimal) => name.to_owned(),
        (true, Some(name), _) => tr!("Playing {game}", game = name),
        (true, None, _) => tr!("Playing a Roblox game"),
    };
    Some(Presence {
        details: details.chars().take(128).collect(),
        state: show_session.then(|| trn!(alts, "Running {n} alt", "Running {n} alts")),
        game_icon: if show_session && cfg.image == RpcImage::Game {
            game.and_then(|g| g.icon_url.as_deref()).and_then(game_icon)
        } else { None },
        since: session.filter(|_| show_session).map(|(_, joined_at)| joined_at),
        playing,
    })
}

fn activity(p: &Presence) -> Value {
    let mut obj = json!({
        "details": p.details,
        "assets": {
            "large_image": p.game_icon.as_deref().unwrap_or(LOGO_ASSET),
            "large_text": APP_NAME
        }
    });
    if let Some(state) = &p.state {
        obj["state"] = json!(state);
    }
    if let Some(since) = p.since {
        obj["timestamps"] = json!({ "start": since / 1000 });
    }
    if p.playing {
        obj["buttons"] = json!(BUTTONS.map(|(label, url)| json!({ "label": label, "url": url })));
    }
    obj
}

/// Prefer the uploaded Rich Presence asset. If Discord's reply drops that key, use the
/// same app's registered icon for this connection. Custom and Roblox images pass through.
fn send_presence(
    pipe: &File,
    presence: Option<&Presence>,
    nonce: &mut u64,
    use_app_icon: &mut bool,
) -> io::Result<Value> {
    let mut payload = presence.map_or(Value::Null, activity);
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

/// Keep at most one lookup for the displayed place. Public game metadata uses the existing
/// Roblox cache and never uses a saved account cookie.
struct GameLookup {
    place: i64,
    game: Option<GameInfo>,
    retry_at: Instant,
    pending: Option<mpsc::Receiver<Option<GameInfo>>>,
}

impl GameLookup {
    fn update(&mut self, app: &AppHandle, s: &App, now: Instant) {
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(game) => { self.game = game; self.pending = None; }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(mpsc::TryRecvError::Empty) => return,
            }
        }
        if self.game.is_some() || now < self.retry_at {
            return;
        }
        self.game = cached_game(s, self.place);
        if self.game.is_none() {
            let (tx, rx) = mpsc::sync_channel(1);
            let place = self.place;
            let app = app.clone();
            self.pending = Some(rx);
            self.retry_at = now + Duration::from_secs(120);
            tauri::async_runtime::spawn(async move {
                let game = get_game_info(&app.state::<App>(), place).await.ok();
                let _ = tx.try_send(game);
            });
        }
    }
}

/// The pipe carries a desktop activity, so Discord applies the user's activity-sharing settings.
pub fn spawn(app: AppHandle) {
    let Some(application_id) = owned_id(APPLICATION_ID) else {
        log::debug!("discord presence is waiting for the UnknownALT application ID");
        return;
    };
    let (wake_tx, wake_rx) = mpsc::sync_channel(1);
    app.listen("settings://changed", move |_| { let _ = wake_tx.try_send(()); });
    std::thread::spawn(move || {
        let mut pipe: Option<File> = None;
        let mut shown: Option<Presence> = None;
        let mut nonce = 0;
        let mut use_app_icon = false;
        let mut retry_at = Instant::now();
        let mut next_send = retry_at;
        let mut lookup: Option<GameLookup> = None;
        loop {
            let now = Instant::now();
            let s = app.state::<App>();
            let settings = s.db.settings().ok().filter(|v| v.discord_presence);
            let want = settings.and_then(|v| {
                let main = s.db.main_account_id().ok()?;
                let (alts, session) = s.tracker.discord_session(main);
                let place = if v.discord_rpc.look == RpcLook::Idle { None } else { session.and_then(|(place, _)| place) };
                if lookup.as_ref().map(|l| l.place) != place {
                    lookup = place.map(|place| GameLookup { place, game: None, retry_at: now, pending: None });
                }
                if let Some(l) = &mut lookup {
                    l.update(&app, &s, now);
                }
                status(&v.discord_rpc, alts, session, lookup.as_ref().and_then(|l| l.game.as_ref()))
            });
            if want.is_none() {
                // Wake on settings changes and clear immediately, even during the send cooldown.
                if let Some(p) = pipe.take() {
                    let _ = send_presence(&p, None, &mut nonce, &mut use_app_icon);
                }
                shown = None;
                lookup = None;
                retry_at = now;
            } else {
                if pipe.as_ref().is_some_and(|p| {
                    // SAFETY: the live overlapped pipe handle is owned by this worker.
                    unsafe { PeekNamedPipe(HANDLE(p.as_raw_handle()), None, 0, None, None, None) }.is_err()
                }) {
                    pipe = None;
                    shown = None;
                    retry_at = now;
                }
                if pipe.is_none() && now >= retry_at {
                    pipe = connect(application_id);
                    use_app_icon = false;
                    retry_at = now + Duration::from_secs(15);
                }
                if want != shown && now >= next_send && let Some(p) = &pipe {
                    next_send = now + TICK;
                    match send_presence(p, want.as_ref(), &mut nonce, &mut use_app_icon) {
                        Ok(_) => shown = want,
                        Err(e) => {
                            log::debug!("discord presence: {e}");
                            pipe = None;
                            shown = None;
                        }
                    }
                }
            }
            if let Err(mpsc::RecvTimeoutError::Disconnected) = wake_rx.recv_timeout(TICK) {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_uses_official_links_and_join_timestamp() {
        let cfg = DiscordRpc::default();
        let idle = activity(&status(&cfg, 0, None, None).unwrap());
        assert_eq!(idle["assets"]["large_image"], LOGO_ASSET);
        assert!(idle.get("buttons").is_none() && idle.get("timestamps").is_none());

        let active = activity(&status(&cfg, 2, Some((Some(10), 4_000)), None).unwrap());
        assert_eq!(active["state"], "Running 2 alts");
        assert_eq!(active["timestamps"]["start"], 4);
        assert_eq!(active["buttons"][0], json!({ "label": "Visit Website", "url": WEBSITE }));
        assert_eq!(active["buttons"][1], json!({ "label": "Join Discord", "url": INVITE }));
    }

    #[test]
    fn looks_keep_game_sharing_under_user_control() {
        let cfg = DiscordRpc { look: RpcLook::Idle, image: RpcImage::Game };
        let p = status(&cfg, 2, Some((Some(10), 4_000)), None).unwrap();
        assert_eq!(p.details, "Idling");
        assert!(p.state.is_none() && p.since.is_none() && p.game_icon.is_none());
        assert!(p.playing);

        let minimal = DiscordRpc { look: RpcLook::Minimal, ..cfg };
        assert!(status(&minimal, 2, None, None).is_none());
        let p = status(&minimal, 2, Some((Some(10), 4_000)), None).unwrap();
        assert_eq!(p.since, Some(4_000));
        assert!(game_icon("https://tr.rbxcdn.com/abc.png").is_some());
        assert!(game_icon("https://tr.rbxcdn.com.example.com/abc.png").is_none());
    }

    #[test]
    fn old_presence_settings_keep_supported_pictures_only() {
        let legacy = json!({"image":"custom","customDetails":"Other app","button1Url":"https://example.org","clientId":"123"});
        let cfg: DiscordRpc = serde_json::from_value(legacy).unwrap();
        assert_eq!(cfg, DiscordRpc::default());
        assert_eq!(serde_json::to_value(&cfg).unwrap(), json!({"look":"default","image":"logo"}));
        let game: DiscordRpc = serde_json::from_value(json!({"image":"game"})).unwrap();
        assert_eq!(game.image, RpcImage::Game);
    }

    #[test]
    #[ignore = "needs Discord desktop and briefly sends and clears a test activity"]
    fn live_desktop_accepts_and_clears_unknownalt() {
        let id = owned_id(APPLICATION_ID).unwrap();
        let pipe = connect(id).expect("Connect to Discord desktop");
        let presence = status(&DiscordRpc::default(), 1, Some((Some(10), crate::commands::now_ms())), None).unwrap();
        let mut nonce = 0;
        let mut use_app_icon = false;
        let sent = send_presence(&pipe, Some(&presence), &mut nonce, &mut use_app_icon);
        let cleared = send_presence(&pipe, None, &mut nonce, &mut use_app_icon).unwrap();
        let sent = sent.unwrap();
        assert_eq!(sent["data"]["name"], APP_NAME);
        assert_eq!(sent["data"]["application_id"], id);
        assert_eq!(sent["data"]["assets"]["large_image"], "1577417852011675831");
        assert_eq!(sent["data"]["buttons"], json!(["Visit Website", "Join Discord"]));
        assert_eq!(cleared["cmd"], "SET_ACTIVITY");
        assert!(cleared["data"].is_null());
    }
}
