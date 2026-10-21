//! UI languages: English (source / default) and Brazilian Portuguese.
//! `t("English text")` returns the text in the current language; `tf` fills `{}` placeholders.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

static LANG: AtomicU8 = AtomicU8::new(0); // 0 = en, 1 = pt

pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("pt", "Português (Brasil)")];

pub fn set_lang(code: &str) {
    LANG.store(if code.to_ascii_lowercase().starts_with("pt") { 1 } else { 0 }, Ordering::Relaxed);
}
pub fn is_pt() -> bool {
    LANG.load(Ordering::Relaxed) == 1
}

pub fn t(s: &'static str) -> &'static str {
    if !is_pt() {
        return s;
    }
    PT.get(s).copied().unwrap_or(s)
}

/// Translate a runtime string (exact match), e.g. device state messages.
pub fn t_dyn(s: &str) -> String {
    if !is_pt() {
        return s.to_string();
    }
    PT.get(s).map(|x| x.to_string()).unwrap_or_else(|| s.to_string())
}

/// Translate a template and replace each `{}` with the next argument.
pub fn tf(template: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut it = args.iter();
    let mut rest = t(template);
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = it.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// Sensor labels/groups are generated in English; translate them word by word for display.
pub fn sensor_text(s: &str) -> String {
    if !is_pt() {
        return s.to_string();
    }
    const WORDS: &[(&str, &str)] = &[
        ("CPU usage", "CPU uso"),
        ("CPU frequency", "CPU frequência"),
        ("CPU temperature", "CPU temperatura"),
        ("RAM usage", "RAM uso"),
        ("RAM used", "RAM usada"),
        ("RAM total", "RAM total"),
        ("RAM free", "RAM livre"),
        ("Swap usage", "Swap uso"),
        ("Network download", "Rede download"),
        ("Network upload", "Rede upload"),
        ("memory controller", "controlador de memória"),
        ("VRAM usage", "VRAM uso"),
        ("VRAM used", "VRAM usada"),
        ("memory clock", "clock da memória"),
        ("temperature", "temperatura"),
        ("usage", "uso"),
        ("power", "potência"),
        ("fan", "ventoinha"),
        ("used", "usado"),
        ("free", "livre"),
        ("Core", "Núcleo"),
        ("Disk", "Disco"),
        ("Disks", "Discos"),
        ("Memory", "Memória"),
        ("Network", "Rede"),
        ("System", "Sistema"),
        ("Temperatures", "Temperaturas"),
        ("Uptime", "Tempo ligado"),
    ];
    let mut out = s.to_string();
    for (en, pt) in WORDS {
        // whole-word replacement
        let mut res = String::new();
        let mut rest = out.as_str();
        while let Some(i) = rest.find(en) {
            let before_ok = i == 0 || !rest[..i].chars().last().unwrap().is_alphanumeric();
            let after = &rest[i + en.len()..];
            let after_ok = after.chars().next().map_or(true, |c| !c.is_alphanumeric());
            res.push_str(&rest[..i]);
            res.push_str(if before_ok && after_ok { pt } else { en });
            rest = after;
        }
        res.push_str(rest);
        out = res;
    }
    out
}

static PT: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        // ---- menus / top bar
        ("File", "Arquivo"),
        ("Edit", "Editar"),
        ("View", "Exibir"),
        ("Panel", "Painel"),
        ("Help", "Ajuda"),
        ("➕ New theme…", "➕ Novo tema…"),
        ("📥 Import theme…", "📥 Importar tema…"),
        ("📤 Export theme…", "📤 Exportar tema…"),
        ("📁 Open themes folder", "📁 Abrir pasta dos temas"),
        ("💾 Save  (Ctrl+S)", "💾 Salvar  (Ctrl+S)"),
        ("⚙ Settings…", "⚙ Configurações…"),
        ("Quit", "Sair"),
        ("⏪ Undo  (Ctrl+Z)", "⏪ Desfazer  (Ctrl+Z)"),
        ("⏩ Redo  (Ctrl+Y)", "⏩ Refazer  (Ctrl+Y)"),
        ("📋 Copy  (Ctrl+C)", "📋 Copiar  (Ctrl+C)"),
        ("📥 Paste  (Ctrl+V)", "📥 Colar  (Ctrl+V)"),
        ("🗐 Duplicate  (Ctrl+D)", "🗐 Duplicar  (Ctrl+D)"),
        ("🗑 Delete  (Del)", "🗑 Excluir  (Del)"),
        ("Select all  (Ctrl+A)", "Selecionar tudo  (Ctrl+A)"),
        ("Grid  (Ctrl+G)", "Grade  (Ctrl+G)"),
        ("Snap to grid", "Encaixar na grade"),
        ("Smart guides (Alt disables)", "Guias inteligentes (Alt desativa)"),
        ("Grid", "Grade"),
        ("Fit zoom  (Ctrl+0)", "Ajustar zoom  (Ctrl+0)"),
        ("Stream to the LCD", "Transmitir para o LCD"),
        ("💡 Turn screen on", "💡 Ligar tela"),
        ("🌙 Turn screen off", "🌙 Desligar tela"),
        ("Shortcuts and tips", "Atalhos e dicas"),
        // ---- USB permission (Linux)
        ("⚠ No USB permission for the LCD: fix", "⚠ Sem permissão USB para o LCD: corrigir"),
        ("USB access granted", "Acesso ao USB liberado"),
        ("Not granted: {}", "Não liberado: {}"),
        ("USB permission for the LCD", "Permissão USB para o LCD"),
        ("✔ The LCD is accessible.", "✔ O LCD está acessível."),
        ("No Thermaltake LCD is connected.", "Nenhum LCD Thermaltake conectado."),
        ("The LCD was found ({}), but your user is not allowed to open it. Linux needs a udev rule for that, installed once with administrator permission.", "O LCD foi encontrado ({}), mas o seu usuário não tem permissão para abri-lo. O Linux precisa de uma regra udev para isso, instalada uma vez com permissão de administrador."),
        ("Waiting for the password…", "Aguardando a senha…"),
        ("🔓 Grant USB access (asks for your password)", "🔓 Liberar acesso ao USB (pede sua senha)"),
        ("Or run these commands in a terminal:", "Ou rode estes comandos num terminal:"),
        ("password prompt cancelled or not authorized", "pedido de senha cancelado ou não autorizado"),
        ("no password agent (polkit) is running; use the commands below in a terminal", "nenhum agente de senha (polkit) está rodando; use os comandos abaixo num terminal"),
        // ---- tray
        ("Open editor", "Abrir editor"),
        ("Turn screen on", "Ligar tela"),
        ("Turn screen off", "Desligar tela"),
        ("Minimize", "Minimizar"),
        ("minimize to the tray icon (next to the clock)", "minimizar para o ícone da bandeja (perto do relógio)"),
        ("Language", "Idioma"),
        ("Rotation", "Rotação"),
        ("⏺ screen off", "⏺ tela desligada"),
        ("⏺ looking for the LCD…", "⏺ procurando LCD…"),
        // ---- left panel
        ("Themes", "Temas"),
        ("Layers", "Camadas"),
        ("Delete theme", "Excluir tema"),
        ("Rename", "Renomear"),
        ("Duplicate theme", "Duplicar tema"),
        ("New theme", "Novo tema"),
        ("My theme", "Meu tema"),
        ("{} (copy)", "{} (cópia)"),
        ("{} copy", "{} cópia"),
        ("Send backward", "Recuar"),
        ("Bring forward", "Avançar"),
        ("Show/hide", "Mostrar/ocultar"),
        ("Lock", "Travar"),
        // ---- right panel
        ("Add", "Adicionar"),
        ("{} items selected", "{} itens selecionados"),
        ("Drag on the canvas to move them together; right-click for order, lock, duplicate.", "Arraste no canvas para mover juntos; use o menu do botão direito para ordem, travar, duplicar."),
        ("⬅ left", "⬅ esquerda"),
        ("⬌ center", "⬌ centro"),
        ("➡ right", "➡ direita"),
        ("⬆ top", "⬆ topo"),
        ("⬍ middle", "⬍ meio"),
        ("⬇ bottom", "⬇ base"),
        ("Sensors (click to add)", "Sensores (clique para adicionar)"),
        ("filter…", "filtrar…"),
        // ---- bottom bar
        ("usb {} fps · {} ms/frame", "usb {} fps · {} ms/quadro"),
        ("{} sensors{}", "{} sensores{}"),
        ("⚠ No CPU temperature: how to enable", "⚠ CPU sem temperatura: como ativar"),
        ("⏺ unsaved", "⏺ não salvo"),
        // ---- toasts
        ("Theme saved", "Tema salvo"),
        ("Theme imported", "Tema importado"),
        ("Error saving: {}", "Erro ao salvar: {}"),
        ("{} item(s) copied", "{} item(ns) copiado(s)"),
        ("Failed to import theme: {}", "Falha ao importar tema: {}"),
        ("Failed to import {}: {}", "Falha ao importar {}: {}"),
        ("Failed: {}", "Falha: {}"),
        ("Exported to {}", "Exportado para {}"),
        ("Cannot delete the only theme", "Não é possível excluir o único tema"),
        ("Enabling… the temperature shows up in a few seconds", "Ativando… a temperatura aparece em alguns segundos"),
        ("Not enabled: {}", "Não ativado: {}"),
        // ---- settings
        ("Settings", "Configurações"),
        ("JPEG quality", "Qualidade JPEG"),
        ("ffmpeg (video)", "ffmpeg (vídeo)"),
        ("automatic", "automático"),
        ("Apply", "Aplicar"),
        ("using {}", "usando {}"),
        ("not found — videos will not play", "não encontrado — vídeos não vão tocar"),
        ("CPU, motherboard, fan and liquid temperatures on Windows:\nLHM → Options → Remote Web Server → Run.", "Temperaturas de CPU, placa-mãe, ventoinhas e líquido no Windows:\nLHM → Options → Remote Web Server → Run."),
        ("Sensor interval", "Intervalo sensores"),
        ("Date language", "Idioma das datas"),
        ("When closing the window", "Ao fechar a janela"),
        ("keep streaming in the background", "continuar transmitindo em segundo plano"),
        ("Startup", "Inicialização"),
        ("start with the system (no window)", "iniciar com o sistema (sem janela)"),
        ("Data folder", "Pasta de dados"),
        ("Close the original TT LCD Screen: only one program can use the panel.", "Feche o TT LCD Screen original: só um programa pode usar o painel."),
        // ---- CPU help
        ("CPU temperature on Windows", "Temperatura da CPU no Windows"),
        ("Windows does not provide the CPU temperature without a hardware driver. The official TT LCD Screen uses a licensed copy of HWiNFO running as administrator for that.", "O Windows não fornece a temperatura da CPU sem um driver de hardware. O TT LCD Screen oficial usa uma cópia licenciada do HWiNFO e roda como administrador para isso."),
        ("ttlcd ships LibreHardwareMonitor (open source). Enable it once:", "O ttlcd já traz o LibreHardwareMonitor (código aberto). Ative uma vez:"),
        ("Windows asks for administrator permission only once. LibreHardwareMonitor then starts with Windows (minimized); the first time it may ask to install the PawnIO driver: accept it.", "O Windows vai pedir permissão de administrador uma única vez. O LibreHardwareMonitor passa a iniciar junto com o Windows (minimizado), e na primeira vez ele pode pedir para instalar o driver PawnIO: aceite."),
        ("🔥 Enable CPU temperature now", "🔥 Ativar temperatura da CPU agora"),
        ("Alternatives (if you prefer another program):", "Alternativas (se preferir usar outro programa):"),
        ("ttlcd reads automatically from one of these free programs while it is running (nothing to configure):", "O ttlcd lê automaticamente de um destes programas gratuitos quando ele estiver aberto (não precisa configurar nada):"),
        ("Option 1: HWiNFO", "Opção 1: HWiNFO"),
        ("Install it, open in \"Sensors only\" mode and, in Settings, check \"Shared Memory Support\". To avoid opening it every time, also check \"Auto Start\" and \"Minimize Sensors on Startup\".", "Instale, abra em \"Sensors only\" e, em Settings, marque \"Shared Memory Support\". Para não precisar abrir sempre, marque também \"Auto Start\" e \"Minimize Sensors on Startup\"."),
        ("Download HWiNFO", "Baixar HWiNFO"),
        ("Option 2: LibreHardwareMonitor (open source)", "Opção 2: LibreHardwareMonitor (código aberto)"),
        ("Run it as administrator and enable Options → Remote Web Server → Run (port 8085). To start it with Windows: Options → Run On Windows Startup.", "Abra como administrador e ligue Options → Remote Web Server → Run (porta 8085). Para iniciar junto com o Windows: Options → Run On Windows Startup."),
        ("Download LibreHardwareMonitor", "Baixar LibreHardwareMonitor"),
        ("✔ Working: CPU {} °C", "✔ Funcionando: CPU {} °C"),
        ("Waiting... active sources: {}", "Aguardando... fontes ativas: {}"),
        ("none", "nenhuma"),
        // ---- help window
        ("Editing", "Editar"),
        ("Dynamic text", "Texto dinâmico"),
        (
            "Click / Shift+click     select / add to selection\nDrag on empty area     box selection\nDrag handles           resize (Shift keeps ratio)\nRound handle           rotate (Shift: 15° steps)\nAlt while moving       disables smart guides\nArrows / Shift+arrows  move 1 px / 10 px\nCtrl+wheel / middle    zoom / pan the view\nRight click            order, duplicate, lock, delete",
            "Clique / Shift+clique   selecionar / adicionar à seleção\nArrastar no vazio      seleção por caixa\nArrastar alças         redimensionar (Shift mantém proporção)\nAlça redonda           girar (Shift: passos de 15°)\nAlt ao mover           desliga guias inteligentes\nSetas / Shift+setas    mover 1 px / 10 px\nCtrl+roda / botão meio zoom / mover a vista\nBotão direito          ordem, duplicar, travar, excluir",
        ),
        (
            "Ctrl+Z / Ctrl+Y   undo / redo\nCtrl+C/X/V/D      copy, cut, paste, duplicate\nCtrl+A            select all\nDel               delete\nCtrl+S            save\nCtrl+G            grid",
            "Ctrl+Z / Ctrl+Y   desfazer / refazer\nCtrl+C/X/V/D      copiar, recortar, colar, duplicar\nCtrl+A            selecionar tudo\nDel               excluir\nCtrl+S            salvar\nCtrl+G            grade",
        ),
        (
            "{cpu.temp}       value, no decimals\n{cpu.temp:1}     1 decimal\n{gpu.usage:u}    with unit\n{time:%H:%M}     time   {date:%d/%m}  date",
            "{cpu.temp}       valor sem casas\n{cpu.temp:1}     1 casa decimal\n{gpu.usage:u}    com unidade\n{time:%H:%M}     hora   {date:%d/%m}  data",
        ),
        ("Drop images, GIFs and videos on the window to add them; drop a theme.json to import a theme.", "Arraste imagens, GIFs e vídeos para a janela para adicioná-los; arraste um theme.json para importar um tema."),
        // ---- modals
        ("Create", "Criar"),
        ("Cancel", "Cancelar"),
        ("Rename theme", "Renomear tema"),
        ("Delete \"{}\" and its media? This cannot be undone.", "Excluir \"{}\" e suas mídias? Não dá para desfazer."),
        ("Delete", "Excluir"),
        // ---- canvas context menu
        ("⬆ Bring to front", "⬆ Trazer para frente"),
        ("↑ Bring forward", "↑ Avançar"),
        ("↓ Send backward", "↓ Recuar"),
        ("⬇ Send to back", "⬇ Enviar para trás"),
        ("🔒 Lock/unlock", "🔒 Travar/destravar"),
        ("📥 Paste here  (Ctrl+V)", "📥 Colar aqui  (Ctrl+V)"),
        // ---- widget types / add buttons
        ("Text", "Texto"),
        ("Sensor", "Sensor"),
        ("Clock", "Relógio"),
        ("Gauge", "Medidor"),
        ("Bar", "Barra"),
        ("Graph", "Gráfico"),
        ("Image", "Imagem"),
        ("GIF/Video", "GIF/Vídeo"),
        ("Shape", "Forma"),
        ("🔤 Text", "🔤 Texto"),
        ("📊 Sensor", "📊 Sensor"),
        ("🕒 Clock", "🕒 Relógio"),
        ("◔ Gauge", "◔ Medidor"),
        ("📏 Bar", "📏 Barra"),
        ("📈 Graph", "📈 Gráfico"),
        ("🖼 Image", "🖼 Imagem"),
        ("🎞 GIF/Video", "🎞 GIF/Vídeo"),
        ("⬛ Rectangle", "⬛ Retângulo"),
        ("⭕ Circle", "⭕ Círculo"),
        ("➖ Line", "➖ Linha"),
        // ---- properties
        ("Position and size", "Posição e tamanho"),
        ("Size", "L / A"),
        ("Opacity", "Opacidade"),
        ("Align", "Alinhar"),
        ("Left", "Esquerda"),
        ("Horizontal center", "Centro horizontal"),
        ("Right", "Direita"),
        ("Top", "Topo"),
        ("Vertical center", "Centro vertical"),
        ("Bottom", "Base"),
        ("Full screen", "Tela inteira"),
        ("Content", "Conteúdo"),
        ("insert sensor", "inserir sensor"),
        ("{cpu.temp} value · {cpu.temp:1u} 1 decimal + unit · {time:%H:%M}", "{cpu.temp} valor · {cpu.temp:1u} 1 casa + unidade · {time:%H:%M}"),
        ("Decimals", "Casas"),
        ("unit", "unidade"),
        ("Prefix", "Prefixo"),
        ("suffix", "sufixo"),
        ("Format", "Formato"),
        ("presets", "modelos"),
        ("%H hour · %M min · %S sec · %d day · %m month · %Y year · %a/%A weekday · %b/%B month name", "%H hora · %M min · %S seg · %d dia · %m mês · %Y ano · %a/%A dia da semana · %b/%B mês"),
        ("seconds", "segundos"),
        ("Range", "Faixa"),
        ("min ", "mín "),
        ("max ", "máx "),
        ("Arc", "Arco"),
        ("start ", "início "),
        ("sweep ", "abertura "),
        ("Thickness", "Espessura"),
        ("round caps", "pontas redondas"),
        ("Colors", "Cores"),
        ("track", "fundo"),
        ("Color at maximum (gradient)", "Cor no máximo (gradiente)"),
        ("Value", "Valor"),
        ("show", "mostrar"),
        (" decimals", " casas"),
        ("Style", "Forma"),
        ("vertical", "vertical"),
        ("radius", "raio"),
        ("Scale", "Escala"),
        ("automatic ", "automática"),
        ("Window", "Janela"),
        ("Line", "Linha"),
        ("Fill", "Preench."),
        ("background", "fundo"),
        ("no file", "nenhum arquivo"),
        ("📂 Choose…", "📂 Escolher…"),
        ("📂 Upload file…", "📂 Enviar arquivo…"),
        ("Fit", "Ajuste"),
        ("Cover", "Preencher"),
        ("Contain", "Ajustar"),
        ("Stretch", "Esticar"),
        ("Corners", "Cantos"),
        ("GIFs and videos (mp4, mkv, webm…) animate; video uses ffmpeg.", "GIF e vídeo (mp4, mkv, webm…) animam; vídeo usa ffmpeg."),
        ("Rectangle", "Retângulo"),
        ("Ellipse", "Elipse"),
        ("Fill color", "Preenchimento"),
        ("Border", "Borda"),
        ("Theme", "Tema"),
        ("Name", "Nome"),
        ("Animation FPS", "FPS animação"),
        ("used with GIF/video; 60 reduces tearing on the panel", "usado com GIF/vídeo; 60 reduz rasgos no painel"),
        ("Background", "Fundo"),
        ("Color", "Cor"),
        ("Gradient", "Gradiente"),
        ("Angle", "Ângulo"),
        ("⚠ background: {}", "⚠ fundo: {}"),
        ("Media", "Mídia"),
        ("Failed to import: {}", "Falha ao importar: {}"),
        // ---- text style
        ("Font", "Fonte"),
        ("Font size", "Tamanho"),
        ("filter fonts…", "filtrar fontes…"),
        ("Choose a font file", "Escolher arquivo de fonte"),
        ("Fonts", "Fontes"),
        ("Bold", "Negrito"),
        ("Alignment", "Alinhamento"),
        ("Spacing", "Espaçamento"),
        ("line", "linha"),
        ("Shadow", "Sombra"),
        ("blur", "desfoque"),
        ("Outline", "Contorno"),
        ("choose sensor", "escolher sensor"),
        ("{} (no reading)", "{} (sem leitura)"),
        (" (built-in)", " (embutida)"),
        // ---- device states
        ("handshake", "handshake"),
        ("waking the screen", "acordando a tela"),
        ("enabling real-time mode", "ativando modo tempo real"),
        ("streaming", "transmitindo"),
        ("screen off", "painel desligado"),
        ("Thermaltake LCD not found", "LCD Thermaltake não encontrado"),
        ("send failed: {}", "envio falhou: {}"),
        // ---- media / render errors
        ("file not found: {}", "arquivo não encontrado: {}"),
        ("ffmpeg not found (needed for video)", "ffmpeg não encontrado (necessário para vídeo)"),
        ("ffmpeg could not open the video", "ffmpeg não conseguiu abrir o vídeo"),
        ("empty GIF", "GIF vazio"),
        ("invalid size", "tamanho inválido"),
        ("invalid format", "formato inválido"),
        // ---- misc
        ("LibreHardwareMonitor not found in ttlcd's 'sensores' folder", "LibreHardwareMonitor não encontrado na pasta 'sensores' do ttlcd"),
        ("administrator request cancelled or denied", "pedido de administrador cancelado ou negado"),
        ("could not open the registry", "não foi possível abrir o registro"),
        ("theme not found", "tema não encontrado"),
    ])
});
