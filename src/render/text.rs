//! Text rasterization with ab_glyph into alpha masks (cached glyphs), plus effects.

use crate::theme::{Align, TextStyle, VAlign};
use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont};
use std::collections::HashMap;
use std::sync::Arc;

pub const EMBEDDED: &[(&str, &[u8])] = &[
    ("Montserrat", include_bytes!("../../assets/fonts/Montserrat-Regular.ttf")),
    ("Rajdhani", include_bytes!("../../assets/fonts/Rajdhani-Medium.ttf")),
];

struct GlyphMask {
    w: usize,
    h: usize,
    left: i32,
    top: i32,
    data: Vec<u8>,
}

#[derive(Default)]
pub struct Fonts {
    fonts: HashMap<String, Option<FontArc>>,
    glyphs: HashMap<(String, GlyphId, u32), Arc<GlyphMask>>,
}

/// Alpha coverage canvas.
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

impl Mask {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, data: vec![0; w * h] }
    }
    fn max_at(&mut self, x: i32, y: i32, v: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            if v > self.data[i] {
                self.data[i] = v;
            }
        }
    }
    /// Separable box blur (approximates a gaussian with 2 passes).
    pub fn blur(&mut self, r: usize) {
        if r == 0 {
            return;
        }
        for _ in 0..2 {
            let mut tmp = vec![0u8; self.data.len()];
            for y in 0..self.h {
                let row = &self.data[y * self.w..(y + 1) * self.w];
                let mut acc: u32 = 0;
                let n = (2 * r + 1) as u32;
                for x in 0..(self.w + r) {
                    if x < self.w {
                        acc += row[x] as u32;
                    }
                    if x >= 2 * r + 1 {
                        acc -= row[x - 2 * r - 1] as u32;
                    }
                    if x >= r {
                        tmp[y * self.w + x - r] = (acc / n) as u8;
                    }
                }
            }
            for x in 0..self.w {
                let mut acc: u32 = 0;
                let n = (2 * r + 1) as u32;
                for y in 0..(self.h + r) {
                    if y < self.h {
                        acc += tmp[y * self.w + x] as u32;
                    }
                    if y >= 2 * r + 1 {
                        acc -= tmp[(y - 2 * r - 1) * self.w + x] as u32;
                    }
                    if y >= r {
                        self.data[(y - r) * self.w + x] = (acc / n) as u8;
                    }
                }
            }
        }
    }
    pub fn dilate(&self, r: i32) -> Mask {
        let mut o = Mask::new(self.w, self.h);
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let v = self.data[y as usize * self.w + x as usize];
                if v == 0 {
                    continue;
                }
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx * dx + dy * dy <= r * r + r {
                            o.max_at(x + dx, y + dy, v);
                        }
                    }
                }
            }
        }
        o
    }
}

impl Fonts {
    pub fn font(&mut self, name: &str) -> FontArc {
        if let Some(Some(f)) = self.fonts.get(name) {
            return f.clone();
        }
        if !self.fonts.contains_key(name) {
            let f = EMBEDDED
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .and_then(|(_, b)| FontArc::try_from_slice(b).ok())
                .or_else(|| std::fs::read(name).ok().and_then(|b| FontArc::try_from_vec(b).ok()));
            self.fonts.insert(name.to_string(), f);
        }
        match self.fonts.get(name) {
            Some(Some(f)) => f.clone(),
            _ => FontArc::try_from_slice(EMBEDDED[0].1).unwrap(),
        }
    }

