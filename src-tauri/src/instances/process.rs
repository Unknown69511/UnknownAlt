//! Roblox client processes: listing, liveness, closing. Handles are short-lived and
//! limited-rights (Roblox's anti-cheat has flagged long-held full handles).
//!
//! Listing uses a Toolhelp snapshot (no process handles at all); sysinfo would open every
//! process with PROCESS_VM_READ and keep those handles, so it is not used here.

use std::collections::HashMap;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_ACCESSDENIED, FILETIME, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowThreadProcessId, IsHungAppWindow,
    IsIconic, IsWindow, IsWindowVisible, PostMessageW, WM_CLOSE, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, Owned};

use crate::error::{AppError, Result};

const CLIENT_EXE: &str = "RobloxPlayerBeta.exe";
const INSTALLER_EXE: &str = "RobloxPlayerInstaller.exe";
/// 1601-01-01 (FILETIME's epoch) to 1970-01-01, in 100 ns ticks.
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcInfo {
    pub pid: u32,
    /// Process start, seconds since the Unix epoch (pid + start time identify a process).
    pub start_time: u64,
}

/// This app and WebView2 descendants, sampled only while Monitor is open.
pub fn unknownalt_processes() -> Vec<ProcInfo> {
    let root = std::process::id();
    let Some(root_start) = start_time(root) else { return Vec::new(); };
    let mut nodes = Vec::new();
    unsafe {
        if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let snapshot = Owned::new(snapshot);
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(*snapshot, &mut entry).is_ok();
            while more {
                if is_named(&entry.szExeFile, "msedgewebview2.exe") {
                    nodes.push((entry.th32ProcessID, entry.th32ParentProcessID));
                }
                more = Process32NextW(*snapshot, &mut entry).is_ok();
            }
        }
    }
    let mut ours = vec![ProcInfo { pid: root, start_time: root_start }];
    while let Some(index) = nodes.iter().position(|(_, parent)| ours.iter().any(|p| p.pid == *parent)) {
        let (pid, _) = nodes.swap_remove(index);
        if let Some(start_time) = start_time(pid).filter(|&start| start >= root_start) {
            ours.push(ProcInfo { pid, start_time });
        }
    }
    ours
}

/// Running `RobloxPlayerBeta.exe` processes.
pub fn roblox_processes() -> Vec<ProcInfo> {
    named(CLIENT_EXE)
}

/// Live `RobloxPlayerBeta.exe` PIDs that `start_time` couldn't open (e.g. running as
/// administrator). Exited processes still lingered by a handle are excluded.
pub fn unreadable_roblox_pids() -> Vec<u32> {
    let mut out = Vec::new();
    // SAFETY: as in `named`.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let snap = Owned::new(snap);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(*snap, &mut e).is_ok();
        while more {
            if is_named(&e.szExeFile, CLIENT_EXE) && start_time(e.th32ProcessID).is_none() && unreadable_client(e.th32ProcessID) {
                out.push(e.th32ProcessID);
            }
            more = Process32NextW(*snap, &mut e).is_ok();
        }
    }
    out
}

