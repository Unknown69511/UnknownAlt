//! A click-through native overlay. There is no WebView, injection, or game memory access.
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use tauri::{AppHandle, Manager};
use windows::core::{PCWSTR, w};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use crate::{App, main_play::{OverlayCorner, PlayOptions}, model::Limits};
use crate::instances::process;

type Client = (String, u32, u64, Limits);
static WANTED: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
type CpuSample = (Instant, u32, u64, u64);
static LAST_CPU: Mutex<Option<CpuSample>> = Mutex::new(None);
const CLASS: PCWSTR = w!("UnknownALT.MainAccountOverlay");

struct Panel { hwnd: HWND, bounds: (i32, i32, i32, i32), text: String }
thread_local! { static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) }; }

pub(crate) fn update(app: &AppHandle, request: Option<(PlayOptions, &Client)>) {
    let pid = request.map_or(0, |(_, c)| c.1);
    let previous = WANTED.swap(pid, Relaxed);
    let Some((options, client)) = request else {
        if previous != 0 {
            *LAST_CPU.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let _ = app.run_on_main_thread(close);
        }
        return;
    };
    if BUSY.swap(true, Relaxed) { return; }
    let (pid, started) = (client.1, client.2);
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = app.state::<App>();
        let text = readings(&s, pid, started);
        let queued = app.run_on_main_thread(move || {
            BUSY.store(false, Relaxed);
            if WANTED.load(Relaxed) != pid || process::foreground_pid() != Some(pid) {
                close();
                return;
            }
            if process::start_time(pid) == Some(started) { place(pid, options.corner, text); }
            else { close(); }
        });
        if queued.is_err() { BUSY.store(false, Relaxed); }
    });
}

fn readings(s: &App, pid: u32, started: u64) -> String {
    let info = crate::instances::metrics::read(pid, started);
    let cpu = info.and_then(|reading| {
        let mut previous = LAST_CPU.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let old = previous.replace((now, pid, started, reading.cpu));
        let (at, prior_pid, prior_start, ticks) = old?;
        let duration = now.duration_since(at);
        if (prior_pid, prior_start) != (pid, started) || duration < Duration::from_millis(100) { return None; }
        let cores = std::thread::available_parallelism().ok()?.get() as f64;
        Some((reading.cpu.saturating_sub(ticks) as f64 / 1e7 / duration.as_secs_f64() / cores * 100.0).min(100.0))
    });
    let pct = |p: Option<f64>| p.map_or_else(|| "–".into(), |n| format!("{n:.0}%"));
    let cpu = pct(cpu);
    let ram = info.map_or_else(|| "–".into(), |m| format!("{} MB", m.memory >> 20));
    let gpu = pct(s.metrics.gpu_pct(pid));
    format!("CPU {cpu}   RAM {ram}   GPU {gpu}\r\nFPS / ping: Roblox diagnostics")
}

pub(crate) fn close() {
    // The overlay is ours and this runs on its window thread.
    PANEL.with(|slot| {
        if let Some(panel) = slot.borrow_mut().take() {
            let _ = unsafe { DestroyWindow(panel.hwnd) };
        }
    });
}

fn place(pid: u32, corner: OverlayCorner, text: String) {
    let Some((game, false)) = process::main_window(pid) else { close(); return; };
    let mut client = RECT::default();
    let mut origin = POINT::default();
    let dpi = unsafe {
        if GetClientRect(game, &mut client).is_err() || !ClientToScreen(game, &mut origin).as_bool() {
            close();
            return;
        }
        GetDpiForWindow(game).max(96)
    } as i32;
    let (w, h, pad) = (318 * dpi / 96, 55 * dpi / 96, 10 * dpi / 96);
    if client.right < w + 2 * pad || client.bottom < h + 2 * pad {
        close();
        return;
    }
    let x = origin.x + match corner {
        OverlayCorner::TopRight | OverlayCorner::BottomRight => client.right - w - pad,
        _ => pad,
    };
    let y = origin.y + match corner {
        OverlayCorner::BottomLeft | OverlayCorner::BottomRight => client.bottom - h - pad,
        _ => pad,
    };
    let bounds = (x, y, w, h);
    PANEL.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(panel) = slot.as_mut() {
            if panel.bounds != bounds {
                if unsafe { SetWindowPos(panel.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE) }.is_ok() { panel.bounds = bounds; }
            }
            if panel.text != text {
                put_text(panel.hwnd, &text);
                panel.text = text;
            }
            return;
        }
        // Our window has its own Win32 class and never changes the Roblox HWND or takes focus.
        unsafe {
            let instance = GetModuleHandleW(None).ok().map(Into::into);
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(draw), lpszClassName: CLASS, hInstance: instance.unwrap_or_default(), ..Default::default() });
            let Ok(hwnd) = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                CLASS, w!(""), WS_POPUP, x, y, w, h, None, None, instance, None) else { return; };
            if SetLayeredWindowAttributes(hwnd, COLORREF(0), 230, LWA_ALPHA).is_err() {
                let _ = DestroyWindow(hwnd);
                return;
            }
            put_text(hwnd, &text);
            if SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_SHOWWINDOW | SWP_NOACTIVATE).is_err() {
                let _ = DestroyWindow(hwnd);
                return;
            }
            *slot = Some(Panel { hwnd, bounds, text });
        }
    });
}

fn put_text(hwnd: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe extern "system" fn draw(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            let mut area = RECT::default();
            let _ = GetClientRect(hwnd, &mut area);
            let brush = CreateSolidBrush(COLORREF(0x00201c1a));
            FillRect(dc, &area, brush);
            let _ = DeleteObject(brush.into());
            let previous = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
            SetTextColor(dc, COLORREF(0x00eeeae9));
            SetBkMode(dc, TRANSPARENT);
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            area.left += 12 * dpi / 96;
            area.top += 7 * dpi / 96;
            let mut text = [0u16; 180];
            let len = GetWindowTextW(hwnd, &mut text).max(0) as usize;
            DrawTextW(dc, &mut text[..len], &mut area, DT_LEFT | DT_NOPREFIX | DT_WORDBREAK);
            SelectObject(dc, previous);
            let _ = EndPaint(hwnd, &paint);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}
