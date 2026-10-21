use super::ui_util::*;
use crate::i18n::{t, tf};
use crate::sensors::Snapshot;
use crate::theme::*;
use eframe::egui::{self, RichText, Ui};
use std::path::Path;

pub const ADDABLE: &[(&str, &str)] = &[
    ("text", "🔤 Text"),
    ("sensor", "📊 Sensor"),
    ("clock", "🕒 Clock"),
    ("gauge", "◔ Gauge"),
    ("bar", "📏 Bar"),
    ("graph", "📈 Graph"),
    ("image", "🖼 Image"),
    ("media", "🎞 GIF/Video"),
    ("rect", "⬛ Rectangle"),
    ("ellipse", "⭕ Circle"),
    ("line", "➖ Line"),
];

pub fn new_widget(kind: &str, cx: f32, cy: f32) -> Widget {
    let accent = Color::rgba(41, 211, 255, 255);
    let (w, h, k) = match kind {
        "text" => (300.0, 60.0, WidgetKind::Text { text: t("Text").into(), style: TextStyle::default() }),
        "sensor" => (260.0, 90.0, WidgetKind::Sensor { sensor: "cpu.usage".into(), decimals: 0, show_unit: true, prefix: String::new(), suffix: String::new(), style: TextStyle { size: 64.0, ..Default::default() } }),
        "clock" => (360.0, 110.0, WidgetKind::Clock { format: "%H:%M".into(), style: TextStyle { size: 96.0, bold: true, ..Default::default() } }),
        "gauge" => (240.0, 240.0, WidgetKind::Gauge {
            sensor: "cpu.usage".into(),
            range: Range::default(),
            start_angle: -135.0,
            sweep: 270.0,
            thickness: 22.0,
            color: accent,
            color_end: None,
            track: Color::rgba(255, 255, 255, 35),
            round_caps: true,
            show_value: true,
            decimals: 0,
            show_unit: true,
            style: TextStyle { size: 56.0, ..Default::default() },
        }),
        "bar" => (400.0, 22.0, WidgetKind::Bar { sensor: "mem.usage".into(), range: Range::default(), vertical: false, color: accent, color_end: None, track: Color::rgba(255, 255, 255, 35), radius: 11.0 }),
        "graph" => (420.0, 140.0, WidgetKind::Graph { sensor: "cpu.usage".into(), range: Some(Range::default()), seconds: 120, color: accent, fill: Color::rgba(41, 211, 255, 50), line_width: 3.0, background: Color::rgba(0, 0, 0, 0) }),
        "image" => (300.0, 300.0, WidgetKind::Image { path: String::new(), fit: Fit::Contain, radius: 0.0 }),
        "media" => (300.0, 300.0, WidgetKind::Media { path: String::new(), fit: Fit::Cover, radius: 0.0 }),
        "rect" => (240.0, 160.0, WidgetKind::Shape { shape: ShapeKind::Rect, fill: Some(Color::rgba(255, 255, 255, 40)), stroke: None, stroke_width: 2.0, radius: 16.0 }),
        "ellipse" => (200.0, 200.0, WidgetKind::Shape { shape: ShapeKind::Ellipse, fill: None, stroke: Some(accent), stroke_width: 6.0, radius: 0.0 }),
        _ => (300.0, 8.0, WidgetKind::Shape { shape: ShapeKind::Line, fill: None, stroke: Some(Color::rgba(255, 255, 255, 120)), stroke_width: 4.0, radius: 0.0 }),
    };
    Widget { x: (cx - w / 2.0).round(), y: (cy - h / 2.0).round(), w, h, kind: k, ..Default::default() }
}

pub struct Ctx<'a> {
    pub theme_dir: &'a Path,
    pub snap: &'a Snapshot,
    pub fonts: &'a [FontEntry],
    pub filter: &'a mut String,
    pub font_filter: &'a mut String,
    pub error: Option<&'a String>,
    pub toast: &'a mut Option<String>,
    pub canvas_w: f32,
    pub canvas_h: f32,
}

