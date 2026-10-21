//! Frame renderer: theme + sensors -> 720x720 pixmap. Shared by the editor preview and the device.

pub mod media;
pub mod text;

use crate::sensors::{format_value, SensorHub, Snapshot};
use crate::theme::*;
use media::MediaCache;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use text::{blend_mask, Fonts};
use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LineCap, LinearGradient, Paint, Path as SkPath, PathBuilder, Pattern, Pixmap, PixmapPaint, Point, Rect, SpreadMode,
    Stroke, Transform,
};

pub struct Renderer {
    pub fonts: Fonts,
    pub media: MediaCache,
    /// widget id (0 = background) -> last error
    pub errors: HashMap<u64, String>,
    pub locale: chrono::Locale,
}

fn sk(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.0[0], c.0[1], c.0[2], c.0[3])
}
fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(sk(c));
    p.anti_alias = true;
    p
}
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let mut o = [0u8; 4];
    for i in 0..4 {
        o[i] = (a.0[i] as f32 + (b.0[i] as f32 - a.0[i] as f32) * t).round() as u8;
    }
    Color(o)
}

/// Rounded rectangle path.
pub fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<SkPath> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r < 0.5 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w.max(0.01), h.max(0.01))?));
    }
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// Arc path; angles in degrees, 0 = 12 o'clock, clockwise.
pub fn arc(cx: f32, cy: f32, r: f32, start: f32, sweep: f32) -> Option<SkPath> {
    if sweep.abs() < 0.01 {
        return None;
    }
    let mut pb = PathBuilder::new();
    let n = (sweep.abs() / 90.0).ceil().max(1.0) as usize;
    let d = sweep.to_radians() / n as f32;
    let mut a = (start - 90.0).to_radians();
    pb.move_to(cx + r * a.cos(), cy + r * a.sin());
    let k = 4.0 / 3.0 * (d / 4.0).tan();
    for _ in 0..n {
        let b = a + d;
        let (c0, s0, c1, s1) = (a.cos(), a.sin(), b.cos(), b.sin());
        pb.cubic_to(cx + r * (c0 - k * s0), cy + r * (s0 + k * c0), cx + r * (c1 + k * s1), cy + r * (s1 - k * c1), cx + r * c1, cy + r * s1);
        a = b;
    }
    pb.finish()
}

fn fmt_time(fmt: &str, locale: chrono::Locale) -> String {
    let mut s = String::new();
    if write!(s, "{}", chrono::Local::now().format_localized(fmt, locale)).is_err() {
        return crate::i18n::t("invalid format").into();
    }
    s
}

/// Expand placeholders: {cpu.temp}  {cpu.temp:1}  {cpu.temp:u} (with unit)  {cpu.temp:1u}  {time:%H:%M}  {{ }}
pub fn expand(text: &str, snap: &Snapshot, locale: chrono::Locale) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c == '{' {
            if text[i + 1..].starts_with('{') {
                out.push('{');
                it.next();
                continue;
            }
            if let Some(end) = text[i + 1..].find('}') {
                let tok = &text[i + 1..i + 1 + end];
                let (id, opt) = tok.split_once(':').unwrap_or((tok, ""));
                if id == "time" || id == "date" {
                    out += &fmt_time(if opt.is_empty() { if id == "time" { "%H:%M" } else { "%d/%m/%Y" } } else { opt }, locale);
                } else {
                    let dec: u8 = opt.trim_end_matches('u').parse().unwrap_or(0);
                    let (v, u) = format_value(snap.get(id), dec);
                    out += &v;
                    if opt.ends_with('u') && !u.is_empty() {
                        if !u.starts_with('°') && u != "%" {
                            out.push(' ');
                        }
                        out += &u;
                    }
                }
                for _ in 0..tok.chars().count() + 1 {
                    it.next();
                }
                continue;
            }
        } else if c == '}' && text[i + 1..].starts_with('}') {
            out.push('}');
            it.next();
            continue;
        }
        out.push(c);
    }
    out
}

