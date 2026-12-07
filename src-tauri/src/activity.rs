//! Local activity entries deliberately exclude raw log text, cookies and server codes.
use crate::{App, error::Result, storage::Db};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

pub const RETENTION_MS: i64 = 14 * 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Joined, Disconnected, Crashed, Hung, MemoryRestart, TimedRestart,
    Reauthenticated, UnlockFailed, CookieRevealed, CookieCopied, BackupSaved, VaultChanged,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Joined => "joined", Self::Disconnected => "disconnected",
            Self::Crashed => "crashed", Self::Hung => "hung",
            Self::MemoryRestart => "memoryRestart", Self::TimedRestart => "timedRestart",
            Self::Reauthenticated => "reauthenticated", Self::UnlockFailed => "unlockFailed",
            Self::CookieRevealed => "cookieRevealed", Self::CookieCopied => "cookieCopied",
            Self::BackupSaved => "backupSaved", Self::VaultChanged => "vaultChanged",
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityEntry {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub account_id: Option<i64>,
    pub place_id: Option<i64>,
}

pub fn record(db: &Db, kind: Kind, account_id: Option<i64>, place_id: Option<i64>) {
    if let Err(error) = db.record_activity(kind, account_id, place_id, crate::commands::now_ms()) {
        log::warn!("Could not record activity {}: {error}", kind.as_str());
    }
}

#[tauri::command(async)]
pub fn activity_list(s: State<'_, App>) -> Result<Vec<ActivityEntry>> {
    if s.vault.is_locked() { return Err(crate::error::AppError::Locked); }
    s.db.activity_since(crate::commands::now_ms() - RETENTION_MS)
}
