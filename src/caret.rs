//! Finds the text caret and the keyboard language of the window the user is typing in.
use crate::logic::{is_game, label, plausible, Rect};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    System,
    Msaa,
    Uia,
}

pub struct Focus {
    pub label: String,
    pub caret: Option<(Rect, Source)>,
    pub fullscreen: bool,
    /// The inside of a game window. Games draw their text cursor themselves, so Windows cannot tell where it is.
    pub game: Option<Rect>,
}

pub struct Finder {
    uia: Option<IUIAutomation>,
    uia_next: Instant,
    uia_last: Option<Rect>,
}

impl Finder {
    pub fn new() -> Self {
        // SAFETY: called once on the worker thread that uses the object.
        let uia = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
        Finder { uia, uia_next: Instant::now(), uia_last: None }
    }

    pub fn look(&mut self) -> Option<Focus> {
        // SAFETY: plain Win32 queries; every out-pointer refers to a live local.
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() {
                return None;
            }
            let mut gui = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let ok = GetGUIThreadInfo(0, &mut gui).is_ok();
            let focus = if ok && !gui.hwndFocus.is_invalid() { gui.hwndFocus } else { fg };
            let label = language(focus);
            let game = game(fg);
            if game.is_some() || fullscreen(fg) {
                return Some(Focus { label, caret: None, fullscreen: true, game });
            }
            let caret = (if ok { system_caret(&gui) } else { None })
                .map(|r| (r, Source::System))
                .or_else(|| msaa_caret(focus).map(|r| (r, Source::Msaa)))
                .or_else(|| self.uia_caret().map(|r| (r, Source::Uia)));
            Some(Focus { label, caret, fullscreen: false, game: None })
        }
    }

    /// UI Automation is the slowest way, so it is asked at most every 120 ms.
    unsafe fn uia_caret(&mut self) -> Option<Rect> {
        if Instant::now() >= self.uia_next {
            self.uia_last = self.uia_query();
            self.uia_next = Instant::now() + Duration::from_millis(120);
        }
        self.uia_last
    }

    unsafe fn uia_query(&self) -> Option<Rect> {
        let el = self.uia.as_ref()?.GetFocusedElement().ok()?;
        let range = match el.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id) {
            Ok(tp) => tp.GetCaretRange(&mut windows::core::BOOL(0)).ok()?,
            // Older providers (Qt: Telegram) only know the selection; with nothing selected it is the caret.
            Err(_) => {
                let tp: IUIAutomationTextPattern = el.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
                let sel = tp.GetSelection().ok()?;
                if sel.Length().ok()? < 1 {
                    return None;
                }
                sel.GetElement(0).ok()?
            }
        };
        if let Some(r) = range_rect(&range) {
            return Some(r);
        }
        // An empty range often has no rectangle: take the left edge of the character next to the caret.
        let near = range.Clone().ok()?;
        near.ExpandToEnclosingUnit(TextUnit_Character).ok()?;
        range_rect(&near).map(|r| Rect { r: r.l + 1, ..r })
    }
}

unsafe fn range_rect(range: &IUIAutomationTextRange) -> Option<Rect> {
    let sa = range.GetBoundingRectangles().ok()?;
    if sa.is_null() {
        return None;
    }
    let mut data = std::ptr::null_mut();
    let mut out = None;
    if SafeArrayAccessData(sa, &mut data).is_ok() {
        if (*sa).rgsabound[0].cElements >= 4 {
            let d = std::slice::from_raw_parts(data as *const f64, 4);
            let r = Rect { l: d[0] as i32, t: d[1] as i32, r: (d[0] + d[2]) as i32, b: (d[1] + d[3]) as i32 };
            out = Some(r).filter(|r| plausible(*r));
        }
        let _ = SafeArrayUnaccessData(sa);
    }
    let _ = SafeArrayDestroy(sa);
    out
}

unsafe fn system_caret(gui: &GUITHREADINFO) -> Option<Rect> {
    if gui.hwndCaret.is_invalid() {
        return None;
    }
    let mut a = POINT { x: gui.rcCaret.left, y: gui.rcCaret.top };
    let mut b = POINT { x: gui.rcCaret.right, y: gui.rcCaret.bottom };
    if !ClientToScreen(gui.hwndCaret, &mut a).as_bool() || !ClientToScreen(gui.hwndCaret, &mut b).as_bool() {
        return None;
    }
    // In mirrored (right-to-left) windows the corners come out swapped.
    Some(Rect { l: a.x.min(b.x), t: a.y, r: a.x.max(b.x), b: b.y }).filter(|r| plausible(*r))
}

unsafe fn msaa_caret(hwnd: HWND) -> Option<Rect> {
    let mut p = std::ptr::null_mut();
    AccessibleObjectFromWindow(hwnd, OBJID_CARET.0 as u32, &IAccessible::IID, &mut p).ok()?;
    if p.is_null() {
        return None;
    }
    let acc = IAccessible::from_raw(p);
    let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
    acc.accLocation(&mut x, &mut y, &mut w, &mut h, &VARIANT::from(0i32)).ok()?;
    Some(Rect { l: x, t: y, r: x + w, b: y + h }).filter(|r| plausible(*r))
}

unsafe fn language(hwnd: HWND) -> String {
    let layout = GetKeyboardLayout(GetWindowThreadProcessId(hwnd, None));
    label(&iso_code(layout.0 as usize as u32 & 0xFFFF))
}

/// ISO 639 code ("ru") of a Windows language id.
pub fn iso_code(lang: u32) -> String {
    let mut buf = [0u16; 16];
    // SAFETY: the buffer carries its own length.
    let n = unsafe { GetLocaleInfoW(lang, LOCALE_SISO639LANGNAME, Some(&mut buf)) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

unsafe fn class_name(hwnd: HWND) -> String {
    let mut class = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
    String::from_utf16_lossy(&class[..n])
}

unsafe fn game(hwnd: HWND) -> Option<Rect> {
    if !is_game(&class_name(hwnd)) {
        return None;
    }
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r).ok()?;
    let mut p = POINT::default();
    let _ = ClientToScreen(hwnd, &mut p);
    Some(Rect { l: p.x, t: p.y, r: p.x + r.right, b: p.y + r.bottom }).filter(|r| r.r > r.l && r.b > r.t)
}

/// Full-screen video and the like: a window without a title bar that covers the whole monitor.
unsafe fn fullscreen(hwnd: HWND) -> bool {
    if matches!(class_name(hwnd).as_str(), "Progman" | "WorkerW") {
        return false;
    }
    let mut w = RECT::default();
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetWindowRect(hwnd, &mut w).is_err()
        || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool()
    {
        return false;
    }
    let m = mi.rcMonitor;
    let caption = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
    !caption && w.left <= m.left && w.top <= m.top && w.right >= m.right && w.bottom >= m.bottom
}
