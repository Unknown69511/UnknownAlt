//! Main Account launch profiles and playing-only options.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::{App, error::{AppError, Result}, main_mode::{self, MainTuning}, model::InstanceState};

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum OverlayCorner { TopLeft, #[default] TopRight, BottomLeft, BottomRight }

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PlayOptions {
    pub gaming: bool,
    pub protection: bool,
    pub overlay: bool,
    pub corner: OverlayCorner,
}
impl Default for PlayOptions {
    fn default() -> Self {
        Self { gaming: false, protection: true, overlay: false, corner: OverlayCorner::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameProfile {
    pub universe_id: i64,
    pub root_place_id: i64,
    pub name: String,
    pub tuning: MainTuning,
    pub volume: u8,
    pub muted: bool,
}
fn options_key(user_id: i64) -> String { format!("main_play:{user_id}") }
fn profiles_key(user_id: i64) -> String { format!("main_game_profiles:{user_id}") }
fn load<T: serde::de::DeserializeOwned + Default>(s: &App, key: &str) -> Result<T> {
    s.db.setting_value(key)?.map(|value| serde_json::from_str(&value).map_err(|e| AppError::Internal(e.to_string())))
        .transpose().map(|value| value.unwrap_or_default())
}
fn save(s: &App, key: &str, value: &impl Serialize) -> Result<()> {
    s.db.set_setting_value(key, Some(&serde_json::to_string(value).map_err(|e| AppError::Internal(e.to_string()))?))
}
fn options(s: &App, user_id: i64) -> Result<PlayOptions> { load(s, &options_key(user_id)) }
fn profiles(s: &App, user_id: i64) -> Result<Vec<GameProfile>> { load(s, &profiles_key(user_id)) }
fn owner(s: &App, account_id: i64) -> Result<i64> {
    let account = s.db.account(account_id)?;
    if account.main { Ok(account.user_id) } else { Err(AppError::NotFound) }
}
#[tauri::command]
pub(crate) fn main_play_get(s: State<'_, App>, account_id: i64) -> Result<(PlayOptions, Vec<GameProfile>)> {
    let user_id = owner(&s, account_id)?;
    Ok((options(&s, user_id)?, profiles(&s, user_id)?))
}
#[tauri::command]
pub(crate) fn main_play_options(s: State<'_, App>, account_id: i64, value: PlayOptions) -> Result<()> {
    save(&s, &options_key(owner(&s, account_id)?), &value)
}
#[tauri::command]
pub(crate) fn main_game_save(s: State<'_, App>, account_id: i64, universe_id: i64, profile: Option<GameProfile>) -> Result<()> {
    let user_id = owner(&s, account_id)?;
    if universe_id <= 0 { return Err(AppError::NotFound); }
    // These commands run on Tauri's main thread, so two saves cannot interleave.
    let mut values = profiles(&s, user_id)?;
    values.retain(|p| p.universe_id != universe_id);
    if let Some(mut profile) = profile {
        profile.name = profile.name.chars().filter(|c| !c.is_control()).take(120).collect();
        if profile.universe_id != universe_id || profile.root_place_id <= 0 || values.len() >= 250 {
            return Err(AppError::Invalid("Invalid game profile or the 250-profile limit was reached.".into()));
        }
        main_mode::validate(&profile.tuning, profile.volume)?;
        values.push(profile);
    }
    save(&s, &profiles_key(user_id), &values)
}

pub(crate) async fn for_join(s: &App, account_id: i64, user_id: i64, join: &crate::launcher::Join, cookie: &crate::vault::Secret) -> Option<GameProfile> {
    let mut values = profiles(s, user_id).ok()?;
    if values.is_empty() { return None; }
    let (place, universe) = match *join {
        crate::launcher::Join::Follow { user_id: friend } => {
            let mut rows = s.api.presence(account_id, cookie, &[friend]).await.ok()?;
            let presence = rows.drain(..).find(|p| p.user_id == friend)?;
            (presence.root_place_id.or(presence.place_id), presence.universe_id)
        }
        _ => (join.place_id(), None),
    };
    if let Some(id) = universe {
        return values.into_iter().find(|p| p.universe_id == id);
    }
    let place = place?;
    if let Some(index) = values.iter().position(|p| p.root_place_id == place) {
        return Some(values.swap_remove(index));
    }
    let id = match crate::commands::cached_game(s, place) {
        Some(info) => info.universe_id,
        None => tokio::time::timeout(std::time::Duration::from_secs(2), s.api.place_universe(place)).await.ok()?.ok()??,
    };
    values.into_iter().find(|p| p.universe_id == id)
}

#[derive(Default)]
pub(crate) struct Runtime {
    quiet: AtomicBool,
    protected: AtomicBool,
}

pub(crate) fn quiet(s: &App) -> bool { s.main_play.quiet.load(Relaxed) }
pub(crate) fn protect_alt(s: &App, account_id: i64) -> bool {
    s.main_play.protected.load(Relaxed) && s.db.main_account_id().ok().flatten() != Some(account_id)
}

/// Tracker calls this with its existing client snapshot. No process sampling without an active
/// overlay. Most frames need no work beyond the local state read.
pub(crate) fn update(app: &AppHandle, s: &App, main: Option<i64>, clients: &[(String, u32, u64, crate::model::Limits)]) {
    let playing = main.and_then(|account| clients.iter().find(|(id, ..)| s.tracker.get(id)
        .is_some_and(|i| i.account_id == account && i.state == InstanceState::InGame)).map(|c| (account, c)));
    let active = playing.and_then(|(account, client)| {
        let user_id = owner(s, account).ok()?;
        Some((options(s, user_id).unwrap_or_default(), client))
    });
    let quiet = active.is_some_and(|(p, _)| p.gaming);
    if s.main_play.quiet.swap(quiet, Relaxed) != quiet {
        let _ = app.emit("main-play://quiet", quiet);
    }
    s.main_play.protected.store(active.is_some_and(|(p, _)| p.protection), Relaxed);
    let overlay = active.filter(|(p, c)| p.overlay && crate::instances::process::foreground_pid() == Some(c.1));
    crate::main_overlay::update(app, overlay);
}

#[tauri::command]
pub(crate) fn main_play_quiet(s: State<'_, App>) -> bool { quiet(&s) }
