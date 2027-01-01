//! Installation for the current user, no administrator rights: the program in %LOCALAPPDATA%\Programs, shortcuts on the
//! desktop and in the Start menu, start with Windows, and an entry in "Installed apps" that removes it all.
use crate::i18n::t;
use crate::{update, wide, APP, APPROVED_KEY, RUN_KEY};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{w, Interface, GUID, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const UNINSTALL_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\LangCaret");
const SETTINGS_KEY: PCWSTR = w!(r"Software\LangCaret");
/// Path of a copy whose user chose to run it without installing.
const PORTABLE: PCWSTR = w!("Portable");
/// Resource 1 of this program, see assets/app.rc.
const OWN_ICON: PCWSTR = PCWSTR(1 as _);
const PAGE: &str = "https://github.com/PsyMoss/lang-caret";

type Res<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn folder(id: &GUID) -> Res<PathBuf> {
    // SAFETY: the returned string is copied and then freed as documented.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(text)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from).map_err(text)
    }
}

fn target() -> Res<PathBuf> {
    Ok(folder(&FOLDERID_LocalAppData)?.join(r"Programs\LangCaret\lang-caret.exe"))
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Is this process the installed copy?
fn installed() -> bool {
    matches!((std::env::current_exe(), target()), (Ok(a), Ok(b)) if same(&a, &b))
}

fn read(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = size_of_val(&buf) as u32;
    // SAFETY: the buffer and its size in bytes are passed together.
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut n)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

fn write(key: PCWSTR, name: PCWSTR, value: &str) -> Res<()> {
    let v = wide(value);
    // SAFETY: a zero-terminated string with its size in bytes.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, Some(v.as_ptr() as _), (v.len() * 2) as u32) }.ok().map_err(text)
}

fn number(name: PCWSTR, v: u32) -> Res<()> {
    // SAFETY: the value is a u32 and its size is passed along.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, UNINSTALL_KEY, name, REG_DWORD.0, Some(&v as *const u32 as _), 4) }.ok().map_err(text)
}

/// A task dialog, not MessageBox: Windows takes a program that shows a MessageBox and soon exits for one that has failed,
/// and opens its Program Compatibility Assistant.
fn ask(main: &str, body: &str, icon: PCWSTR, buttons: &[(MESSAGEBOX_RESULT, &str)]) -> MESSAGEBOX_RESULT {
    let (main, body) = (wide(main), wide(body));
    let texts: Vec<_> = buttons.iter().map(|b| (b.0 .0, wide(b.1))).collect();
    let list: Vec<_> = texts.iter().map(|b| TASKDIALOG_BUTTON { nButtonID: b.0, pszButtonText: PCWSTR(b.1.as_ptr()) }).collect();
    let mut flags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT;
    if list.len() > 1 {
        flags |= TDF_USE_COMMAND_LINKS;
    }
    if t().rtl {
        flags |= TDF_RTL_LAYOUT;
    }
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        // SAFETY: a query about this very program.
        hInstance: unsafe { GetModuleHandleW(None) }.unwrap_or_default().into(),
        dwFlags: flags,
        pszWindowTitle: APP,
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: icon },
        pszMainInstruction: PCWSTR(main.as_ptr()),
        pszContent: PCWSTR(body.as_ptr()),
        cButtons: list.len() as u32,
        pButtons: list.as_ptr(),
        ..Default::default()
    };
    let mut pressed = 0;
    // SAFETY: the structure and everything it points to outlive the call.
    let shown = unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, None) };
    MESSAGEBOX_RESULT(if shown.is_ok() { pressed } else { IDCANCEL.0 })
}

fn tell(main: &str, body: &str, icon: PCWSTR) {
    ask(main, body, icon, &[(IDOK, "OK")]);
}

/// Started from somewhere else: offer to install. True = this process has nothing more to do.
pub fn offer() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let here = exe.to_string_lossy().into_owned();
    if installed() || read(SETTINGS_KEY, PORTABLE).is_some_and(|p| p == here) {
        return false;
    }
    match ask(t().offer, "", OWN_ICON, &[(IDYES, t().offer_yes), (IDNO, t().offer_no)]) {
        IDYES => {
            report(install());
            true
        }
        IDNO => {
            let _ = write(SETTINGS_KEY, PORTABLE, &here);
            false
        }
        _ => true,
    }
}

pub fn report(r: Res<()>) {
    if let Err(e) = r {
        tell("LangCaret", &format!("{}{e}", t().install_failed), TD_ERROR_ICON);
    }
}

/// Copy the program, register it and start the installed copy with its settings open.
pub fn install() -> Res<()> {
    let exe = target()?;
    let dir = exe.parent().ok_or("no folder")?;
    let me = std::env::current_exe().map_err(text)?;
    close_running();
    std::fs::create_dir_all(dir).map_err(text)?;
    if !same(&me, &exe) {
        replace(&me, &exe)?;
    }
    // A user who has switched it off keeps it off when installing again.
    if read(UNINSTALL_KEY, w!("DisplayName")).is_none() || read(RUN_KEY, APP).is_some() {
        write(RUN_KEY, APP, &format!("\"{}\"", exe.display()))?;
    }
    register(&exe)?;
    for f in [&FOLDERID_Programs, &FOLDERID_Desktop] {
        shortcut(&folder(f)?.join("LangCaret.lnk"), &exe).map_err(text)?;
    }
    std::process::Command::new(&exe).arg("--settings").current_dir(dir).spawn().map(|_| ()).map_err(text)
}

