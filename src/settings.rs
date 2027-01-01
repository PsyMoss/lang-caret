//! Settings kept in HKCU\Software\LangCaret and the window that edits them.
use crate::dark;
use crate::i18n::{t, Strings};
use crate::logic::{self, Rect};
use crate::update;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Slider {
    name: PCWSTR,
    title: fn(&Strings) -> &'static str,
    min: u32,
    max: u32,
    default: u32,
    value: AtomicU32,
    show: fn(u32) -> String,
}
// SAFETY: `name` points to a static string literal.
unsafe impl Sync for Slider {}

impl Slider {
    pub fn get(&self) -> u32 {
        self.value.load(Relaxed)
    }
    fn caption(&self) -> Vec<u16> {
        crate::wide(&format!("{}: {}", (self.title)(t()), (self.show)(self.get())))
    }
}

/// Half-seconds before the label fades; 0 = stays.
fn fade_text(v: u32) -> String {
    if v == 0 {
        return t().never.into();
    }
    t().after.replace("{}", &format!("{}{}{}", v / 2, t().decimal, v % 2 * 5))
}

pub static OPACITY: Slider = Slider {
    name: w!("Opacity"), title: |s| s.opacity, min: 15, max: 100, default: 65, value: AtomicU32::new(65), show: |v| format!("{v}%"),
};
pub static SIZE: Slider = Slider {
    name: w!("Size"), title: |s| s.size, min: 60, max: 250, default: 100, value: AtomicU32::new(100), show: |v| format!("{v}%"),
};
pub static FADE: Slider = Slider {
    name: w!("FadeHalfSeconds"), title: |s| s.fade, min: 0, max: 120, default: 0, value: AtomicU32::new(0), show: fade_text,
};
static ALL: [&Slider; 3] = [&OPACITY, &SIZE, &FADE];

/// Colours the user has chosen, 0x00BBGGRR; other languages use the built-in ones.
static COLORS: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());
/// Languages with a colour button, in button order, and the one shown in the preview.
static LANGS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static EDITED: Mutex<Option<String>> = Mutex::new(None);

const KEY: PCWSTR = w!(r"Software\LangCaret");
const COLOR_KEY: PCWSTR = w!(r"Software\LangCaret\Colors");
/// TBM_GETPOS is missing from the windows crate; it is WM_USER.
const TBM_GETPOS: u32 = WM_USER;
const ID_TRACK: i32 = 100;
const ID_TEXT: i32 = 200;
const ID_RESET: i32 = 300;
const ID_COLOR: i32 = 400;
const ID_FEEDBACK: i32 = 301;
const ID_UPDATE: i32 = 302;
const ID_STATUS: i32 = 303;
const ID_GAMES: i32 = 304;
const ID_GAMES_TEXT: i32 = 305;

const ID_AUTOSTART: i32 = 306;
const ID_AUTOSTART_TEXT: i32 = 307;
/// Two radio buttons, their texts follow: +0 stay near the clock, +1 open this window.
const ID_START: i32 = 308;
const ID_START_TEXT: i32 = 310;

const OPEN_NAME: PCWSTR = w!("OpenAtStart");
static OPEN_AT_START: AtomicU32 = AtomicU32::new(0);

/// Show this window when the program starts? Otherwise only the icon near the clock appears.
pub fn open_at_start() -> bool {
    OPEN_AT_START.load(Relaxed) != 0
}

unsafe fn set_open_at_start(win: HWND, on: bool) {
    OPEN_AT_START.store(on as u32, Relaxed);
    write(KEY, OPEN_NAME, on as u32);
    sync(win);
}

const GAMES_NAME: PCWSTR = w!("ShowInGames");
static GAMES: AtomicU32 = AtomicU32::new(1);

pub fn games() -> bool {
    GAMES.load(Relaxed) != 0
}

