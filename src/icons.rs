//! Small vector icons, drawn in widget units.

use crate::data::Sky;
use crate::draw::{rrect_path, Canvas};
use crate::theme::Rgba;
use tiny_skia::*;

fn tri(c: &mut Canvas, pts: [(f32, f32); 3], col: Rgba) {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    pb.line_to(pts[1].0, pts[1].1);
    pb.line_to(pts[2].0, pts[2].1);
    pb.close();
    if let Some(p) = pb.finish() {
        c.fill(&p, col);
        // A thin stroke in the same colour rounds the corners a little.
        c.stroke(&p, 1.2, col);
    }
}

/// Play triangle, centred on (x, y), `s` tall.
pub fn play(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let h = s / 2.0;
    tri(c, [(x - h * 0.75, y - h), (x - h * 0.75, y + h), (x + h * 1.0, y)], col);
}

pub fn pause(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let w = s * 0.28;
    c.rrect(x - s * 0.36, y - s / 2.0, w, s, w * 0.35, col);
    c.rrect(x + s * 0.36 - w, y - s / 2.0, w, s, w * 0.35, col);
}

pub fn next(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let h = s / 2.0;
    tri(c, [(x - h, y - h * 0.8), (x - h, y + h * 0.8), (x + h * 0.25, y)], col);
    tri(c, [(x - h * 0.05, y - h * 0.8), (x - h * 0.05, y + h * 0.8), (x + h * 1.2, y)], col);
}

pub fn prev(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let h = s / 2.0;
    tri(c, [(x + h, y - h * 0.8), (x + h, y + h * 0.8), (x - h * 0.25, y)], col);
    tri(c, [(x + h * 0.05, y - h * 0.8), (x + h * 0.05, y + h * 0.8), (x - h * 1.2, y)], col);
}

pub fn chevron(c: &mut Canvas, x: f32, y: f32, s: f32, left: bool, col: Rgba) {
    let d = if left { 1.0 } else { -1.0 };
    let mut pb = PathBuilder::new();
    pb.move_to(x + d * s * 0.22, y - s * 0.4);
    pb.line_to(x - d * s * 0.22, y);
    pb.line_to(x + d * s * 0.22, y + s * 0.4);
    if let Some(p) = pb.finish() {
        c.stroke(&p, 2.0, col);
    }
}

/// A musical note.
pub fn note(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let r = s * 0.17;
    c.circle(x - s * 0.18, y + s * 0.3, r, col);
    c.circle(x + s * 0.3, y + s * 0.2, r, col);
    c.line(x - s * 0.18 + r * 0.85, y + s * 0.3, x - s * 0.18 + r * 0.85, y - s * 0.32, s * 0.08, col);
    c.line(x + s * 0.3 + r * 0.85, y + s * 0.2, x + s * 0.3 + r * 0.85, y - s * 0.42, s * 0.08, col);
    let mut pb = PathBuilder::new();
    let (ax, bx) = (x - s * 0.18 + r * 0.85, x + s * 0.3 + r * 0.85);
    pb.move_to(ax, y - s * 0.32);
    pb.line_to(bx, y - s * 0.42);
    pb.line_to(bx, y - s * 0.27);
    pb.line_to(ax, y - s * 0.17);
    pb.close();
    if let Some(p) = pb.finish() {
        c.fill(&p, col);
    }
}

pub fn pencil(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let a = -std::f32::consts::FRAC_PI_4;
    let (ca, sa) = (a.cos(), a.sin());
    let rot = |px: f32, py: f32| (x + px * ca - py * sa, y + px * sa + py * ca);
    let w = s * 0.11;
    let mut pb = PathBuilder::new();
    let pts = [rot(-s * 0.42, -w), rot(s * 0.28, -w), rot(s * 0.48, 0.0), rot(s * 0.28, w), rot(-s * 0.42, w)];
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    if let Some(p) = pb.finish() {
        c.fill(&p, col);
    }
}

pub fn pin(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let r = s * 0.3;
    let cy = y - s * 0.12;
    let mut pb = PathBuilder::new();
    pb.move_to(x, y + s * 0.48);
    pb.line_to(x - r * 0.95, cy + r * 0.3);
    pb.line_to(x + r * 0.95, cy + r * 0.3);
    pb.close();
    if let Some(p) = pb.finish() {
        c.fill(&p, col);
    }
    c.circle(x, cy, r, col);
    // Punch the hole.
    if let Some(p) = PathBuilder::from_circle(x, cy, r * 0.4) {
        let t = c.t();
        let mut pt = Paint::default();
        pt.blend_mode = BlendMode::DestinationOut;
        pt.anti_alias = true;
        pt.set_color_rgba8(0, 0, 0, 200);
        c.pix.fill_path(&p, &pt, FillRule::Winding, t, None);
    }
}

pub fn refresh(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    let r = s * 0.36;
    c.arc(x, y, r, -1.2, 5.0, s * 0.11, col);
    let a = -1.2f32;
    let (ex, ey) = (x + r * a.cos(), y + r * a.sin());
    tri(c, [(ex - s * 0.05, ey - s * 0.2), (ex + s * 0.22, ey + s * 0.02), (ex - s * 0.12, ey + s * 0.14)], col);
}

// ----- weather -----

const SUN: Rgba = [255, 196, 48, 255];
const DROP: Rgba = [90, 170, 255, 255];
const BOLT: Rgba = [255, 205, 60, 255];

