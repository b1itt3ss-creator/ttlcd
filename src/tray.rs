//! System tray icon (like Steam/Discord): left click opens the editor, right click shows a menu.
//! Windows: Shell_NotifyIcon on its own thread with a message-only window (no extra deps).
//! Linux: StatusNotifierItem over D-Bus (KDE, and GNOME with the AppIndicator extension).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    ToggleScreen,
    Quit,
}

type Callback = Box<dyn Fn(TrayEvent) + Send + 'static>;
static CALLBACK: Mutex<Option<Callback>> = Mutex::new(None);
/// screen state shown in the menu ("Turn screen off" / "Turn screen on")
pub static SCREEN_OFF: AtomicBool = AtomicBool::new(false);

fn emit(e: TrayEvent) {
    if let Some(cb) = CALLBACK.lock().unwrap().as_ref() {
        cb(e);
    }
}

fn menu_labels() -> [&'static str; 3] {
    use crate::i18n::t;
    [t("Open editor"), if SCREEN_OFF.load(Ordering::Relaxed) { t("Turn screen on") } else { t("Turn screen off") }, t("Quit")]
}

/// 32x32 RGBA version of the app icon (tray icons are small).
fn icon_rgba32() -> Vec<u8> {
    let ic = crate::gui::icon(); // 64x64
    let mut out = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            for c in 0..4 {
                let mut s = 0u32;
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    s += ic.rgba[((y * 2 + dy) * 64 + x * 2 + dx) * 4 + c] as u32;
                }
                out[(y * 32 + x) * 4 + c] = (s / 4) as u8;
            }
        }
    }
    out
}

/// Start the tray icon. Returns false if the platform has no tray.
pub fn start(on_event: impl Fn(TrayEvent) + Send + 'static) -> bool {
    *CALLBACK.lock().unwrap() = Some(Box::new(on_event));
    imp::start()
}

/// Remove the icon (call before the process exits so no ghost icon stays behind).
pub fn remove() {
    imp::remove();
}