const MEDIA_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv"];
const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];

/// "Upload": pick a file and copy it into the theme folder; returns the stored relative name.
pub fn pick_media(theme_dir: &Path, only_images: bool, toast: &mut Option<String>) -> Option<String> {
    let p = rfd::FileDialog::new().add_filter(t("Media"), if only_images { IMAGE_EXT } else { MEDIA_EXT }).pick_file()?;
    match crate::store::import_media(theme_dir, &p) {
        Ok(n) => Some(n),
        Err(e) => {
            *toast = Some(tf("Failed to import: {}", &[&e]));
            None
        }
    }
}

fn fit_ui(ui: &mut Ui, f: &mut Fit) -> bool {
    let mut c = false;
    for (v, n) in [(Fit::Cover, "Cover"), (Fit::Contain, "Contain"), (Fit::Stretch, "Stretch")] {
        c |= ui.selectable_value(f, v, t(n)).changed();
    }
    c
}

fn range_ui(ui: &mut Ui, r: &mut Range) -> bool {
    row(ui, t("Range"), |ui| {
        let a = ui.add(egui::DragValue::new(&mut r.min).speed(0.5).prefix(t("min "))).changed();
        let b = ui.add(egui::DragValue::new(&mut r.max).speed(0.5).prefix(t("max "))).changed();
        a | b
    })
}

/// (format, example in English, example in Portuguese)
const CLOCK_PRESETS: &[(&str, &str, &str)] = &[
    ("%H:%M", "14:05", "14:05"),
    ("%H:%M:%S", "14:05:09", "14:05:09"),
    ("%I:%M %p", "02:05 PM", "02:05 PM"),
    ("%m/%d/%Y", "10/21/2026", "10/21/2026"),
    ("%d/%m/%Y", "21/10/2026", "21/10/2026"),
    ("%a, %b %d", "Wed, Oct 21", "qua, out 21"),
    ("%a, %d de %b", "Wed, 21 de Oct", "qua, 21 de out"),
    ("%A", "Wednesday", "quarta-feira"),
    ("%B %d, %Y", "October 21, 2026", "outubro 21, 2026"),
    ("%d de %B de %Y", "21 de October de 2026", "21 de outubro de 2026"),
    ("%S", "seconds", "segundos"),
];

