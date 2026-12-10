//! MAIN frame pacing, temporary alt limits, and explicitly requested load checks.
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use crate::{
    App, error::{AppError, Result}, frame_telemetry::{self, Frames}, instances::process,
    model::{AccountStatus, BulkRequest, BulkStage, Instance, InstanceState, LaunchTarget, SameServer, Settings, TunerMode, TunerTarget},
};

const SAMPLE_LIFETIME: Duration = Duration::from_secs(20);
const CAPACITY_KEY: &str = "main_tuner_capacity";

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Capacity {
    pub alts: u32,
    pub target: TunerTarget,
    #[serde(default)]
    pub limited: bool,
}

#[derive(Clone, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Trial {
    pub running: bool,
    pub message: String,
    pub completed: u32,
    pub total: u32,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TunerStatus {
    pub recorder_installed: bool,
    pub collector: String,
    pub main: Option<Frames>,
    pub bottleneck: Option<String>,
    pub step: u8,
    pub trial: Trial,
    pub capacity: Option<Capacity>,
}

#[derive(Clone, Default)]
struct Pressure {
    memory: bool,
    cpu: bool,
    gpu: bool,
    frame: bool,
}
impl Pressure {
    fn reason(&self) -> Option<&'static str> {
        if self.memory { Some("memory") }
        else if self.cpu { Some("cpu") }
        else if self.gpu { Some("gpu") }
        else if self.frame { Some("frame") }
        else { None }
    }
}

fn budget(target: TunerTarget) -> f64 {
    match target { TunerTarget::Strict => 24.0, TunerTarget::Balanced => 34.0, TunerTarget::Relaxed => 50.0 }
}

struct Sample {
    at: Instant,
    serial: u64,
    main_id: Option<String>,
    foreground: bool,
    alts: u32,
    readings: HashMap<String, Frames>,
    pressure: Pressure,
    target: TunerTarget,
}

#[derive(Default)]
struct Controller {
    step: u8,
    streak: u8,
    calm: u8,
}

impl Controller {
    fn observe(&mut self, stutter: bool) {
        if stutter {
            self.calm = 0;
            self.streak += 1;
            if self.streak >= 2 { self.step = (self.step + 1).min(3); self.streak = 0; }
        } else {
            self.streak = 0;
            self.calm += 1;
            if self.calm >= 3 { self.step = self.step.saturating_sub(1); self.calm = 0; }
        }
    }
}

#[derive(Default)]
pub struct Runtime {
    inner: Mutex<Inner>,
}
#[derive(Default)]
struct Inner {
    sample: Option<Sample>,
    collector: &'static str,
    control: Controller,
    trial: Trial,
    cancelled: bool,
    batch_id: Option<String>,
}

impl Runtime {
    fn lock(&self) -> MutexGuard<'_, Inner> { self.inner.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn frames(&self, instance: &str) -> Option<Frames> {
        self.lock().sample.as_ref().filter(|s| s.at.elapsed() < SAMPLE_LIFETIME)?.readings.get(instance).cloned()
    }
    pub fn step(&self, v: &Settings, main: Option<&str>) -> u8 {
        if !v.frame_telemetry || v.tuner_mode != TunerMode::Auto || main.is_none() { return 0; }
        let state = self.lock();
        if state.sample.as_ref().is_some_and(|s| s.at.elapsed() < SAMPLE_LIFETIME && s.main_id.as_deref() == main && s.target == v.tuner_target && s.foreground) {
            state.control.step
        } else { 0 }
    }
    pub fn measuring(&self) -> bool { self.lock().trial.running }
}

pub fn measured_capacity(s: &App) -> Option<Capacity> {
    s.db.setting_value(CAPACITY_KEY).ok().flatten().and_then(|v| serde_json::from_str(&v).ok())
}

#[tauri::command]
pub fn tuner_status(s: State<'_, App>) -> TunerStatus {
    let v = s.db.settings().unwrap_or_default();
    let installed = frame_telemetry::configured(&s);
    let capacity = measured_capacity(&s);
    let state = s.tuner.lock();
    let sample = state.sample.as_ref().filter(|p| p.at.elapsed() < SAMPLE_LIFETIME && v.frame_telemetry);
    TunerStatus {
        recorder_installed: installed,
        collector: if !v.frame_telemetry { "off" } else if !installed { "notInstalled" } else if state.collector.is_empty() { "waiting" } else { state.collector }.into(),
        main: sample.and_then(|p| p.readings.get(p.main_id.as_ref()?)).cloned(),
        bottleneck: sample.and_then(|p| p.pressure.reason()).map(str::to_owned),
        step: if v.tuner_mode == TunerMode::Off || sample.is_none() { 0 } else { state.control.step },
        trial: state.trial.clone(),
        capacity,
    }
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let handle = app.clone();
            let result = crate::launcher::update::blocking(move || {
                observe(&handle);
                Ok(())
            }).await;
            if let Err(error) = result { log::debug!("MAIN frame observation stopped: {error}"); }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    });
}