fn session_id(pid: u32) -> Option<u32> {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let mut id = 0;
    unsafe { ProcessIdToSessionId(pid, &mut id) }.ok()?;
    Some(id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerWindow {
    Open,
    Minimized,
    NoGameWindow,
}

pub(crate) struct DesktopPlayer {
    pub pid: u32,
    pub window: PlayerWindow,
}

/// Conflicts require a live Player in this session. Roblox can leave a tray-only copy with
/// exactly the same image name after its game closes. A new check must see today's windows.
pub(crate) fn desktop_players(managed: impl Fn(&ProcInfo) -> bool) -> Vec<DesktopPlayer> {
    let Some(session) = session_id(std::process::id()) else { return Vec::new(); };
    let players: Vec<_> = roblox_processes().into_iter().filter(|p| !managed(p)).collect();
    if players.is_empty() {
        return Vec::new();
    }
    let windows = all_windows();
    players.iter().filter_map(|player| {
        let handles = windows.get(&player.pid).map_or(&[][..], Vec::as_slice);
        desktop_player(player, session, handles)
    }).collect()
}

fn desktop_player(candidate: &ProcInfo, session: u32, windows: &[isize]) -> Option<DesktopPlayer> {
    let pid = candidate.pid;
    let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE)?;
    if session_id(pid) != Some(session)
        || started(*handle) != Some(candidate.start_time)
        || !image_path(*handle)?.file_name()?.eq_ignore_ascii_case(CLIENT_EXE)
    {
        return None;
    }
    let window = windows.iter().find_map(|&window| {
        let window = HWND(window as _);
        let mut owner = 0;
        // An HWND can close or change owners after EnumWindows captured it.
        unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut owner));
            if owner != pid || GetWindow(window, GW_OWNER).is_ok()
                || GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
            {
                return None;
            }
            if IsIconic(window).as_bool() {
                Some(PlayerWindow::Minimized)
            } else {
                IsWindowVisible(window).as_bool().then_some(PlayerWindow::Open)
            }
        }
    }).unwrap_or(PlayerWindow::NoGameWindow);
    if (window == PlayerWindow::NoGameWindow && has_tray_command_line(*handle))
        || started(*handle) != Some(candidate.start_time)
    {
        return None;
    }
    Some(DesktopPlayer { pid, window })
}

/// Roblox's own helper executables that can inherit or hold `ROBLOX_singletonEvent` even after
/// `RobloxPlayerBeta.exe` has exited.
pub fn is_roblox_helper(exe: &str) -> bool {
    exe.eq_ignore_ascii_case("RobloxCrashHandler.exe") || exe.eq_ignore_ascii_case("RobloxPlayerLauncher.exe")
}

/// Whether Roblox's own installer (or its launcher, which can update too) runs: it updates the
/// client, then starts it again.
pub fn installer_running() -> bool {
    !named(INSTALLER_EXE).is_empty() || !named("RobloxPlayerLauncher.exe").is_empty()
}


/// Search only children of managed clients that just ended. A visible or unverified copy stays open.
pub fn close_owned_tray_copies(ended: &[(u32, u64, u64)], tracked: impl Fn(u32) -> bool) {
    if ended.is_empty() {
        return;
    }
    let mut children = Vec::new();
    // SAFETY: the owned snapshot and entry are used only for the lifetime of this read.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
        let snap = Owned::new(snap);
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(*snap, &mut entry).is_ok();
        while more {
            if is_named(&entry.szExeFile, CLIENT_EXE)
                && let Some(&(_, since, until)) = ended.iter().find(|(pid, _, _)| *pid == entry.th32ParentProcessID)
                && let Some(started) = start_time(entry.th32ProcessID)
                && (since..=until).contains(&started)
            {
                children.push((entry.th32ProcessID, entry.th32ParentProcessID, started));
            }
            more = Process32NextW(*snap, &mut entry).is_ok();
        }
    }
    for (pid, parent, started) in children {
        if tracked(pid) || start_time(parent).is_some() || main_window(pid).is_some() || !launched_to_tray(pid) || main_window(pid).is_some() {
            continue;
        }
        if let Err(error) = terminate(pid, started) {
            log::debug!("Could not close a managed Roblox client's tray copy: {error}");
        }
    }
}

#[repr(C)]
struct ProcessCommandLine {
    length: u16,
    capacity: u16,
    buffer: *const u16,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(
        process: HANDLE, class: u32, info: *mut std::ffi::c_void, len: u32, result_len: *mut u32,
    ) -> i32;
}

fn has_tray_arg(line: &[u16]) -> bool {
    let tray: Vec<u16> = "--launch-to-tray".encode_utf16().collect();
    let quote = [u16::from(b'"')];
    line.split(|&unit| matches!(unit, 9 | 10 | 13 | 32)).any(|arg| {
        arg == tray.as_slice() || arg.strip_prefix(&quote).and_then(|s| s.strip_suffix(&quote)) == Some(tray.as_slice())
    })
}

/// Query the specific tray argument without retaining the command line or sign-in ticket.
fn launched_to_tray(pid: u32) -> bool {
    open(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|handle| has_tray_command_line(*handle))
}

