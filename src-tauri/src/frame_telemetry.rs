//! Capture graphics presents using the pinned PresentMon console binary. No injected code,
//! keyboard telemetry, saved trace files, or system-wide configuration changes.
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use crate::{App, error::{AppError, Result}};

const FILE: &str = "PresentMon-2.6.1-x64.exe";
const SIZE: usize = 980_320;
const SHA256: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
const SOURCE: &str = "https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe";
const CSV_LIMIT: u64 = 12 * 1024 * 1024;
static DOWNLOADING: AtomicBool = AtomicBool::new(false);

fn binary(s: &App) -> PathBuf { s.data_dir.join(FILE) }
pub fn configured(s: &App) -> bool { binary(s).is_file() }

fn matches_release(bytes: &[u8]) -> bool {
    bytes.len() == SIZE && format!("{:x}", Sha256::digest(bytes)) == SHA256
}

fn pin(path: &Path) -> Result<File> {
    let mut file = OpenOptions::new().read(true).share_mode(1).open(path)
        .map_err(|_| AppError::Invalid("Install the optional frame recorder in Performance settings.".into()))?;
    let mut bytes = Vec::with_capacity(SIZE);
    (&mut file).take(SIZE as u64 + 1).read_to_end(&mut bytes)?;
    if !matches_release(&bytes) {
        return Err(AppError::Invalid("The frame recorder did not match the published SHA-256.".into()));
    }
    Ok(file)
}

#[tauri::command]
pub async fn tuner_install_recorder(app: AppHandle) -> Result<()> {
    let s = app.state::<App>();
    if s.vault.is_locked() { return Err(AppError::Locked); }
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Err(AppError::Busy("The frame recorder is already downloading.".into()));
    }
    struct Reset;
    impl Drop for Reset { fn drop(&mut self) { DOWNLOADING.store(false, Ordering::SeqCst); } }
    let _reset = Reset;
    let path = binary(&s);
    if pin(&path).is_ok() { return Ok(()); }
    let network = |_| AppError::Network("Could not download the official frame recorder from GitHub.".into());
    let client = reqwest::Client::builder().timeout(Duration::from_secs(40))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 4 && attempt.url().scheme() == "https"
                && matches!(attempt.url().host_str(), Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com"))
            { attempt.follow() } else { attempt.stop() }
        })).build().map_err(network)?;
    let mut response = client.get(SOURCE).send().await.map_err(network)?.error_for_status().map_err(network)?;
    let mut bytes = Vec::with_capacity(SIZE);
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if bytes.len() + chunk.len() > SIZE {
            return Err(AppError::Invalid("The frame recorder was larger than the published asset.".into()));
        }
        bytes.extend_from_slice(&chunk);
    }
    if !matches_release(&bytes) {
        return Err(AppError::Invalid("The frame recorder failed SHA-256 verification.".into()));
    }
    let pending = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&pending)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&pending, path)?;
        Ok(())
    })();
    if result.is_err() { let _ = std::fs::remove_file(pending); }
    result
}

#[derive(Clone, Debug, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Frames {
    pub fps: f64,
    pub low: Option<f64>,
    pub p99_ms: Option<f64>,
    pub graph: Vec<f64>,
}

fn summarize(frames: Vec<f64>) -> Option<Frames> {
    if frames.len() < 12 { return None; }
    let fps = 1000.0 * frames.len() as f64 / frames.iter().sum::<f64>();
    let graph = frames.chunks(frames.len().div_ceil(60))
        .map(|chunk| chunk.iter().copied().fold(0.0, f64::max)).collect();
    let n = frames.len();
    let mut ordered = frames;
    ordered.sort_unstable_by(f64::total_cmp);
    let tail = &ordered[n - n.div_ceil(100)..];
    let low = (n >= 100).then(|| 1000.0 * tail.len() as f64 / tail.iter().sum::<f64>());
    let p99_ms = ordered[(n * 99).div_ceil(100) - 1];
    Some(Frames { fps, low, p99_ms: Some(p99_ms), graph })
}