unsafe fn set_games(win: HWND, on: bool) {
    GAMES.store(on as u32, Relaxed);
    write(KEY, GAMES_NAME, on as u32);
    sync(win);
}
const FEEDBACK_URL: PCWSTR = w!("https://github.com/PsyMoss/lang-caret/issues/new/choose");

/// What the update thread has found: Ok(None) = already the latest.
type Found = Result<Option<update::Release>, String>;
static FOUND: Mutex<Option<Found>> = Mutex::new(None);
/// A newer version, waiting for the user to press the button again.
static READY: Mutex<Option<update::Release>> = Mutex::new(None);
const PER_ROW: i32 = 6;
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static SAMPLE: AtomicIsize = AtomicIsize::new(0);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn read(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    // SAFETY: the buffer is a u32 and its size is passed along.
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    r.is_ok().then_some(v)
}

fn write(key: PCWSTR, name: PCWSTR, v: u32) {
    // SAFETY: the value is a u32 and its size is passed along.
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&v as *const u32 as _), 4);
    }
}

pub fn load() {
    GAMES.store(read(KEY, GAMES_NAME).unwrap_or(1), Relaxed);
    OPEN_AT_START.store(read(KEY, OPEN_NAME).unwrap_or(0), Relaxed);
    for s in ALL {
        s.value.store(read(KEY, s.name).map_or(s.default, |v| v.clamp(s.min, s.max)), Relaxed);
    }
}

pub fn color(label: &str) -> u32 {
    let mut map = lock(&COLORS);
    if let Some(c) = map.get(label) {
        return *c;
    }
    let c = read(COLOR_KEY, PCWSTR(crate::wide(label).as_ptr())).map_or(logic::color(label), |c| c & 0x00FF_FFFF);
    map.insert(label.into(), c);
    c
}

pub fn window() -> HWND {
    HWND(WINDOW.load(Relaxed) as _)
}