fn has_tray_command_line(handle: HANDLE) -> bool {
    const CLASS: u32 = 60;
    let mut len = 0;
    // SAFETY: size query, only the local length may be written.
    unsafe { NtQueryInformationProcess(handle, CLASS, std::ptr::null_mut(), 0, &mut len) };
    if (len as usize) < size_of::<ProcessCommandLine>() || len > 128 * 1024 {
        return false;
    }
    let mut bytes = zeroize::Zeroizing::new(vec![0u64; (len as usize).div_ceil(8)]);
    // SAFETY: the buffer is aligned and holds at least len bytes. The resulting view is
    // bounds-checked before reading and wiped by Zeroizing when this function returns.
    unsafe {
        if NtQueryInformationProcess(handle, CLASS, bytes.as_mut_ptr().cast(), len, &mut len) < 0 {
            return false;
        }
        let result = &*bytes.as_ptr().cast::<ProcessCommandLine>();
        let len = usize::from(result.length);
        let start = result.buffer as usize;
        let base = bytes.as_ptr() as usize;
        let limit = base + bytes.len() * size_of::<u64>();
        if len == 0 || len % 2 != 0 || start % 2 != 0 || start < base || start.checked_add(len).is_none_or(|end| end > limit) {
            return false;
        }
        has_tray_arg(std::slice::from_raw_parts(result.buffer, len / 2))
    }
}

/// Running processes whose executable is `exe`.
fn named(exe: &str) -> Vec<ProcInfo> {
    let mut out = Vec::new();
    // SAFETY: the snapshot handle is owned and closed on drop; `e` is a zeroed PROCESSENTRY32W
    // with dwSize set, as Process32FirstW/NextW require.
    unsafe {
        let snap = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(snap) => snap,
            Err(e) => {
                // Polled every second: said once.
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| log::warn!("could not list processes: {e}"));
                return out;
            }
        };
        let snap = Owned::new(snap);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(*snap, &mut e).is_ok();
        while more {
            if is_named(&e.szExeFile, exe) {
                match start_time(e.th32ProcessID) {
                    Some(start_time) => out.push(ProcInfo { pid: e.th32ProcessID, start_time }),
                    None => log::debug!("{exe} process {} can't be opened; left out", e.th32ProcessID),
                }
            }
            more = Process32NextW(*snap, &mut e).is_ok();
        }
    }
    out
}

/// Start time of a running process, `None` if it is gone or can't be read (`unreadable_client`).
pub fn start_time(pid: u32) -> Option<u64> {
    started(*open(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE)?)
}

/// The executable a running process was started from; None if it is gone or can't be read.
pub fn exe_path(pid: u32) -> Option<std::path::PathBuf> {
    let h = open(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    image_path(*h)
}

fn image_path(h: HANDLE) -> Option<std::path::PathBuf> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `h` is a live handle with PROCESS_QUERY_LIMITED_INFORMATION; `buf` holds `len` u16s.
    unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]).into())
}

/// `start_time` said None, yet this is a Roblox client that hasn't exited: Windows still lists
/// it (no handle needed) and it isn't signalled. Anything else with its pid doesn't count.
pub fn unreadable_client(pid: u32) -> bool {
    // SAFETY: `h` is a live handle with PROCESS_SYNCHRONIZE.
    if open(pid, PROCESS_SYNCHRONIZE).is_some_and(|h| unsafe { WaitForSingleObject(*h, 0) } == WAIT_OBJECT_0) {
        return false;
    }
    exe_name(pid).is_some_and(|n| n.eq_ignore_ascii_case(CLIENT_EXE))
}

/// The executable name the process list has for `pid` (no handle needed); None if not listed.
pub fn exe_name(pid: u32) -> Option<String> {
    // SAFETY: as in `named`.
    unsafe {
        let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(*snap, &mut e).is_ok();
        while more {
            if e.th32ProcessID == pid {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                return Some(String::from_utf16_lossy(&e.szExeFile[..len]));
            }
            more = Process32NextW(*snap, &mut e).is_ok();
        }
    }
    None
}

