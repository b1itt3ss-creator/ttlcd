# Componentes de terceiros

O código do ttlcd está sob a licença MIT (veja `LICENSE`). Os pacotes de release incluem também:

| Componente | Onde | Licença | Origem |
|---|---|---|---|
| FFmpeg 8.1 (build LGPL de BtbN/FFmpeg-Builds) | `ffmpeg.exe` / `ffmpeg` | LGPL 2.1+ (`LICENSES/LGPL-FFmpeg.txt`) | https://ffmpeg.org, https://github.com/BtbN/FFmpeg-Builds |
| LibreHardwareMonitor 0.9.6 (só no Windows) | `sensores/` | MPL 2.0 (`LICENSES/MPL-2.0-LibreHardwareMonitor.txt`) | https://github.com/LibreHardwareMonitor/LibreHardwareMonitor |
| Driver PawnIO (instalado pelo LibreHardwareMonitor, com permissão do usuário) | — | GPL 2.0 (driver), LGPL 2.1 (módulos) | https://github.com/namazso/PawnIO |
| Fontes Montserrat e Rajdhani (embutidas no executável) | `assets/fonts` | SIL OFL 1.1 (`LICENSES/OFL-1.1-fonts.txt`) | Google Fonts |
| Crates Rust (egui, tiny-skia, ab_glyph, image, jpeg-encoder, sysinfo, nvml-wrapper, serde…) | executável | MIT / Apache-2.0 | crates.io |

O FFmpeg e o LibreHardwareMonitor são programas separados que o ttlcd executa como processos à parte. Eles não são linkados ao ttlcd.

"Thermaltake" e "TT LCD Screen" são marcas dos seus donos. Este projeto não é afiliado à Thermaltake.
O protocolo foi documentado por engenharia reversa para fins de interoperabilidade, e nenhum arquivo do software oficial é distribuído.