fn read_csv(csv: &str, allowed: &HashSet<u32>) -> HashMap<u32, Frames> {
    let mut rows = csv.lines();
    let Some(header) = rows.next() else { return HashMap::new(); };
    let header: Vec<_> = header.trim_start_matches('\u{feff}').split(',').collect();
    let columns = ["ProcessID", "SwapChainAddress", "MsBetweenPresents"].map(|name| header.iter().position(|s| *s == name));
    let [Some(pid_idx), Some(chain_idx), Some(ms_idx)] = columns else { return HashMap::new(); };
    let mut chains: HashMap<u32, HashMap<&str, Vec<f64>>> = HashMap::new();
    for row in rows {
        let columns: Vec<_> = row.split(',').collect();
        let Some(pid) = columns.get(pid_idx).and_then(|x| x.parse::<u32>().ok()).filter(|x| allowed.contains(x)) else { continue; };
        let (Some(chain), Some(ms)) = (columns.get(chain_idx), columns.get(ms_idx).and_then(|x| x.parse::<f64>().ok())) else { continue; };
        if !(0.01..=5000.0).contains(&ms) { continue; }
        let by_chain = chains.entry(pid).or_default();
        if by_chain.len() >= 16 && !by_chain.contains_key(chain) { continue; }
        let values = by_chain.entry(chain).or_default();
        if values.len() < 8192 { values.push(ms); }
    }
    chains.into_iter().filter_map(|(pid, chains)| {
        let primary = chains.into_values().max_by_key(Vec::len)?;
        summarize(primary).map(|r| (pid, r))
    }).collect()
}

pub fn capture(s: &App, targets: &HashSet<u32>) -> Result<HashMap<u32, Frames>> {
    let path = binary(s);
    let _pin = pin(&path)?;
    let mut child = Command::new(path)
        .args(["--output_stdout", "--no_console_stats", "--no_track_input", "--no_track_gpu",
            "--no_track_display", "--v1_metrics", "--timed", "5", "--terminate_after_timed",
            "--process_name", "RobloxPlayerBeta.exe", "--session_name"])
        .arg(format!("UnknownALT-{}", uuid::Uuid::new_v4()))
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000)
        .spawn()?;
    let pipe = child.stdout.take().expect("piped stdout");
    let output = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.take(CSV_LIMIT + 1).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    });
    let started = Instant::now();
    let exit = loop {
        if let Ok(Some(status)) = child.try_wait() { break Some(status); }
        if started.elapsed() >= Duration::from_secs(12) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(125));
    };
    let bytes = output.join().map_err(|_| AppError::Internal("Could not read the frame recorder output.".into()))??;
    if !exit.is_some_and(|code| code.success()) || bytes.len() as u64 > CSV_LIMIT {
        return Err(AppError::Invalid("Windows frame capture is unavailable. Check Windows Performance Log Users access and close other frame capture tools.".into()));
    }
    let csv = String::from_utf8_lossy(&bytes);
    Ok(read_csv(&csv, targets))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_samples_are_scoped_to_the_managed_pid_and_primary_swap_chain() {
        let mut csv = String::from("Application,ProcessID,SwapChainAddress,MsBetweenPresents\n");
        for _ in 0..99 { csv.push_str("RobloxPlayerBeta.exe,11,0x1,16\n"); }
        csv.push_str("RobloxPlayerBeta.exe,11,0x1,40\nRobloxPlayerBeta.exe,11,0x2,4\nRobloxPlayerBeta.exe,22,0x1,7\n");
        let result = read_csv(&csv, &HashSet::from([11]));
        assert_eq!(result.len(), 1);
        assert_eq!(result[&11].low, Some(25.0));
        assert!((61.0..63.0).contains(&result[&11].fps));
        assert!(result[&11].graph.contains(&40.0));
        assert!(read_csv(&csv, &HashSet::from([22])).is_empty());
    }
}
