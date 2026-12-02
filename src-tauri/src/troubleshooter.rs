//! Evidence-based local checks. No telemetry, sponsor request, credentials or remote diagnosis.
use crate::{
    App,
    error::{AppError, Result},
    model::{CrashKind, IdleReminderStatus, Instance, InstanceState},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Repair {
    RescanInstallation,
    CancelPendingLaunches,
    RetryAutomation,
    ReinstallRoblox,
}
impl Repair {
    pub fn major(self) -> bool {
        self == Self::ReinstallRoblox
    }
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Diagnosis {
    pub id: String,
    pub title: String,
    pub cause: String,
    pub solutions: Vec<String>,
    pub severity: String,
    pub fix: Option<Repair>,
    pub needs_confirmation: bool,
}
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TroubleshootReport {
    pub findings: Vec<Diagnosis>,
    pub checks: Vec<String>,
    pub repairs: Vec<RepairResult>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RepairStatus {
    Repairing,
    Resolved,
    Failed,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepairResult {
    pub id: String,
    pub title: String,
    pub status: RepairStatus,
    pub detail: String,
    pub next_action: Option<String>,
    /// Seconds until another explicit attempt is allowed.
    pub retry_in: u32,
}

static REPAIR_GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static REPAIRS: Mutex<Vec<Attempt>> = Mutex::new(Vec::new());
const RETRY_DELAY: Duration = Duration::from_secs(60);

struct Attempt {
    at: Instant,
    result: RepairResult,
}

fn attempts() -> std::sync::MutexGuard<'static, Vec<Attempt>> {
    REPAIRS.lock().unwrap_or_else(|e| e.into_inner())
}

fn recent_repairs() -> Vec<RepairResult> {
    attempts().iter().map(|attempt| {
        let mut result = attempt.result.clone();
        if result.status == RepairStatus::Failed {
            result.retry_in = retry_seconds(attempt.at);
        }
        result
    }).collect()
}

fn retry_seconds(at: Instant) -> u32 {
    RETRY_DELAY.saturating_sub(at.elapsed()).as_millis().div_ceil(1000) as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Connection,
    Refused,
    SignIn,
    RateLimit,
    Dependency,
    Storage,
    Other,
}
static RECENT: Mutex<Option<(Instant, Failure)>> = Mutex::new(None);
pub fn record_error(error: &AppError) {
    let failure = match error {
        AppError::Network(_) => Failure::Connection,
        AppError::Roblox(_) if error.is_forbidden() => Failure::Refused,
        AppError::CookieInvalid | AppError::Challenge | AppError::BoundSessionRequired => {
            Failure::SignIn
        }
        AppError::RateLimited(_) => Failure::RateLimit,
        AppError::Crypto | AppError::Storage(_) => Failure::Storage,
        AppError::Internal(why) if why.contains("WebView2") => Failure::Dependency,
        AppError::Internal(_) | AppError::Roblox(_) => Failure::Other,
        _ => return,
    };
    *RECENT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), failure));
}

