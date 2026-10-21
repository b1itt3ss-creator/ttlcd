//! Start with the system (per user): Windows HKCU\...\Run, Linux XDG autostart.

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| "ttlcd".into())
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::System::Registry::*;
    const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const NAME: &str = "ttlcd";
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    fn open(write: bool) -> Option<HKEY> {
        let mut h: HKEY = std::ptr::null_mut();
        let r = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, w(KEY).as_ptr(), 0, if write { KEY_SET_VALUE | KEY_QUERY_VALUE } else { KEY_QUERY_VALUE }, &mut h) };
        (r == 0).then_some(h)
    }
    pub fn enabled() -> bool {
        let Some(h) = open(false) else { return false };
        let r = unsafe { RegQueryValueExW(h, w(NAME).as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        unsafe { RegCloseKey(h) };
        r == 0
    }
    pub fn set(on: bool) -> Result<(), String> {
        let h = open(true).ok_or(crate::i18n::t("could not open the registry"))?;
        let r = unsafe {
            if on {
                let v = w(&format!("\"{}\" --headless", super::exe()));
                RegSetValueExW(h, w(NAME).as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32)
            } else {
                RegDeleteValueW(h, w(NAME).as_ptr())
            }
        };
        unsafe { RegCloseKey(h) };
        if r == 0 || (!on && r == 2) { Ok(()) } else { Err(format!("registry error {r}")) }
    }
}

#[cfg(not(windows))]
mod imp {
    fn file() -> std::path::PathBuf {
        dirs::config_dir().unwrap_or_default().join("autostart").join("ttlcd.desktop")
    }
    pub fn enabled() -> bool {
        file().is_file()
    }
    pub fn set(on: bool) -> Result<(), String> {
        let f = file();
        if on {
            std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
            let s = format!("[Desktop Entry]\nType=Application\nName=ttlcd\nComment=Thermaltake LCD\nExec=\"{}\" --headless\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n", super::exe());
            std::fs::write(&f, s).map_err(|e| e.to_string())
        } else {
            match std::fs::remove_file(&f) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }
}

pub use imp::{enabled, set};