pub use imp::{hide_main_window, show_main_window};

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::AtomicIsize;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WM_TRAY: u32 = WM_APP + 1;
    static HWND_TRAY: AtomicIsize = AtomicIsize::new(0);
    static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    unsafe fn make_icon() -> HICON {
        let rgba = icon_rgba32();
        // CreateIcon wants BGRA for the color plane and a 1-bpp AND mask (all zero = use alpha)
        let mut bgra = vec![0u8; rgba.len()];
        for (i, px) in rgba.chunks_exact(4).enumerate() {
            bgra[i * 4..i * 4 + 4].copy_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
        let and_mask = vec![0u8; 32 * 32 / 8];
        CreateIcon(GetModuleHandleW(null()), 32, 32, 1, 32, and_mask.as_ptr(), bgra.as_ptr())
    }

    unsafe fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid
    }

    unsafe fn add_icon(hwnd: HWND) {
        let mut nid = notify_data(hwnd);
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = make_icon();
        let tip = wide("TT LCD (ttlcd)");
        nid.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }

    unsafe fn show_menu(hwnd: HWND) {
        let m = CreatePopupMenu();
        let [open, screen, quit] = menu_labels();
        AppendMenuW(m, MF_STRING | MF_DEFAULT, 1, wide(open).as_ptr());
        AppendMenuW(m, MF_STRING, 2, wide(screen).as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 3, wide(quit).as_ptr());
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd); // required so the menu closes when clicking elsewhere
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, null());
        DestroyMenu(m);
        match cmd {
            1 => emit(TrayEvent::Open),
            2 => emit(TrayEvent::ToggleScreen),
            3 => emit(TrayEvent::Quit),
            _ => {}
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TRAY => {
                match (lp as u32) & 0xffff {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => emit(TrayEvent::Open),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                let nid = notify_data(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &nid);
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                add_icon(hwnd); // Explorer restarted: re-add the icon
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    pub fn start() -> bool {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("ttlcd-tray".into())
            .spawn(move || unsafe {
                let class = wide("ttlcd_tray");
                let mut wc: WNDCLASSEXW = std::mem::zeroed();
                wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
                wc.lpfnWndProc = Some(wndproc);
                wc.hInstance = GetModuleHandleW(null());
                wc.lpszClassName = class.as_ptr();
                RegisterClassExW(&wc);
                TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
                // a hidden top-level window (message-only windows do not receive TaskbarCreated)
                let hwnd = CreateWindowExW(0, class.as_ptr(), wide("ttlcd tray").as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), wc.hInstance, null());
                if hwnd.is_null() {
                    let _ = tx.send(false);
                    return;
                }
                HWND_TRAY.store(hwnd as isize, Ordering::Relaxed);
                add_icon(hwnd);
                let _ = tx.send(true);
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if std::env::var("TTLCD_TRAY_DEBUG").is_ok() {
                    eprintln!("[tray] message loop ended: last msg {:#x} err {}", msg.message, std::io::Error::last_os_error());
                }
            })
            .ok();
        rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or(false)
    }

    pub fn remove() {
        let h = HWND_TRAY.swap(0, Ordering::Relaxed);
        if h != 0 {
            unsafe {
                // synchronous: the icon is gone before we return
                SendMessageW(h as HWND, WM_CLOSE, 0, 0);
            }
        }
    }

    /// The editor's top-level window of this process.
    fn main_window() -> Option<HWND> {
        struct Find {
            pid: u32,
            hwnd: HWND,
        }
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            let f = &mut *(l as *mut Find);
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == f.pid {
                let mut buf = [0u16; 64];
                let n = GetWindowTextW(h, buf.as_mut_ptr(), 64);
                if String::from_utf16_lossy(&buf[..n.max(0) as usize]).starts_with("TT LCD") {
                    f.hwnd = h;
                    return 0;
                }
            }
            1
        }
        let mut f = Find { pid: std::process::id(), hwnd: null_mut() };
        unsafe { EnumWindows(Some(cb), &mut f as *mut Find as LPARAM) };
        (!f.hwnd.is_null()).then_some(f.hwnd)
    }

    /// Hide the editor window (off the taskbar). Returns true if it was found.
    pub fn hide_main_window() -> bool {
        match main_window() {
            Some(h) => unsafe {
                ShowWindow(h, SW_HIDE);
                true
            },
            None => false,
        }
    }

    /// Show, restore and focus the editor window.
    pub fn show_main_window() -> bool {
        match main_window() {
            Some(h) => unsafe {
                ShowWindow(h, SW_SHOW);
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
                true
            },
            None => false,
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;

    struct Tray;

    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "ttlcd".into()
        }
        fn title(&self) -> String {
            "TT LCD (ttlcd)".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // StatusNotifierItem wants ARGB32 in network byte order
            let rgba = icon_rgba32();
            let mut argb = Vec::with_capacity(rgba.len());
            for px in rgba.chunks_exact(4) {
                argb.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
            }
            vec![ksni::Icon { width: 32, height: 32, data: argb }]
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            emit(TrayEvent::Open);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            let [open, screen, quit] = menu_labels();
            vec![
                StandardItem { label: open.into(), activate: Box::new(|_| emit(TrayEvent::Open)), ..Default::default() }.into(),
                StandardItem { label: screen.into(), activate: Box::new(|_| emit(TrayEvent::ToggleScreen)), ..Default::default() }.into(),
                ksni::MenuItem::Separator,
                StandardItem { label: quit.into(), activate: Box::new(|_| emit(TrayEvent::Quit)), ..Default::default() }.into(),
            ]
        }
    }

    static HANDLE: Mutex<Option<ksni::blocking::Handle<Tray>>> = Mutex::new(None);

    pub fn start() -> bool {
        use ksni::blocking::TrayMethods;
        match Tray.spawn() {
            Ok(h) => {
                *HANDLE.lock().unwrap() = Some(h);
                true
            }
            Err(_) => false,
        }
    }

    pub fn remove() {
        if let Some(h) = HANDLE.lock().unwrap().take() {
            h.shutdown();
        }
    }

    // On Linux the window is shown/hidden through egui viewport commands instead.
    pub fn hide_main_window() -> bool {
        false
    }
    pub fn show_main_window() -> bool {
        false
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub fn start() -> bool {
        false
    }
    pub fn remove() {}
    pub fn hide_main_window() -> bool {
        false
    }
    pub fn show_main_window() -> bool {
        false
    }
}
