//! Visual editor canvas: selection, move with smart guides, resize/rotate handles, marquee, zoom/pan.

use crate::i18n::t as tr;
use crate::theme::{Theme, Widget};
use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, Ui, Vec2};

const ACCENT: Color32 = Color32::from_rgb(41, 170, 255);
const GUIDE: Color32 = Color32::from_rgb(255, 60, 200);
const HANDLE_R: f32 = 5.0;

#[derive(Clone)]
pub enum Drag {
    Move { start: Pos2, orig: Vec<(u64, f32, f32)> },
    Resize { id: u64, handle: usize, orig: Widget, start: Pos2 },
    Rotate { id: u64, center: Pos2, orig: f32, start_ang: f32 },
    Marquee { start: Pos2, cur: Pos2, base: Vec<u64> },
    Pan { last: Pos2 },
}

pub enum Action {
    Front,
    Back,
    Forward,
    Backward,
    Duplicate,
    Delete,
    Lock,
    Copy,
    Paste(Pos2),
}

pub struct Canvas {
    pub drag: Option<Drag>,
    pub zoom: f32,
    pub pan: Vec2,
    pub grid: bool,
    pub snap: bool,
    pub guides_on: bool,
    guides: Vec<(bool, f32)>,
    pub hover: Option<Pos2>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self { drag: None, zoom: 1.0, pan: Vec2::ZERO, grid: false, snap: true, guides_on: true, guides: vec![], hover: None }
    }
}

fn rot(v: Vec2, deg: f32) -> Vec2 {
    let (s, c) = deg.to_radians().sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}
fn center(w: &Widget) -> Pos2 {
    pos2(w.x + w.w / 2.0, w.y + w.h / 2.0)
}
fn local(w: &Widget, p: Pos2) -> Vec2 {
    rot(p - center(w), -w.rotation)
}
fn contains(w: &Widget, p: Pos2) -> bool {
    let l = local(w, p);
    l.x.abs() <= w.w / 2.0 && l.y.abs() <= w.h / 2.0
}
fn corners(w: &Widget) -> [Pos2; 4] {
    let c = center(w);
    let (hw, hh) = (w.w / 2.0, w.h / 2.0);
    [vec2(-hw, -hh), vec2(hw, -hh), vec2(hw, hh), vec2(-hw, hh)].map(|v| c + rot(v, w.rotation))
}
fn aabb(w: &Widget) -> Rect {
    Rect::from_points(&corners(w))
}
const HANDLES: [(f32, f32); 8] = [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];
fn handle_pos(w: &Widget, i: usize) -> Pos2 {
    let (hx, hy) = HANDLES[i];
    center(w) + rot(vec2(hx * w.w / 2.0, hy * w.h / 2.0), w.rotation)
}
fn rot_handle(w: &Widget, s: f32) -> Pos2 {
    center(w) + rot(vec2(0.0, -w.h / 2.0 - 26.0 / s), w.rotation)
}
fn handle_cursor(i: usize, deg: f32) -> CursorIcon {
    let a = ((match i { 0 | 4 => 45.0, 1 | 5 => 90.0, 2 | 6 => 135.0, _ => 0.0 }) + deg).rem_euclid(180.0);
    match ((a + 22.5) / 45.0) as i32 % 4 {
        0 => CursorIcon::ResizeHorizontal,
        1 => CursorIcon::ResizeNwSe,
        2 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNeSw,
    }
}

pub struct Out {
    pub changed: bool,
    pub action: Option<Action>,
    pub drop_at: Option<Pos2>,
}

