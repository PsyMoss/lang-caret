//! Shows the current keyboard language (EN / RU / HE / UA ...) right under the text caret.
//!   lang-caret                run (icon near the clock, or the settings on top: the user's choice); if it is already
//!                             running, open its settings
//!   lang-caret --settings    the same, always with the settings open
//!   lang-caret --install     install for the current user without questions; --uninstall [--quiet] removes it
//!   lang-caret --update       update to the latest release without questions
//!   lang-caret --probe 10     print for 10 s what is detected, show nothing
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod caret;
mod dark;
mod i18n;
mod install;
mod logic;
mod settings;
mod update;

use logic::Rect;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{LoadIconMetric, LIM_SMALL, _LI_METRIC};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TICK: Duration = Duration::from_millis(33);
/// No caret found: after a language switch the label shows at the mouse for this long.
const AT_MOUSE: Duration = Duration::from_millis(1500);
const WM_UPDATE: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_SETTINGS: u32 = WM_APP + 3;
const WM_FOUND: u32 = WM_APP + 4;
const CMD_PAUSE: usize = 1;
const CMD_AUTOSTART: usize = 2;
const CMD_EXIT: usize = 3;
const CMD_SETTINGS: usize = 4;
const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// Windows keeps the choice made in Task Manager or Settings > Apps > Startup here.
const APPROVED_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const APP: PCWSTR = w!("LangCaret");

/// What the window must show: caret, text, visibility 0..=100. None = hidden.
static SHOW: Mutex<Option<(Rect, String, u8)>> = Mutex::new(None);
static HWND_LABEL: AtomicIsize = AtomicIsize::new(0);
static PAUSED: AtomicBool = AtomicBool::new(false);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Ask the label window to draw itself again.
fn refresh() {
    post(WM_UPDATE);
}

fn post(msg: u32) {
    // SAFETY: posting to our own window; a dead handle just returns an error.
    unsafe {
        let _ = PostMessageW(Some(HWND(HWND_LABEL.load(Relaxed) as _)), msg, WPARAM(0), LPARAM(0));
    }
}

fn worker() {
    let mut finder = caret::Finder::new();
    let mut last_label = String::new();
    let mut switched: Option<Instant> = None;
    let mut active = (Rect::default(), Instant::now());
    let mut input = (0, Instant::now());
    let mut fading = false;
    loop {
        let now = last_input();
        if now != input.0 {
            input = (now, Instant::now());
        }
        std::thread::sleep(Duration::from_millis(logic::pause(input.1.elapsed().as_millis() as u64, fading)));
        let next = if PAUSED.load(Relaxed) { None } else { finder.look() }.and_then(|f| {
            if f.label != last_label {
                if !last_label.is_empty() {
                    switched = Some(Instant::now());
                }
                last_label = f.label.clone();
                active.1 = Instant::now();
            }
            if let Some(g) = f.game.filter(|_| settings::games()) {
                return Some((in_game(g), f.label, 100));
            }
            if f.fullscreen {
                return None;
            }
            match f.caret {
                Some((r, _)) => {
                    if r != active.0 {
                        active = (r, Instant::now());
                    }
                    let hold = settings::FADE.get() as u64 * 500;
                    let level = logic::level(active.1.elapsed().as_millis() as u64, hold);
                    (level > 0).then_some((r, f.label, level))
                }
                None if switched.is_some_and(|t| t.elapsed() < AT_MOUSE) => mouse().map(|r| (r, f.label, 100)),
                None => None,
            }
        });
        let next = match settings::preview() {
            Some((r, edited)) => Some((r, edited.unwrap_or_else(|| last_label.clone()), 100)),
            None => next,
        };
        fading = next.as_ref().is_some_and(|n| n.2 < 100);
        let mut cur = SHOW.lock().unwrap_or_else(|e| e.into_inner());
        if *cur != next {
            *cur = next;
            drop(cur);
            refresh();
        }
    }
}

/// Changes with every key press and mouse movement in any program.
fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
    // SAFETY: out-pointer to a live local.
    let _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}

