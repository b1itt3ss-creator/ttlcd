use crate::i18n::{sensor_text, t, tf};
use crate::sensors::Snapshot;
use crate::theme::*;
use eframe::egui::{self, Color32, RichText, Ui};

pub fn c32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0[0], c.0[1], c.0[2], c.0[3])
}

/// Color button with alpha. Returns true when changed.
pub fn color_edit(ui: &mut Ui, c: &mut Color) -> bool {
    let mut v = c32(*c);
    let r = egui::color_picker::color_edit_button_srgba(ui, &mut v, egui::color_picker::Alpha::OnlyBlend);
    if r.changed() {
        *c = Color(v.to_srgba_unmultiplied());
        return true;
    }
    false
}

/// Checkbox + color for optional colors.
pub fn opt_color(ui: &mut Ui, label: &str, c: &mut Option<Color>, default: Color) -> bool {
    let mut on = c.is_some();
    let mut ch = false;
    ui.horizontal(|ui| {
        if ui.checkbox(&mut on, label).changed() {
            *c = if on { Some(c.unwrap_or(default)) } else { None };
            ch = true;
        }
        if let Some(col) = c {
            ch |= color_edit(ui, col);
        }
    });
    ch
}

pub fn row(ui: &mut Ui, label: &str, f: impl FnOnce(&mut Ui) -> bool) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([92.0, 18.0], egui::Label::new(RichText::new(label).weak()).truncate());
        ch = f(ui);
    });
    ch
}

pub fn drag(ui: &mut Ui, v: &mut f32, speed: f32, range: std::ops::RangeInclusive<f32>) -> bool {
    ui.add(egui::DragValue::new(v).speed(speed).range(range).max_decimals(1)).changed()
}

/// Searchable sensor combo with live values.
pub fn sensor_picker(ui: &mut Ui, id: impl std::hash::Hash, sensor: &mut String, snap: &Snapshot, filter: &mut String) -> bool {
    let mut ch = false;
    let cur = snap.get(sensor).map(|r| format!("{}  ({:.1} {})", sensor_text(&r.label), r.value, r.unit)).unwrap_or_else(|| if sensor.is_empty() { t("choose sensor").into() } else { tf("{} (no reading)", &[&sensor]) });
    egui::ComboBox::from_id_salt(id).width(ui.available_width().min(260.0)).selected_text(cur).height(360.0).show_ui(ui, |ui| {
        ui.add(egui::TextEdit::singleline(filter).hint_text(t("filter…")).desired_width(240.0));
        let f = filter.to_lowercase();
        let mut group = String::new();
        for id in &snap.order {
            let r = &snap.map[id];
            if !f.is_empty() && !r.label.to_lowercase().contains(&f) && !r.id.contains(&f) {
                continue;
            }
            if r.group != group {
                group = r.group.clone();
                ui.label(RichText::new(sensor_text(&group)).strong().small());
            }
            let txt = format!("{}   {:.1} {}", sensor_text(&r.label), r.value, r.unit);
            if ui.selectable_label(*sensor == r.id, txt).on_hover_text(&r.id).clicked() {
                *sensor = r.id.clone();
                ch = true;
            }
        }
    });
    ch
}

#[derive(Clone)]
pub struct FontEntry {
    pub name: String,
    pub value: String,
}

/// Embedded fonts + .ttf/.otf files from the usual system/user font folders.
pub fn scan_fonts() -> Vec<FontEntry> {
    let mut v: Vec<FontEntry> = crate::render::text::EMBEDDED.iter().map(|(n, _)| FontEntry { name: format!("{n}{}", t(" (built-in)")), value: n.to_string() }).collect();
    let mut dirs: Vec<std::path::PathBuf> = vec![];
    if cfg!(windows) {
        dirs.push(std::env::var("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts")).unwrap_or_else(|_| "C:\\Windows\\Fonts".into()));
        if let Some(l) = dirs::data_local_dir() {
            dirs.push(l.join("Microsoft").join("Windows").join("Fonts"));
        }
    } else {
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts"].iter().map(std::path::PathBuf::from));
        if let Some(h) = dirs::home_dir() {
            dirs.push(h.join(".local/share/fonts"));
            dirs.push(h.join(".fonts"));
        }
    }
    let mut files = vec![];
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: u32) {
        if depth > 4 {
            return;
        }
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out, depth + 1);
                } else if p.extension().map_or(false, |e| matches!(e.to_string_lossy().to_lowercase().as_str(), "ttf" | "otf")) {
                    out.push(p);
                }
            }
        }
    }
    for d in dirs {
        walk(&d, &mut files, 0);
    }
    files.sort_by_key(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()));
    for f in files {
        v.push(FontEntry { name: f.file_stem().unwrap_or_default().to_string_lossy().to_string(), value: f.to_string_lossy().to_string() });
    }
    v
}

