//! Built-in themes installed on first run (in the UI language at that moment).
use crate::theme::*;

fn ts(size: f32, color: Color) -> TextStyle {
    TextStyle { size, color, ..Default::default() }
}

fn gauge(sensor: &str, color: Color) -> WidgetKind {
    WidgetKind::Gauge {
        sensor: sensor.into(),
        range: Range { min: 0.0, max: 100.0 },
        start_angle: -135.0,
        sweep: 270.0,
        thickness: 22.0,
        color,
        color_end: None,
        track: Color::rgba(255, 255, 255, 30),
        round_caps: true,
        show_value: false,
        decimals: 0,
        show_unit: true,
        style: ts(40.0, Color::WHITE),
    }
}

fn w(name: &str, x: f32, y: f32, ww: f32, h: f32, kind: WidgetKind) -> Widget {
    Widget { name: name.into(), x, y, w: ww, h, kind, ..Default::default() }
}

/// pick the English or Portuguese text
fn l<'a>(pt: bool, en: &'a str, ptxt: &'a str) -> &'a str {
    if pt { ptxt } else { en }
}

pub fn dashboard(pt: bool) -> Theme {
    let mut t = Theme { name: l(pt, "Sensors", "Sensores").into(), fps: 30, background: Background::Gradient { from: Color::rgba(8, 12, 24, 255), to: Color::rgba(2, 3, 8, 255), angle: 0.0 }, ..Default::default() };
    let cyan = Color::rgba(41, 211, 255, 255);
    let purple = Color::rgba(157, 107, 255, 255);
    let dim = Color::rgba(255, 255, 255, 190);
    t.add(w(l(pt, "Time", "Hora"), 160.0, 40.0, 400.0, 110.0, WidgetKind::Clock { format: "%H:%M".into(), style: TextStyle { size: 104.0, bold: true, ..ts(104.0, Color::WHITE) } }));
    t.add(w(l(pt, "Date", "Data"), 160.0, 140.0, 400.0, 40.0, WidgetKind::Clock { format: l(pt, "%a, %b %d", "%a, %d de %b").into(), style: ts(30.0, dim) }));
    for (i, (name, p, c)) in [("CPU", "cpu", cyan), ("GPU", "gpu", purple)].into_iter().enumerate() {
        let cx = 80.0 + i as f32 * 320.0;
        let mut g = w(&format!("{name} {}", l(pt, "usage", "uso")), cx, 200.0, 240.0, 240.0, gauge(&format!("{p}.usage"), c));
        if let WidgetKind::Gauge { color_end, .. } = &mut g.kind {
            *color_end = Some(Color::rgba(255, 80, 80, 255));
        }
        t.add(g);
        t.add(w(&format!("{name} {}", l(pt, "label", "rótulo")), cx, 250.0, 240.0, 40.0, WidgetKind::Text { text: name.into(), style: ts(30.0, dim) }));
        t.add(w(&format!("{name} temp"), cx, 285.0, 240.0, 90.0, WidgetKind::Sensor { sensor: format!("{p}.temp"), decimals: 0, show_unit: true, prefix: String::new(), suffix: String::new(), style: TextStyle { size: 76.0, bold: true, ..ts(76.0, Color::WHITE) } }));
        t.add(w(&format!("{name} %"), cx, 370.0, 240.0, 40.0, WidgetKind::Sensor { sensor: format!("{p}.usage"), decimals: 0, show_unit: true, prefix: String::new(), suffix: String::new(), style: ts(32.0, dim) }));
    }
    t.add(w(l(pt, "RAM label", "RAM rótulo"), 60.0, 510.0, 300.0, 36.0, WidgetKind::Text { text: "RAM".into(), style: TextStyle { align: Align::Left, ..ts(28.0, dim) } }));
    t.add(w(l(pt, "RAM value", "RAM valor"), 360.0, 510.0, 300.0, 36.0, WidgetKind::Text { text: "{mem.used:1} / {mem.total:0} GB".into(), style: TextStyle { align: Align::Right, ..ts(28.0, dim) } }));
    t.add(w(l(pt, "RAM bar", "RAM barra"), 60.0, 552.0, 600.0, 16.0, WidgetKind::Bar { sensor: "mem.usage".into(), range: Range::default(), vertical: false, color: cyan, color_end: None, track: Color::rgba(255, 255, 255, 30), radius: 8.0 }));
    t.add(w(l(pt, "CPU history", "CPU histórico"), 60.0, 590.0, 600.0, 80.0, WidgetKind::Graph { sensor: "cpu.usage".into(), range: Some(Range::default()), seconds: 120, color: cyan, fill: Color::rgba(41, 211, 255, 50), line_width: 3.0, background: Color::rgba(0, 0, 0, 0) }));
    t
}