/// Bottom left corner of the game: chats are usually there.
fn in_game(g: Rect) -> Rect {
    // SAFETY: plain queries.
    let dy = unsafe {
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(MonitorFromPoint(POINT { x: g.l, y: g.b - 1 }, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        dy as i32
    };
    logic::corner(g, 17 * dy * settings::SIZE.get() as i32 / 9600, 8 * dy / 96)
}

fn mouse() -> Option<Rect> {
    let mut p = POINT::default();
    // SAFETY: out-pointer to a live local.
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some(Rect { l: p.x + 14, t: p.y, r: p.x + 15, b: p.y + 20 })
}

fn probe(seconds: u64) {
    let mut finder = caret::Finder::new();
    let (t0, mut last, mut slowest) = (Instant::now(), String::new(), Duration::ZERO);
    while t0.elapsed().as_secs() < seconds {
        let t = Instant::now();
        let s = match finder.look() {
            None => "no foreground window".into(),
            Some(f) => format!("{} caret={:?} fullscreen={}", f.label, f.caret, f.fullscreen),
        };
        slowest = slowest.max(t.elapsed());
        if s != last {
            println!("{:6.2}s {s}", t0.elapsed().as_secs_f32());
            last = s;
        }
        std::thread::sleep(TICK);
    }
    println!("slowest look: {slowest:?}");
}

unsafe fn update(hwnd: HWND) {
    let Some((caret, text, level)) = SHOW.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        let _ = ShowWindow(hwnd, SW_HIDE);
        return;
    };
    let mon = MonitorFromPoint(POINT { x: caret.l, y: caret.t }, MONITOR_DEFAULTTONEAREST);
    let (mut dx, mut dy) = (96, 96);
    let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(mon, &mut mi).as_bool() {
        return;
    }
    let px = |v: i32| v * dy as i32 * settings::SIZE.get() as i32 / 9600;
    let alpha = 255 * settings::OPACITY.get() * level as u32 / 10_000;
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha as u8, LWA_ALPHA);
    let rect = |r: RECT| Rect { l: r.left, t: r.top, r: r.right, b: r.bottom };
    let (work, dpi) = (rect(mi.rcWork), |v: i32| v * dy as i32 / 96);
    let full = px(17);
    let wide = px(8 + 9 * text.chars().count() as i32);
    let (x, y, w, h) = if caret::system_menu(GetForegroundWindow()) {
        let (y, h) = logic::outside_menu(caret, full, work, rect(mi.rcMonitor), dpi);
        let w = wide * h / full.max(1);
        (caret.l.min(work.r - w).max(work.l), y, w, h)
    } else {
        let (x, y) = logic::place(caret, wide, full, dpi(8), work);
        (x, y, wide, full)
    };
    let _ = SetWindowRgn(hwnd, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, px(6), px(6))), false);
    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let _ = InvalidateRect(Some(hwnd), None, false);
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let text = SHOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.1.clone()).unwrap_or_default();
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    draw_label(dc, rc, &text, rc.bottom * 13 / 17);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn draw_label(dc: HDC, mut rc: RECT, text: &str, font_px: i32) {
    let bg = settings::color(text);
    let brush = CreateSolidBrush(COLORREF(bg));
    FillRect(dc, &rc, brush);
    let _ = DeleteObject(brush.into());
    let font = CreateFontW(
        -font_px, 0, 0, 0, FW_BOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"),
    );
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(logic::ink(bg)));
    let mut t: Vec<u16> = text.encode_utf16().collect();
    if !t.is_empty() {
        // An empty Vec has a dangling pointer, and DrawTextW reads it even for length 0.
        DrawTextW(dc, &mut t, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    }
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
}

unsafe fn autostart_on() -> bool {
    let mut state = [0u8; 12];
    let mut n = state.len() as u32;
    // An odd first byte means "switched off"; the value may be missing.
    let _ = RegGetValueW(HKEY_CURRENT_USER, APPROVED_KEY, APP, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as _), Some(&mut n));
    state[0] & 1 == 0 && RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, APP, RRF_RT_REG_SZ, None, None, None).is_ok()
}

unsafe fn toggle_autostart() {
    if autostart_on() {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP);
    } else if let Ok(exe) = std::env::current_exe() {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED_KEY, APP);
        let v = wide(&format!("\"{}\"", exe.display()));
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP, REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32);
    }
}

unsafe fn open_settings() {
    if let Ok(m) = GetModuleHandleW(None) {
        settings::open(m.into());
    }
}