pub fn font_label(font: &str) -> String {
    std::path::Path::new(font).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| font.to_string())
}

pub fn font_picker(ui: &mut Ui, id: impl std::hash::Hash, font: &mut String, fonts: &[FontEntry], filter: &mut String) -> bool {
    let mut ch = false;
    egui::ComboBox::from_id_salt(id).width(180.0).selected_text(font_label(font)).height(360.0).show_ui(ui, |ui| {
        ui.add(egui::TextEdit::singleline(filter).hint_text(t("filter fonts…")).desired_width(200.0));
        let f = filter.to_lowercase();
        for e in fonts.iter().filter(|e| f.is_empty() || e.name.to_lowercase().contains(&f)).take(400) {
            if ui.selectable_label(*font == e.value, &e.name).clicked() {
                *font = e.value.clone();
                ch = true;
            }
        }
    });
    if ui.small_button("…").on_hover_text(t("Choose a font file")).clicked() {
        if let Some(p) = rfd::FileDialog::new().add_filter(t("Fonts"), &["ttf", "otf"]).pick_file() {
            *font = p.to_string_lossy().to_string();
            ch = true;
        }
    }
    ch
}

pub fn style_editor(ui: &mut Ui, id: u64, s: &mut TextStyle, fonts: &[FontEntry], filter: &mut String) -> bool {
    let mut ch = false;
    ch |= row(ui, t("Font"), |ui| font_picker(ui, ("font", id), &mut s.font, fonts, filter));
    ch |= row(ui, t("Font size"), |ui| {
        let a = drag(ui, &mut s.size, 0.5, 4.0..=600.0);
        let b = color_edit(ui, &mut s.color);
        let c = ui.toggle_value(&mut s.bold, RichText::new("B").strong()).on_hover_text(t("Bold")).changed();
        a | b | c
    });
    ch |= row(ui, t("Alignment"), |ui| {
        let mut c = false;
        for (a, t) in [(Align::Left, "⬅"), (Align::Center, "⬌"), (Align::Right, "➡")] {
            c |= ui.selectable_value(&mut s.align, a, t).changed();
        }
        ui.separator();
        for (a, t) in [(VAlign::Top, "⬆"), (VAlign::Middle, "⬍"), (VAlign::Bottom, "⬇")] {
            c |= ui.selectable_value(&mut s.valign, a, t).changed();
        }
        c
    });
    ch |= row(ui, t("Spacing"), |ui| {
        let a = drag(ui, &mut s.letter_spacing, 0.2, -20.0..=100.0);
        ui.label(t("line"));
        let b = ui.add(egui::DragValue::new(&mut s.line_height).speed(0.01).range(0.5..=3.0)).changed();
        a | b
    });
    ui.horizontal(|ui| {
        let mut on = s.shadow.is_some();
        if ui.checkbox(&mut on, t("Shadow")).changed() {
            s.shadow = on.then(Shadow::default);
            ch = true;
        }
        if let Some(sh) = &mut s.shadow {
            ch |= color_edit(ui, &mut sh.color);
            ch |= drag(ui, &mut sh.dx, 0.2, -50.0..=50.0);
            ch |= drag(ui, &mut sh.dy, 0.2, -50.0..=50.0);
            ui.label(t("blur"));
            ch |= drag(ui, &mut sh.blur, 0.1, 0.0..=30.0);
        }
    });
    ui.horizontal(|ui| {
        let mut on = s.outline.is_some();
        if ui.checkbox(&mut on, t("Outline")).changed() {
            s.outline = on.then_some((Color::BLACK, 2.0));
            ch = true;
        }
        if let Some((c, w)) = &mut s.outline {
            ch |= color_edit(ui, c);
            ch |= drag(ui, w, 0.1, 0.5..=20.0);
        }
    });
    ch
}