/// After an update: "Installed apps" must show the new version, and the shortcuts of versions before 0.4.0 always opened
/// the settings. A shortcut the user has deleted stays deleted.
pub fn refresh_version() {
    if let (true, Ok(exe)) = (installed(), target()) {
        let _ = register(&exe);
        for f in [&FOLDERID_Programs, &FOLDERID_Desktop] {
            if let Some(link) = folder(f).ok().map(|d| d.join("LangCaret.lnk")).filter(|l| l.exists()) {
                let _ = shortcut(&link, &exe);
            }
        }
    }
}

fn register(exe: &Path) -> Res<()> {
    let path = exe.display();
    let size = std::fs::metadata(exe).map_or(0, |m| m.len() / 1024) as u32;
    write(UNINSTALL_KEY, w!("DisplayName"), "LangCaret")?;
    write(UNINSTALL_KEY, w!("DisplayVersion"), update::CURRENT)?;
    write(UNINSTALL_KEY, w!("Publisher"), "PsyMoss")?;
    write(UNINSTALL_KEY, w!("DisplayIcon"), &path.to_string())?;
    write(UNINSTALL_KEY, w!("InstallLocation"), &exe.parent().unwrap_or(exe).to_string_lossy())?;
    write(UNINSTALL_KEY, w!("URLInfoAbout"), PAGE)?;
    write(UNINSTALL_KEY, w!("UninstallString"), &format!("\"{path}\" --uninstall"))?;
    write(UNINSTALL_KEY, w!("QuietUninstallString"), &format!("\"{path}\" --uninstall --quiet"))?;
    number(w!("EstimatedSize"), size)?;
    number(w!("NoModify"), 1)?;
    number(w!("NoRepair"), 1)
}

/// Explorer may hold a shortcut open for a moment, for example to read its icon.
fn remove(file: &Path) {
    for _ in 0..30 {
        if std::fs::remove_file(file).is_ok() || !file.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The file of a program that is just closing stays locked for a moment.
fn replace(from: &Path, to: &Path) -> Res<()> {
    let data = std::fs::read(from).map_err(text)?;
    let mut result = Ok(());
    for _ in 0..30 {
        result = std::fs::write(to, &data).map_err(text);
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    result
}

fn close_running() {
    for _ in 0..50 {
        // SAFETY: asking a window of our own class to close; a dead handle just returns an error.
        unsafe {
            let Ok(h) = FindWindowW(APP, APP) else { return };
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// No arguments: the user's choice decides whether the settings open; if the program is running, they always do.
fn shortcut(file: &Path, exe: &Path) -> windows::core::Result<()> {
    let (file, dir) = (wide(&file.to_string_lossy()), wide(&exe.parent().unwrap_or(exe).to_string_lossy()));
    let (exe, tip) = (wide(&exe.to_string_lossy()), wide(t().tip));
    // SAFETY: all strings are zero-terminated and outlive the calls.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(exe.as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(dir.as_ptr()))?;
        link.SetIconLocation(PCWSTR(exe.as_ptr()), 0)?;
        link.SetDescription(PCWSTR(tip.as_ptr()))?;
        link.cast::<IPersistFile>()?.Save(PCWSTR(file.as_ptr()), true)
    }
}

/// Remove everything `install` has made, and the settings.
pub fn uninstall(quiet: bool) -> Res<()> {
    if !quiet && ask(t().remove, "", OWN_ICON, &[(IDYES, t().remove_yes), (IDCANCEL, t().cancel)]) != IDYES {
        return Ok(());
    }
    close_running();
    for f in [&FOLDERID_Programs, &FOLDERID_Desktop] {
        remove(&folder(f)?.join("LangCaret.lnk"));
    }
    let exe = target()?;
    // SAFETY: deleting this program's own keys and value.
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP);
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED_KEY, APP);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, UNINSTALL_KEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, SETTINGS_KEY);
    }
    let _ = std::fs::remove_file(exe.with_extension("old"));
    let temp = std::env::temp_dir();
    let _ = std::env::set_current_dir(&temp); // our own folder cannot be removed while it is the current one
    if installed() {
        // A running program cannot delete itself, but it can move away; Windows clears the temporary folder.
        std::fs::rename(&exe, temp.join(format!("lang-caret-removed-{}.exe", std::process::id()))).map_err(text)?;
    } else {
        let _ = std::fs::remove_file(&exe);
    }
    if let Some(dir) = exe.parent() {
        let _ = std::fs::remove_dir(dir);
    }
    if !quiet {
        tell(t().removed, "", TD_INFORMATION_ICON);
    }
    Ok(())
}