#[derive(Default)]
struct Evidence {
    frozen_recovery: bool,
    disconnected_recovery: bool,
    missing_client: bool,
    missing_runtime: bool,
    damaged_client: bool,
    stalled: bool,
    frozen: bool,
    confirmed_crash: bool,
    unconfirmed_exit: bool,
    disconnected: bool,
    idle_disconnected: bool,
    sign_in: bool,
    public_guard: bool,
    vpn: bool,
    resource_wait: bool,
    paused: bool,
    recent: Option<Failure>,
}
fn finding(
    id: &str,
    title: &str,
    cause: &str,
    solutions: &[&str],
    fix: Option<Repair>,
    severe: bool,
) -> Diagnosis {
    Diagnosis {
        id: id.into(),
        title: title.into(),
        cause: cause.into(),
        solutions: solutions.iter().map(|s| (*s).into()).collect(),
        severity: if severe { "error" } else { "warning" }.into(),
        needs_confirmation: fix.is_some_and(Repair::major),
        fix,
    }
}
fn assess(e: &Evidence) -> Vec<Diagnosis> {
    let mut out = Vec::new();
    if e.missing_runtime || e.recent == Some(Failure::Dependency) {
        out.push(finding("webview2","WebView2 dependency needs attention","The required browser runtime could not be detected or initialized.",
            &["Run the UnknownALT installer again to repair its Microsoft WebView2 prerequisite.","Keep Windows 10 1809 or newer and use the x64 build. Do not disable Windows security protections."],None,true));
    }
    if e.missing_client || e.damaged_client {
        out.push(finding("roblox-install","Roblox installation issue",if e.missing_client {"No usable Roblox launcher was found."}else{"The detected Roblox launcher cannot be read as a Windows executable."},
            &["Rescan if Roblox was just installed or a different launcher was selected.","Reinstall Roblox using its verified official installer. Running clients must be closed by you first."],Some(Repair::ReinstallRoblox),true));
    }
    if e.stalled {
        out.push(finding("stalled-launch","Roblox launch is taking too long","A tracked process has not reached a game within two minutes. This is not proof of a crash; its window remains open.",
            &["Look for a Roblox update, sign-in or error dialog in that window.","Refresh Roblox detection. If the client is damaged, close it yourself and use the installation repair.","Cancel pending launches to stop the queue without closing running windows."],Some(Repair::RescanInstallation),false));
    }
    if e.frozen {
        out.push(finding(
            "frozen-window",
            "Roblox window is not responding",
            "Windows repeatedly reported that a managed Roblox window was not responding.",
            &[
                "Check the window for a prompt and allow it time to finish loading.",
                "Try lowering graphics or client count if this repeats.",
                "Retry configured recovery only if you want the existing restart rules to run.",
            ],
            e.frozen_recovery.then_some(Repair::RetryAutomation),
            false,
        ));
    }
    if e.confirmed_crash {
        out.push(finding("confirmed-crash","Confirmed Roblox crash","A matching Windows process fault or associated crash-handler dump was recorded.",
            &["Use the crash details to inspect the affected client's log.","Try Roblox defaults or lower the client count. If failures repeat, repair Roblox after closing its windows."],None,true));
    } else if e.unconfirmed_exit {
        out.push(finding("unconfirmed-exit","Client closed; cause unconfirmed","The process ended, but no matching crash evidence was found. A manual close, update or another program can cause this.",
            &["Check the affected client's window/log and any Roblox update prompt.","No automatic reinstall or destructive repair is needed solely because of an unconfirmed exit."],None,false));
    }
    if e.sign_in || e.recent == Some(Failure::SignIn) || e.recent == Some(Failure::Refused) {
        out.push(finding("sign-in","Roblox sign-in or refusal","Roblox rejected a session, requested verification or refused the launch. This does not establish an application crash.",
            &["Use Add account → Sign in with Roblox to refresh that account's session.","Complete any human verification yourself. Never share your cookie or password.","A game/private-server permission refusal must be resolved with the account or game owner."],None,false));
    }
    if e.idle_disconnected {
        out.push(finding("idle-disconnect", "Roblox ended an idle session",
            "Roblox reported an idle disconnect for a managed account.",
            &["Rejoin the experience manually from Play. Idle reminders do not keep sessions connected."], None, false));
    }
    if e.disconnected || e.recent == Some(Failure::Connection) {
        out.push(finding("connection","Recent connection failure","A network request failed or a managed client disconnected. This event alone does not identify which service or part of the connection failed.",
            &["Check your internet connection and the affected service's status, such as Roblox or GitHub for UnknownALT updates.","Retry after the connection returns; leave firewall and antivirus protection enabled.","Retry configured automation without bypassing Pause All, Take control or the resource queue."],e.disconnected_recovery.then_some(Repair::RetryAutomation),false));
    }
    if e.vpn && (e.sign_in || e.disconnected
        || matches!(e.recent, Some(Failure::Refused | Failure::SignIn | Failure::Connection | Failure::RateLimit))) {
        out.push(finding("vpn-route", "Possible VPN connection issue",
            "Windows reports an internet route through an adapter that looks like a VPN.",
            &["If your network policy allows it, try without the VPN or use split tunneling for Roblox and UnknownALT.",
              "Wait for any Roblox retry interval and complete account verification in Roblox before retrying."],
            None, false));
    }
    if e.recent == Some(Failure::RateLimit) {
        out.push(finding(
            "rate-limit",
            "Roblox is limiting requests",
            "Roblox returned a rate-limit response.",
            &[
                "Wait for the retry interval before trying again.",
                "Increase the launch delay or launch fewer accounts at a time.",
            ],
            None,
            false,
        ));
    }
    if e.public_guard {
        out.push(finding("network-policy","Launch blocked by your network policy","The current Windows network category is blocked by your existing app setting.",
            &["Use a network you trust, or review the existing Public network setting yourself. UnknownALT will not change it automatically."],None,false));
    }
    if e.resource_wait {
        out.push(finding("resource-queue","Launch queue is waiting for resources","CPU/RAM readings have insufficient headroom, are warming up or are unavailable. Existing Roblox windows remain running.",
            &["Reduce other work or the number of clients, or wait for usage to fall.","Review the CPU/RAM thresholds in Settings → Launching → Smart Launch Queue.","Cancel only the pending launches if you no longer want them."],Some(Repair::CancelPendingLaunches),false));
    }
    if e.paused {
        out.push(finding("paused","Client management is paused","Pause All is active. Automation and new launches wait until Resume All.",
            &["Use Resume All when you want automation to continue. Individual Take control choices are preserved."],None,false));
    }
    if e.recent == Some(Failure::Storage) {
        out.push(finding("storage","Local encrypted data needs attention","A database or encryption operation failed. No key, account or settings file will be deleted automatically.",
            &["Check free disk space and that this is the same Windows user who owns the data.","Close UnknownALT before restoring a complete encrypted local backup. Keep its database and wrapped key together.","Never delete or reset the vault to try to repair a launch."],None,true));
    }
    if e.recent == Some(Failure::Other) {
        out.push(finding(
            "launch-error",
            "Recent operation failed",
            "The operation returned an error that does not establish a specific crash cause.",
            &[
                "Read the operation's error message, then rescan the detected installation.",
                "Use the local Debug report if the problem repeats; review it before sharing.",
            ],
            None,
            false,
        ));
    }
    out
}

