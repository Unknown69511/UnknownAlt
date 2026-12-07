use std::future::Future;
use tokio::sync::Mutex;
use crate::{activity, commands::now_ms, error::{AppError, Result}, storage::Db};

const KEY: &str = "vault_wrong_attempts_v1";
static TURN: Mutex<()> = Mutex::const_new(());

fn wait_ms(failures: u32, last: i64, now: i64) -> i64 {
    if failures < 3 { return 0; }
    let delay = (2_000_i64 * (1 << (failures - 3).min(8))).min(300_000);
    delay.saturating_sub(now.saturating_sub(last).max(0)).max(0)
}

pub async fn attempt<T>(db: &Db, check: impl Future<Output = Result<T>>) -> Result<T> {
    let _turn = TURN.lock().await;
    let (count, at): (u32, i64) = db.setting_value(KEY)?.as_deref()
        .and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
    let remaining = wait_ms(count, at, now_ms());
    if remaining > 0 {
        return Err(AppError::Wait(format!("Too many incorrect vault attempts. Try again in {} seconds.", (remaining + 999) / 1_000)));
    }
    match check.await {
        Err(AppError::WrongPassword) => {
            db.set_setting_value(KEY, Some(&format!("[{},{}]", count.saturating_add(1), now_ms())))?;
            activity::record(db, activity::Kind::UnlockFailed, None, None);
            Err(AppError::WrongPassword)
        }
        Ok(value) => {
            if count != 0 && let Err(error) = db.set_setting_value(KEY, None) {
                log::warn!("Could not clear the vault attempt count: {error}");
            }
            Ok(value)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::wait_ms;
    #[test]
    fn backoff_is_bounded_and_expires() {
        assert_eq!(wait_ms(2, 0, 0), 0);
        assert_eq!(wait_ms(3, 0, 0), 2_000);
        assert_eq!(wait_ms(4, 1_000, 500), 4_000);
        assert_eq!(wait_ms(4, 0, 4_000), 0);
        assert_eq!(wait_ms(u32::MAX, 0, 0), 300_000);
    }
}
