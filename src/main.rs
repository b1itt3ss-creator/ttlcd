#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! ttlcd — lightweight replacement for Thermaltake "TT LCD Screen" (Linux + Windows).

/// println!/eprintln! that never panic: on Windows the GUI-subsystem binary may have its
/// output pipe closed early (e.g. PowerShell does not wait for GUI programs).
macro_rules! say {
    ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stdout(), $($t)*); }};
}
macro_rules! say_err {
    ($($t:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stderr(), $($t)*); }};
}

mod autostart;
mod cpu_sensor;
mod device;
mod engine;
mod ipc;
mod gui;
mod hid;
mod i18n;
mod presets;
mod protocol;
mod render;
mod sensors;
mod store;
mod theme;
mod tray;
mod usb_access;

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

const HELP_EN: &str = "ttlcd — lightweight replacement for Thermaltake TT LCD Screen

Usage:
  ttlcd                      open the editor (GUI)
  ttlcd --headless [--theme ID]   only stream the theme to the LCD (service / startup)
  ttlcd list                 list connected panels
  ttlcd info                 handshake and panel properties
  ttlcd themes               list installed themes
  ttlcd sensors              show detected sensors
  ttlcd render ID out.png    render a theme to PNG (test)
  ttlcd ctl suspend|resume|reload|quit   control the running instance

Options: --debug  --pid 0x2348  --lang en|pt
Signals (Linux): SIGUSR1 turns the panel off, SIGUSR2 back on; SIGTERM/SIGINT quit.";

const HELP_PT: &str = "ttlcd — substituto leve do TT LCD Screen (Thermaltake)

Uso:
  ttlcd                      abre o editor (GUI)
  ttlcd --headless [--theme ID]   só transmite o tema para o LCD (serviço / inicialização)
  ttlcd list                 lista painéis conectados
  ttlcd info                 handshake e propriedades do painel
  ttlcd themes               lista temas instalados
  ttlcd sensors              mostra os sensores detectados
  ttlcd render ID saida.png  renderiza um tema em PNG (teste)
  ttlcd ctl suspend|resume|reload|quit   controla a instância em execução

Opções: --debug  --pid 0x2348  --lang en|pt
Sinais (Linux): SIGUSR1 apaga o painel, SIGUSR2 reacende; SIGTERM/SIGINT encerram.";

pub fn device_config(s: &store::Settings, debug: bool) -> device::DeviceConfig {
    device::DeviceConfig {
        pid: u16::from_str_radix(s.pid.trim_start_matches("0x"), 16).ok(),
        serial: None,
        brightness: s.brightness,
        rotation: s.rotation,
        debug,
    }
}

pub fn ffmpeg_of(s: &store::Settings) -> Option<std::path::PathBuf> {
    render::media::ffmpeg_path(Some(&s.ffmpeg))
}

pub fn sensor_config(s: &store::Settings) -> sensors::SensorConfig {
    sensors::SensorConfig { interval_ms: s.sensor_interval_ms, lhm_url: (!s.lhm_url.trim().is_empty()).then(|| s.lhm_url.trim().to_string()) }
}

/// Windows: if the CPU temperature is missing but the LHM logon task exists (LHM was closed),
/// start it again through the task (no UAC prompt).
pub fn ensure_cpu_sensor(hub: Arc<sensors::SensorHub>) {
    if !cfg!(windows) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        if hub.snapshot().get("cpu.temp").is_none() && cpu_sensor::task_exists() {
            cpu_sensor::start_via_task();
        }
    });
}

/// Path used to start ttlcd again (background mode, editor, autostart). Inside an AppImage
/// the running binary lives in a temporary mount that disappears when it exits, so the
/// .AppImage file itself ($APPIMAGE) must be used instead.
pub fn self_exe() -> std::io::Result<std::path::PathBuf> {
    if let Some(a) = std::env::var_os("APPIMAGE").filter(|a| std::path::Path::new(a).is_file()) {
        return Ok(a.into());
    }
    std::env::current_exe()
}

/// Before starting another ttlcd process: mark every open descriptor close-on-exec so the
/// child inherits nothing (GPU handles, the HID device, and inside an AppImage the runtime's
/// handle to its mount, which would otherwise keep the old mount alive forever).
pub fn no_fd_leaks() {
    #[cfg(target_os = "linux")]
    if let Ok(rd) = std::fs::read_dir("/proc/self/fd") {
        let fds: Vec<i32> = rd.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).filter(|&fd| fd > 2).collect();
        for fd in fds {
            unsafe {
                let flags = libc::fcntl(fd, libc::F_GETFD);
                if flags >= 0 {
                    libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
                }
            }
        }
    }
}

static SIGNAL: AtomicU8 = AtomicU8::new(0); // 1 = quit, 2 = suspend, 3 = resume
static RUNNING: AtomicBool = AtomicBool::new(true);

