//! Theme model (serialized as JSON in <config>/themes/<id>/theme.json, media copied alongside).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Color(pub [u8; 4]);

impl Color {
    pub const WHITE: Color = Color([255, 255, 255, 255]);
    pub const BLACK: Color = Color([0, 0, 0, 255]);
    pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color([r, g, b, a])
    }
    pub fn with_alpha(self, a: u8) -> Self {
        Color([self.0[0], self.0[1], self.0[2], a])
    }
    pub fn hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        let p = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
        match s.len() {
            6 => Some(Color([p(0)?, p(2)?, p(4)?, 255])),
            8 => Some(Color([p(0)?, p(2)?, p(4)?, p(6)?])),
            _ => None,
        }
    }
}
impl From<String> for Color {
    fn from(s: String) -> Self {
        Color::hex(&s).unwrap_or(Color::WHITE)
    }
}
impl From<Color> for String {
    fn from(c: Color) -> String {
        let [r, g, b, a] = c.0;
        if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VAlign {
    Top,
    #[default]
    Middle,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shadow {
    pub color: Color,
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
}
impl Default for Shadow {
    fn default() -> Self {
        Self { color: Color::rgba(0, 0, 0, 160), dx: 2.0, dy: 2.0, blur: 3.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    /// "Montserrat", "Rajdhani" (embedded) or a path to a .ttf/.otf file
    pub font: String,
    pub size: f32,
    pub color: Color,
    pub align: Align,
    pub valign: VAlign,
    pub letter_spacing: f32,
    pub line_height: f32,
    pub bold: bool,
    pub shadow: Option<Shadow>,
    pub outline: Option<(Color, f32)>,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self { font: "Montserrat".into(), size: 40.0, color: Color::WHITE, align: Align::Center, valign: VAlign::Middle, letter_spacing: 0.0, line_height: 1.15, bold: false, shadow: None, outline: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShapeKind {
    #[default]
    Rect,
    Ellipse,
    Line,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}
impl Default for Range {
    fn default() -> Self {
        Self { min: 0.0, max: 100.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum WidgetKind {
    /// Free text. Supports placeholders: {cpu.temp}, {cpu.temp:1} (decimals), {time:%H:%M}
    Text { text: String, style: TextStyle },
    Sensor {
        sensor: String,
        decimals: u8,
        show_unit: bool,
        prefix: String,
        suffix: String,
        style: TextStyle,
    },
    Clock { format: String, style: TextStyle },
    Gauge {
        sensor: String,
        range: Range,
        start_angle: f32,
        sweep: f32,
        thickness: f32,
        color: Color,
        color_end: Option<Color>,
        track: Color,
        round_caps: bool,
        show_value: bool,
        decimals: u8,
        show_unit: bool,
        style: TextStyle,
    },
    Bar {
        sensor: String,
        range: Range,
        vertical: bool,
        color: Color,
        color_end: Option<Color>,
        track: Color,
        radius: f32,
    },
    Graph {
        sensor: String,
        range: Option<Range>,
        seconds: u32,
        color: Color,
        fill: Color,
        line_width: f32,
        background: Color,
    },
    Image { path: String, fit: Fit, radius: f32 },
    /// Animated GIF / video (video needs ffmpeg)
    Media { path: String, fit: Fit, radius: f32 },
    Shape { shape: ShapeKind, fill: Option<Color>, stroke: Option<Color>, stroke_width: f32, radius: f32 },
}

impl WidgetKind {
    pub fn type_name(&self) -> &'static str {
        match self {
            WidgetKind::Text { .. } => "Text",
            WidgetKind::Sensor { .. } => "Sensor",
            WidgetKind::Clock { .. } => "Clock",
            WidgetKind::Gauge { .. } => "Gauge",
            WidgetKind::Bar { .. } => "Bar",
            WidgetKind::Graph { .. } => "Graph",
            WidgetKind::Image { .. } => "Image",
            WidgetKind::Media { .. } => "GIF/Video",
            WidgetKind::Shape { .. } => "Shape",
        }
    }
    pub fn sensor(&self) -> Option<&str> {
        match self {
            WidgetKind::Sensor { sensor, .. } | WidgetKind::Gauge { sensor, .. } | WidgetKind::Bar { sensor, .. } | WidgetKind::Graph { sensor, .. } => Some(sensor),
            _ => None,
        }
    }
    pub fn style_mut(&mut self) -> Option<&mut TextStyle> {
        match self {
            WidgetKind::Text { style, .. } | WidgetKind::Sensor { style, .. } | WidgetKind::Clock { style, .. } | WidgetKind::Gauge { style, .. } => Some(style),
            _ => None,
        }
    }
    pub fn media_path(&self) -> Option<&str> {
        match self {
            WidgetKind::Image { path, .. } | WidgetKind::Media { path, .. } => Some(path),
            _ => None,
        }
    }
    /// Needs continuous rendering (everything else only changes with sensors/clock/edits).
    pub fn is_animated(&self) -> bool {
        matches!(self, WidgetKind::Media { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget {
    pub id: u64,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    pub kind: WidgetKind,
}

impl Default for Widget {
    fn default() -> Self {
        Self { id: 0, name: String::new(), x: 0.0, y: 0.0, w: 100.0, h: 50.0, rotation: 0.0, opacity: 1.0, visible: true, locked: false, kind: WidgetKind::Text { text: "Text".into(), style: TextStyle::default() } }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Background {
    Color { color: Color },
    Gradient { from: Color, to: Color, angle: f32 },
    Image { path: String, fit: Fit },
    Media { path: String, fit: Fit },
}
impl Default for Background {
    fn default() -> Self {
        Background::Color { color: Color::rgba(5, 7, 13, 255) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub format: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// frames per second when something animates (video/GIF/graphs)
    pub fps: u32,
    pub background: Background,
    pub widgets: Vec<Widget>,
    pub next_id: u64,
}

impl Default for Theme {
    fn default() -> Self {
        Self { format: 1, name: "New theme".into(), width: 720, height: 720, fps: 30, background: Background::default(), widgets: vec![], next_id: 1 }
    }
}

impl Theme {
    pub fn add(&mut self, mut w: Widget) -> u64 {
        w.id = self.next_id;
        self.next_id += 1;
        if w.name.is_empty() {
            w.name = format!("{} {}", crate::i18n::t(w.kind.type_name()), w.id);
        }
        self.widgets.push(w);
        self.next_id - 1
    }
    pub fn get(&self, id: u64) -> Option<&Widget> {
        self.widgets.iter().find(|w| w.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }
    pub fn animated(&self) -> bool {
        matches!(self.background, Background::Media { .. }) || self.widgets.iter().any(|w| w.visible && w.kind.is_animated())
    }
    /// all media paths referenced by the theme
    pub fn media_paths(&self) -> Vec<String> {
        let mut v: Vec<String> = self.widgets.iter().filter_map(|w| w.kind.media_path().map(String::from)).collect();
        match &self.background {
            Background::Image { path, .. } | Background::Media { path, .. } => v.push(path.clone()),
            _ => {}
        }
        v
    }
}

/// Resolve a media path stored in a theme: relative paths live inside the theme folder.
pub fn resolve(theme_dir: &Path, p: &str) -> PathBuf {
    let pb = PathBuf::from(p);
    if pb.is_absolute() { pb } else { theme_dir.join(pb) }
}

pub fn is_video(p: &str) -> bool {
    let l = p.to_ascii_lowercase();
    [".mp4", ".mkv", ".webm", ".mov", ".avi", ".m4v", ".flv", ".wmv", ".ts", ".mpg", ".mpeg"].iter().any(|e| l.ends_with(e))
}
pub fn is_gif(p: &str) -> bool {
    p.to_ascii_lowercase().ends_with(".gif")
}