/// Properties of one widget. Returns true if anything changed.
pub fn widget_props(ui: &mut Ui, w: &mut Widget, cx: &mut Ctx) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(t(w.kind.type_name())).strong());
        ch |= ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(170.0)).changed();
    });
    if let Some(e) = cx.error {
        ui.colored_label(egui::Color32::from_rgb(255, 120, 100), format!("⚠ {}", crate::i18n::t_dyn(e)));
    }
    egui::CollapsingHeader::new(t("Position and size")).id_salt("pos").default_open(true).show(ui, |ui| {
        ch |= row(ui, "X / Y", |ui| drag(ui, &mut w.x, 1.0, -2000.0..=4000.0) | drag(ui, &mut w.y, 1.0, -2000.0..=4000.0));
        ch |= row(ui, t("Size"), |ui| drag(ui, &mut w.w, 1.0, 1.0..=4000.0) | drag(ui, &mut w.h, 1.0, 1.0..=4000.0));
        ch |= row(ui, t("Rotation"), |ui| ui.add(egui::Slider::new(&mut w.rotation, -180.0..=180.0).suffix("°")).changed());
        ch |= row(ui, t("Opacity"), |ui| ui.add(egui::Slider::new(&mut w.opacity, 0.0..=1.0)).changed());
        ch |= row(ui, t("Align"), |ui| {
            let mut c = false;
            let (cw, chh) = (cx.canvas_w, cx.canvas_h);
            if ui.small_button("⬅").on_hover_text(t("Left")).clicked() { w.x = 0.0; c = true; }
            if ui.small_button("⬌").on_hover_text(t("Horizontal center")).clicked() { w.x = ((cw - w.w) / 2.0).round(); c = true; }
            if ui.small_button("➡").on_hover_text(t("Right")).clicked() { w.x = cw - w.w; c = true; }
            if ui.small_button("⬆").on_hover_text(t("Top")).clicked() { w.y = 0.0; c = true; }
            if ui.small_button("⬍").on_hover_text(t("Vertical center")).clicked() { w.y = ((chh - w.h) / 2.0).round(); c = true; }
            if ui.small_button("⬇").on_hover_text(t("Bottom")).clicked() { w.y = chh - w.h; c = true; }
            if ui.small_button("⛶").on_hover_text(t("Full screen")).clicked() { w.x = 0.0; w.y = 0.0; w.w = cw; w.h = chh; c = true; }
            c
        });
    });
    let id = w.id;
    egui::CollapsingHeader::new(t("Content")).id_salt("content").default_open(true).show(ui, |ui| match &mut w.kind {
        WidgetKind::Text { text, style } => {
            ch |= ui.add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(f32::INFINITY)).changed();
            ui.horizontal(|ui| {
                let mut s = String::new();
                if sensor_picker(ui, ("ins", id), &mut s, cx.snap, cx.filter) && !s.is_empty() {
                    text.push_str(&format!("{{{s}:u}}"));
                    ch = true;
                }
                ui.label(RichText::new(t("insert sensor")).weak().small());
            });
            ui.label(RichText::new(t("{cpu.temp} value · {cpu.temp:1u} 1 decimal + unit · {time:%H:%M}")).weak().small());
            ch |= style_editor(ui, id, style, cx.fonts, cx.font_filter);
        }
        WidgetKind::Sensor { sensor, decimals, show_unit, prefix, suffix, style } => {
            ch |= row(ui, t("Sensor"), |ui| sensor_picker(ui, ("s", id), sensor, cx.snap, cx.filter));
            ch |= row(ui, t("Decimals"), |ui| {
                let a = ui.add(egui::DragValue::new(decimals).range(0..=3)).changed();
                let b = ui.checkbox(show_unit, t("unit")).changed();
                a | b
            });
            ch |= row(ui, t("Prefix"), |ui| {
                let a = ui.add(egui::TextEdit::singleline(prefix).desired_width(70.0)).changed();
                ui.label(t("suffix"));
                let b = ui.add(egui::TextEdit::singleline(suffix).desired_width(70.0)).changed();
                a | b
            });
            ch |= style_editor(ui, id, style, cx.fonts, cx.font_filter);
        }
        WidgetKind::Clock { format, style } => {
            ch |= row(ui, t("Format"), |ui| {
                let a = ui.add(egui::TextEdit::singleline(format).desired_width(120.0)).changed();
                let mut b = false;
                egui::ComboBox::from_id_salt(("cp", id)).selected_text(t("presets")).show_ui(ui, |ui| {
                    for (f, en, pt) in CLOCK_PRESETS {
                        let ex = if crate::i18n::is_pt() { pt } else { en };
                        if ui.selectable_label(format == f, format!("{ex}   ({f})")).clicked() {
                            *format = f.to_string();
                            b = true;
                        }
                    }
                });
                a | b
            });
            ui.label(RichText::new(t("%H hour · %M min · %S sec · %d day · %m month · %Y year · %a/%A weekday · %b/%B month name")).weak().small());
            ch |= style_editor(ui, id, style, cx.fonts, cx.font_filter);
        }
        WidgetKind::Gauge { sensor, range, start_angle, sweep, thickness, color, color_end, track, round_caps, show_value, decimals, show_unit, style } => {
            ch |= row(ui, t("Sensor"), |ui| sensor_picker(ui, ("g", id), sensor, cx.snap, cx.filter));
            ch |= range_ui(ui, range);
            ch |= row(ui, t("Arc"), |ui| {
                let a = ui.add(egui::DragValue::new(start_angle).speed(1.0).range(-360.0..=360.0).prefix(t("start ")).suffix("°")).changed();
                let b = ui.add(egui::DragValue::new(sweep).speed(1.0).range(-360.0..=360.0).prefix(t("sweep ")).suffix("°")).changed();
                a | b
            });
            ch |= row(ui, t("Thickness"), |ui| drag(ui, thickness, 0.5, 1.0..=300.0) | ui.checkbox(round_caps, t("round caps")).changed());
            ch |= row(ui, t("Colors"), |ui| {
                let a = color_edit(ui, color);
                ui.label(t("track"));
                a | color_edit(ui, track)
            });
            ch |= opt_color(ui, t("Color at maximum (gradient)"), color_end, Color::rgba(255, 70, 70, 255));
            ch |= row(ui, t("Value"), |ui| {
                let a = ui.checkbox(show_value, t("show")).changed();
                let b = ui.add(egui::DragValue::new(decimals).range(0..=3).suffix(t(" decimals"))).changed();
                let c = ui.checkbox(show_unit, t("unit")).changed();
                a | b | c
            });
            if *show_value {
                ch |= style_editor(ui, id, style, cx.fonts, cx.font_filter);
            }
        }
        WidgetKind::Bar { sensor, range, vertical, color, color_end, track, radius } => {
            ch |= row(ui, t("Sensor"), |ui| sensor_picker(ui, ("b", id), sensor, cx.snap, cx.filter));
            ch |= range_ui(ui, range);
            ch |= row(ui, t("Shape"), |ui| {
                let a = ui.checkbox(vertical, t("vertical")).changed();
                ui.label(t("radius"));
                a | drag(ui, radius, 0.5, 0.0..=500.0)
            });
            ch |= row(ui, t("Colors"), |ui| {
                let a = color_edit(ui, color);
                ui.label(t("track"));
                a | color_edit(ui, track)
            });
            ch |= opt_color(ui, t("Color at maximum (gradient)"), color_end, Color::rgba(255, 70, 70, 255));
        }
        WidgetKind::Graph { sensor, range, seconds, color, fill, line_width, background } => {
            ch |= row(ui, t("Sensor"), |ui| sensor_picker(ui, ("gr", id), sensor, cx.snap, cx.filter));
            let mut auto = range.is_none();
            ch |= row(ui, t("Scale"), |ui| {
                let c = ui.checkbox(&mut auto, t("automatic")).changed();
                if c {
                    *range = if auto { None } else { Some(Range::default()) };
                }
                c
            });
            if let Some(r) = range {
                ch |= range_ui(ui, r);
            }
            ch |= row(ui, t("Window"), |ui| ui.add(egui::DragValue::new(seconds).range(10..=600).suffix(" s")).changed());
            ch |= row(ui, t("Line"), |ui| color_edit(ui, color) | drag(ui, line_width, 0.1, 0.5..=30.0));
            ch |= row(ui, t("Fill"), |ui| {
                let a = color_edit(ui, fill);
                ui.label(t("background"));
                a | color_edit(ui, background)
            });
        }
        WidgetKind::Image { path, fit, radius } | WidgetKind::Media { path, fit, radius } => {
            ui.horizontal(|ui| {
                ui.label(if path.is_empty() { t("no file").to_string() } else { path.clone() });
                if ui.button(t("📂 Choose…")).clicked() {
                    if let Some(n) = pick_media(cx.theme_dir, false, cx.toast) {
                        *path = n;
                        ch = true;
                    }
                }
            });
            ch |= row(ui, t("Fit"), |ui| fit_ui(ui, fit));
            ch |= row(ui, t("Corners"), |ui| drag(ui, radius, 0.5, 0.0..=1000.0));
            ui.label(RichText::new(t("GIFs and videos (mp4, mkv, webm…) animate; video uses ffmpeg.")).weak().small());
        }
        WidgetKind::Shape { shape, fill, stroke, stroke_width, radius } => {
            ch |= row(ui, t("Shape"), |ui| {
                let mut c = false;
                for (v, n) in [(ShapeKind::Rect, "Rectangle"), (ShapeKind::Ellipse, "Ellipse"), (ShapeKind::Line, "Line")] {
                    c |= ui.selectable_value(shape, v, t(n)).changed();
                }
                c
            });
            ch |= opt_color(ui, t("Fill color"), fill, Color::rgba(255, 255, 255, 60));
            ch |= opt_color(ui, t("Border"), stroke, Color::WHITE);
            ch |= row(ui, t("Thickness"), |ui| drag(ui, stroke_width, 0.2, 0.0..=200.0));
            if *shape == ShapeKind::Rect {
                ch |= row(ui, t("Corners"), |ui| drag(ui, radius, 0.5, 0.0..=1000.0));
            }
        }
    });
    ch
}