impl Canvas {
    pub fn ui(&mut self, ui: &mut Ui, tex: Option<&TextureHandle>, t: &mut Theme, sel: &mut Vec<u64>, grid: f32) -> Out {
        let mut out = Out { changed: false, action: None, drop_at: None };
        let avail = ui.available_rect_before_wrap();
        let (cw, chh) = (t.width as f32, t.height as f32);
        let fit = ((avail.width() - 40.0) / cw).min((avail.height() - 40.0) / chh).max(0.05);
        let s = fit * self.zoom;
        let cr = Rect::from_center_size(avail.center() + self.pan, vec2(cw * s, chh * s));
        let resp = ui.allocate_rect(avail, Sense::click_and_drag());
        let painter = ui.painter_at(avail);
        let to_s = |p: Pos2| cr.min + p.to_vec2() * s;
        let to_c = |p: Pos2| pos2((p.x - cr.min.x) / s, (p.y - cr.min.y) / s);

        // zoom (ctrl + wheel) around the pointer
        if resp.hovered() {
            let (scroll, ctrl) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.command));
            if ctrl && scroll != 0.0 {
                let old = self.zoom;
                self.zoom = (self.zoom * (1.0 + scroll * 0.0015)).clamp(0.25, 8.0);
                if let Some(p) = resp.hover_pos() {
                    let k = self.zoom / old;
                    let c = avail.center() + self.pan;
                    self.pan += (p - c) * (1.0 - k);
                }
            }
        }

        // background
        painter.rect_filled(avail, 0.0, Color32::from_gray(22));
        painter.rect_filled(cr.expand(1.0), 2.0, Color32::from_gray(8));
        if let Some(tex) = tex {
            painter.image(tex.id(), cr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        if self.grid && grid >= 2.0 {
            let st = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
            let mut x = grid;
            while x < cw {
                painter.line_segment([to_s(pos2(x, 0.0)), to_s(pos2(x, chh))], st);
                x += grid;
            }
            let mut y = grid;
            while y < chh {
                painter.line_segment([to_s(pos2(0.0, y)), to_s(pos2(cw, y))], st);
                y += grid;
            }
        }
        painter.rect_stroke(cr, 0.0, Stroke::new(1.0_f32, Color32::from_gray(70)));

        let pointer = resp.hover_pos().or(resp.interact_pointer_pos());
        self.hover = pointer.map(to_c);
        let shift = ui.input(|i| i.modifiers.shift);
        let single = if sel.len() == 1 { t.get(sel[0]).filter(|w| !w.locked).cloned() } else { None };

        // cursor feedback
        if self.drag.is_none() {
            if let (Some(p), Some(w)) = (pointer, &single) {
                if p.distance(to_s(rot_handle(w, s))) <= HANDLE_R + 3.0 {
                    ui.ctx().set_cursor_icon(CursorIcon::Alias);
                } else if let Some(i) = (0..8).find(|&i| p.distance(to_s(handle_pos(w, i))) <= HANDLE_R + 3.0) {
                    ui.ctx().set_cursor_icon(handle_cursor(i, w.rotation));
                } else if contains(w, to_c(p)) {
                    ui.ctx().set_cursor_icon(CursorIcon::Move);
                }
            }
        }

        // press: decide what we are dragging
        let middle = ui.input(|i| i.pointer.middle_down());
        if resp.drag_started() {
            let p = resp.interact_pointer_pos().unwrap_or_default();
            let pc = to_c(p);
            self.drag = if middle {
                Some(Drag::Pan { last: p })
            } else if let Some(w) = single.as_ref().filter(|w| p.distance(to_s(rot_handle(w, s))) <= HANDLE_R + 3.0) {
                let c = to_s(center(w));
                Some(Drag::Rotate { id: w.id, center: c, orig: w.rotation, start_ang: (p - c).angle().to_degrees() })
            } else if let Some((w, i)) = single.as_ref().and_then(|w| (0..8).find(|&i| p.distance(to_s(handle_pos(w, i))) <= HANDLE_R + 3.0).map(|i| (w, i))) {
                Some(Drag::Resize { id: w.id, handle: i, orig: w.clone(), start: pc })
            } else if let Some(hit) = t.widgets.iter().rev().find(|w| w.visible && !w.locked && contains(w, pc)).map(|w| w.id) {
                if !sel.contains(&hit) {
                    if !shift {
                        sel.clear();
                    }
                    sel.push(hit);
                }
                let orig = t.widgets.iter().filter(|w| sel.contains(&w.id) && !w.locked).map(|w| (w.id, w.x, w.y)).collect();
                Some(Drag::Move { start: pc, orig })
            } else {
                let base = if shift { sel.clone() } else { vec![] };
                Some(Drag::Marquee { start: p, cur: p, base })
            };
        }

        // click without drag: select / deselect
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let pc = to_c(p);
                match t.widgets.iter().rev().find(|w| w.visible && !w.locked && contains(w, pc)).map(|w| w.id) {
                    Some(id) if shift => {
                        if let Some(i) = sel.iter().position(|&x| x == id) { sel.remove(i); } else { sel.push(id); }
                    }
                    Some(id) => *sel = vec![id],
                    None if !shift => sel.clear(),
                    None => {}
                }
            }
        }

        // dragging
        self.guides.clear();
        if resp.dragged() {
            let p = resp.interact_pointer_pos().unwrap_or_default();
            let pc = to_c(p);
            let thr = 6.0 / s;
            match self.drag.clone() {
                Some(Drag::Pan { last }) => {
                    self.pan += p - last;
                    self.drag = Some(Drag::Pan { last: p });
                }
                Some(Drag::Move { start, orig }) => {
                    let mut d = pc - start;
                    // bounding box of the moving set at the original position
                    let moving: Vec<Widget> = orig.iter().filter_map(|(id, x, y)| t.get(*id).map(|w| Widget { x: *x, y: *y, ..w.clone() })).collect();
                    if let Some(bb) = moving.iter().map(aabb).reduce(|a, b| a.union(b)) {
                        let ids: Vec<u64> = orig.iter().map(|o| o.0).collect();
                        let others: Vec<Rect> = t.widgets.iter().filter(|w| w.visible && !ids.contains(&w.id)).map(aabb).collect();
                        let mut tx = vec![0.0, cw / 2.0, cw];
                        let mut ty = vec![0.0, chh / 2.0, chh];
                        for r in &others {
                            tx.extend([r.left(), r.center().x, r.right()]);
                            ty.extend([r.top(), r.center().y, r.bottom()]);
                        }
                        let mut snapped = (false, false);
                        if self.guides_on && !ui.input(|i| i.modifiers.alt) {
                            let b = bb.translate(d);
                            if let Some((off, at)) = best(&[b.left(), b.center().x, b.right()], &tx, thr) {
                                d.x += off;
                                self.guides.push((true, at));
                                snapped.0 = true;
                            }
                            if let Some((off, at)) = best(&[b.top(), b.center().y, b.bottom()], &ty, thr) {
                                d.y += off;
                                self.guides.push((false, at));
                                snapped.1 = true;
                            }
                        }
                        if self.snap && grid >= 2.0 {
                            if !snapped.0 { d.x = ((bb.left() + d.x) / grid).round() * grid - bb.left(); }
                            if !snapped.1 { d.y = ((bb.top() + d.y) / grid).round() * grid - bb.top(); }
                        }
                    }
                    for (id, x, y) in &orig {
                        if let Some(w) = t.get_mut(*id) {
                            w.x = (x + d.x).round();
                            w.y = (y + d.y).round();
                        }
                    }
                    out.changed = true;
                }
                Some(Drag::Resize { id, handle, orig, start }) => {
                    let dl = rot(pc - start, -orig.rotation);
                    let (hx, hy) = HANDLES[handle];
                    let (mut l, mut r, mut tp, mut b) = (-orig.w / 2.0, orig.w / 2.0, -orig.h / 2.0, orig.h / 2.0);
                    if hx < 0.0 { l += dl.x }
                    if hx > 0.0 { r += dl.x }
                    if hy < 0.0 { tp += dl.y }
                    if hy > 0.0 { b += dl.y }
                    if shift && hx != 0.0 && hy != 0.0 {
                        // keep aspect ratio
                        let ar = orig.w / orig.h.max(1.0);
                        let (nw, nh) = (r - l, b - tp);
                        if nw / ar > nh { let h2 = nw / ar; if hy < 0.0 { tp = b - h2 } else { b = tp + h2 } } else { let w2 = nh * ar; if hx < 0.0 { l = r - w2 } else { r = l + w2 } }
                    }
                    if self.snap && grid >= 2.0 && orig.rotation.abs() < 0.01 {
                        let (ox, oy) = (orig.x + orig.w / 2.0, orig.y + orig.h / 2.0);
                        let g = |v: f32, o: f32| ((v + o) / grid).round() * grid - o;
                        if hx < 0.0 { l = g(l, ox) }
                        if hx > 0.0 { r = g(r, ox) }
                        if hy < 0.0 { tp = g(tp, oy) }
                        if hy > 0.0 { b = g(b, oy) }
                    }
                    let (nw, nh) = ((r - l).max(4.0), (b - tp).max(4.0));
                    let c = center(&orig) + rot(vec2((l + r) / 2.0, (tp + b) / 2.0), orig.rotation);
                    if let Some(w) = t.get_mut(id) {
                        w.w = nw.round();
                        w.h = nh.round();
                        w.x = (c.x - w.w / 2.0).round();
                        w.y = (c.y - w.h / 2.0).round();
                    }
                    out.changed = true;
                }
                Some(Drag::Rotate { id, center: c, orig, start_ang }) => {
                    let mut a = orig + (p - c).angle().to_degrees() - start_ang;
                    if shift { a = (a / 15.0).round() * 15.0 }
                    a = (a + 180.0).rem_euclid(360.0) - 180.0;
                    if let Some(w) = t.get_mut(id) {
                        w.rotation = (a * 10.0).round() / 10.0;
                    }
                    out.changed = true;
                }
                Some(Drag::Marquee { start, base, .. }) => {
                    let r = Rect::from_two_pos(to_c(start), pc);
                    *sel = base.clone();
                    for w in t.widgets.iter().filter(|w| w.visible && !w.locked && r.intersects(aabb(w))) {
                        if !sel.contains(&w.id) { sel.push(w.id); }
                    }
                    self.drag = Some(Drag::Marquee { start, cur: p, base });
                }
                None => {}
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }

        // overlays: outlines, selection, handles
        let hover_id = if self.drag.is_none() { pointer.map(to_c).and_then(|pc| t.widgets.iter().rev().find(|w| w.visible && contains(w, pc)).map(|w| w.id)) } else { None };
        for w in t.widgets.iter().filter(|w| w.visible) {
            let selected = sel.contains(&w.id);
            if selected || Some(w.id) == hover_id {
                let pts: Vec<Pos2> = corners(w).iter().map(|&c| to_s(c)).collect();
                let col = if selected { ACCENT } else { Color32::from_rgba_unmultiplied(41, 170, 255, 110) };
                painter.add(Shape::closed_line(pts, Stroke::new(if selected { 1.5_f32 } else { 1.0 }, col)));
                if w.locked && selected {
                    painter.text(to_s(corners(w)[0]) + vec2(2.0, -2.0), egui::Align2::LEFT_BOTTOM, "🔒", egui::FontId::proportional(12.0), ACCENT);
                }
            }
        }
        if let Some(w) = &single {
            let rh = to_s(rot_handle(w, s));
            painter.line_segment([to_s(center(w) + rot(vec2(0.0, -w.h / 2.0), w.rotation)), rh], Stroke::new(1.0_f32, ACCENT));
            painter.circle(rh, HANDLE_R, Color32::WHITE, Stroke::new(1.5_f32, ACCENT));
            for i in 0..8 {
                let hp = to_s(handle_pos(w, i));
                painter.rect(Rect::from_center_size(hp, vec2(HANDLE_R * 2.0, HANDLE_R * 2.0)), 1.0, Color32::WHITE, Stroke::new(1.5_f32, ACCENT));
            }
            if self.drag.is_some() {
                painter.text(to_s(pos2(w.x, w.y + w.h)) + vec2(0.0, 6.0), egui::Align2::LEFT_TOP, format!("{:.0},{:.0}  {:.0}×{:.0}  {:.0}°", w.x, w.y, w.w, w.h, w.rotation), egui::FontId::monospace(11.0), Color32::WHITE);
            }
        }
        for (vertical, at) in &self.guides {
            let st = Stroke::new(1.0_f32, GUIDE);
            if *vertical {
                painter.line_segment([to_s(pos2(*at, -2000.0)).max(avail.min), to_s(pos2(*at, 4000.0)).min(avail.max)], st);
            } else {
                painter.line_segment([to_s(pos2(-2000.0, *at)).max(avail.min), to_s(pos2(4000.0, *at)).min(avail.max)], st);
            }
        }
        if let Some(Drag::Marquee { start, cur, .. }) = &self.drag {
            let r = Rect::from_two_pos(*start, *cur);
            painter.rect(r, 0.0, Color32::from_rgba_unmultiplied(41, 170, 255, 30), Stroke::new(1.0_f32, ACCENT));
        }

        // right-click menu
        let at = pointer.map(to_c).unwrap_or(pos2(cw / 2.0, chh / 2.0));
        resp.context_menu(|ui| {
            if !sel.is_empty() {
                if ui.button(tr("⬆ Bring to front")).clicked() { out.action = Some(Action::Front); ui.close_menu(); }
                if ui.button(tr("↑ Bring forward")).clicked() { out.action = Some(Action::Forward); ui.close_menu(); }
                if ui.button(tr("↓ Send backward")).clicked() { out.action = Some(Action::Backward); ui.close_menu(); }
                if ui.button(tr("⬇ Send to back")).clicked() { out.action = Some(Action::Back); ui.close_menu(); }
                ui.separator();
                if ui.button(tr("🗐 Duplicate  (Ctrl+D)")).clicked() { out.action = Some(Action::Duplicate); ui.close_menu(); }
                if ui.button(tr("📋 Copy  (Ctrl+C)")).clicked() { out.action = Some(Action::Copy); ui.close_menu(); }
                if ui.button(tr("🔒 Lock/unlock")).clicked() { out.action = Some(Action::Lock); ui.close_menu(); }
                if ui.button(tr("🗑 Delete  (Del)")).clicked() { out.action = Some(Action::Delete); ui.close_menu(); }
            }
            if ui.button(tr("📥 Paste here  (Ctrl+V)")).clicked() { out.action = Some(Action::Paste(at)); ui.close_menu(); }
        });

        // files dropped on the canvas
        if ui.input(|i| !i.raw.dropped_files.is_empty()) {
            out.drop_at = Some(pointer.filter(|p| cr.contains(*p)).map(to_c).unwrap_or(pos2(cw / 2.0, chh / 2.0)));
        }
        out
    }
}

/// Smallest offset that aligns one of `edges` to one of `targets` within `thr`.
fn best(edges: &[f32], targets: &[f32], thr: f32) -> Option<(f32, f32)> {
    let mut b: Option<(f32, f32)> = None;
    for &e in edges {
        for &t in targets {
            let d = t - e;
            if d.abs() <= thr && b.map_or(true, |(bd, _)| d.abs() < bd.abs()) {
                b = Some((d, t));
            }
        }
    }
    b
}