fn roblox_executable(path: &std::path::Path) -> bool {
    use windows::{Win32::Storage::FileSystem::GetBinaryTypeW, core::HSTRING};
    const SCS_32BIT_BINARY: u32 = 0;
    const SCS_64BIT_BINARY: u32 = 6;
    let path = HSTRING::from(path.as_os_str());
    let mut kind = 0;
    // SAFETY: path is NUL-terminated and the output points to a valid u32.
    (unsafe { GetBinaryTypeW(&path, &mut kind) }).is_ok()
        && matches!(kind, SCS_32BIT_BINARY | SCS_64BIT_BINARY)
}

fn frozen(i: &Instance) -> bool {
    i.state != InstanceState::Exited && i.note.as_deref() == Some(crate::instances::hung().as_str())
}

fn connection_lost(i: &Instance) -> bool {
    i.state == InstanceState::Disconnected && i.afk_status != IdleReminderStatus::IdleDisconnected
}

fn collect(s: &App, instances: &[Instance]) -> Result<TroubleshootReport> {
    let client = crate::launcher::client::find().ok();
    let usable_client = client.as_ref().is_some_and(|c| roblox_executable(&c.path));
    let runtime = tauri::webview_version().is_ok();
    let crashes = s.db.crashes()?;
    let now = crate::commands::now_ms();
    let recent_crashes: Vec<_> = crashes
        .iter()
        .filter(|c| now.saturating_sub(c.at) < 300_000 && c.kind == CrashKind::Crash)
        .collect();
    let latest = RECENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|(at, _)| at.elapsed() < Duration::from_secs(300))
        .map(|(_, f)| *f);
    let management = s.management.status();
    let evidence = Evidence {
        missing_client: client.is_none(),
        missing_runtime: !runtime,
        damaged_client: client.is_some() && !usable_client,
        stalled: instances.iter().any(|i| i.launch_stalled),
        frozen: instances.iter().any(frozen),
        frozen_recovery: !management.config.paused && instances.iter().any(|i| frozen(i) && i.relaunching),
        disconnected_recovery: !management.config.paused && instances.iter().any(|i| connection_lost(i) && i.relaunching),
        confirmed_crash: recent_crashes
            .iter()
            .any(|c| c.verdict.as_deref() == Some("crashed")),
        unconfirmed_exit: recent_crashes
            .iter()
            .any(|c| c.verdict.as_deref() != Some("crashed")),
        disconnected: instances.iter().any(connection_lost),
        idle_disconnected: instances.iter().any(|i| i.afk_status == IdleReminderStatus::IdleDisconnected),
        sign_in: instances.iter().any(|i| i.sign_in_problem),
        public_guard: crate::network::blocked(s).is_some(),
        vpn: crate::network::vpn_on(),
        resource_wait: management.waiting > 0 && !management.config.paused,
        paused: management.config.paused,
        recent: latest,
    };
    Ok(TroubleshootReport {
        findings: assess(&evidence),
        repairs: recent_repairs(),
        checks: vec![
            if runtime {
                "Microsoft WebView2 runtime detected."
            } else {
                "Microsoft WebView2 runtime not detected."
            }
            .into(),
            if usable_client {
                "A Roblox launcher executable was detected."
            } else {
                "A usable Roblox launcher was not detected."
            }
            .into(),
            "Checks run locally. No diagnostic data is uploaded.".into(),
        ],
    })
}

