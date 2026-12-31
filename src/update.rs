//! Updates from the GitHub releases page. Nothing is requested until the user presses the button.
use crate::logic;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const FILES: &str = "https://github.com/PsyMoss/lang-caret/releases/latest/download";

pub struct Release {
    pub version: String,
    sha256: String,
}

fn download(name: &str, to: &Path) -> Result<Vec<u8>, String> {
    // The changing query keeps the Windows cache from answering with an old file.
    let t = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
    let (url, file) = (crate::wide(&format!("{FILES}/{name}?t={t}")), crate::wide(&to.to_string_lossy()));
    // SAFETY: both strings are zero-terminated and outlive the call.
    unsafe { URLDownloadToFileW(None, PCWSTR(url.as_ptr()), PCWSTR(file.as_ptr()), 0, None) }.map_err(|e| e.message())?;
    std::fs::read(to).map_err(|e| e.to_string())
}

/// The newer release, or None if this is the latest one.
pub fn check() -> Result<Option<Release>, String> {
    let tmp = std::env::temp_dir().join(format!("lang-caret-{}.txt", std::process::id()));
    let data = download("version.txt", &tmp);
    let _ = std::fs::remove_file(&tmp);
    let text = String::from_utf8_lossy(&data?).into_owned();
    let (version, sha256) = logic::parse_release(&text).ok_or("unexpected answer from the server")?;
    Ok(logic::newer(&version, CURRENT).then_some(Release { version, sha256 }))
}

/// Download, verify, swap the program file and start the new version. The caller then exits.
pub fn install(r: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    let result = (|| {
        let data = download("lang-caret.exe", &new)?;
        if sha256(&data) != r.sha256 {
            return Err("the downloaded file is damaged".to_string());
        }
        let _ = std::fs::remove_file(&old);
        // A running program can be renamed, but not overwritten.
        std::fs::rename(&exe, &old).map_err(|e| e.to_string())?;
        std::fs::rename(&new, &exe)
            .and_then(|_| std::process::Command::new(&exe).arg("--updated").spawn())
            .map(|_| ())
            .map_err(|e| {
                let _ = std::fs::rename(&old, &exe); // put the working version back
                e.to_string()
            })
    })();
    let _ = std::fs::remove_file(&new);
    result
}

/// Remove the previous version left by `install`; it may need a moment to exit.
pub fn clean() {
    let Ok(old) = std::env::current_exe().map(|e| e.with_extension("old")) else { return };
    for _ in 0..50 {
        if !old.exists() || std::fs::remove_file(&old).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    // SAFETY: the predefined algorithm handle is always valid; the output is 32 bytes long.
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.is_err() {
        return String::new();
    }
    out.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_hash() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
