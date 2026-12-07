//! What UnknownAlt looks at by itself while it runs, so trouble is known before a launch finds it:
//! every account's sign-in (`settings.sign_in_watch`: 90 s after start, then every 6 hours), only
//! with the vault unlocked, one account at a time.

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::App;
use crate::commands;
use crate::model::AccountStatus;

const SIGN_IN_FIRST: Duration = Duration::from_secs(90);
const SIGN_IN_EVERY: Duration = Duration::from_secs(6 * 3600);
/// When a check couldn't run (switched off, locked, a launch under way): looked at again this soon.
const SIGN_IN_RETRY: Duration = Duration::from_secs(5 * 60);
/// A sign-in checked within this long isn't asked about again by the watch.
const JUST_CHECKED_MS: i64 = 10 * 60_000;

/// Runs for the app's lifetime.
pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SIGN_IN_FIRST).await;
        loop {
            let wait = if sign_ins(&app).await { SIGN_IN_EVERY } else { SIGN_IN_RETRY };
            tokio::time::sleep(wait).await;
        }
    });
}

/// Checks the sign-in of every account not known dead already (`commands::validate_accounts`:
/// one that died is marked, and told to Discord). False when it didn't run now.
async fn sign_ins(app: &AppHandle) -> bool {
    let s = app.state::<App>();
    if !s.db.settings().is_ok_and(|v| v.sign_in_watch) || s.vault.is_locked() || s.bulk.any_busy() || crate::main_play::quiet(&s) {
        return false;
    }
    // Not one checked a moment ago (the Accounts list checks once when it first shows).
    let stale = commands::now_ms() - JUST_CHECKED_MS;
    let ids: Vec<i64> = match s.db.accounts() {
        Ok(list) => list.into_iter().filter(|a| a.status != AccountStatus::Invalid && a.status_checked_at.is_none_or(|t| t < stale)).map(|a| a.id).collect(),
        Err(e) => {
            log::info!("sign-in watch: accounts unreadable: {e}");
            return false;
        }
    };
    if ids.is_empty() {
        maintain_sessions(app, &s).await;
        return true;
    }
    log::debug!("sign-in watch: checking {} accounts", ids.len());
    let checked = commands::validate_accounts(app, &s, Some(ids)).await.inspect_err(|e| log::info!("sign-in watch: not checked: {e}")).is_ok();
    if checked { maintain_sessions(app, &s).await; }
    checked
}

async fn maintain_sessions(app: &AppHandle, state: &App) {
    const EVERY_MS: i64 = 3 * 86_400_000;
    if !state.db.settings().is_ok_and(|v| v.session_maintenance && v.sign_in_watch)
        || crate::data_dir_overridden() { return; }
    let Ok(accounts) = state.db.accounts() else { return; };
    for account in accounts.into_iter().filter(|a| a.status == AccountStatus::Valid) {
        if state.vault.is_locked() || state.bulk.any_busy() || crate::main_play::quiet(state)
            || crate::webview::browsing(app) || crate::webview::signing_in(app)
            || !state.db.settings().is_ok_and(|v| v.session_maintenance && v.sign_in_watch)
        { break; }
        let id = account.id;
        let key = format!("session_maintenance_v1:{id}");
        let now = commands::now_ms();
        let Ok(previous) = state.db.setting_value(&key) else { continue; };
        let Some(previous) = previous.and_then(|text| text.parse::<i64>().ok()) else {
            // Start the three-day clock when the user enables maintenance, without rotating on enable.
            let _ = state.db.set_setting_value(&key, Some(&now.to_string()));
            continue;
        };
        if now.saturating_sub(previous) < EVERY_MS { continue; }
        let Some(_claim) = state.tracker.claim(id) else { continue; };
        let Ok((user_id, encrypted)) = state.db.account_cookie(id) else { continue; };
        let aad = crate::vault::cookie_aad(user_id);
        let Ok(cookie) = state.vault.decrypt_secret(&aad, &encrypted) else { break; };
        // Record the attempt, including refusals, so a failed maintenance does not retry indefinitely.
        if state.db.set_setting_value(&key, Some(&now.to_string())).is_err() { break; }
        match state.api.refresh_saved_session(&cookie).await {
            Ok(fresh) => match state.vault.encrypt(&aad, fresh.expose().as_bytes()) {
                Ok(blob) => {
                    if !state.db.replace_cookie_if_current(id, &encrypted, &blob).unwrap_or(false) {
                        log::warn!("Session maintenance could not save the replacement for account {id}");
                    }
                }
                Err(crate::error::AppError::Locked) => state.store_rotated(id, fresh),
                Err(e) => log::warn!("Session maintenance could not encrypt the replacement for account {id}: {e}"),
            },
            Err(error) => {
                let _ = commands::record_cookie_error(app, state, id, &error);
                if matches!(error, crate::error::AppError::RateLimited(_) | crate::error::AppError::Network(_)) { break; }
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}