fn permit_repair(action: Repair, confirmed: bool, running: bool) -> Result<()> {
    if action.major() && !confirmed {
        return Err(AppError::Invalid(
            "This repair requires your confirmation. Nothing was changed.".into(),
        ));
    }
    if action.major() && running {
        return Err(AppError::Invalid(
            "Close running Roblox clients yourself before reinstalling. No windows were closed."
                .into(),
        ));
    }
    Ok(())
}
#[tauri::command]
pub async fn troubleshoot_diagnose(app: AppHandle) -> Result<TroubleshootReport> {
    crate::launcher::update::blocking(move || {
        let s = app.state::<App>();
        collect(&s, &s.tracker.list())
    }).await
}
/// Pairs every result to the finding and the exact clients seen before repair.
fn affected(id: &str, instance: &Instance) -> bool {
    match id {
        "stalled-launch" => instance.launch_stalled,
        "frozen-window" => frozen(instance),
        "connection" => connection_lost(instance),
        _ => false,
    }
}

fn game_recovered(id: &str, before: &Instance, after: &Instance) -> bool {
    after.state == InstanceState::InGame && !after.launch_stalled && !after.sign_in_problem && !frozen(after)
        && (after.id == before.id || (id != "stalled-launch"
            && after.account_id == before.account_id
            && after.started_at > before.started_at
            && (after.target == before.target || before.place_id.is_some() && after.place_id == before.place_id)))
}

fn verified(s: &App, id: &str, original: &[Instance]) -> bool {
    match id {
        "roblox-install" => crate::launcher::client::find().is_ok_and(|c| roblox_executable(&c.path)),
        "resource-queue" => s.management.status().waiting == 0,
        "stalled-launch" | "frozen-window" | "connection" => {
            let current = s.tracker.list();
            !original.is_empty() && original.iter().all(|before| {
                current.iter().any(|after| game_recovered(id, before, after)
                    && (id != "frozen-window" || (crate::instances::process::main_window(after.pid).is_some()
                        && !crate::instances::process::hung(after.pid))))
            })
        }
        _ => false,
    }
}

