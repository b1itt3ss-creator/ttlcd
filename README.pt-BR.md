# ttlcd: substituto leve do Thermaltake "TT LCD Screen" (Linux e Windows)

**Português** · [English](README.md)

> [!IMPORTANT]
> **Testado apenas com o Thermaltake TH360 V3 Ultra** (LCD na bomba, USB `264a:2348`, 720×720, firmware V1.0.6).
> Outros water coolers e painéis da Thermaltake suportados pelo TT LCD Screen podem usar o mesmo protocolo, mas **não foram testados**. Use por sua conta e risco; relatos de resultado são bem-vindos nas Issues.

Editor e transmissor para o LCD do water cooler Thermaltake (USB `264a:2348`, 720×720), escrito em Rust.
É um binário único: ~7 MB no Windows e ~11 MB no Linux, sem instalador e sem runtime.
O protocolo USB foi obtido por engenharia reversa do app oficial e está documentado em [docs/PROTOCOL.pt-BR.md](docs/PROTOCOL.pt-BR.md).

|                          | TT LCD Screen (oficial) | ttlcd |
|--------------------------|-------------------------|-------|
| Instalação               | ~480 MB (Electron, ffmpeg, OpenCV…) | programa de ~7–11 MB (+ ffmpeg e LibreHardwareMonitor no pacote) |
| RAM (transmitindo)       | centenas de MB          | ~47 MB em serviço, ~110 MB com o editor aberto |
| Linux                    | não                     | sim |
| Vídeo no painel          | sim                     | sim, 60 fps estáveis, qualidade adaptativa |

## O que faz

- **Modo editor completo**, com o que você vê sendo exatamente o que vai para o LCD (mesmo renderizador):
  - widgets: texto com variáveis (`{cpu.temp:u}`), sensor, relógio/data (vários idiomas), medidor circular, barra, gráfico histórico, imagem, GIF/vídeo, retângulo, círculo e linha;
  - mover, redimensionar e girar com o mouse; seleção múltipla e por caixa; guias inteligentes de alinhamento; grade com encaixe; zoom e pan;
  - camadas (ordem, mostrar/ocultar, travar, renomear com duplo clique), alinhar e distribuir;
  - copiar, colar, duplicar e desfazer/refazer (200 passos); salvamento automático;
  - estilo de texto: qualquer fonte do sistema ou embutida (Montserrat, Rajdhani), cor com transparência, negrito, alinhamento, espaçamento, sombra com desfoque e contorno;
  - medidores e barras com faixa, ângulos, espessura e gradiente de cor pelo valor.
- **Mídia ("upload")**: imagens, GIFs e vídeos (mp4, mkv, webm, mov…) como fundo ou como widget. Arraste os arquivos para a janela; eles são copiados para dentro do tema.
- **Idiomas**: interface em inglês (padrão) e português — troque em Configurações → Idioma.
- **Temas**: vários temas, troca com um clique, duplicar, renomear, exportar/importar (pasta com `theme.json` e mídias). Vem com 3 temas prontos.
- **Painel**: brilho, rotação 0/90/180/270, desligar/ligar a tela, transmissão liga/desliga, reconexão automática e acordar a tela (`power resume`) como o app oficial.
- **Sensores**: CPU (uso total e por núcleo, frequência), RAM, swap, rede, discos e GPU NVIDIA (temperatura, uso, VRAM, potência, ventoinha, clocks).
  - Linux: tudo do hwmon (temperaturas, ventoinhas, bomba, potência, tensões, GPU AMD).
  - Windows: temperaturas e ventoinhas via LibreHardwareMonitor (incluído) ou HWiNFO.
- **Serviço**: `ttlcd --headless` transmite sem janela; pode iniciar com o sistema; ao fechar o editor, pode continuar em segundo plano.
- **Ícone na bandeja** (como Steam/Discord): minimizar o editor manda ele para a bandeja. Clique no ícone para voltar; botão direito tem "Abrir editor", "Desligar/ligar tela" e "Sair". O ícone também aparece no modo segundo plano.
- **Instância única**: abrir o editor com o serviço rodando faz o serviço ceder o painel. `ttlcd ctl suspend|resume|reload|quit` controla a instância em execução.

## Download