fn cloud_shape(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    // Several overlapping round shapes, all in one solid colour.
    c.circle(x - s * 0.17, y + s * 0.02, s * 0.2, col);
    c.circle(x + s * 0.06, y - s * 0.08, s * 0.26, col);
    c.circle(x + s * 0.27, y + s * 0.05, s * 0.17, col);
    if let Some(p) = rrect_path(x - s * 0.4, y + s * 0.0, s * 0.84, s * 0.22, s * 0.11) {
        c.fill(&p, col);
    }
}

fn sun(c: &mut Canvas, x: f32, y: f32, s: f32) {
    c.circle(x, y, s * 0.22, SUN);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        c.line(x + a.cos() * s * 0.32, y + a.sin() * s * 0.32, x + a.cos() * s * 0.43, y + a.sin() * s * 0.43, s * 0.065, SUN);
    }
}

fn moon(c: &mut Canvas, x: f32, y: f32, s: f32) {
    let size = (s * c.s * 1.2).ceil().max(4.0) as u32;
    let Some(mut m) = Pixmap::new(size, size) else { return };
    let k = size as f32 / (s * 1.2);
    let (mx, my) = (size as f32 / 2.0, size as f32 / 2.0);
    let col = [235, 232, 255, 255];
    if let Some(p) = PathBuilder::from_circle(mx, my, s * 0.3 * k) {
        m.fill_path(&p, &crate::draw::paint(col), FillRule::Winding, Transform::identity(), None);
    }
    if let Some(p) = PathBuilder::from_circle(mx + s * 0.17 * k, my - s * 0.13 * k, s * 0.25 * k) {
        let mut pt = Paint::default();
        pt.blend_mode = BlendMode::Clear;
        pt.anti_alias = true;
        m.fill_path(&p, &pt, FillRule::Winding, Transform::identity(), None);
    }
    let dx = (c.ox + x * c.s - mx).round() as i32;
    let dy = (c.oy + y * c.s - my).round() as i32;
    c.pix.draw_pixmap(dx, dy, m.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
}

/// Weather picture centred on (x, y), about `s` wide.
pub fn sky(c: &mut Canvas, x: f32, y: f32, s: f32, kind: Sky, day: bool, dark: bool) {
    let cloud: Rgba = if dark { [236, 240, 248, 255] } else { [255, 255, 255, 255] };
    let grey: Rgba = if dark { [170, 178, 195, 255] } else { [160, 170, 186, 255] };
    let ring = |c: &mut Canvas, x: f32, y: f32, s: f32| {
        if !dark {
            // Light glass is pale: give white clouds a soft grey edge.
            cloud_shape(c, x, y + s * 0.012, s * 1.04, [150, 160, 176, 150]);
        }
    };
    match kind {
        Sky::Clear => {
            if day {
                sun(c, x, y, s)
            } else {
                moon(c, x, y, s)
            }
        }
        Sky::PartlyCloudy => {
            if day {
                sun(c, x - s * 0.15, y - s * 0.14, s * 0.8);
            } else {
                moon(c, x - s * 0.14, y - s * 0.14, s * 0.85);
            }
            ring(c, x + s * 0.08, y + s * 0.1, s * 0.82);
            cloud_shape(c, x + s * 0.08, y + s * 0.1, s * 0.82, cloud);
        }
        Sky::Cloudy => {
            cloud_shape(c, x + s * 0.12, y - s * 0.12, s * 0.7, grey);
            ring(c, x - s * 0.04, y + s * 0.06, s * 0.9);
            cloud_shape(c, x - s * 0.04, y + s * 0.06, s * 0.9, cloud);
        }
        Sky::Fog => {
            ring(c, x, y - s * 0.12, s * 0.85);
            cloud_shape(c, x, y - s * 0.12, s * 0.85, cloud);
            for (i, w) in [0.7f32, 0.55].iter().enumerate() {
                let yy = y + s * 0.22 + i as f32 * s * 0.13;
                c.line(x - s * w / 2.0, yy, x + s * w / 2.0, yy, s * 0.07, grey);
            }
        }
        Sky::Drizzle | Sky::Rain | Sky::Storm => {
            ring(c, x, y - s * 0.12, s * 0.9);
            cloud_shape(c, x, y - s * 0.12, s * 0.9, if kind == Sky::Storm { grey } else { cloud });
            if kind == Sky::Storm {
                let mut pb = PathBuilder::new();
                pb.move_to(x + s * 0.04, y + s * 0.08);
                pb.line_to(x - s * 0.12, y + s * 0.3);
                pb.line_to(x + s * 0.0, y + s * 0.3);
                pb.line_to(x - s * 0.08, y + s * 0.48);
                pb.line_to(x + s * 0.14, y + s * 0.22);
                pb.line_to(x + s * 0.02, y + s * 0.22);
                pb.close();
                if let Some(p) = pb.finish() {
                    c.fill(&p, BOLT);
                }
            } else {
                let n = if kind == Sky::Drizzle { 2 } else { 3 };
                for i in 0..n {
                    let dx = x - s * 0.18 + i as f32 * s * 0.18 + if n == 2 { s * 0.09 } else { 0.0 };
                    c.line(dx, y + s * 0.18, dx - s * 0.06, y + s * 0.36, s * 0.07, DROP);
                }
            }
        }
        Sky::Snow => {
            ring(c, x, y - s * 0.12, s * 0.9);
            cloud_shape(c, x, y - s * 0.12, s * 0.9, cloud);
            let flake: Rgba = if dark { [210, 230, 255, 255] } else { [120, 170, 230, 255] };
            for i in 0..3 {
                let dx = x - s * 0.18 + i as f32 * s * 0.18;
                let dy = y + s * 0.28 + if i == 1 { s * 0.08 } else { 0.0 };
                c.circle(dx, dy, s * 0.055, flake);
            }
        }
    }
}