async fn perform(app: &AppHandle, fix: Repair, confirmed: bool, original: &[Instance]) -> Result<()> {
    let s = app.state::<App>();
    // Recheck before any major operation. The installer also checks again just before launch.
    permit_repair(fix, confirmed, fix.major() && (
        s.tracker.any_running() || !crate::instances::process::roblox_processes().is_empty()
    ))?;
    match fix {
        Repair::RescanInstallation => {
            let handle = app.clone();
            crate::launcher::update::blocking(move || {
                crate::launcher::update::publish(&handle);
                Ok(())
            }).await?;
        }
        Repair::CancelPendingLaunches => s.management.cancel_pending(),
        Repair::RetryAutomation => {
            let ids: Vec<_> = original.iter().filter(|i| i.relaunching).map(|i| i.id.clone()).collect();
            if s.tracker.paused() || !crate::instances::rejoin::retry_clients(&ids) {
                return Err(AppError::Wait("No recovery is waiting for the affected clients. Check their current status before retrying.".into()));
            }
        }
        Repair::ReinstallRoblox => {
            let handle = app.clone();
            crate::launcher::update::blocking(move || {
                crate::automatic_backup::create_at(
                    &handle.state::<App>().db,
                    &crate::automatic_backup::root()?,
                    "before-repair",
                )
            })
            .await?;
            crate::launcher::update::install(app).await?;
        }
    }
    Ok(())
}

fn verification_message(id: &str, passed: bool) -> &'static str {
    match (id, passed) {
        ("roblox-install", true) => "The official installer finished and the detected launcher can be read as a Windows executable.",
        ("roblox-install", false) => "The post-repair check still could not read a usable Roblox launcher.",
        ("resource-queue", true) => "The resource queue reports that no launches are waiting.",
        ("resource-queue", false) => "The queue still reports waiting launches. New launches can also enter the queue while it is being checked.",
        ("stalled-launch", true) => "The originally stalled clients reached a game.",
        ("stalled-launch", false) => "At least one original client has not reached a game. Refreshing launcher detection cannot unblock a Roblox window.",
        (_, true) => "The affected clients or their matching replacement sessions reached a game.",
        (_, false) => "At least one affected session has not returned to a game. Recovery may still be pending, blocked, or stopped.",
    }
}