/// Asks the client to close: WM_CLOSE to its top-level windows, again after ~400 ms (Roblox may
/// show a leave prompt), then TerminateProcess if it is still alive after `grace`. `force`
/// terminates at once. `expected` is the start time the process was seen with; another
/// process now holding `pid` is left alone. Already gone → Ok. A client that can't be read is
/// only asked, and it stays an error: it may not close.
pub fn close(pid: u32, expected: Option<u64>, force: bool, grace: Duration) -> Result<()> {
    let seen = start_time(pid);
    if seen.is_none() && unreadable_client(pid) {
        post_close(pid);
        return Err(AppError::Internal(tr!("Could not close Roblox (process {pid}): {why}", pid = pid, why = tr!("access denied"))));
    }
    // Pid + start time, so a pid already reused, or reused while we wait, is never touched.
    let Some(t0) = seen.filter(|t| expected.is_none_or(|e| e == *t)) else { return Ok(()) };
    let alive = || start_time(pid) == Some(t0);
    if !force {
        let deadline = Instant::now() + grace;
        post_close(pid);
        sleep(Duration::from_millis(400));
        if alive() {
            post_close(pid);
        }
        while alive() && Instant::now() < deadline {
            sleep(Duration::from_millis(100));
        }
        if !alive() {
            return Ok(());
        }
    }
    terminate(pid, t0)
}

fn terminate(pid: u32, t0: u64) -> Result<()> {
    let failed = |e: String| AppError::Internal(tr!("Could not close Roblox (process {pid}): {why}", pid = pid, why = e));
    let Some(h) = open(pid, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE) else {
        return if start_time(pid) == Some(t0) { Err(failed(tr!("access denied"))) } else { Ok(()) };
    };
    if started(*h) != Some(t0) {
        return Ok(());
    }
    // SAFETY: `h` is a live handle with PROCESS_TERMINATE | SYNCHRONIZE, closed on drop.
    unsafe {
        if let Err(e) = TerminateProcess(*h, 1)
            && started(*h).is_some()
            // Access is denied also for a process already on its way out.
            && WaitForSingleObject(*h, 3_000) == WAIT_TIMEOUT
        {
            return Err(failed(e.message()));
        }
        // Termination is asynchronous: wait (≤ 3 s) until its objects are gone, so taking the
        // multi-instance lock right after doesn't find Roblox's event still there.
        if WaitForSingleObject(*h, 3_000) == WAIT_TIMEOUT {
            log::debug!("process {pid} still not gone 3 s after TerminateProcess");
        }
    }
    Ok(())
}

/// Posts WM_CLOSE to every top-level window (visible or not) of `pid`.
fn post_close(pid: u32) {
    unsafe extern "system" fn each(hwnd: HWND, pid: LPARAM) -> BOOL {
        let mut owner = 0u32;
        // SAFETY: `hwnd` comes from EnumWindows; PostMessageW only queues a message.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&raw mut owner));
            if owner as isize == pid.0 {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        true.into()
    }
    // SAFETY: `each` has the WNDENUMPROC signature and only uses its arguments.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(pid as isize)) };
}

/// Every process's top-level windows in Z order, from one `EnumWindows` for all: the tracker, the
/// tiny sweep and the previews each ask for one client's many times a second.
struct Windows {
    at: Instant,
    by_pid: HashMap<u32, Vec<isize>>,
}

static WINDOWS: Mutex<Option<Windows>> = Mutex::new(None);
/// The list is made again once it is this old...
const WINDOWS_FRESH: Duration = Duration::from_millis(500);
/// ...or a window of the client asked about is gone, or it has none and the list is this old.
const WINDOWS_RETRY: Duration = Duration::from_millis(100);

/// `pid`'s top-level windows (visible or not), in Z order as of at most `WINDOWS_FRESH` ago.
fn top_windows(pid: u32) -> Vec<HWND> {
    let mut w = WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
    let stale = w.as_ref().is_none_or(|w| {
        let age = w.at.elapsed();
        age >= WINDOWS_FRESH
            || match w.by_pid.get(&pid) {
                // SAFETY: asks whether a handle still names a window.
                Some(list) => list.iter().any(|&h| !unsafe { IsWindow(Some(HWND(h as _))) }.as_bool()),
                None => age >= WINDOWS_RETRY,
            }
    });
    if stale {
        *w = Some(Windows { at: Instant::now(), by_pid: all_windows() });
    }
    w.as_ref().and_then(|w| w.by_pid.get(&pid)).map_or_else(Vec::new, |l| l.iter().map(|&h| HWND(h as _)).collect())
}

/// Every top-level window by its process (window queries only).
fn all_windows() -> HashMap<u32, Vec<isize>> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the map passed to EnumWindows below, alive for the whole call.
        let map = unsafe { &mut *(data.0 as *mut HashMap<u32, Vec<isize>>) };
        let mut owner = 0u32;
        // SAFETY: `hwnd` comes from EnumWindows; this only reads which process owns it.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut owner)) };
        map.entry(owner).or_default().push(hwnd.0 as isize);
        true.into()
    }
    let mut map = HashMap::new();
    // SAFETY: `each` has the WNDENUMPROC signature; `map` outlives the call.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut map as isize)) };
    map
}

