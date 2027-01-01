//! Finds the text caret and the keyboard language of the window the user is typing in.
use crate::logic::{empty_field, is_game, label, plausible, right_to_left, Rect};
use std::time::{Duration, Instant};
use windows::core::{w, Interface};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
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
    /// Window in front, its web page window, when it was looked up.
    page: (HWND, Option<HWND>, Instant),
}

impl Finder {
    pub fn new() -> Self {
        // SAFETY: called once on the worker thread that uses the object.
        let uia = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
        Finder { uia, uia_next: Instant::now(), uia_last: None, page: (HWND::default(), None, Instant::now()) }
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
                .or_else(|| self.uia_caret(fg, right_to_left(&label)).map(|r| (r, Source::Uia)));
            Some(Focus { label, caret, fullscreen: false, game: None })
        }
    }

    /// UI Automation is the slowest way, so it is asked at most every 120 ms.
    unsafe fn uia_caret(&mut self, fg: HWND, rtl: bool) -> Option<Rect> {
        if Instant::now() >= self.uia_next {
            self.uia_last = self.uia_query(fg, rtl);
            self.uia_next = Instant::now() + Duration::from_millis(120);
        }
        self.uia_last
    }

    unsafe fn uia_query(&mut self, fg: HWND, rtl: bool) -> Option<Rect> {
        let uia = self.uia.clone()?;
        let focused = uia.GetFocusedElement().ok();
        if let Some(r) = focused.and_then(|el| element_caret(&el, rtl)) {
            return Some(r);
        }
        // WhatsApp and others show a web page (WebView2) whose window is separate from their own.
        let page = self.page_of(fg)?;
        if let Some(r) = msaa_caret(page) {
            return Some(r);
        }
        let page = uia.ElementFromHandle(page).ok()?;
        let yes = uia.CreatePropertyCondition(UIA_HasKeyboardFocusPropertyId, &VARIANT::from(true)).ok()?;
        let edit = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0)).ok()?;
        let field = page.FindFirst(TreeScope_Descendants, &uia.CreateAndCondition(&yes, &edit).ok()?).ok()?;
        element_caret(&field, rtl)
    }

    /// The web page window of the program that owns `fg`, looked up at most once a second.
    unsafe fn page_of(&mut self, fg: HWND) -> Option<HWND> {
        if self.page.0 != fg || self.page.2.elapsed() > Duration::from_secs(1) {
            self.page = (fg, find_page(fg), Instant::now());
        }
        self.page.1
    }
}

unsafe fn find_page(fg: HWND) -> Option<HWND> {
    let mut host = 0;
    GetWindowThreadProcessId(fg, Some(&mut host));
    let pages = web_processes(host);
    let mut h = HWND::default();
    while !pages.is_empty() {
        h = FindWindowExW(None, Some(h), w!("Chrome_WidgetWin_1"), None).ok()?;
        let mut owner = 0;
        GetWindowThreadProcessId(h, Some(&mut owner));
        if IsWindowVisible(h).as_bool() && pages.contains(&owner) {
            return Some(h);
        }
    }
    None
}

/// WebView2 processes started by the program.
unsafe fn web_processes(host: u32) -> Vec<u32> {
    let mut found = Vec::new();
    let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
    let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut more = Process32FirstW(snap, &mut e).is_ok();
    while more {
        if e.th32ParentProcessID == host && String::from_utf16_lossy(&e.szExeFile).starts_with("msedgewebview2.exe") {
            found.push(e.th32ProcessID);
        }
        more = Process32NextW(snap, &mut e).is_ok();
    }
    let _ = CloseHandle(snap);
    found
}

unsafe fn element_caret(el: &IUIAutomationElement, rtl: bool) -> Option<Rect> {
    let tp: IUIAutomationTextPattern = el.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
    let exact = el.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id);
    let range = match exact.and_then(|tp2| tp2.GetCaretRange(&mut windows::core::BOOL(0))) {
        Ok(r) => r,
        // Older providers (Qt: Telegram) only know the selection; with nothing selected it is the caret.
        Err(_) => {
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
    let _ = near.ExpandToEnclosingUnit(TextUnit_Character);
    if let Some(r) = range_rect(&near) {
        return Some(Rect { r: r.l + 1, ..r });
    }
    // Nothing typed yet, so there is no character either: the caret is at the beginning of the field. Some fields never
    // tell more than that; in a field of one line its beginning is close enough. Only the number of characters is asked
    // for, not the text.
    if el.CurrentControlType().ok()? != UIA_EditControlTypeId {
        return None;
    }
    let b = el.CurrentBoundingRectangle().ok()?;
    let all = tp.DocumentRange().ok()?;
    if b.bottom - b.top > 45 && all.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, 2).ok()? > 1 {
        return None;
    }
    let qt = el.CurrentFrameworkId().is_ok_and(|f| f == "Qt"); // it puts the caret on the side of the keyboard language
    empty_field(Rect { l: b.left, t: b.top, r: b.right, b: b.bottom }, rtl && qt)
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

/// Start, Search and other parts of Windows that are drawn over every program. Apps have another class in front.
pub unsafe fn system_menu(hwnd: HWND) -> bool {
    class_name(hwnd) == "Windows.UI.Core.CoreWindow"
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