fn playing_main(s: &App) -> Option<Instance> {
    let id = s.db.main_account_id().ok().flatten()?;
    s.tracker.list().into_iter().find(|i| i.account_id == id && i.state == InstanceState::InGame && !i.held)
}

fn observe(app: &AppHandle) {
    let s = app.state::<App>();
    let Ok(v) = s.db.settings() else { return; };
    let clients = s.tracker.clients();
    if !v.frame_telemetry || clients.is_empty() || s.vault.is_locked() || !frame_telemetry::configured(&s) {
        let mut state = s.tuner.lock();
        state.sample = None;
        state.collector = "waiting";
        state.control = Controller::default();
        return;
    }
    let main = playing_main(&s);
    let front_before = process::foreground_pid();
    let targets: HashSet<_> = clients.iter().map(|(_, pid, ..)| *pid).collect();
    let captured = frame_telemetry::capture(&s, &targets);
    let front_after = process::foreground_pid();
    let current = s.tracker.clients();
    let frame_budget = main.as_ref().map_or(budget(v.tuner_target), |m| {
        let fps = m.main_game.as_ref().map(|profile| profile.tuning.fps)
            .or_else(|| crate::main_mode::prefs(&s.db, m.account_id).ok().map(|profile| profile.tuning().fps)).unwrap_or(0);
        if fps > 0 { budget(v.tuner_target).max(1200.0 / fps as f64) } else { budget(v.tuner_target) }
    });
    let alt_count = current.iter().filter(|(id, ..)| s.tracker.get(id).is_some_and(|i|
        i.state == InstanceState::InGame && main.as_ref().is_none_or(|m| m.account_id != i.account_id))).count() as u32;
    let same_main = main.as_ref().zip(playing_main(&s)).is_some_and(|(before, after)| before.id == after.id && before.pid == after.pid && before.place_id == after.place_id);
    let foreground = same_main && main.as_ref().is_some_and(|m| Some(m.pid) == front_before && Some(m.pid) == front_after);
    let readings: HashMap<String, Frames> = captured.as_ref().ok().map(|by_pid| current.iter()
        .filter(|client| clients.iter().any(|old| old.0 == client.0 && old.1 == client.1 && old.2 == client.2))
        .filter_map(|(id, pid, ..)| by_pid.get(pid).cloned().map(|frame| (id.clone(), frame)))
        .collect()).unwrap_or_default();
    let main_id = main.filter(|_| same_main).map(|m| m.id);
    let main_frame = main_id.as_ref().and_then(|id| readings.get(id));
    let system = foreground.then(|| s.metrics.system()).flatten();
    let gpu = foreground.then(|| s.metrics.sample(&current).into_iter().find(|m| Some(&m.instance_id) == main_id.as_ref()).and_then(|m| m.gpu_pct)).flatten();
    let pressure = Pressure {
        memory: system.is_some_and(|p| p.mem_used_mb >= p.mem_total_mb * 0.90 || p.mem_total_mb - p.mem_used_mb < 768.0),
        cpu: system.and_then(|p| p.cpu_pct).is_some_and(|p| p >= 90.0),
        gpu: gpu.is_some_and(|p| p >= 95.0),
        frame: main_frame.and_then(|x: &Frames| x.p99_ms).is_some_and(|p| p > frame_budget),
    };
    let valid = foreground && main_frame.is_some_and(|f| f.p99_ms.is_some());
    let mut state = s.tuner.lock();
    let serial = state.sample.as_ref().map_or(1, |x| x.serial.wrapping_add(1));
    if state.sample.as_ref().is_some_and(|old| old.main_id != main_id || old.target != v.tuner_target)
        || !valid || alt_count == 0 || v.tuner_mode == TunerMode::Off {
        state.control = Controller::default();
    } else if !state.trial.running {
        let prior = state.control.step;
        state.control.observe(pressure.frame);
        let step = state.control.step;
        if step != prior {
            log::info!("MAIN Tuner {:?}: background relief step {step}/3, {} active alts", v.tuner_mode, alt_count);
            if v.tuner_alerts && step == 1 && prior == 0 {
                let _ = app.emit("tuner://alert", "stutter");
            }
        }
    }
    state.collector = if captured.is_err() { "unavailable" } else if readings.is_empty() { "noFrames" } else { "ready" };
    state.sample = Some(Sample { at: Instant::now(), serial, main_id, foreground, alts: alt_count, readings, pressure, target: v.tuner_target });
}