/// A visible top-level window of `pid` is not responding (`IsHungAppWindow`: it handled no
/// messages for 5 s). Window queries only: no process handle is opened.
pub fn hung(pid: u32) -> bool {
    // SAFETY: reads windows' state; a stale handle answers false.
    top_windows(pid).into_iter().any(|h| unsafe { IsWindowVisible(h).as_bool() && IsHungAppWindow(h).as_bool() })
}

/// The client's main window: its first visible top-level window without an owner (window
/// queries only), and whether it is minimized.
pub fn main_window(pid: u32) -> Option<(HWND, bool)> {
    // SAFETY: reads windows' state; a stale handle answers false.
    let main = top_windows(pid).into_iter().find(|&h| unsafe { IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).is_err() })?;
    // SAFETY: reads one window's state.
    Some((main, unsafe { IsIconic(main) }.as_bool()))
}

/// The process owning the window in front (window queries only), for the adaptive manager.
pub fn foreground_pid() -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: reads which window is in front and its owner into a local; no handle is opened.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
    }
    (pid != 0).then_some(pid)
}

pub(super) fn open(pid: u32, rights: PROCESS_ACCESS_RIGHTS) -> Option<Owned<HANDLE>> {
    // SAFETY: on success the handle is ours; Owned closes it on drop.
    match unsafe { OpenProcess(rights, false, pid) } {
        // SAFETY: as above.
        Ok(h) => Some(unsafe { Owned::new(h) }),
        Err(e) => {
            // Polled every second; a process that is gone is normal, access denied (an elevated
            // client) is said once.
            if e.code() == E_ACCESSDENIED {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| log::warn!("process {pid}: access denied (is Roblox running as administrator?)"));
            }
            log::debug!("could not open process {pid}: {e}");
            None
        }
    }
}

/// Start of the process behind `h` in Unix seconds, `None` once it has exited (signalled).
pub(super) fn started(h: HANDLE) -> Option<u64> {
    let (mut created, mut exited, mut kernel, mut user) =
        (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: `h` is a live handle with PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE; the out
    // pointers are locals.
    unsafe {
        let wait = WaitForSingleObject(h, 0);
        if wait != WAIT_TIMEOUT {
            if wait != WAIT_OBJECT_0 {
                log::debug!("process wait failed: {wait:?}");
            }
            return None;
        }
        GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user)
            .inspect_err(|e| log::debug!("process times unreadable: {e}"))
            .ok()?;
    }
    let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    Some(ticks.saturating_sub(UNIX_EPOCH_TICKS) / 10_000_000)
}

