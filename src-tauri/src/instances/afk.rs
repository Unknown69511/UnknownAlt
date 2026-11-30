//! Local, per-client idle reminders. Keep the old setting keys for existing profiles.
use std::{
    sync::{OnceLock, atomic::{AtomicBool, Ordering}},
    thread::{Thread, park, park_timeout, sleep},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput};
use windows::Win32::UI::WindowsAndMessaging::{BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};

use crate::{App, model::AntiAfk, session::{self, ReminderSession}};

static WORKER: OnceLock<Thread> = OnceLock::new();
static DIRTY: AtomicBool = AtomicBool::new(true);
const SETTLE: Duration = Duration::from_millis(500);

pub fn wake() {
    if let Some(thread) = WORKER.get() { thread.unpark(); }
}

pub fn settings_changed() {
    DIRTY.store(true, Ordering::Release);
    wake();
}

pub fn interval(settings: AntiAfk) -> Duration {
    Duration::from_secs(u64::from(settings.interval_min) * 60)
}

/// Uses monotonic time and starts a fresh schedule after an interruption. It never
/// sends catch-up reminders for time spent paused, locked, asleep or outside a game.
pub fn deadline(
    previous: Option<Instant>, now: Instant, every: Option<Duration>, reset: bool,
) -> (Option<Instant>, bool) {
    let Some(every) = every else { return (None, false) };
    match previous.filter(|_| !reset) {
        Some(at) if at > now => (Some(at), false),
        Some(_) => (Some(now + every), true),
        None => (Some(now + every), false),
    }
}

pub fn spawn(app: AppHandle) {
    let result = std::thread::Builder::new().name("idle-reminders".into()).spawn(move || {
        let _ = WORKER.set(std::thread::current());
        let s = app.state::<App>();
        let mut settings = None;
        let mut last_revision = session::revision();
        loop {
            let previous = settings;
            if DIRTY.swap(false, Ordering::AcqRel) || settings.is_none() {
                settings = s.db.settings().ok().map(|v| v.anti_afk).filter(|v| (1..=19).contains(&v.interval_min));
            }
            let revision = session::revision();
            let session = session::reminder_session();
            let reset = previous != settings || last_revision != revision;
            last_revision = revision;
            let now = Instant::now();
            let (changed, due, next) = s.tracker.schedule_reminders(settings, session, now, crate::commands::now_ms(), reset);
            if changed { let _ = app.emit("instances://changed", ()); }
            if due != 0 { remind(&app, due); }
            match next {
                Some(at) => park_timeout(at.saturating_duration_since(Instant::now())),
                None if settings.is_none() => park_timeout(Duration::from_secs(30)),
                None => park(),
            }
        }
    });
    if result.is_err() { log::warn!("Idle reminder worker could not start."); }
}

fn remind(app: &AppHandle, due: usize) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if session::reminder_session() != ReminderSession::Ready || handle.state::<App>().tracker.paused() { return; }
        let body = tr!("Idle reminder for {count} Roblox session(s). Return to Roblox if you want to keep playing.", count = due);
        let focused = handle.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
        if focused || crate::notifications::native_notification(
            handle.clone(), uuid::Uuid::new_v4().to_string(), tr!("Idle reminders"), body.clone(),
        ).is_err() {
            crate::commands::notice(&handle, false, body);
        }
    });
}

// Window activation for existing window controls. The reminder scheduler never calls it.
/// True once `hwnd` is the window in front. A SetForegroundWindow that worked leaves no window in
/// front until the window's own thread takes the focus (0.1 to 15 ms with Roblox clients, measured
/// 2026-11-15), so this waits while there is none: checked at once, a third of the clients counted
/// as not brought to the front.
fn in_front(hwnd: HWND) -> bool {
    let until = Instant::now() + SETTLE;
    loop {
        // SAFETY: reads which window is in front.
        let now = unsafe { GetForegroundWindow() };
        if !now.is_invalid() || Instant::now() >= until {
            return now == hwnd;
        }
        sleep(Duration::from_millis(1));
    }
}

/// Brings `hwnd` to the front and waits until it is: plainly; else attached to the input of the
/// window in front (whose thread may hand the focus over); else after a zero-movement mouse
/// input, which makes this process the last input source and so lifts Windows' foreground lock
/// without any window reacting (an ALT tap would open menus).
pub(super) fn to_front(hwnd: HWND) -> bool {
    // SAFETY: a window-manager call on a top-level window handle; one that is gone just fails.
    if unsafe { SetForegroundWindow(hwnd) }.as_bool() && in_front(hwnd) {
        return true;
    }
    // SAFETY: attaches this thread's input to the foreground window's thread only for these
    // calls and detaches it again; both thread ids are live (ours, the window's owner).
    unsafe {
        let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        if fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool() {
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = AttachThreadInput(me, fg_thread, false);
        }
    }
    if in_front(hwnd) {
        return true;
    }
    let nudge = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } },
    };
    // SAFETY: one fully initialised mouse INPUT and its size, as SendInput requires.
    if unsafe { SendInput(&[nudge], size_of::<INPUT>() as i32) } == 0 {
        log::debug!("Window activation mouse nudge not sent: {}", std::io::Error::last_os_error());
    }
    // SAFETY: as the first SetForegroundWindow.
    let _ = unsafe { SetForegroundWindow(hwnd) };
    in_front(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_once_and_drops_overdue_work_while_unavailable() {
        let now = Instant::now();
        let min = Duration::from_secs(60);
        let (at, due) = deadline(None, now, Some(min), false);
        assert_eq!((at, due), (Some(now + min), false));
        assert_eq!(deadline(at, now + min, None, false), (None, false));
        assert_eq!(deadline(at, now + min, Some(min), false), (Some(now + min * 2), true));
        assert_eq!(deadline(at, now + min, Some(min * 2), true), (Some(now + min * 3), false));
    }
}