#[tauri::command]
pub fn tuner_start(app: AppHandle, account_ids: Vec<i64>) -> Result<()> {
    let s = app.state::<App>();
    if s.vault.is_locked() { return Err(AppError::Locked); }
    if !s.db.settings()?.frame_telemetry || !frame_telemetry::configured(&s) {
        return Err(AppError::Invalid("Enable Windows frame telemetry first.".into()));
    }
    let main = playing_main(&s).ok_or_else(|| AppError::Invalid("Start MAIN and wait for it to join a game.".into()))?;
    let place = main.place_id.filter(|p| *p > 0).ok_or_else(|| AppError::Invalid("MAIN's current game is unavailable.".into()))?;
    let played = crate::instances::limits::played(&s);
    if account_ids.len() > 24 || account_ids.iter().copied().collect::<HashSet<_>>().len() != account_ids.len() {
        return Err(AppError::Invalid("Select up to 24 different alt accounts.".into()));
    }
    for id in &account_ids {
        let account = s.db.account(*id)?;
        if account.status != AccountStatus::Valid || played.contains(id) || s.tracker.has_live_client(*id) {
            return Err(AppError::Invalid("Select signed-in, stopped alts without Full Quality overrides.".into()));
        }
    }
    if !account_ids.is_empty() && (!s.db.settings()?.multi_instance || s.tracker.paused() || s.bulk.any_busy()) {
        return Err(AppError::Invalid("Enable multi-instance and resume client management before a limit check.".into()));
    }
    let mut state = s.tuner.lock();
    if state.trial.running { return Err(AppError::Busy("A Tuner check is already running.".into())); }
    state.cancelled = false;
    state.trial = Trial { running: true, message: "Focus MAIN's game while UnknownALT measures it.".into(), completed: 0, total: account_ids.len() as u32 };
    drop(state);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let s = handle.state::<App>();
        let checked = run_trial(&handle, &s, &main, place, account_ids).await;
        let cancelled = s.tuner.lock().cancelled;
        let message = if cancelled { "Check cancelled. Running clients were left open.".into() }
            else { checked.unwrap_or_else(|e| e.message()) };
        let mut state = s.tuner.lock();
        if let Some(batch) = state.batch_id.take() { let _ = s.bulk.cancel(&batch); }
        state.trial.running = false;
        state.trial.message = message;
        drop(state);
        if !cancelled && s.db.settings().is_ok_and(|v| v.tuner_alerts) {
            let _ = handle.emit("tuner://alert", "complete");
        }
    });
    Ok(())
}

#[tauri::command]
pub fn tuner_cancel(s: State<'_, App>) {
    let mut state = s.tuner.lock();
    state.cancelled = true;
    if let Some(batch) = &state.batch_id { let _ = s.bulk.cancel(batch); }
}

fn trial_ok(s: &App, main: &Instance) -> Result<()> {
    if s.tuner.lock().cancelled { return Err(AppError::Cancelled); }
    if s.vault.is_locked() || playing_main(s).is_none_or(|current| current.id != main.id || current.place_id != main.place_id) {
        return Err(AppError::Invalid("The MAIN session changed. Start the check again in its current game.".into()));
    }
    Ok(())
}

