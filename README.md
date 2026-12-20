# ttlcd: a lightweight replacement for Thermaltake "TT LCD Screen" (Linux and Windows)

**English** · [Português](README.pt-BR.md)

> [!IMPORTANT]
> **Only tested with the Thermaltake TH360 V3 Ultra** (LCD on the pump, USB `264a:2348`, 720×720, firmware V1.0.6).
> Other Thermaltake coolers and panels supported by TT LCD Screen may use the same protocol, but they have **not been tested**. Use them at your own risk, and feel free to report results in the Issues.

ttlcd is an editor and streamer for the Thermaltake AIO water-cooler LCD (USB `264a:2348`, 720×720), written in Rust.
The program itself is a single file: ~7 MB on Windows and ~11 MB on Linux, with no runtime to install.
The USB protocol was reverse-engineered from the official app and is documented in [docs/PROTOCOL.md](docs/PROTOCOL.md).

|                       | TT LCD Screen (official) | ttlcd |
|-----------------------|--------------------------|-------|
| Install size          | ~480 MB (Electron, ffmpeg, OpenCV…) | ~7–11 MB program (+ ffmpeg and LibreHardwareMonitor in the package) |
| RAM while streaming   | hundreds of MB           | ~50 MB in the background, ~110 MB with the editor open |
| Linux                 | no                       | yes |
| Video on the panel    | yes                      | yes, steady 60 fps with adaptive quality |

## Features

- **Full visual editor**. What you see is exactly what goes to the LCD, because both use the same renderer.
  - Widgets: text with sensor variables (`{cpu.temp:u}`), sensor, clock/date (several languages), circular gauge, bar, history graph, image, GIF/video, rectangle, circle and line.
  - Mouse editing: move, resize and rotate; multi-select and box select; smart alignment guides; grid with snapping; zoom and pan.
  - Layers: reorder, show/hide, lock, rename with a double click. Align and distribute multiple items.
  - Copy, paste and duplicate. Undo/redo (200 steps). Autosave.
  - Text style: any system font or the built-in Montserrat/Rajdhani, color with transparency, bold, alignment, spacing, shadow with blur, outline.
  - Gauges and bars: value range, angles, thickness, and a color gradient driven by the value.
- **Media ("upload")**: images, GIFs and videos (mp4, mkv, webm, mov…) as the background or as widgets. Drop files on the window and they are copied into the theme.
- **Themes**: many themes, switched with one click. Duplicate, rename, export/import (a folder with `theme.json` plus its media). Three built-in themes are included.
- **Languages**: the interface is in English (default) or Portuguese. Change it in Settings → Language.
- **Panel controls**: brightness, rotation 0/90/180/270, screen on/off, streaming on/off, automatic reconnection, and waking the screen (`power resume`) the way the official app does.
- **Sensors**: CPU (total and per-core usage, frequency), RAM, swap, network, disks, and NVIDIA GPUs (temperature, usage, VRAM, power, fan, clocks).
  - Linux: everything from hwmon (temperatures, fans, pump, power, voltages, AMD GPUs).
  - Windows: temperatures and fans via the bundled LibreHardwareMonitor, or via HWiNFO.
- **Background mode**: `ttlcd --headless` streams without a window. It can start with the system, and closing the editor can keep streaming in the background.
- **Tray icon** (like Steam/Discord): minimizing the editor sends it to the tray. Click the icon to bring it back; right-click for "Open editor", "Turn screen off/on" and "Quit". The icon is also there in background mode.
- **Single instance**: opening the editor while the background mode is running makes the background mode hand the panel over. `ttlcd ctl suspend|resume|reload|quit` controls the running instance.

## Download

