//! Draws the app icon (res/app.ico): four glass tiles, like widgets on a
//! desktop. Usage: make-icon <out.ico>

use glass_widgets::draw::rrect_path;
use tiny_skia::*;

fn draw(size: u32) -> Pixmap {
    let s = size as f32;
    let mut p = Pixmap::new(size, size).unwrap();
    let grad = |x0, y0, x1, y1, a: Color, b: Color| {
        LinearGradient::new(Point::from_xy(x0, y0), Point::from_xy(x1, y1), vec![GradientStop::new(0.0, a), GradientStop::new(1.0, b)], SpreadMode::Pad, Transform::identity()).unwrap()
    };
    let fill = |p: &mut Pixmap, path: &Path, shader: Shader| {
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        p.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    };
    let colours = [
        (Color::from_rgba8(90, 150, 255, 255), Color::from_rgba8(70, 110, 240, 255)),
        (Color::from_rgba8(190, 110, 255, 255), Color::from_rgba8(150, 80, 230, 255)),
        (Color::from_rgba8(80, 210, 220, 255), Color::from_rgba8(40, 160, 200, 255)),
        (Color::from_rgba8(255, 120, 170, 255), Color::from_rgba8(240, 80, 120, 255)),
    ];
    if size <= 32 {
        // Tray: four bright tiles, readable on light and dark taskbars.
        let gap = (s * 0.09).max(1.0);
        let t = (s - gap) / 2.0;
        for (i, (a, b)) in colours.iter().enumerate() {
            let (x, y) = ((i % 2) as f32 * (t + gap), (i / 2) as f32 * (t + gap));
            fill(&mut p, &rrect_path(x, y, t, t, t * 0.28).unwrap(), grad(x, y, x + t, y + t, *a, *b));
        }
    } else {
        // Tile: a dusk-coloured square with four frosted widgets on it.
        let bg = rrect_path(s * 0.04, s * 0.04, s * 0.92, s * 0.92, s * 0.22).unwrap();
        fill(&mut p, &bg, grad(0.0, 0.0, s, s, Color::from_rgba8(46, 60, 140, 255), Color::from_rgba8(200, 90, 130, 255)));
        let (x0, y0, w0) = (s * 0.17, s * 0.17, s * 0.66);
        let gap = s * 0.06;
        let t = (w0 - gap) / 2.0;
        // A taller tile on the left, like a calendar, and three on the right.
        let tiles = [(x0, y0, t, w0), (x0 + t + gap, y0, t, t * 0.62), (x0 + t + gap, y0 + t * 0.62 + gap, t, w0 - t * 0.62 - gap)];
        for (k, &(x, y, w, h)) in tiles.iter().enumerate() {
            let path = rrect_path(x, y, w, h, s * 0.06).unwrap();
            fill(&mut p, &path, Shader::SolidColor(Color::from_rgba8(255, 255, 255, 70)));
            let paint = Paint { shader: Shader::SolidColor(Color::from_rgba8(255, 255, 255, 150)), anti_alias: true, ..Paint::default() };
            p.stroke_path(&path, &paint, &Stroke { width: (s * 0.012).max(1.0), ..Stroke::default() }, Transform::identity(), None);
            let (a, b) = colours[k];
            match k {
                0 => {
                    // Calendar dots.
                    for r in 0..4 {
                        for c in 0..3 {
                            let cx = x + w * (0.22 + 0.28 * c as f32);
                            let cy = y + h * (0.2 + 0.2 * r as f32);
                            let col = if r == 2 && c == 1 { a } else { Color::from_rgba8(255, 255, 255, 220) };
                            fill(&mut p, &PathBuilder::from_circle(cx, cy, s * 0.022).unwrap(), Shader::SolidColor(col));
                        }
                    }
                }
                1 => {
                    // A clock-like bar.
                    fill(&mut p, &rrect_path(x + w * 0.18, y + h * 0.38, w * 0.64, h * 0.24, h * 0.12).unwrap(), Shader::SolidColor(Color::from_rgba8(255, 255, 255, 230)));
                }
                _ => {
                    // A ring, like the system widget.
                    let (cx, cy, r) = (x + w / 2.0, y + h / 2.0, w.min(h) * 0.28);
                    let ring = |p: &mut Pixmap, sweep: f32, col: Shader| {
                        let path = glass_widgets::draw::arc_path(cx, cy, r, -std::f32::consts::FRAC_PI_2, sweep).unwrap();
                        let paint = Paint { shader: col, anti_alias: true, ..Paint::default() };
                        p.stroke_path(&path, &paint, &Stroke { width: s * 0.035, line_cap: LineCap::Round, ..Stroke::default() }, Transform::identity(), None);
                    };
                    ring(&mut p, std::f32::consts::TAU - 0.01, Shader::SolidColor(Color::from_rgba8(255, 255, 255, 90)));
                    ring(&mut p, std::f32::consts::TAU * 0.68, grad(cx - r, cy, cx + r, cy, a, b));
                }
            }
        }
    }
    p
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "res/app.ico".into());
    let sizes = [16u32, 20, 24, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| draw(s).encode_png().unwrap()).collect();
    let mut ico = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, png) in sizes.iter().zip(&pngs) {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        ico.extend_from_slice(&[b, b, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        ico.extend_from_slice(png);
    }
    std::fs::write(&out, ico).unwrap();
    draw(256).save_png("/tmp/icon-256.png").unwrap();
    draw(32).save_png("/tmp/icon-32.png").unwrap();
    println!("wrote {out}");
}
