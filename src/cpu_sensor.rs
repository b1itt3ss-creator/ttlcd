//! Windows CPU temperature helper: drives the LibreHardwareMonitor copy bundled in the release
//! (`<ttlcd dir>/sensores/LibreHardwareMonitor.exe`). Windows only exposes CPU temperatures to a
//! kernel driver, so LHM (with its PawnIO driver) runs elevated through a logon task that is
//! registered once with the user's approval (one UAC prompt).

#[allow(dead_code)]
pub const TASK: &str = "ttlcd LibreHardwareMonitor";

pub fn bundled_lhm() -> Option<std::path::PathBuf> {
    let p = std::env::current_exe().ok()?.parent()?.join("sensores").join("LibreHardwareMonitor.exe");
    (cfg!(windows) && p.is_file()).then_some(p)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Is the logon task registered?
    pub fn task_exists() -> bool {
        std::process::Command::new("schtasks").args(["/Query", "/TN", TASK]).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
    }

    /// Start LHM through the existing task (no UAC). Returns false if that is not possible.
    pub fn start_via_task() -> bool {
        std::process::Command::new("schtasks").args(["/Run", "/TN", TASK]).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
    }

    /// Register the logon task (highest privileges) and start LHM now. Shows one UAC prompt.
    pub fn enable() -> Result<(), String> {
        let exe = bundled_lhm().ok_or(crate::i18n::t("LibreHardwareMonitor not found in ttlcd's 'sensores' folder"))?;
        let exe = exe.to_string_lossy();
        let params = format!("/c schtasks /Create /F /TN \"{TASK}\" /SC ONLOGON /RL HIGHEST /TR \"\\\"{exe}\\\"\" && schtasks /Run /TN \"{TASK}\"");
        let r = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                wide("runas").as_ptr(),
                wide("cmd.exe").as_ptr(),
                wide(&params).as_ptr(),
                std::ptr::null(),
                0, // SW_HIDE
            )
        };
        if r as isize > 32 { Ok(()) } else { Err(crate::i18n::t("administrator request cancelled or denied").into()) }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn task_exists() -> bool {
        false
    }
    pub fn start_via_task() -> bool {
        false
    }
    pub fn enable() -> Result<(), String> {
        Err("not needed outside Windows".into())
    }
}

pub use imp::{enable, start_via_task, task_exists};