pub fn clock(pt: bool) -> Theme {
    let mut t = Theme { name: l(pt, "Clock", "Relógio").into(), fps: 30, background: Background::Gradient { from: Color::rgba(20, 20, 40, 255), to: Color::rgba(60, 10, 60, 255), angle: 135.0 }, ..Default::default() };
    t.add(w(l(pt, "Ring", "Anel"), 60.0, 60.0, 600.0, 600.0, WidgetKind::Shape { shape: ShapeKind::Ellipse, fill: None, stroke: Some(Color::rgba(255, 255, 255, 40)), stroke_width: 6.0, radius: 0.0 }));
    t.add(w(l(pt, "Time", "Hora"), 110.0, 230.0, 500.0, 180.0, WidgetKind::Clock { format: "%H:%M".into(), style: TextStyle { font: "Rajdhani".into(), size: 190.0, shadow: Some(Shadow::default()), ..ts(190.0, Color::WHITE) } }));
    t.add(w(l(pt, "Seconds", "Segundos"), 260.0, 400.0, 200.0, 60.0, WidgetKind::Clock { format: "%S".into(), style: ts(48.0, Color::rgba(255, 255, 255, 170)) }));
    t.add(w(l(pt, "Date", "Data"), 110.0, 170.0, 500.0, 50.0, WidgetKind::Clock { format: l(pt, "%A, %B %d", "%A, %d de %B").into(), style: ts(32.0, Color::rgba(255, 255, 255, 200)) }));
    t.add(w(l(pt, "Temperatures", "Temperaturas"), 110.0, 500.0, 500.0, 50.0, WidgetKind::Text { text: "CPU {cpu.temp:u}   GPU {gpu.temp:u}".into(), style: ts(30.0, Color::rgba(255, 255, 255, 210)) }));
    t
}

pub fn minimal(pt: bool) -> Theme {
    let mut t = Theme { name: l(pt, "Minimal", "Mínimo").into(), fps: 30, background: Background::Color { color: Color::BLACK }, ..Default::default() };
    let red = Color::rgba(255, 70, 90, 255);
    t.add(w("CPU", 60.0, 120.0, 600.0, 60.0, WidgetKind::Text { text: "CPU".into(), style: TextStyle { font: "Rajdhani".into(), letter_spacing: 8.0, ..ts(48.0, red) } }));
    t.add(w("CPU temp", 60.0, 170.0, 600.0, 170.0, WidgetKind::Sensor { sensor: "cpu.temp".into(), decimals: 0, show_unit: true, prefix: String::new(), suffix: String::new(), style: TextStyle { font: "Rajdhani".into(), ..ts(180.0, Color::WHITE) } }));
    t.add(w(l(pt, "Divider", "Divisor"), 160.0, 358.0, 400.0, 4.0, WidgetKind::Shape { shape: ShapeKind::Rect, fill: Some(Color::rgba(255, 255, 255, 60)), stroke: None, stroke_width: 0.0, radius: 2.0 }));
    t.add(w("GPU", 60.0, 380.0, 600.0, 60.0, WidgetKind::Text { text: "GPU".into(), style: TextStyle { font: "Rajdhani".into(), letter_spacing: 8.0, ..ts(48.0, red) } }));
    t.add(w("GPU temp", 60.0, 430.0, 600.0, 170.0, WidgetKind::Sensor { sensor: "gpu.temp".into(), decimals: 0, show_unit: true, prefix: String::new(), suffix: String::new(), style: TextStyle { font: "Rajdhani".into(), ..ts(180.0, Color::WHITE) } }));
    t
}

pub fn all(pt: bool) -> Vec<Theme> {
    vec![dashboard(pt), clock(pt), minimal(pt)]
}