#[tauri::command]
pub async fn troubleshoot_fix(app: AppHandle, id: String, action: Repair, confirmed: bool) -> Result<TroubleshootReport> {
    let _gate = REPAIR_GATE.try_lock().map_err(|_| AppError::Busy("A repair is already being checked.".into()))?;
    if let Some(attempt) = attempts().iter().find(|a| a.result.id == id && a.result.status == RepairStatus::Failed) {
        if retry_seconds(attempt.at) != 0 {
            return Err(AppError::Wait("The last repair failed. Follow the suggested next action and check again before you retry.".into()));
        }
    }
    let handle = app.clone();
    let (finding, original) = crate::launcher::update::blocking(move || {
        let s = handle.state::<App>();
        let instances = s.tracker.list();
        let finding = collect(&s, &instances)?.findings.into_iter().find(|f| f.id == id && f.fix == Some(action))
            .ok_or_else(|| AppError::Wait("The finding or its available repair changed. Check again before taking action.".into()))?;
        let affected = instances.into_iter().filter(|i| affected(&finding.id, i)).collect::<Vec<_>>();
        Ok((finding, affected))
    }).await?;
    {
        let mut history = attempts();
        history.retain(|a| a.result.id != finding.id);
        history.push(Attempt {
            at: Instant::now(),
            result: RepairResult {
                id: finding.id.clone(), title: finding.title.clone(), status: RepairStatus::Repairing,
                detail: "The action is running. Its result will be checked against the original problem.".into(),
                next_action: None, retry_in: 0,
            },
        });
    }
    let action_result = perform(&app, action, confirmed, &original).await;

    // Never report success based on a completed command, a disappearing historical warning,
    // or a replacement that is still joining. Wait briefly for the live tracker to catch up.
    let waited = if action_result.is_err() || action.major() { 0 } else { 8 };
    for round in 0..=waited {
        let handle = app.clone();
        let id = finding.id.clone();
        let targets = original.clone();
        let check = crate::launcher::update::blocking(move || Ok(verified(&handle.state::<App>(), &id, &targets))).await;
        let passed = matches!(check, Ok(true));
        if passed || round == waited {
            let resolved = passed && action_result.is_ok();
            let detail = match action_result {
                Err(error) => error.message(),
                Ok(()) if check.is_err() => "The action finished, but the post-repair check could not verify the original problem.".into(),
                Ok(()) if !passed && action == Repair::RetryAutomation => {
                    let s = app.state::<App>();
                    if s.tracker.paused() {
                        "Pause All is active. Resume management before retrying recovery.".into()
                    } else {
                        original.iter().find_map(|before| s.tracker.get(&before.id).and_then(|i| i.relaunch_problem))
                            .unwrap_or_else(|| verification_message(&finding.id, false).into())
                    }
                }
                Ok(()) => verification_message(&finding.id, passed).into(),
            };
            let mut history = attempts();
            history.retain(|a| a.result.id != finding.id);
            history.push(Attempt {
                at: Instant::now(),
                result: RepairResult {
                    id: finding.id,
                    title: finding.title,
                    status: if resolved { RepairStatus::Resolved } else { RepairStatus::Failed },
                    detail,
                    next_action: if resolved { None } else { finding.solutions.first().cloned() },
                    retry_in: 0,
                },
            });
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    troubleshoot_diagnose(app).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_exits_are_not_presented_as_confirmed_crashes() {
        let findings = assess(&Evidence {
            unconfirmed_exit: true,
            ..Default::default()
        });
        assert_eq!(findings[0].id, "unconfirmed-exit");
        assert_eq!(findings[0].severity, "warning");
        assert!(findings[0].fix.is_none());
        let findings = assess(&Evidence {
            confirmed_crash: true,
            ..Default::default()
        });
        assert_eq!(findings[0].id, "confirmed-crash");
    }
    #[test]
    fn diagnostics_explain_all_supported_failure_classes() {
        for e in [
            Evidence {
                missing_client: true,
                ..Default::default()
            },
            Evidence {
                missing_runtime: true,
                ..Default::default()
            },
            Evidence {
                stalled: true,
                ..Default::default()
            },
            Evidence {
                recent: Some(Failure::Connection),
                ..Default::default()
            },
            Evidence {
                recent: Some(Failure::Refused),
                ..Default::default()
            },
            Evidence {
                resource_wait: true,
                ..Default::default()
            },
        ] {
            let findings = assess(&e);
            assert!(!findings.is_empty());
            assert!(!findings[0].cause.is_empty());
            assert!(!findings[0].solutions.is_empty());
        }
        assert!(assess(&Evidence::default()).is_empty());
    }
    #[test]
    fn launcher_detection_checks_windows_executable_type() {
        assert!(roblox_executable(&std::env::current_exe().unwrap()));
        let path = std::env::temp_dir().join(format!("UnknownALT-repair-{}.exe", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"MZ").unwrap();
        let detected = roblox_executable(&path);
        std::fs::remove_file(path).unwrap();
        assert!(!detected);
    }

    #[test]
    fn only_the_original_session_or_a_matching_replacement_can_verify_recovery() {
        use crate::{instances::Tracker, model::{LaunchInfo, LaunchTarget}};
        let info = LaunchInfo {
            account_id: 1, pid: 100, browser_tracker_id: 42, place_id: Some(44),
            started_at: 5, via_bootstrapper: false, warning: None, fps_cap: None, pid_start: None, main_game: None,
        };
        let mut before = Tracker::new().register(&info, LaunchTarget::Place { place_id: 44, launch_data: None });
        before.state = InstanceState::Disconnected;
        let mut after = before.clone();
        after.state = InstanceState::Exited;
        assert!(!game_recovered("connection", &before, &after));
        after.state = InstanceState::InGame;
        assert!(game_recovered("connection", &before, &after));
        after.id = "replacement".into();
        after.started_at += 1;
        assert!(game_recovered("connection", &before, &after));
        assert!(!game_recovered("stalled-launch", &before, &after));
        after.account_id += 1;
        assert!(!game_recovered("connection", &before, &after));
    }

    #[test]
    fn major_repairs_require_confirmation_and_never_close_running_windows() {
        assert!(permit_repair(Repair::ReinstallRoblox, false, false).is_err());
        assert!(permit_repair(Repair::ReinstallRoblox, true, true).is_err());
        assert!(permit_repair(Repair::ReinstallRoblox, true, false).is_ok());
        for action in [
            Repair::CancelPendingLaunches,
            Repair::RescanInstallation,
            Repair::RetryAutomation,
        ] {
            assert!(permit_repair(action, false, true).is_ok());
        }
    }
}