/// While the settings window is in front, the label is shown under its sample text.
pub fn preview() -> Option<(Rect, Option<String>)> {
    let (win, sample) = (window(), HWND(SAMPLE.load(Relaxed) as _));
    // SAFETY: queries only; dead handles return errors.
    unsafe {
        if win.is_invalid() || GetForegroundWindow() != win {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(sample, &mut r).ok()?;
        Some((Rect { l: r.left, t: r.top, r: r.left + 1, b: r.bottom }, lock(&EDITED).clone()))
    }
}

/// Labels of all keyboard languages switched on in Windows.
unsafe fn installed() -> Vec<String> {
    let mut list = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
    let n = GetKeyboardLayoutList(Some(&mut list)).max(0) as usize;
    let mut out: Vec<String> = Vec::new();
    for h in list.iter().take(n) {
        let l = logic::label(&crate::caret::iso_code(h.0 as usize as u32 & 0xFFFF));
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out
}

/// Above all ordinary windows. At the start of Windows a program may not take the foreground, so the window is made
/// topmost for a moment; it does not stay so, because the label must be above it for the preview.
unsafe fn raise(win: HWND) {
    for z in [HWND_TOPMOST, HWND_NOTOPMOST] {
        let _ = SetWindowPos(win, Some(z), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    let _ = SetForegroundWindow(win);
}

pub unsafe fn open(inst: HINSTANCE) {
    if !window().is_invalid() {
        raise(window());
        return;
    }
    let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
    let _ = InitCommonControlsEx(&icc);
    let class = w!("LangCaretSettings");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: inst,
        lpszClassName: class,
        hIcon: crate::icon(LIM_LARGE),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: dark::back(),
        ..Default::default()
    };
    RegisterClassW(&wc); // the second time it just fails: the class is already there
    let langs = installed();
    let rows = (langs.len() as i32 + PER_ROW - 1) / PER_ROW;
    let bottom = 352 + rows * 34;
    let dpi = GetDpiForSystem() as i32;
    let px = |v: i32| v * dpi / 96;
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
    // Not topmost: the label is, and must stay above this window for the preview.
    let ex = if t().rtl { WS_EX_LAYOUTRTL } else { Default::default() };
    let mut r = RECT { left: 0, top: 0, right: px(360), bottom: px(bottom + 134) };
    let _ = AdjustWindowRectEx(&mut r, style, false, ex);
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - ww) / 2, (GetSystemMetrics(SM_CYSCREEN) - wh) / 2);
    let title = crate::wide(t().title);
    let Ok(win) = CreateWindowExW(ex, class, PCWSTR(title.as_ptr()), style, x, y, ww, wh, None, None, Some(inst), None) else {
        return;
    };
    dark::frame(win);
    WINDOW.store(win.0 as isize, Relaxed);
    *lock(&EDITED) = None;
    *lock(&READY) = None;
    let font = CreateFontW(
        -px(14), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY, 0, w!("Segoe UI"),
    );
    SetWindowLongPtrW(win, GWLP_USERDATA, font.0 as isize);
    let child = |cls: PCWSTR, text: &[u16], st: i32, pos: [i32; 4], id: i32| {
        let c = CreateWindowExW(
            Default::default(), cls, PCWSTR(text.as_ptr()), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(st as u32), px(pos[0]),
            px(pos[1]), px(pos[2]), px(pos[3]), Some(win), Some(HMENU(id as isize as _)), Some(inst), None,
        )
        .unwrap_or_default();
        dark::control(c);
        SendMessageW(c, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        c
    };
    let tab = WS_TABSTOP.0 as i32;
    for (i, s) in ALL.iter().enumerate() {
        let (n, y) = (i as i32, 14 + 64 * i as i32);
        child(w!("STATIC"), &s.caption(), 0, [20, y, 320, 20], ID_TEXT + n);
        let tr = child(w!("msctls_trackbar32"), &[0], tab | TBS_NOTICKS as i32, [12, y + 22, 336, 30], ID_TRACK + n);
        SendMessageW(tr, TBM_SETRANGE, Some(WPARAM(1)), Some(LPARAM((s.max << 16 | s.min) as isize)));
    }
    // Dark check boxes keep black text, so the text is a control of its own.
    let group = WS_GROUP.0 as i32;
    const SS_NOTIFY: i32 = 0x100;
    let choices = [
        (t().games, tab | BS_AUTOCHECKBOX, ID_GAMES, ID_GAMES_TEXT),
        (t().autostart, tab | BS_AUTOCHECKBOX, ID_AUTOSTART, ID_AUTOSTART_TEXT),
        (t().start_hidden, tab | group | BS_AUTORADIOBUTTON, ID_START, ID_START_TEXT),
        (t().start_open, BS_AUTORADIOBUTTON, ID_START + 1, ID_START_TEXT + 1),
    ];
    for (i, (text, style, id, id_text)) in choices.into_iter().enumerate() {
        let (text, y) = (crate::wide(text), 210 + 26 * i as i32);
        child(w!("BUTTON"), &text, style, [20, y, 18, 20], id);
        child(w!("STATIC"), &text, SS_NOTIFY, [44, y, 296, 20], id_text);
    }
    sync(win);
    child(w!("STATIC"), &crate::wide(t().colors), group, [20, 318, 320, 20], -1);
    for (i, l) in langs.iter().enumerate() {
        let i = i as i32;
        child(w!("BUTTON"), &crate::wide(l), tab | BS_OWNERDRAW, [20 + i % PER_ROW * 54, 344 + i / PER_ROW * 34, 48, 28], ID_COLOR + i);
    }
    *lock(&LANGS) = langs;
    let sample = child(w!("STATIC"), &crate::wide(t().sample), 0, [20, bottom + 8, 200, 20], -1);
    child(w!("BUTTON"), &crate::wide(t().reset), tab, [226, bottom + 20, 114, 30], ID_RESET);
    child(w!("BUTTON"), &crate::wide(t().feedback), tab, [20, bottom + 68, 90, 30], ID_FEEDBACK);
    child(w!("BUTTON"), &crate::wide(t().update), tab, [118, bottom + 68, 160, 30], ID_UPDATE);
    child(w!("STATIC"), &crate::wide(&format!("v{}", update::CURRENT)), 0, [290, bottom + 74, 60, 20], -1);
    // SS_ENDELLIPSIS | SS_NOPREFIX
    child(w!("STATIC"), &[0], 0x4080, [20, bottom + 106, 320, 20], ID_STATUS);
    SAMPLE.store(sample.0 as isize, Relaxed);
    dark::show(win);
    raise(win);
}

/// Put the current values on the controls and their captions.
pub unsafe fn sync(win: HWND) {
    for (id, on) in [
        (ID_GAMES, games()),
        (ID_AUTOSTART, crate::autostart_on()),
        (ID_START, !open_at_start()),
        (ID_START + 1, open_at_start()),
    ] {
        let _ = CheckDlgButton(win, id, if on { BST_CHECKED } else { BST_UNCHECKED });
    }
    for (i, s) in ALL.iter().enumerate() {
        if let Ok(tr) = GetDlgItem(Some(win), ID_TRACK + i as i32) {
            SendMessageW(tr, TBM_SETPOS, Some(WPARAM(1)), Some(LPARAM(s.get() as isize)));
        }
        let _ = SetDlgItemTextW(win, ID_TEXT + i as i32, PCWSTR(s.caption().as_ptr()));
    }
}

unsafe fn choose_color(win: HWND, label: String) {
    static CUSTOM: Mutex<[COLORREF; 16]> = Mutex::new([COLORREF(0x00FF_FFFF); 16]);
    let mut custom = *lock(&CUSTOM);
    *lock(&EDITED) = Some(label.clone());
    let mut cc = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: win,
        rgbResult: COLORREF(color(&label)),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN | CC_ENABLEHOOK,
        lpfnHook: Some(dark::dialog),
        ..Default::default()
    };
    if ChooseColorW(&mut cc).as_bool() {
        write(COLOR_KEY, PCWSTR(crate::wide(&label).as_ptr()), cc.rgbResult.0);
        lock(&COLORS).insert(label, cc.rgbResult.0);
    }
    *lock(&CUSTOM) = custom;
}

unsafe fn reset(win: HWND) {
    for s in ALL {
        s.value.store(s.default, Relaxed);
        write(KEY, s.name, s.default);
    }
    set_games(win, true);
    set_open_at_start(win, false);
    let _ = RegDeleteTreeW(HKEY_CURRENT_USER, COLOR_KEY);
    lock(&COLORS).clear();
    sync(win);
}

/// Run `job` off the interface thread; the answer comes back through `on_found`.
unsafe fn in_background(job: impl FnOnce() -> Found + Send + 'static) {
    set_update_button(false);
    std::thread::spawn(move || {
        let found = job();
        *lock(&FOUND) = Some(found);
        crate::post(crate::WM_FOUND);
    });
}

unsafe fn set_update_button(ready: bool) {
    let text = match (ready, lock(&READY).is_some()) {
        (false, _) => t().wait,
        (_, true) => t().install,
        _ => t().update,
    };
    if let Ok(b) = GetDlgItem(Some(window()), ID_UPDATE) {
        let _ = SetWindowTextW(b, PCWSTR(crate::wide(text).as_ptr()));
        let _ = EnableWindow(b, ready);
    }
}

/// Show the answer inside the window itself: a system message box would be white.
pub unsafe fn on_found() {
    let Some(found) = lock(&FOUND).take() else { return };
    let text = match found {
        Ok(None) => t().latest.to_string(),
        Err(e) => format!("{}{e}", t().failed),
        Ok(Some(r)) => {
            let text = t().available.replace("{}", &r.version);
            *lock(&READY) = Some(r);
            text
        }
    };
    set_update_button(true);
    status(&text);
}

unsafe fn status(text: &str) {
    let _ = SetDlgItemTextW(window(), ID_STATUS, PCWSTR(crate::wide(text).as_ptr()));
}

/// The first press looks for a new version, the second one installs it.
unsafe fn on_update_button() {
    status("");
    let Some(r) = lock(&READY).take() else { return in_background(update::check) };
    in_background(move || {
        update::install(&r)?;
        crate::post(WM_CLOSE); // the new version is starting
        // This thread ends together with the program; no message is needed.
        std::thread::sleep(std::time::Duration::from_secs(30));
        Ok(None)
    });
}

unsafe extern "system" fn wndproc(win: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HSCROLL => {
            let track = HWND(lp.0 as _);
            let i = GetDlgCtrlID(track) - ID_TRACK;
            if let Some(s) = usize::try_from(i).ok().and_then(|i| ALL.get(i)) {
                let v = (SendMessageW(track, TBM_GETPOS, None, None).0 as u32).clamp(s.min, s.max);
                s.value.store(v, Relaxed);
                write(KEY, s.name, v);
                let _ = SetDlgItemTextW(win, ID_TEXT + i, PCWSTR(s.caption().as_ptr()));
                crate::refresh();
            }
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xFFFF) as i32;
            let lang = usize::try_from(id - ID_COLOR).ok().and_then(|i| lock(&LANGS).get(i).cloned());
            match lang {
                Some(l) => choose_color(win, l),
                None if id == ID_RESET => reset(win),
                None if id == ID_GAMES || id == ID_GAMES_TEXT => set_games(win, !games()),
                None if id == ID_AUTOSTART || id == ID_AUTOSTART_TEXT => {
                    crate::toggle_autostart();
                    sync(win);
                }
                None if id == ID_START || id == ID_START_TEXT => set_open_at_start(win, false),
                None if id == ID_START + 1 || id == ID_START_TEXT + 1 => set_open_at_start(win, true),
                None if id == ID_FEEDBACK => {
                    ShellExecuteW(Some(win), w!("open"), FEEDBACK_URL, None, None, SW_SHOWNORMAL);
                }
                None if id == ID_UPDATE => on_update_button(),
                None => return LRESULT(0),
            }
            let _ = InvalidateRect(Some(win), None, true);
            crate::refresh();
        }
        WM_DRAWITEM => {
            let d = &*(lp.0 as *const DRAWITEMSTRUCT);
            let lang = usize::try_from(d.CtlID as i32 - ID_COLOR).ok().and_then(|i| lock(&LANGS).get(i).cloned());
            if let Some(l) = lang {
                crate::draw_label(d.hDC, d.rcItem, &l, (d.rcItem.bottom - d.rcItem.top) / 2);
                if d.itemState.0 & ODS_FOCUS.0 != 0 {
                    let _ = DrawFocusRect(d.hDC, &d.rcItem);
                }
            }
            return LRESULT(1);
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => return dark::colors(wp),
        WM_NOTIFY => {
            let n = &*(lp.0 as *const NMHDR);
            if n.code == NM_CUSTOMDRAW && (ID_TRACK..ID_TRACK + ALL.len() as i32).contains(&(n.idFrom as i32)) {
                return dark::slider(&*(lp.0 as *const NMCUSTOMDRAW));
            }
            return DefWindowProcW(win, msg, wp, lp);
        }
        WM_CLOSE => {
            let _ = DestroyWindow(win);
        }
        WM_DESTROY => {
            WINDOW.store(0, Relaxed);
            SAMPLE.store(0, Relaxed);
        }
        WM_NCDESTROY => {
            let _ = DeleteObject(HGDIOBJ(GetWindowLongPtrW(win, GWLP_USERDATA) as _));
        }
        _ => return DefWindowProcW(win, msg, wp, lp),
    }
    LRESULT(0)
}