impl Renderer {
    pub fn new(ffmpeg: Option<std::path::PathBuf>) -> Self {
        Self { fonts: Fonts::default(), media: MediaCache::new(ffmpeg), errors: HashMap::new(), locale: chrono::Locale::pt_BR }
    }

    fn draw_text(&mut self, pm: &mut Pixmap, style: &TextStyle, s: &str) {
        let (w, h) = (pm.width() as usize, pm.height() as usize);
        let m = self.fonts.render(style, s, w, h);
        let data = pm.data_mut();
        if let Some(sh) = &style.shadow {
            let mut sm = text::Mask { w: m.w, h: m.h, data: m.data.clone() };
            sm.blur(sh.blur.round().max(0.0) as usize);
            blend_mask(data, w, h, &sm, sh.dx.round() as i32, sh.dy.round() as i32, sh.color.0);
        }
        if let Some((c, ow)) = style.outline {
            if ow > 0.0 {
                blend_mask(data, w, h, &m.dilate(ow.round().max(1.0) as i32), 0, 0, c.0);
            }
        }
        blend_mask(data, w, h, &m, 0, 0, style.color.0);
    }

    fn value(snap: &Snapshot, id: &str) -> Option<f64> {
        snap.get(id).map(|r| r.value)
    }

    fn widget(&mut self, w: &Widget, dir: &Path, snap: &Snapshot, hub: &SensorHub) -> Result<Option<Pixmap>, String> {
        let (pw, ph) = (w.w.round().max(1.0) as u32, w.h.round().max(1.0) as u32);
        let mut pm = Pixmap::new(pw, ph).ok_or("invalid size")?;
        let (fw, fh) = (pw as f32, ph as f32);
        match &w.kind {
            WidgetKind::Text { text, style } => {
                let s = expand(text, snap, self.locale);
                self.draw_text(&mut pm, style, &s);
            }
            WidgetKind::Sensor { sensor, decimals, show_unit, prefix, suffix, style } => {
                let (v, u) = format_value(snap.get(sensor), *decimals);
                let mut s = format!("{prefix}{v}");
                if *show_unit && !u.is_empty() {
                    if !u.starts_with('°') && u != "%" {
                        s.push(' ');
                    }
                    s += &u;
                }
                s += suffix;
                self.draw_text(&mut pm, style, &s);
            }
            WidgetKind::Clock { format, style } => {
                let s = fmt_time(format, self.locale);
                self.draw_text(&mut pm, style, &s);
            }
            WidgetKind::Gauge { sensor, range, start_angle, sweep, thickness, color, color_end, track, round_caps, show_value, decimals, show_unit, style } => {
                let v = Self::value(snap, sensor);
                let f = v.map(|v| ((v - range.min) / (range.max - range.min).max(1e-9)).clamp(0.0, 1.0) as f32).unwrap_or(0.0);
                let r = (fw.min(fh) - thickness) / 2.0;
                let stroke = Stroke { width: *thickness, line_cap: if *round_caps { LineCap::Round } else { LineCap::Butt }, ..Default::default() };
                if let Some(p) = arc(fw / 2.0, fh / 2.0, r, *start_angle, *sweep) {
                    pm.stroke_path(&p, &paint(*track), &stroke, Transform::identity(), None);
                }
                let c = color_end.map(|e| lerp_color(*color, e, f)).unwrap_or(*color);
                if let Some(p) = arc(fw / 2.0, fh / 2.0, r, *start_angle, *sweep * f) {
                    pm.stroke_path(&p, &paint(c), &stroke, Transform::identity(), None);
                }
                if *show_value {
                    let (val, u) = format_value(snap.get(sensor), *decimals);
                    let s = if *show_unit && !u.is_empty() { format!("{val}{}{u}", if u.starts_with('°') || u == "%" { "" } else { " " }) } else { val };
                    self.draw_text(&mut pm, style, &s);
                }
            }
            WidgetKind::Bar { sensor, range, vertical, color, color_end, track, radius } => {
                let v = Self::value(snap, sensor);
                let f = v.map(|v| ((v - range.min) / (range.max - range.min).max(1e-9)).clamp(0.0, 1.0) as f32).unwrap_or(0.0);
                if let Some(p) = rrect(0.0, 0.0, fw, fh, *radius) {
                    pm.fill_path(&p, &paint(*track), FillRule::Winding, Transform::identity(), None);
                }
                let c = color_end.map(|e| lerp_color(*color, e, f)).unwrap_or(*color);
                let p = if *vertical { rrect(0.0, fh * (1.0 - f), fw, fh * f, *radius) } else { rrect(0.0, 0.0, fw * f, fh, *radius) };
                if f > 0.0 {
                    if let Some(p) = p {
                        pm.fill_path(&p, &paint(c), FillRule::Winding, Transform::identity(), None);
                    }
                }
            }
            WidgetKind::Graph { sensor, range, seconds, color, fill, line_width, background } => {
                if background.0[3] > 0 {
                    pm.fill(sk(*background));
                }
                let n = (*seconds as usize).clamp(2, crate::sensors::HISTORY);
                let hist = hub.history(sensor, n);
                if hist.len() >= 2 {
                    let (lo, hi) = match range {
                        Some(r) => (r.min, r.max),
                        None => {
                            let lo = hist.iter().cloned().fold(f64::MAX, f64::min);
                            let hi = hist.iter().cloned().fold(f64::MIN, f64::max);
                            let pad = ((hi - lo) * 0.1).max(1.0);
                            ((lo - pad).max(if lo >= 0.0 { 0.0 } else { f64::MIN }), hi + pad)
                        }
                    };
                    let lw = *line_width;
                    let pt = |i: usize, v: f64| {
                        let x = (i + n - hist.len()) as f32 / (n - 1) as f32 * fw;
                        let y = lw / 2.0 + (1.0 - ((v - lo) / (hi - lo).max(1e-9)).clamp(0.0, 1.0) as f32) * (fh - lw);
                        (x, y)
                    };
                    let mut pb = PathBuilder::new();
                    for (i, v) in hist.iter().enumerate() {
                        let (x, y) = pt(i, *v);
                        if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
                    }
                    if let Some(line) = pb.clone().finish() {
                        if fill.0[3] > 0 {
                            let (x0, _) = pt(0, hist[0]);
                            pb.line_to(fw, fh);
                            pb.line_to(x0, fh);
                            pb.close();
                            if let Some(area) = pb.finish() {
                                pm.fill_path(&area, &paint(*fill), FillRule::Winding, Transform::identity(), None);
                            }
                        }
                        let st = Stroke { width: lw, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                        pm.stroke_path(&line, &paint(*color), &st, Transform::identity(), None);
                    }
                }
            }
            WidgetKind::Image { path, fit, radius } | WidgetKind::Media { path, fit, radius } => {
                if path.is_empty() {
                    return Ok(None);
                }
                let img = self.media.get(&resolve(dir, path), pw, ph, *fit)?;
                if let Some(img) = img {
                    if *radius > 0.5 {
                        let mut p = Paint::default();
                        p.anti_alias = true;
                        p.shader = Pattern::new(img.as_ref().as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, Transform::identity());
                        if let Some(rr) = rrect(0.0, 0.0, fw, fh, *radius) {
                            pm.fill_path(&rr, &p, FillRule::Winding, Transform::identity(), None);
                        }
                    } else {
                        pm.draw_pixmap(0, 0, img.as_ref().as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                    }
                }
            }
            WidgetKind::Shape { shape, fill, stroke, stroke_width, radius } => {
                let sw = if stroke.is_some() { *stroke_width } else { 0.0 };
                let inset = sw / 2.0;
                let path = match shape {
                    ShapeKind::Rect => rrect(inset, inset, fw - sw, fh - sw, *radius),
                    ShapeKind::Ellipse => Rect::from_xywh(inset, inset, (fw - sw).max(0.1), (fh - sw).max(0.1)).and_then(PathBuilder::from_oval),
                    ShapeKind::Line => {
                        let mut pb = PathBuilder::new();
                        pb.move_to(0.0, fh / 2.0);
                        pb.line_to(fw, fh / 2.0);
                        pb.finish()
                    }
                };
                if let Some(p) = path {
                    if let (Some(c), false) = (fill, *shape == ShapeKind::Line) {
                        pm.fill_path(&p, &paint(*c), FillRule::Winding, Transform::identity(), None);
                    }
                    let line_c = if *shape == ShapeKind::Line { stroke.or(*fill) } else { *stroke };
                    if let Some(c) = line_c {
                        let width = if *shape == ShapeKind::Line { stroke_width.max(fh.min(*stroke_width)) } else { sw };
                        let st = Stroke { width: width.max(0.5), line_cap: LineCap::Round, ..Default::default() };
                        pm.stroke_path(&p, &paint(c), &st, Transform::identity(), None);
                    }
                }
            }
        }
        Ok(Some(pm))
    }

    pub fn render(&mut self, theme: &Theme, dir: &Path, snap: &Snapshot, hub: &SensorHub) -> Pixmap {
        let (w, h) = (theme.width.max(1), theme.height.max(1));
        let mut canvas = Pixmap::new(w, h).unwrap();
        canvas.fill(tiny_skia::Color::BLACK);
        self.media.fps = theme.fps.clamp(1, 60);
        self.media.begin_frame();
        self.errors.clear();
        match &theme.background {
            Background::Color { color } => canvas.fill(sk(color.with_alpha(255))),
            Background::Gradient { from, to, angle } => {
                let a = angle.to_radians();
                let (dx, dy) = (a.sin(), a.cos());
                let half = (w.max(h) as f32) / 2.0;
                let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
                let mut p = Paint::default();
                if let Some(sh) = LinearGradient::new(
                    Point::from_xy(cx - dx * half, cy - dy * half),
                    Point::from_xy(cx + dx * half, cy + dy * half),
                    vec![GradientStop::new(0.0, sk(*from)), GradientStop::new(1.0, sk(*to))],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    p.shader = sh;
                    canvas.fill_rect(Rect::from_xywh(0.0, 0.0, w as f32, h as f32).unwrap(), &p, Transform::identity(), None);
                }
            }
            Background::Image { path, fit } | Background::Media { path, fit } => {
                if !path.is_empty() {
                    match self.media.get(&resolve(dir, path), w, h, *fit) {
                        Ok(Some(img)) => canvas.draw_pixmap(0, 0, img.as_ref().as_ref(), &PixmapPaint::default(), Transform::identity(), None),
                        Ok(None) => {}
                        Err(e) => {
                            self.errors.insert(0, e);
                        }
                    }
                }
            }
        }
        for wd in theme.widgets.iter().filter(|w| w.visible && w.opacity > 0.0) {
            match self.widget(wd, dir, snap, hub) {
                Ok(Some(pm)) => {
                    let rotated = wd.rotation.abs() > 0.01;
                    let (x, y) = if rotated { (wd.x, wd.y) } else { (wd.x.round(), wd.y.round()) };
                    let t = Transform::from_translate(x, y).pre_concat(Transform::from_rotate_at(wd.rotation, pm.width() as f32 / 2.0, pm.height() as f32 / 2.0));
                    let pp = PixmapPaint { opacity: wd.opacity.clamp(0.0, 1.0), quality: if rotated { FilterQuality::Bilinear } else { FilterQuality::Nearest }, ..Default::default() };
                    canvas.draw_pixmap(0, 0, pm.as_ref(), &pp, t, None);
                }
                Ok(None) => {}
                Err(e) => {
                    self.errors.insert(wd.id, e);
                }
            }
        }
        self.media.end_frame();
        canvas
    }
}

/// Encode an opaque premultiplied pixmap as baseline JPEG (4:2:0) for the panel.
pub fn encode_jpeg(pm: &Pixmap, quality: u8) -> Vec<u8> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let src = pm.data();
    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in src.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    let mut out = Vec::with_capacity(64 * 1024);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(10, 100));
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_0);
    let _ = enc.encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb);
    out
}
