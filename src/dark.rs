//! Always-dark windows, whatever theme Windows uses.
use std::sync::OnceLock;
use windows::core::{w, BOOL, PCSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Controls::{SetWindowTheme, NMCUSTOMDRAW, TBCD_CHANNEL};
use windows::Win32::UI::Controls::{CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDRF_DODEFAULT, CDRF_NOTIFYITEMDRAW, CDRF_SKIPDEFAULT};
use windows::Win32::UI::WindowsAndMessaging::*;

// 0x00BBGGRR
const CAPTION: COLORREF = COLORREF(0x0000_0000);
const BACK: COLORREF = COLORREF(0x0020_2020);
const TRACK: COLORREF = COLORREF(0x0060_6060);
const BORDER: COLORREF = COLORREF(0x0040_4040);
const TEXT: COLORREF = COLORREF(0x00E6_E6E6);

pub fn back() -> HBRUSH {
    static B: OnceLock<isize> = OnceLock::new();
    // SAFETY: a plain brush that lives as long as the program.
    HBRUSH(*B.get_or_init(|| unsafe { CreateSolidBrush(BACK) }.0 as isize) as _)
}

/// Dark menus and buttons. The call has no name in uxtheme.dll, only the number 135
/// (Windows 10 1809 and newer); without it they just stay light.
pub unsafe fn init() {
    let Ok(ux) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
    if let Some(f) = GetProcAddress(ux, PCSTR(135 as _)) {
        const FORCE_DARK: i32 = 2;
        let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
        set_mode(FORCE_DARK);
    }
}

unsafe fn attr<T>(win: HWND, a: DWMWINDOWATTRIBUTE, v: T) {
    let _ = DwmSetWindowAttribute(win, a, &v as *const T as _, size_of::<T>() as u32);
}

/// Black title bar, active or not. Call before the window is shown.
pub unsafe fn frame(win: HWND) {
    attr(win, DWMWA_USE_IMMERSIVE_DARK_MODE, BOOL(1)); // Windows 10
    attr(win, DWMWA_CAPTION_COLOR, CAPTION); // Windows 11
    attr(win, DWMWA_TEXT_COLOR, TEXT);
    attr(win, DWMWA_BORDER_COLOR, BORDER);
}

/// Show the window only when it is completely painted: no white flash.
pub unsafe fn show(win: HWND) {
    attr(win, DWMWA_CLOAK, BOOL(1));
    let _ = ShowWindow(win, SW_SHOW);
    let _ = RedrawWindow(Some(win), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW);
    let _ = DwmFlush();
    attr(win, DWMWA_CLOAK, BOOL(0));
}

pub unsafe fn control(c: HWND) {
    let _ = SetWindowTheme(c, w!("DarkMode_Explorer"), None);
}

/// The answer to WM_CTLCOLOR...
pub unsafe fn colors(wp: WPARAM) -> LRESULT {
    let dc = HDC(wp.0 as _);
    SetTextColor(dc, TEXT);
    SetBkColor(dc, BACK);
    LRESULT(back().0 as isize)
}

/// The answer to NM_CUSTOMDRAW of a slider: only its groove needs another colour.
pub unsafe fn slider(d: &NMCUSTOMDRAW) -> LRESULT {
    LRESULT(match d.dwDrawStage {
        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW,
        CDDS_ITEMPREPAINT if d.dwItemSpec == TBCD_CHANNEL as usize => {
            let b = CreateSolidBrush(TRACK);
            FillRect(d.hdc, &d.rc, b);
            let _ = DeleteObject(b.into());
            CDRF_SKIPDEFAULT
        }
        _ => CDRF_DODEFAULT,
    } as isize)
}

/// Hook that darkens the system colour dialog.
pub unsafe extern "system" fn dialog(win: HWND, msg: u32, wp: WPARAM, _: LPARAM) -> usize {
    unsafe extern "system" fn each(c: HWND, _: LPARAM) -> BOOL {
        control(c);
        BOOL(1)
    }
    match msg {
        WM_INITDIALOG => {
            frame(win);
            let _ = EnumChildWindows(Some(win), Some(each), LPARAM(0));
            1
        }
        WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => colors(wp).0 as usize,
        _ => 0,
    }
}