Baixe em **[Releases](https://github.com/b1itt3ss-creator/ttlcd/releases/latest)**. Os pacotes já trazem tudo o que é preciso, sem nenhum download extra:

| Pacote | Conteúdo |
|---|---|
| `ttlcd-…-windows-x64-setup.exe` | **Instalador do Windows**: os mesmos arquivos do zip, atalho no menu Iniciar, opção de iniciar com o Windows e desinstalador |
| `ttlcd-…-windows-x64.zip` | `ttlcd.exe`, `ffmpeg.exe` (vídeos) e `sensores/` (LibreHardwareMonitor, para a temperatura da CPU) |
| `ttlcd-…-x86_64.AppImage` | **Linux, arquivo único**: `ttlcd` + `ffmpeg`. É só dar permissão de execução e abrir |
| `ttlcd-…-linux-x64.tar.gz` | `ttlcd`, `ffmpeg` e o instalador (atalho no menu, regra udev, serviço) |

## Windows

1. Rode o `ttlcd-…-windows-x64-setup.exe` (não precisa de administrador: instala em `%LOCALAPPDATA%\Programs\ttlcd` e pode iniciar o ttlcd com o Windows), ou extraia o zip numa pasta (por exemplo `C:\Programas\ttlcd`) e abra o `ttlcd.exe`.
2. Feche o TT LCD Screen oficial antes: só um programa pode usar o painel por vez.
3. **Temperatura da CPU**: o Windows só expõe esse dado a um driver de hardware. Na primeira execução, o ttlcd oferece **"Ativar temperatura da CPU"**:
   - o Windows pede permissão de administrador **uma única vez**;
   - o LibreHardwareMonitor incluído passa a iniciar com o Windows, minimizado, acessível só pelo próprio PC;
   - na primeira vez ele pede para instalar o driver PawnIO (aceite).

   Depois disso, CPU, placa-mãe, ventoinhas e bomba aparecem sozinhos. O ttlcd também lê do HWiNFO (*Shared Memory Support*), se você preferir usá-lo.
4. **Iniciar com o Windows**: em Configurações, marque "iniciar com o sistema" (roda `ttlcd.exe --headless`).

Os dados ficam em `%APPDATA%\ttlcd`.

## Linux

**AppImage (mais fácil):** baixe o `ttlcd-…-x86_64.AppImage` e rode:

```bash
chmod +x ttlcd-*-x86_64.AppImage
./ttlcd-*-x86_64.AppImage
```

Na primeira execução, se o seu usuário ainda não puder abrir o LCD, o ttlcd mostra **"Liberar acesso ao USB"**. Ele instala a regra udev pedindo sua senha uma vez (polkit). Programas como o Gear Lever ou o AppImageLauncher podem adicioná-lo ao menu de aplicativos.

**Instalador (tar.gz):**

```bash
tar -xzf ttlcd-*-linux-x64.tar.gz && cd ttlcd-*-linux-x64
sh install.sh                          # ttlcd + ffmpeg, atalho no menu, regra udev (pede sudo uma vez)
sh install.sh --service --sleep-hook   # opcional: serviço de usuário + apagar o painel na suspensão
```

- Depende só da glibc ≥ 2.28. X11/Wayland, OpenGL e NVML são carregados na hora, se existirem.
- As temperaturas vêm direto do kernel (hwmon), sem programa extra.
- Sem a regra udev, o LCD só abre como root.
- Para rodar sem instalar: `chmod +x ttlcd && ./ttlcd`.
## Linha de comando

```
ttlcd                         editor
ttlcd --headless [--theme ID] só transmite (serviço)
ttlcd list | info | themes | sensors
ttlcd render ID saida.png     renderiza um tema (teste)
ttlcd ctl suspend|resume|reload|quit
```

## Variáveis em textos

`{cpu.temp}` dá o valor, `{cpu.temp:1}` dá uma casa decimal, `{gpu.usage:u}` inclui a unidade.
Para data e hora: `{time:%H:%M}` e `{date:%d/%m}`. Os IDs dos sensores aparecem no seletor (passe o mouse) e em `ttlcd sensors`.

## Compilar

```bash
cargo build --release                 # Linux ou Windows (MSVC)
cargo test                            # testes byte a byte contra o tráfego real do app oficial
```

Com a toolchain GNU no Windows sem Visual Studio, use o WinLibs no PATH (só pelo `dlltool` e por algumas bibliotecas de importação; o `build.rs` cuida disso).
O binário Linux também pode ser gerado a partir do Windows: `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28`.

## Estrutura

```
src/protocol.rs   frames de controle (0x5A, byte-stuffing, checksum) e blocos JPEG (0x5C)
src/hid/          HID sem dependências C: hidraw (Linux) e SetupAPI/HID.dll (Windows)
src/device.rs     thread do painel: handshake, acordar, tempo real, keep-alive, reconexão
src/render/       renderizador (tiny-skia + ab_glyph), mídia (imagem, GIF, vídeo via ffmpeg)
src/engine.rs     ritmo de quadros por prazo, JPEG com qualidade adaptativa, prévia
src/sensors/      sysinfo, hwmon, NVML, LibreHardwareMonitor
src/gui/          editor (egui): canvas, propriedades, camadas, temas
```

## Créditos

Desenvolvido por [b1itt3ss-creator](https://github.com/b1itt3ss-creator), com engenharia reversa e código feitos em conjunto com o Claude (Anthropic).