/// Use only fresh windows collected with MAIN foreground. Two consecutive windows must agree
/// before calling a limit or recording stable capacity.
async fn measure(s: &App, main: &Instance, alts: Option<u32>, target: TunerTarget) -> Result<(Option<&'static str>, u32)> {
    let serial = || s.tuner.lock().sample.as_ref().map_or(0, |r| r.serial);
    let mut last_serial = serial();
    let started = Instant::now();
    let mut previous = None;
    while started.elapsed() < Duration::from_secs(50) {
        trial_ok(s, main)?;
        {
            let state = s.tuner.lock();
            if let Some(r) = state.sample.as_ref().filter(|r| r.serial != last_serial) {
                last_serial = r.serial;
                let valid = r.foreground && r.main_id.as_deref() == Some(&main.id) && r.target == target
                    && alts.is_none_or(|n| n == r.alts) && r.readings.get(&main.id).is_some_and(|f| f.p99_ms.is_some());
                if valid {
                    let result = (r.pressure.reason(), r.alts);
                    if previous == Some(result) { return Ok(result); }
                    previous = Some(result);
                } else { previous = None; }
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err(AppError::Invalid("No stable MAIN frame measurements. Keep its game in front and check Windows frame capture access.".into()))
}

async fn run_trial(app: &AppHandle, s: &App, main: &Instance, place: i64, ids: Vec<i64>) -> Result<String> {
    let target = s.db.settings()?.tuner_target;
    let (first, measured_alts) = measure(s, main, None, target).await?;
    if let Some(reason) = first {
        return Ok(format!("MAIN reached the {reason} limit with {measured_alts} running alts."));
    }
    if ids.is_empty() {
        return Ok(format!("MAIN stayed within the selected target with {measured_alts} running alts."));
    }
    let mut stable = measured_alts;
    for id in ids {
        trial_ok(s, main)?;
        let batch = crate::launcher::bulk::start(app.clone(), BulkRequest {
            account_ids: vec![id], target: LaunchTarget::Place { place_id: place, launch_data: None },
            delay_ms: s.db.settings()?.launch_delay_ms, same_server: SameServer::Off, fps_cap: None, favourite_id: None,
        })?;
        s.tuner.lock().batch_id = Some(batch.clone());
        let started = Instant::now();
        loop {
            trial_ok(s, main)?;
            let row = s.bulk.current().filter(|p| p.batch_id == batch).and_then(|p| p.items.into_iter().next());
            match row.map(|r| r.stage) {
                Some(BulkStage::InGame) => break,
                Some(BulkStage::Failed { .. } | BulkStage::Cancelled | BulkStage::Done) | None => {
                    return Ok("A selected alt did not join. See the launch panel for its result.".into());
                }
                _ if started.elapsed() >= Duration::from_secs(120) => return Ok("A selected launch timed out or is waiting for resources.".into()),
                _ => tokio::time::sleep(Duration::from_millis(500)).await,
            }
        }
        s.tuner.lock().batch_id = None;
        let (limit, count) = measure(s, main, Some(stable + 1), target).await?;
        if let Some(reason) = limit {
            save_capacity(s, stable, target, true)?;
            return Ok(format!("Stopped at the {reason} limit. MAIN met the target with {stable} alts. Running clients were left open."));
        }
        stable = count;
        s.tuner.lock().trial.completed += 1;
    }
    save_capacity(s, stable, target, false)?;
    Ok(format!("MAIN met the selected target with {stable} alts. No limit was reached in this check."))
}

fn save_capacity(s: &App, alts: u32, target: TunerTarget, limited: bool) -> Result<()> {
    let json = serde_json::to_string(&Capacity { alts, target, limited }).map_err(|e| AppError::Internal(e.to_string()))?;
    s.db.set_setting_value(CAPACITY_KEY, Some(&json))
}

/// The confirmed suggestion affects future launches only. Effective group/account overrides,
/// existing performance choices, and protected clients keep their values.
#[tauri::command]
pub fn tuner_apply_suggestion(app: AppHandle, s: State<'_, App>, account_ids: Vec<i64>) -> Result<u32> {
    if s.vault.is_locked() { return Err(AppError::Locked); }
    if !measured_capacity(&s).is_some_and(|c| c.limited) || account_ids.is_empty() || account_ids.len() > 24 {
        return Err(AppError::Invalid("A measured limit and up to 24 selected accounts are required.".into()));
    }
    let v = s.db.settings()?;
    let mut changed = 0;
    for id in account_ids.into_iter().collect::<HashSet<_>>() {
        let account = s.db.effective(id)?;
        if account.main || account.full_quality || s.tracker.has_live_client(id) { continue; }
        let mut profile = account.profile.clone().unwrap_or_default();
        let before = profile.clone();
        if account.fps_cap.is_none() && profile.fps_cap.is_none() && (v.fps_cap == 0 || v.fps_cap > 30) { profile.fps_cap = Some(30); }
        if profile.low_graphics.is_none() && !v.low_graphics { profile.low_graphics = Some(true); }
        if before != profile {
            crate::performance::check(&profile, &v)?;
            s.db.update_account(id, &crate::model::AccountPatch { profile: Some(profile), ..Default::default() })?;
            changed += 1;
        }
    }
    crate::commands::accounts_changed(&app);
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sustained_stutter_adds_one_step_and_resources_return_gradually() {
        let mut control = Controller::default();
        control.observe(true);
        assert_eq!(control.step, 0);
        control.observe(false);
        for _ in 0..4 { control.observe(true); }
        assert_eq!(control.step, 2);
        for _ in 0..2 { control.observe(false); }
        assert_eq!(control.step, 2);
        control.observe(false);
        assert_eq!(control.step, 1);
        for _ in 0..3 { control.observe(false); }
        assert_eq!(control.step, 0);
    }
}
