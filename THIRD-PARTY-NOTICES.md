# Third-party components

ttlcd's own code is under the MIT license (see `LICENSE`). The release packages also include:

| Component | Where | License | Source |
|---|---|---|---|
| FFmpeg 8.1 (LGPL build from BtbN/FFmpeg-Builds) | `ffmpeg.exe` / `ffmpeg` | LGPL 2.1+ (`LICENSES/LGPL-FFmpeg.txt`) | https://ffmpeg.org, https://github.com/BtbN/FFmpeg-Builds |
| LibreHardwareMonitor 0.9.6 (Windows only) | `sensores/` | MPL 2.0 (`LICENSES/MPL-2.0-LibreHardwareMonitor.txt`) | https://github.com/LibreHardwareMonitor/LibreHardwareMonitor |
| PawnIO driver (installed by LibreHardwareMonitor, with the user's permission) | — | GPL 2.0 (driver), LGPL 2.1 (modules) | https://github.com/namazso/PawnIO |
| Montserrat and Rajdhani fonts (embedded in the executable) | `assets/fonts` | SIL OFL 1.1 (`LICENSES/OFL-1.1-fonts.txt`) | Google Fonts |
| Rust crates (egui, tiny-skia, ab_glyph, image, jpeg-encoder, sysinfo, nvml-wrapper, serde…) | executable | MIT / Apache-2.0 | crates.io |

FFmpeg and LibreHardwareMonitor are separate programs that ttlcd runs as their own processes. They are not linked into ttlcd.

"Thermaltake" and "TT LCD Screen" are trademarks of their respective owners. This project is not affiliated with Thermaltake.
The protocol was documented through reverse engineering for interoperability purposes, and no files from the official software are distributed.