#[cfg(unix)]
fn install_signals() {
    extern "C" fn h(sig: libc::c_int) {
        let v = match sig {
            libc::SIGUSR1 => 2,
            libc::SIGUSR2 => 3,
            _ => 1,
        };
        SIGNAL.store(v, Ordering::SeqCst);
    }
    unsafe {
        for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGUSR1, libc::SIGUSR2] {
            libc::signal(s, h as *const () as libc::sighandler_t);
        }
    }
}

#[cfg(windows)]
fn install_signals() {
    unsafe extern "system" fn h(_: u32) -> i32 {
        SIGNAL.store(1, Ordering::SeqCst);
        1
    }
    unsafe {
        windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(h), 1);
    }
}

/// Runs engine + device until a quit signal. Used by --headless and after the GUI closes
/// (when "keep running on close" is enabled).
fn open_editor() {
    if let Ok(exe) = self_exe() {
        no_fd_leaks();
        let mut c = std::process::Command::new(exe);
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0000_0008); // DETACHED_PROCESS
        }
        let _ = c.spawn(); // the editor takes the panel over through the IPC channel
    }
}

pub fn run_background(engine: Arc<engine::Engine>, dev: device::DeviceHandle, ipc_rx: Option<gui::IpcRx>) {
    install_signals();
    engine.preview_enabled.store(false, Ordering::Relaxed);
    // tray icon: click opens the editor; menu toggles the screen or quits
    let tray_ok = tray::start(|e| match e {
        tray::TrayEvent::Open => open_editor(),
        tray::TrayEvent::ToggleScreen => SIGNAL.store(if tray::SCREEN_OFF.load(Ordering::Relaxed) { 3 } else { 2 }, Ordering::SeqCst),
        tray::TrayEvent::Quit => SIGNAL.store(1, Ordering::SeqCst),
    });
    say_err!("[ttlcd] tray icon: {}", if tray_ok { "ok" } else { "unavailable" });
    let set_screen = |off: bool| {
        tray::SCREEN_OFF.store(off, Ordering::Relaxed);
        dev.send(if off { device::Cmd::Suspend } else { device::Cmd::Resume });
    };
    'outer: while RUNNING.load(Ordering::Relaxed) {
        match SIGNAL.swap(0, Ordering::SeqCst) {
            1 => break,
            2 => set_screen(true),
            3 => set_screen(false),
            _ => {}
        }
        if let Some(rx) = &ipc_rx {
            while let Ok((m, reply)) = rx.try_recv() {
                let _ = reply.send("ok".into());
                match m {
                    ipc::Msg::Quit => break 'outer,
                    ipc::Msg::Suspend => set_screen(true),
                    ipc::Msg::Resume => set_screen(false),
                    ipc::Msg::Reload => {
                        let s = store::Settings::load();
                        if let Some((t, d)) = store::load_theme(&s.active_theme) {
                            engine.set_theme(t, d);
                        }
                        engine.quality.store(s.jpeg_quality as u32, Ordering::Relaxed);
                        dev.send(device::Cmd::Brightness(s.brightness));
                        dev.send(device::Cmd::Rotate(s.rotation));
                    }
                    ipc::Msg::Show => {}
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    tray::remove();
    engine.stop();
    dev.shutdown();
}

fn arg_value(args: &[String], k: &str) -> Option<String> {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let debug = args.iter().any(|a| a == "--debug");
    #[cfg(windows)]
    if args.iter().any(|a| !a.starts_with("--") || a == "--debug" || a == "--help") {
        // CLI use from a console: attach to it so say! works with the GUI subsystem build
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        }
    }
    let mut settings = store::Settings::load();
    if let Some(p) = arg_value(&args, "--pid") {
        settings.pid = p;
    }
    if let Some(l) = arg_value(&args, "--lang") {
        settings.language = l;
    }
    i18n::set_lang(&settings.language);
    store::ensure_presets();
    let cmd = args.iter().find(|a| !a.starts_with("--") && Some(*a) != arg_value(&args, "--theme").as_ref() && Some(*a) != arg_value(&args, "--pid").as_ref() && Some(*a) != arg_value(&args, "--lang").as_ref()).cloned();

    match cmd.as_deref() {
        Some("help") => say!("{}", if i18n::is_pt() { HELP_PT } else { HELP_EN }),
        Some("list") => {
            for d in hid::enumerate(device::VENDOR) {
                say!("{:04x}:{:04x}  sn={}  usage_page={:#06x}  {}  {}", d.vendor_id, d.product_id, d.serial, d.usage_page, d.product, d.path);
            }
        }
        Some("themes") => {
            for t in store::list_themes() {
                say!("{:<24} {}", t.id, t.name);
            }
        }
        Some("sensors") => {
            let hub = sensors::SensorHub::start(sensor_config(&settings));
            std::thread::sleep(std::time::Duration::from_millis(2300));
            let s = hub.snapshot();
            for id in &s.order {
                let r = &s.map[id];
                say!("{:<36} {:>10.2} {:<5} {}", r.id, r.value, r.unit, r.label);
            }
        }
        Some("info") => {
            let d = device::DeviceHandle::spawn(device_config(&settings, debug));
            for _ in 0..200 {
                let st = d.status();
                if st.state == device::State::Ready || st.state == device::State::Error {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let st = d.status();
            say!("estado: {:?} {}", st.state, st.message);
            if let Some(p) = &st.props {
                say!("{}", serde_json::to_string_pretty(p).unwrap_or_default());
            }
            d.shutdown();
        }
        Some("render") => {
            let id = args.get(1).cloned().unwrap_or_default();
            let out = args.get(2).cloned().unwrap_or("out.png".into());
            let Some((t, dir)) = store::load_theme(&id) else { say_err!("theme not found: {id}"); std::process::exit(1) };
            let hub = sensors::SensorHub::start(sensor_config(&settings));
            std::thread::sleep(std::time::Duration::from_millis(2300));
            let mut r = render::Renderer::new(ffmpeg_of(&settings));
            r.locale = settings.locale();
            let t0 = std::time::Instant::now();
            let mut pm = r.render(&t, &dir, &hub.snapshot(), &hub);
            for _ in 0..9 {
                pm = r.render(&t, &dir, &hub.snapshot(), &hub);
            }
            let rt = t0.elapsed().as_secs_f32() * 100.0;
            let t1 = std::time::Instant::now();
            let j = render::encode_jpeg(&pm, settings.jpeg_quality);
            say!("render {:.1} ms/quadro, jpeg {:.1} ms ({} KB), erros: {:?}", rt, t1.elapsed().as_secs_f32() * 1000.0, j.len() / 1024, r.errors);
            image::save_buffer(&out, pm.data(), pm.width(), pm.height(), image::ExtendedColorType::Rgba8).expect("png");
            std::fs::write(std::path::Path::new(&out).with_extension("jpg"), j).ok();
        }
        Some("icon") => {
            let ic = gui::icon();
            let out = args.get(1).cloned().unwrap_or("ttlcd.png".into());
            image::save_buffer(&out, &ic.rgba, ic.width, ic.height, image::ExtendedColorType::Rgba8).expect("png");
        }
        Some("ctl") => {
            let c = args.iter().filter(|a| !a.starts_with("--")).nth(1).cloned().unwrap_or("ping".into());
            match ipc::send(&c) {
                Some(r) => say!("{r}"),
                None => {
                    say_err!("no ttlcd instance is running");
                    std::process::exit(1);
                }
            }
        }
        _ if args.iter().any(|a| a == "--headless") => {
            if args.iter().any(|a| a == "--after-gui") {
                // started by the editor when its window closed: wait for it to exit
                for _ in 0..50 {
                    if ipc::send("ping").is_none() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
            if ipc::send("ping").is_some() {
                say_err!("ttlcd is already running (use 'ttlcd ctl quit' to stop it)");
                return;
            }
            let ipc_rx = ipc::listen(Arc::new(AtomicBool::new(false)));
            if let usb_access::Access::Denied(n) = usb_access::status() {
                say_err!("[ttlcd] no permission to open {n}: install the udev rule (open the editor once, or run install.sh)");
            }
            let id = arg_value(&args, "--theme").unwrap_or(settings.active_theme.clone());
            let (t, dir) = store::load_theme(&id).or_else(|| store::list_themes().first().and_then(|e| store::load_theme(&e.id))).expect("no theme");
            let hub = sensors::SensorHub::start(sensor_config(&settings));
            ensure_cpu_sensor(hub.clone());
            let dev = device::DeviceHandle::spawn(device_config(&settings, debug));
            let eng = engine::Engine::start(t, dir, hub, Some(dev.clone()), settings.jpeg_quality, ffmpeg_of(&settings));
            if debug {
                let (e2, d2) = (eng.clone(), dev.clone());
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let (s, d) = (*e2.stats.lock().unwrap(), d2.status());
                    say_err!("[ttlcd] {:?} render {:.1} fps ({:.1} ms + jpeg {:.1} ms, {:.0} KB q{}) | usb {:.1} fps {:.1} ms", d.state, s.fps, s.render_ms, s.encode_ms, s.jpeg_kb, s.quality, d.fps, d.send_ms);
                });
            }
            if let Some(secs) = arg_value(&args, "--duration").and_then(|s| s.parse::<u64>().ok()) {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(secs));
                    SIGNAL.store(1, Ordering::SeqCst);
                });
            }
            run_background(eng, dev, ipc_rx);
        }
        _ => gui::run(settings, debug),
    }
}