Get the packages from **[Releases](https://github.com/b1itt3ss-creator/ttlcd/releases/latest)**. They include everything needed; nothing else is downloaded later.

| Package | Contents |
|---|---|
| `ttlcd-…-windows-x64-setup.exe` | **Windows installer**: the same files as the zip, Start menu shortcut, optional start with Windows, uninstaller |
| `ttlcd-…-windows-x64.zip` | `ttlcd.exe`, `ffmpeg.exe` (videos), `sensores/` (LibreHardwareMonitor, for the CPU temperature) |
| `ttlcd-…-x86_64.AppImage` | **Linux, single file**: `ttlcd` + `ffmpeg`. Just make it executable and run it |
| `ttlcd-…-linux-x64.tar.gz` | `ttlcd`, `ffmpeg` and the installer (menu entry, udev rule, service) |

## Windows

1. Run `ttlcd-…-windows-x64-setup.exe` (no admin needed: it installs in `%LOCALAPPDATA%\Programs\ttlcd` and can start ttlcd with Windows), or extract the zip to a folder (for example `C:\Programs\ttlcd`) and open `ttlcd.exe`.
2. Close the official TT LCD Screen first. Only one program can use the panel at a time.
3. **CPU temperature**: Windows only exposes it to a hardware driver. On first run, ttlcd offers **"Enable CPU temperature"**:
   - Windows asks for administrator permission **only once**.
   - The bundled LibreHardwareMonitor then starts with Windows, minimized and reachable only from this PC.
   - The first time, it asks to install the PawnIO driver; accept it.

   After that, CPU, motherboard, fan and pump readings show up on their own. ttlcd can also read from HWiNFO (*Shared Memory Support*) if you prefer it.
4. **Start with Windows**: in Settings, check "start with the system". This runs `ttlcd.exe --headless`.

Data is stored in `%APPDATA%\ttlcd`.

## Linux

**AppImage (easiest):** download `ttlcd-…-x86_64.AppImage`, then:

```bash
chmod +x ttlcd-*-x86_64.AppImage
./ttlcd-*-x86_64.AppImage
```

On first run, if your user cannot open the LCD yet, ttlcd shows **"Grant USB access"**. It installs the udev rule after asking for your password once (polkit). Tools like Gear Lever or AppImageLauncher can add it to your app menu.

**Installer (tar.gz):**

```bash
tar -xzf ttlcd-*-linux-x64.tar.gz && cd ttlcd-*-linux-x64
sh install.sh                          # ttlcd + ffmpeg, menu entry, udev rule (asks for sudo once)
sh install.sh --service --sleep-hook   # optional: user service + turn the panel off on suspend
```

- The only requirement is glibc ≥ 2.28. X11/Wayland, OpenGL and NVML are loaded at runtime when present.
- Temperatures come straight from the kernel (hwmon); no extra program is needed.
- Without the udev rule, the LCD can only be opened as root.
- To run without installing: `chmod +x ttlcd && ./ttlcd`.

## Command line

```
ttlcd                         editor
ttlcd --headless [--theme ID] stream only (service)
ttlcd list | info | themes | sensors
ttlcd render ID out.png       render a theme (test)
ttlcd ctl suspend|resume|reload|quit
ttlcd --lang en|pt            interface language
```

## Text variables

- `{cpu.temp}` shows the value, `{cpu.temp:1}` shows one decimal, and `{gpu.usage:u}` adds the unit.
- `{time:%H:%M}` and `{date:%d/%m}` show the time and date.
- Sensor IDs appear in the sensor picker (hover over an entry) and in the output of `ttlcd sensors`.

## Building

```bash
cargo build --release                 # Linux or Windows (MSVC)
cargo test                            # byte-exact tests against real traffic from the official app
```

- With the GNU toolchain on Windows and no Visual Studio, put WinLibs on PATH. It is only needed for `dlltool` and a few import libraries; `build.rs` handles the rest.
- The Linux binary can also be built from Windows: `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28`.
- Release packages: `packaging/make-release.ps1` (Windows + Linux tar.gz) and `packaging/linux/make-appimage.sh` (AppImage).

## Layout

```
src/protocol.rs   control frames (0x5A, byte stuffing, checksum) and JPEG blocks (0x5C)
src/hid/          HID without C dependencies: hidraw (Linux), SetupAPI/HID.dll (Windows)
src/device.rs     panel thread: handshake, wake-up, real-time mode, keep-alive, reconnection
src/render/       renderer (tiny-skia + ab_glyph), media (image, GIF, video via ffmpeg)
src/engine.rs     deadline-paced frames, adaptive JPEG quality, preview
src/sensors/      sysinfo, hwmon, NVML, LibreHardwareMonitor, HWiNFO
src/gui/          editor (egui): canvas, properties, layers, themes
src/i18n.rs       English / Portuguese
```

## Credits

Developed by [b1itt3ss-creator](https://github.com/b1itt3ss-creator), with the reverse engineering and code done together with Claude (Anthropic).
