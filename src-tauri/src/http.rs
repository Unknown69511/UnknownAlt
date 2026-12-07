//! Public HTTPS and a session-only ledger of the app's own HTTP destinations.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

static HOSTS: LazyLock<Mutex<BTreeMap<String, HostUse>>> = LazyLock::new(Default::default);

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostUse {
    host: String,
    requests: u32,
    last_at: i64,
}

pub fn note(url: &reqwest::Url) {
    let Some(host) = url.host_str() else { return; };
    let mut hosts = HOSTS.lock().unwrap_or_else(|error| error.into_inner());
    if hosts.len() >= 64 && !hosts.contains_key(host) { return; }
    let entry = hosts.entry(host.to_owned()).or_insert_with(|| HostUse { host: host.to_owned(), requests: 0, last_at: 0 });
    entry.requests = entry.requests.saturating_add(1);
    entry.last_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as i64);
}

#[tauri::command]
pub fn external_hosts() -> Vec<HostUse> {
    HOSTS.lock().unwrap_or_else(|error| error.into_inner()).values().cloned().collect()
}

use std::time::Duration;

use reqwest::redirect::Policy;

/// HTTPS only, no redirects, named `UnknownAlt/<version>`. None (logged under `who`) when it can't be built.
pub fn client(who: &str) -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("UnknownAlt/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .build()
        .inspect_err(|e| log::warn!("{who}: http client unavailable: {e}"))
        .ok()
}

/// The body of a 2xx answer, at most `max` bytes, as UTF-8; None (logged under `who`) otherwise.
pub async fn text(who: &str, sent: reqwest::Result<reqwest::Response>, max: usize) -> Option<String> {
    let mut resp = sent.map_err(|e| log::info!("{who}: unreachable: {}", e.without_url())).ok()?;
    note(resp.url());
    if !resp.status().is_success() {
        log::info!("{who}: answered HTTP {}", resp.status().as_u16());
        return None;
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| log::info!("{who}: cut off: {}", e.without_url())).ok()? {
        if out.len() + chunk.len() > max {
            log::info!("{who}: sent more than {max} bytes");
            return None;
        }
        out.extend_from_slice(&chunk);
    }
    String::from_utf8(out).inspect_err(|_| log::info!("{who}: sent text that isn't UTF-8")).ok()
}