/// Theme-level properties (background, fps).
pub fn theme_props(ui: &mut Ui, th: &mut Theme, cx: &mut Ctx) -> bool {
    let mut ch = false;
    ui.label(RichText::new(t("Theme")).strong());
    ch |= row(ui, t("Name"), |ui| ui.add(egui::TextEdit::singleline(&mut th.name).desired_width(180.0)).changed());
    ch |= row(ui, t("Animation FPS"), |ui| ui.add(egui::Slider::new(&mut th.fps, 1..=60)).on_hover_text(t("used with GIF/video; 60 reduces tearing on the panel")).changed());
    if let Some(e) = cx.error {
        ui.colored_label(egui::Color32::from_rgb(255, 120, 100), tf("⚠ background: {}", &[&crate::i18n::t_dyn(e)]));
    }
    ui.separator();
    ui.label(RichText::new(t("Background")).strong());
    let kind = match &th.background {
        Background::Color { .. } => 0,
        Background::Gradient { .. } => 1,
        Background::Image { .. } => 2,
        Background::Media { .. } => 3,
    };
    let mut nk = kind;
    ui.horizontal(|ui| {
        for (i, n) in ["Color", "Gradient", "Image", "GIF/Video"].iter().enumerate() {
            ui.selectable_value(&mut nk, i, t(n));
        }
    });
    if nk != kind {
        th.background = match nk {
            0 => Background::Color { color: Color::rgba(5, 7, 13, 255) },
            1 => Background::Gradient { from: Color::rgba(20, 24, 60, 255), to: Color::rgba(0, 0, 0, 255), angle: 0.0 },
            2 => Background::Image { path: String::new(), fit: Fit::Cover },
            _ => Background::Media { path: String::new(), fit: Fit::Cover },
        };
        ch = true;
    }
    match &mut th.background {
        Background::Color { color } => ch |= row(ui, t("Color"), |ui| color_edit(ui, color)),
        Background::Gradient { from, to, angle } => {
            ch |= row(ui, t("Colors"), |ui| color_edit(ui, from) | color_edit(ui, to));
            ch |= row(ui, t("Angle"), |ui| ui.add(egui::Slider::new(angle, 0.0..=360.0).suffix("°")).changed());
        }
        Background::Image { path, fit } | Background::Media { path, fit } => {
            ui.horizontal(|ui| {
                ui.label(if path.is_empty() { t("no file").to_string() } else { path.clone() });
                if ui.button(t("📂 Upload file…")).clicked() {
                    if let Some(n) = pick_media(cx.theme_dir, nk == 2, cx.toast) {
                        *path = n;
                        ch = true;
                    }
                }
            });
            ch |= row(ui, t("Fit"), |ui| fit_ui(ui, fit));
        }
    }
    ch
}
