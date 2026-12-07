//! Window actions only for Roblox clients that UnknownALT already tracks.
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SendMessageTimeoutW, WM_SETTEXT, SMTO_ABORTIFHUNG, SMTO_BLOCK};
use crate::{App, model::WindowNames};
use super::{process, window};

type Identity = (u32, u64, usize);
struct Title { original: String, written: String }
static TITLES: LazyLock<Mutex<HashMap<Identity, Title>>> = LazyLock::new(Default::default);

fn read(hwnd: HWND) -> String {
    let mut buffer = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

fn write(hwnd: HWND, text: &str) -> bool {
    let wide: Vec<_> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let mut result = 0;
    unsafe {
        SendMessageTimeoutW(hwnd, WM_SETTEXT, WPARAM(0), LPARAM(wide.as_ptr() as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK, 70, Some(&mut result)).0 != 0 && result != 0
    }
}

pub fn sync_names(app: &App, mode: WindowNames) {
    let Ok(mut titles) = TITLES.try_lock() else { return; };
    if mode == WindowNames::Off && titles.is_empty() { return; }
    let mut seen = HashSet::new();
    for (id, pid, start, _) in app.tracker.clients() {
        if process::start_time(pid) != Some(start) { continue; }
        let Some((hwnd, _)) = process::main_window(pid) else { continue; };
        let key = (pid, start, hwnd.0 as usize);
        seen.insert(key);
        let text = read(hwnd);
        if mode == WindowNames::Off {
            if let Some(title) = titles.get(&key) && (text != title.written || write(hwnd, &title.original)) {
                titles.remove(&key);
            }
            continue;
        }
        let Some(inst) = app.tracker.get(&id) else { continue; };
        if inst.held { continue; }
        let Ok(account) = app.db.account(inst.account_id) else { continue; };
        let name = if mode == WindowNames::Alias && !account.alias.is_empty() { &account.alias } else { &account.username };
        let name: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
        let original = titles.get(&key).filter(|title| title.written == text).map_or(text.clone(), |title| title.original.clone());
        let wanted = format!("{name} · {}", if original.is_empty() { "Roblox" } else { &original });
        if wanted != text && write(hwnd, &wanted) {
            titles.insert(key, Title { original, written: wanted });
        }
    }
    titles.retain(|key, _| seen.contains(key));
}

#[derive(Default)]
struct Cycle { previous: Option<(u32, u64)>, minimize_next: bool }
static CYCLING: LazyLock<Mutex<Cycle>> = LazyLock::new(Default::default);

pub fn cycle(app: &App, backwards: bool) {
    let Ok(mut held) = CYCLING.try_lock() else { return; };
    let mut clients: Vec<_> = app.tracker.clients().into_iter().filter_map(|(_, pid, started, _)| {
        if process::start_time(pid) != Some(started) { return None; }
        Some((started, pid, process::main_window(pid)?.1))
    }).collect();
    if clients.is_empty() { return; }
    clients.sort_unstable();
    let front = process::foreground_pid();
    let current = clients.iter().position(|(_, pid, _)| Some(*pid) == front)
        .or_else(|| clients.iter().position(|(start, pid, _)| held.previous == Some((*pid, *start))));
    let len = clients.len();
    let index = current.map_or_else(|| if backwards { len - 1 } else { 0 }, |i| (i + if backwards { len - 1 } else { 1 }) % len);
    let (started, pid, minimized) = clients[index];
    if window::show(pid, window::Show::Focus).is_ok() {
        if let Some((previous, start)) = held.previous
            && previous != pid && held.minimize_next && process::start_time(previous) == Some(start) && app.tracker.follows(previous)
        {
            let _ = window::show(previous, window::Show::Minimize);
        }
        let keep = held.previous == Some((pid, started)) && held.minimize_next;
        *held = Cycle { previous: Some((pid, started)), minimize_next: minimized || keep };
    }
}