unsafe fn menu(hwnd: HWND) {
    let Ok(m) = CreatePopupMenu() else { return };
    let s = i18n::t();
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(m, MF_STRING, CMD_SETTINGS, PCWSTR(wide(s.settings).as_ptr()));
    let _ = AppendMenuW(m, MF_STRING | check(PAUSED.load(Relaxed)), CMD_PAUSE, PCWSTR(wide(s.pause).as_ptr()));
    let _ = AppendMenuW(m, MF_STRING | check(autostart_on()), CMD_AUTOSTART, PCWSTR(wide(s.autostart).as_ptr()));
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(m, MF_STRING, CMD_EXIT, PCWSTR(wide(s.exit).as_ptr()));
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, None, hwnd, None);
    let _ = DestroyMenu(m);
    match cmd.0 as usize {
        CMD_PAUSE => {
            PAUSED.fetch_xor(true, Relaxed);
        }
        CMD_SETTINGS => open_settings(),
        CMD_AUTOSTART => {
            toggle_autostart();
            settings::sync(settings::window());
        }
        CMD_EXIT => {
            let _ = DestroyWindow(hwnd);
        }
        _ => {}
    }
}

/// The program's own icon (assets/icon.ico) in the size that fits the current screen scale.
unsafe fn icon(size: _LI_METRIC) -> HICON {
    let own = GetModuleHandleW(None).and_then(|m| LoadIconMetric(Some(m.into()), PCWSTR(1 as _), size));
    own.or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default()
}

unsafe fn tray(hwnd: HWND, msg: NOTIFY_ICON_MESSAGE) {
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() };
    n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    n.uCallbackMessage = WM_TRAY;
    n.hIcon = icon(LIM_SMALL);
    for (d, s) in n.szTip.iter_mut().zip(wide(i18n::t().tip).into_iter().take(127)) {
        *d = s;
    }
    let _ = Shell_NotifyIconW(msg, &n);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static TASKBAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let taskbar = *TASKBAR.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
    match msg {
        WM_UPDATE => update(hwnd),
        WM_SETTINGS => open_settings(),
        WM_FOUND => settings::on_found(),
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TRAY if matches!(lp.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP) => menu(hwnd),
        WM_DESTROY => {
            tray(hwnd, NIM_DELETE);
            PostQuitMessage(0);
        }
        // Explorer restarted: its tray is new and empty.
        m if m == taskbar => tray(hwnd, NIM_ADD),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn main() -> windows::core::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    // SAFETY: standard window setup on the main thread.
    unsafe {
        if args.get(1).is_some_and(|a| a == "--probe") {
            probe(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10));
            return Ok(());
        }
        if args.get(1).is_some_and(|a| a == "--update") {
            match update::check().and_then(|r| r.map(|r| update::install(&r).map(|_| r.version)).transpose()) {
                Ok(Some(v)) => println!("updated {} -> {v}", update::CURRENT),
                Ok(None) => println!("{} is the latest version", update::CURRENT),
                Err(e) => println!("update failed: {e}"),
            }
            return Ok(());
        }
        if args.get(1).is_some_and(|a| a == "--install") {
            install::report(install::install());
            return Ok(());
        }
        if args.get(1).is_some_and(|a| a == "--uninstall") {
            install::report(install::uninstall(args.get(2).is_some_and(|a| a == "--quiet")));
            return Ok(());
        }
        let updated = args.get(1).is_some_and(|a| a == "--updated");
        if updated {
            // The previous version is closing: until it is gone, its file cannot be removed.
            update::clean();
            install::refresh_version();
        } else if install::offer() {
            return Ok(());
        }
        let _one = CreateMutexW(None, true, w!("Local\\LangCaret"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Started again: open the settings of the running copy.
            if let (false, Ok(h)) = (updated, FindWindowW(APP, APP)) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(h), WM_SETTINGS, WPARAM(0), LPARAM(0));
            }
            return Ok(());
        }
        settings::load();
        dark::init();
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: APP, ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            APP, APP, WS_POPUP, 0, 0, 10, 10, None, None, Some(inst), None,
        )?;
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
        HWND_LABEL.store(hwnd.0 as isize, Relaxed);
        tray(hwnd, NIM_ADD);
        std::thread::spawn(worker);
        if settings::open_at_start() || args.get(1).is_some_and(|a| a == "--settings") {
            post(WM_SETTINGS);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let s = settings::window();
            if !s.is_invalid() && IsDialogMessageW(s, &m).as_bool() {
                continue; // Tab and arrow keys in the settings window
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    Ok(())
}
