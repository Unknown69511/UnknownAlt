//! Preferences for the designated Main Account, separate from farming profiles.
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

use crate::{App, error::{AppError, Result}, model::Limits, storage::Db};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) enum MainProfile {
    Maximum,
    Balanced,
    #[default]
    RobloxDefaults,
    MaxAlts,
    UltraAlts,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) enum MainPriority {
    #[default]
    Native,
    High,
    Normal,
    BelowNormal,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) enum MainWindowMode {
    #[default]
    Native,
    Windowed,
    Maximized,
    Borderless,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, TS, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub(crate) struct MainTuning {
    pub fps: u32,
    pub graphics: u8,
    pub priority: MainPriority,
    pub cpu_cap: u8,
    pub monitor: String,
    pub window_mode: MainWindowMode,
    pub width: u32,
    pub height: u32,
}

impl MainProfile {
    fn preset(self) -> MainTuning {
        use MainPriority as Cpu;
        let (fps, graphics, priority) = match self {
            Self::Maximum => (360, 10, Cpu::High),
            Self::Balanced => (60, 5, Cpu::Normal),
            Self::RobloxDefaults => (0, 0, Cpu::Native),
            Self::MaxAlts => (10, 1, Cpu::BelowNormal),
            Self::UltraAlts => (5, 1, Cpu::BelowNormal),
            Self::Custom => unreachable!("custom tuning is loaded from preferences"),
        };
        MainTuning { fps, graphics, priority, ..MainTuning::default() }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub(crate) struct MainPrefs {
    pub profile: MainProfile,
    pub custom: MainTuning,
    pub volume: u8,
    pub muted: bool,
    pub smart_priority: bool,
}

impl Default for MainPrefs {
    fn default() -> Self {
        Self {
            profile: MainProfile::RobloxDefaults,
            custom: MainProfile::Maximum.preset(),
            volume: 100,
            muted: false,
            smart_priority: false,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyPrefs {
    fps: u32,
    low_graphics: bool,
    cpu_cap: u8,
    volume: Option<u8>,
    muted: bool,
    smart_priority: bool,
}

impl From<LegacyPrefs> for MainPrefs {
    fn from(old: LegacyPrefs) -> Self {
        let mut prefs = Self { volume: old.volume.unwrap_or(100), muted: old.muted, smart_priority: old.smart_priority, ..Self::default() };
        if old.fps != 0 || old.low_graphics || old.cpu_cap != 0 {
            prefs.profile = MainProfile::Custom;
            prefs.custom = MainTuning { fps: old.fps, graphics: u8::from(old.low_graphics), cpu_cap: old.cpu_cap, ..MainTuning::default() };
        }
        prefs
    }
}

fn decode(value: &str) -> serde_json::Result<MainPrefs> {
    let value: serde_json::Value = serde_json::from_str(value)?;
    if value.get("profile").is_some() {
        serde_json::from_value(value)
    } else {
        serde_json::from_value::<LegacyPrefs>(value).map(Into::into)
    }
}

fn key(user_id: i64) -> String { format!("main_client:{user_id}") }

pub(crate) fn prefs(db: &Db, account_id: i64) -> Result<MainPrefs> {
    let account = db.account(account_id)?;
    db.setting_value(&key(account.user_id))?
        .map(|value| decode(&value).map_err(|e| AppError::Internal(e.to_string())))
        .unwrap_or_else(|| Ok(LegacyPrefs { fps: account.fps_cap.unwrap_or(0), ..LegacyPrefs::default() }.into()))
}

impl MainPrefs {
    pub fn tuning(&self) -> MainTuning {
        if self.profile == MainProfile::Custom { return self.custom.clone(); }
        MainTuning {
            monitor: self.custom.monitor.clone(), window_mode: self.custom.window_mode,
            width: self.custom.width, height: self.custom.height,
            ..self.profile.preset()
        }
    }
}

impl MainTuning {
    pub fn limits(&self) -> Limits {
        Limits { cpu_cap: Some(self.cpu_cap).filter(|&v| v != 0), ..Limits::default() }
    }
}

pub(crate) fn mix(volume: u8, muted: bool, pid: u32, started: u64) -> Result<crate::instances::audio::AudioLevel> {
    crate::instances::audio::mix(pid, started, Some(crate::instances::audio::AudioChange {
        volume: Some(volume), muted: Some(muted),
    }))
}

pub(super) fn validate(tuning: &MainTuning, volume: u8) -> Result<()> {
    crate::commands::launch_fps(Some(tuning.fps))?;
    let valid_size = (tuning.width, tuning.height) == (0, 0)
        || ((640..=7680).contains(&tuning.width) && (360..=4320).contains(&tuning.height));
    if volume > 100 || tuning.cpu_cap > 100 || tuning.graphics > 10 || !valid_size || tuning.monitor.len() > 128 {
        return Err(AppError::Invalid("The Main Account performance settings are out of range.".into()));
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn main_prefs(s: State<'_, App>, account_id: i64) -> Result<MainPrefs> {
    if s.db.main_account_id()? != Some(account_id) { return Err(AppError::NotFound); }
    prefs(&s.db, account_id)
}

#[tauri::command]
pub(crate) async fn main_save_prefs(app: AppHandle, account_id: i64, settings: MainPrefs) -> Result<bool> {
    validate(&settings.custom, settings.volume)?;
    let s = app.state::<App>();
    let account = s.db.account(account_id)?;
    if !account.main { return Err(AppError::NotFound); }
    let previous = prefs(&s.db, account_id)?;
    let json = serde_json::to_string(&settings).map_err(|e| AppError::Internal(e.to_string()))?;
    s.db.set_setting_value(&key(account.user_id), Some(&json))?;
    if (previous.volume, previous.muted) == (settings.volume, settings.muted) {
        return Ok(true);
    }
    let running = s.tracker.clients().into_iter().find(|(id, ..)| {
        s.tracker.get(id).is_some_and(|i| i.account_id == account_id)
    });
    let Some((_, pid, started, _)) = running else { return Ok(true); };
    if s.tracker.clients().into_iter().find(|(_, p, _, _)| *p == pid)
        .and_then(|(id, ..)| s.tracker.get(&id)).is_some_and(|i| i.main_game.is_some()) { return Ok(true); }
    crate::launcher::update::blocking(move || Ok(mix(settings.volume, settings.muted, pid, started).is_ok())).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_and_new_profiles_preserve_main_preferences() {
        let legacy = decode(r#"{"fps":72,"lowGraphics":true,"cpuCap":30,"volume":40,"muted":true,"smartPriority":true}"#).unwrap();
        assert_eq!(legacy.profile, MainProfile::Custom);
        assert_eq!((legacy.tuning().fps, legacy.tuning().graphics, legacy.tuning().limits().cpu_cap), (72, 1, Some(30)));
        assert_eq!((legacy.volume, legacy.muted, legacy.smart_priority), (40, true, true));
        let mut prefs = MainPrefs::default();
        assert_eq!(prefs.tuning(), MainTuning::default());
        assert_eq!(prefs.custom, MainProfile::Maximum.preset());
        prefs.custom.monitor = "Fixture monitor".into();
        prefs.custom.width = 1920;
        prefs.custom.height = 1080;
        prefs.custom.window_mode = MainWindowMode::Windowed;
        prefs.profile = MainProfile::MaxAlts;
        assert_eq!((prefs.tuning().fps, prefs.tuning().graphics), (10, 1));
        prefs.profile = MainProfile::UltraAlts;
        assert_eq!((prefs.tuning().fps, prefs.tuning().graphics), (5, 1));
        let mut restored = decode(&serde_json::to_string(&prefs).unwrap()).unwrap();
        restored.profile = MainProfile::Custom;
        assert_eq!(restored.tuning(), prefs.custom);
    }
}