    fn glyph(&mut self, fname: &str, font: &FontArc, id: GlyphId, size: f32) -> Option<Arc<GlyphMask>> {
        let key = (fname.to_string(), id, (size * 4.0) as u32);
        if let Some(g) = self.glyphs.get(&key) {
            return Some(g.clone());
        }
        if self.glyphs.len() > 4096 {
            self.glyphs.clear();
        }
        let g = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(0.0, 0.0));
        let og = font.outline_glyph(g)?;
        let b = og.px_bounds();
        let (w, h) = (b.width().ceil() as usize + 1, b.height().ceil() as usize + 1);
        let mut data = vec![0u8; w * h];
        og.draw(|x, y, c| {
            let (x, y) = (x as usize, y as usize);
            if x < w && y < h {
                data[y * w + x] = (c.clamp(0.0, 1.0) * 255.0) as u8;
            }
        });
        let gm = Arc::new(GlyphMask { w, h, left: b.min.x.floor() as i32, top: b.min.y.floor() as i32, data });
        self.glyphs.insert(key, gm.clone());
        Some(gm)
    }

    /// Width of one line in pixels.
    pub fn measure(&mut self, style: &TextStyle, line: &str) -> f32 {
        let font = self.font(&style.font);
        let sf = font.as_scaled(PxScale::from(style.size));
        let mut x = 0.0;
        let mut prev: Option<GlyphId> = None;
        for c in line.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            x += sf.h_advance(id) + style.letter_spacing;
            prev = Some(id);
        }
        (x - style.letter_spacing).max(0.0)
    }

    /// Render `text` (may contain \n) into a w x h coverage mask using style alignment.
    pub fn render(&mut self, style: &TextStyle, text: &str, w: usize, h: usize) -> Mask {
        let mut m = Mask::new(w, h);
        let font = self.font(&style.font);
        let size = style.size.max(1.0);
        let sf = font.as_scaled(PxScale::from(size));
        let line_h = (sf.ascent() - sf.descent() + sf.line_gap()) * style.line_height.max(0.5);
        let lines: Vec<&str> = text.split('\n').collect();
        let block_h = line_h * lines.len() as f32 - (line_h - (sf.ascent() - sf.descent()));
        let top = match style.valign {
            VAlign::Top => 0.0,
            VAlign::Middle => (h as f32 - block_h) / 2.0,
            VAlign::Bottom => h as f32 - block_h,
        };
        let bold = if style.bold { (size / 28.0).max(1.0).round() as i32 } else { 0 };
        for (li, line) in lines.iter().enumerate() {
            let lw = self.measure(style, line);
            let x0 = match style.align {
                Align::Left => 0.0,
                Align::Center => (w as f32 - lw) / 2.0,
                Align::Right => w as f32 - lw,
            };
            let baseline = top + sf.ascent() + li as f32 * line_h;
            let mut x = x0;
            let mut prev: Option<GlyphId> = None;
            for c in line.chars() {
                let id = sf.glyph_id(c);
                if let Some(p) = prev {
                    x += sf.kern(p, id);
                }
                if let Some(g) = self.glyph(&style.font, &font, id, size) {
                    let gx = x.round() as i32 + g.left;
                    let gy = baseline.round() as i32 + g.top;
                    for yy in 0..g.h {
                        for xx in 0..g.w {
                            let v = g.data[yy * g.w + xx];
                            if v == 0 {
                                continue;
                            }
                            for b in 0..=bold {
                                m.max_at(gx + xx as i32 + b, gy + yy as i32, v);
                            }
                        }
                    }
                }
                x += sf.h_advance(id) + style.letter_spacing;
                prev = Some(id);
            }
        }
        m
    }
}

/// src-over blend of a coverage mask with `color` into a premultiplied RGBA buffer.
pub fn blend_mask(dst: &mut [u8], dw: usize, dh: usize, m: &Mask, ox: i32, oy: i32, color: [u8; 4]) {
    let ca = color[3] as u32;
    if ca == 0 {
        return;
    }
    for y in 0..m.h as i32 {
        let ty = y + oy;
        if ty < 0 || ty >= dh as i32 {
            continue;
        }
        for x in 0..m.w as i32 {
            let tx = x + ox;
            if tx < 0 || tx >= dw as i32 {
                continue;
            }
            let cov = m.data[y as usize * m.w + x as usize] as u32;
            if cov == 0 {
                continue;
            }
            let a = cov * ca / 255; // src alpha
            let i = (ty as usize * dw + tx as usize) * 4;
            let inv = 255 - a;
            for k in 0..3 {
                let s = color[k] as u32 * a / 255;
                dst[i + k] = (s + dst[i + k] as u32 * inv / 255) as u8;
            }
            dst[i + 3] = (a + dst[i + 3] as u32 * inv / 255) as u8;
        }
    }
}