/// Whether a snapshot's NUL-terminated executable name is `name` (pure).
fn is_named(exe: &[u16], name: &str) -> bool {
    let len = exe.iter().position(|&c| c == 0).unwrap_or(exe.len());
    String::from_utf16_lossy(&exe[..len]).eq_ignore_ascii_case(name)
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// A windowless child from System32 (never Roblox).
    fn spawn(exe: &str, args: &[&str]) -> Child {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
        Command::new(root.join("System32").join(exe))
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap()
    }

    fn sleeper() -> Child {
        spawn("PING.EXE", &["-n", "30", "127.0.0.1"])
    }

    #[test]
    fn start_time_of_live_and_dead_processes() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let own = start_time(std::process::id()).unwrap();
        assert!(own <= now && own > now - 3600, "{own} vs {now}");
        assert_eq!(start_time(u32::MAX), None);
        // Exited, but our Child still holds its handle so the process object lingers: still gone.
        let mut done = spawn("cmd.exe", &["/c", "exit", "0"]);
        done.wait().unwrap();
        assert_eq!(start_time(done.id()), None);
    }

    #[test]
    fn force_close_terminates() {
        let mut child = sleeper();
        let pid = child.id();
        let t0 = start_time(pid);
        assert!(t0.is_some());
        close(pid, t0, true, Duration::from_secs(5)).unwrap();
        assert_eq!(child.try_wait().unwrap().and_then(|s| s.code()), Some(1));
        close(pid, t0, true, Duration::from_secs(5)).unwrap(); // already gone
    }

    #[test]
    fn a_process_started_at_another_time_is_left_alone() {
        let mut child = sleeper();
        let pid = child.id();
        let other = start_time(pid).map(|t| t - 10);
        close(pid, other, true, Duration::from_secs(5)).unwrap();
        assert!(child.try_wait().unwrap().is_none(), "a reused pid must not be closed");
        close(pid, None, true, Duration::from_secs(5)).unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn graceful_close_without_windows_terminates_after_grace() {
        let mut child = sleeper();
        let begun = Instant::now();
        close(child.id(), None, false, Duration::from_millis(200)).unwrap();
        assert!(begun.elapsed() >= Duration::from_millis(400));
        assert_eq!(child.try_wait().unwrap().and_then(|s| s.code()), Some(1));
    }

    #[test]
    fn windowless_and_missing_processes_are_not_hung() {
        let mut child = sleeper();
        assert!(!hung(child.id()));
        assert!(!hung(std::process::id()));
        assert!(!hung(u32::MAX));
        assert_eq!(main_window(child.id()), None);
        assert_eq!(main_window(u32::MAX), None);
        close(child.id(), None, true, Duration::from_secs(5)).unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn a_closed_window_is_looked_up_afresh() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPEDWINDOW, DefWindowProcW};
        use windows::core::w;
        unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> windows::Win32::Foundation::LRESULT {
            // SAFETY: the default for every message.
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let pid = std::process::id();
        // SAFETY: private hidden windows of this thread, destroyed here.
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("unknownalt-test-windows"), ..Default::default() });
            let make = || CreateWindowExW(WINDOW_EX_STYLE(0), w!("unknownalt-test-windows"), w!("t"), WS_OVERLAPPEDWINDOW, 0, 0, 10, 10, None, None, None, None).unwrap();
            let first = make();
            // A new window shows once the list is old (other tests here look up this process too).
            std::thread::sleep(WINDOWS_FRESH);
            assert!(top_windows(pid).contains(&first));
            DestroyWindow(first).unwrap();
            let second = make();
            let now = top_windows(pid);
            assert!(!now.contains(&first) && now.contains(&second), "a window gone: the list is made again at once");
            DestroyWindow(second).unwrap();
        }
    }

    #[test]
    fn roblox_processes_does_not_panic() {
        let _ = roblox_processes();
        let utf16 = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert!(is_named(&utf16("robloxplayerbeta.EXE\0junk"), CLIENT_EXE));
        assert!(!is_named(&utf16("RobloxPlayerBeta.exe.bak"), CLIENT_EXE));
        assert!(is_named(&utf16("RobloxPlayerInstaller.exe\0"), INSTALLER_EXE));
        let _ = installer_running();
    }

    #[test]
    fn desktop_player_fixture() {
        use std::io::{Read, Write};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SW_SHOWMINNOACTIVE, ShowWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        };
        use windows::core::w;

        let Some(mode) = std::env::var_os("UNKNOWNALT_DESKTOP_PLAYER_FIXTURE") else { return; };
        let window = if mode == "no-window" {
            None
        } else {
            let style = if mode == "tray" { WS_EX_TOOLWINDOW } else { WINDOW_EX_STYLE(0) };
            let window = unsafe {
                CreateWindowExW(style, w!("STATIC"), w!("UnknownALT launch guard test"), WS_OVERLAPPEDWINDOW,
                    0, 0, 240, 120, None, None, None, None).unwrap()
            };
            if mode == "minimized" {
                let _ = unsafe { ShowWindow(window, SW_SHOWMINNOACTIVE) };
                assert!(unsafe { IsIconic(window) }.as_bool());
            }
            Some(window)
        };
        println!("UNKNOWNALT_DESKTOP_PLAYER_READY");
        std::io::stdout().flush().unwrap();
        let _ = std::io::stdin().read(&mut [0u8; 1]);
        if let Some(window) = window {
            unsafe { DestroyWindow(window) }.unwrap();
        }
    }

    #[test]
    fn desktop_guard_checks_live_identity_and_minimized_games() {
        use std::io::{BufRead, BufReader};

        struct Fixtures {
            dir: PathBuf,
            children: Vec<Child>,
        }
        impl Drop for Fixtures {
            fn drop(&mut self) {
                for child in &mut self.children {
                    let _ = child.stdin.take();
                    let _ = child.wait();
                }
                for exe in [CLIENT_EXE, "RobloxStudioBeta.exe", INSTALLER_EXE] {
                    let _ = std::fs::remove_file(self.dir.join(exe));
                }
                let _ = std::fs::remove_dir(&self.dir);
            }
        }
        impl Fixtures {
            fn start(&mut self, exe: &str, mode: &str, tray: bool) -> ProcInfo {
                let path = self.dir.join(exe);
                if !path.exists() {
                    std::fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
                }
                let mut command = Command::new(path);
                command.args(["--exact", "instances::process::tests::desktop_player_fixture", "--nocapture"]);
                if tray {
                    command.args(["--", "--launch-to-tray"]);
                }
                let mut child = command
                    .env("UNKNOWNALT_DESKTOP_PLAYER_FIXTURE", mode)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn().unwrap();
                let pid = child.id();
                let output = child.stdout.take().unwrap();
                self.children.push(child);
                let (send, ready) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    for line in BufReader::new(output).lines().map_while(std::result::Result::ok) {
                        if line == "UNKNOWNALT_DESKTOP_PLAYER_READY" {
                            let _ = send.send(());
                        }
                    }
                });
                ready.recv_timeout(Duration::from_secs(8)).expect("fixture window did not start");
                ProcInfo { pid, start_time: start_time(pid).unwrap() }
            }
        }

        let dir = std::env::temp_dir().join(format!("UnknownALT-desktop-fixture-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let mut fixtures = Fixtures { dir, children: Vec::new() };
        let tray = fixtures.start(CLIENT_EXE, "tray", true);
        let studio = fixtures.start("RobloxStudioBeta.exe", "minimized", false);
        let updater = fixtures.start(INSTALLER_EXE, "minimized", false);
        let window_state = |p: &ProcInfo| desktop_players(|_| false).into_iter().find(|c| c.pid == p.pid).map(|c| c.window);
        assert_eq!(window_state(&tray), None, "Player left in the tray after closing");
        assert_eq!(window_state(&studio), None, "Studio is not Player");
        assert_eq!(window_state(&updater), None, "the updater is not Player");

        let regular = fixtures.start(CLIENT_EXE, "minimized", true);
        assert_eq!(window_state(&regular), Some(PlayerWindow::Minimized), "a minimized game still owns a real window");
        assert!(!desktop_players(|p| *p == regular).iter().any(|c| c.pid == regular.pid), "managed client");
        assert!(desktop_players(|p| p.pid == regular.pid && p.start_time == regular.start_time + 1)
            .iter().any(|c| c.pid == regular.pid), "a stale managed identity does not exempt another client");
        let windows = all_windows();
        let handles = windows.get(&regular.pid).unwrap();
        assert!(desktop_player(&regular, session_id(regular.pid).unwrap() ^ 1, handles).is_none(), "another session");
        assert!(desktop_player(&ProcInfo { start_time: regular.start_time + 1, ..regular.clone() },
            session_id(regular.pid).unwrap(), handles).is_none(), "stale snapshot identity");

        // Retain the process handle while the just-closed game may still appear in Windows' list.
        let child = fixtures.children.last_mut().unwrap();
        let _ = child.stdin.take();
        assert!(child.wait().unwrap().success());
        assert_eq!(window_state(&regular), None, "immediate retry after closing");
        assert!(desktop_player(&regular, session_id(std::process::id()).unwrap(), handles).is_none());
    }
}
