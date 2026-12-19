//! Draws the widgets on made-up desktops with the app's own drawing code
//! and made-up data. These are mock-ups, not screenshots from Windows.
//! Usage: preview <out-dir>

use glass_widgets::data::*;
use glass_widgets::draw::{self, Backdrop, BACKDROP_W};
use glass_widgets::layout::{self, R};
use glass_widgets::settings::{Accent, Glass, Kind, Settings};
use glass_widgets::text::{FontSet, TextEngine};
use glass_widgets::theme::Theme;
use glass_widgets::widgets::{Action, View};
use glass_widgets::{window_size, Painter};
use std::sync::Arc;
use tiny_skia::*;

fn fonts() -> FontSet {
    let rd = |p: &str| std::fs::read(p).ok().map(|d| (d, 0u32));
    let dir = "/usr/share/fonts/opentype/inter/";
    let reg = [format!("{dir}Inter-Regular.otf"), "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into()];
    FontSet::new(
        reg.iter().filter_map(|p| rd(p)).collect(),
        rd(&format!("{dir}Inter-SemiBold.otf")).into_iter().collect(),
        rd(&format!("{dir}Inter-Light.otf")).into_iter().collect(),
    )
}

fn grad(p0: (f32, f32), p1: (f32, f32), stops: &[(f32, [u8; 3])]) -> Shader<'static> {
    LinearGradient::new(
        Point::from_xy(p0.0, p0.1),
        Point::from_xy(p1.0, p1.1),
        stops.iter().map(|(t, c)| GradientStop::new(*t, Color::from_rgba8(c[0], c[1], c[2], 255))).collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap()
}

fn ridge(w: f32, h: f32, base: f32, amp: f32, seed: f32) -> Path {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, h);
    let n = 64;
    for i in 0..=n {
        let x = w * i as f32 / n as f32;
        let t = x / w * 6.28;
        let y = base - amp * (0.55 * (t * 1.3 + seed).sin() + 0.3 * (t * 3.1 + seed * 2.0).sin() + 0.15 * (t * 7.7 + seed).sin());
        pb.line_to(x, y);
    }
    pb.line_to(w, h);
    pb.close();
    pb.finish().unwrap()
}

/// A made-up wallpaper: a sunset over mountains, or a daytime lake.
fn wallpaper(w: u32, h: u32, sunset: bool) -> Pixmap {
    let (wf, hf) = (w as f32, h as f32);
    let mut p = Pixmap::new(w, h).unwrap();
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.shader = if sunset {
        grad((0.0, 0.0), (0.0, hf * 0.75), &[(0.0, [22, 28, 74]), (0.45, [110, 64, 140]), (0.8, [238, 118, 96]), (1.0, [255, 186, 120])])
    } else {
        grad((0.0, 0.0), (0.0, hf * 0.7), &[(0.0, [86, 150, 230]), (0.6, [170, 205, 240]), (1.0, [250, 226, 205])])
    };
    p.fill_rect(Rect::from_xywh(0.0, 0.0, wf, hf).unwrap(), &paint, Transform::identity(), None);
    // Sun with a glow.
    let (sx, sy, sr) = if sunset { (wf * 0.33, hf * 0.62, hf * 0.08) } else { (wf * 0.22, hf * 0.2, hf * 0.06) };
    for i in (1..=14).rev() {
        let g = i as f32 * hf * 0.018;
        paint.set_color_rgba8(255, 220, 160, (16.0 * (1.0 - i as f32 / 15.0)) as u8 + 2);
        p.fill_path(&PathBuilder::from_circle(sx, sy, sr + g).unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
    }
    paint.set_color_rgba8(255, 230, 180, 255);
    p.fill_path(&PathBuilder::from_circle(sx, sy, sr).unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
    let layers: [([u8; 3], f32, f32, f32); 4] = if sunset {
        [([132, 74, 128], 0.62, 0.1, 0.7), ([86, 50, 104], 0.7, 0.12, 2.1), ([52, 34, 78], 0.8, 0.1, 3.7), ([26, 20, 48], 0.9, 0.07, 5.2)]
    } else {
        [([120, 160, 190], 0.6, 0.09, 0.9), ([70, 130, 140], 0.7, 0.1, 2.4), ([40, 105, 96], 0.8, 0.08, 4.0), ([24, 74, 64], 0.9, 0.06, 5.5)]
    };
    for (c, base, amp, seed) in layers {
        paint.set_color_rgba8(c[0], c[1], c[2], 255);
        p.fill_path(&ridge(wf, hf, hf * base, hf * amp, seed), &paint, FillRule::Winding, Transform::identity(), None);
    }
    p
}

/// Fake taskbar and a few desktop icons, so the pictures read as a desktop.
fn desktop_bits(p: &mut Pixmap, s: f32) {
    let (w, h) = (p.width() as f32, p.height() as f32);
    let bar = 48.0 * s;
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(24, 24, 32, 215);
    p.fill_rect(Rect::from_xywh(0.0, h - bar, w, bar).unwrap(), &paint, Transform::identity(), None);
    let colors = [[0, 120, 215], [240, 240, 245], [250, 190, 40], [60, 170, 90], [230, 70, 60], [120, 90, 220]];
    let n = colors.len() as f32;
    for (i, c) in colors.iter().enumerate() {
        let x = w / 2.0 - n * 22.0 * s + i as f32 * 44.0 * s + 6.0 * s;
        paint.set_color_rgba8(c[0], c[1], c[2], 255);
        let path = draw::rrect_path(x, h - bar + 10.0 * s, 28.0 * s, 28.0 * s, 7.0 * s).unwrap();
        p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    for i in 0..3 {
        let y = 20.0 * s + i as f32 * 92.0 * s;
        paint.set_color_rgba8(235, 240, 250, 210);
        let path = draw::rrect_path(26.0 * s, y, 44.0 * s, 44.0 * s, 9.0 * s).unwrap();
        p.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        paint.set_color_rgba8(255, 255, 255, 160);
        p.fill_rect(Rect::from_xywh(18.0 * s, y + 54.0 * s, 60.0 * s, 6.0 * s).unwrap(), &paint, Transform::identity(), None);
    }
}

fn art() -> Arc<Pixmap> {
    let mut p = Pixmap::new(96, 96).unwrap();
    let mut paint = Paint { shader: grad((0.0, 0.0), (96.0, 96.0), &[(0.0, [255, 94, 98]), (1.0, [120, 60, 220])]), anti_alias: true, ..Paint::default() };
    p.fill_rect(Rect::from_xywh(0.0, 0.0, 96.0, 96.0).unwrap(), &paint, Transform::identity(), None);
    paint.shader = Shader::SolidColor(Color::from_rgba8(255, 230, 160, 200));
    p.fill_path(&PathBuilder::from_circle(62.0, 38.0, 18.0).unwrap(), &paint, FillRule::Winding, Transform::identity(), None);
    paint.shader = Shader::SolidColor(Color::from_rgba8(30, 10, 60, 160));
    p.fill_path(&ridge(96.0, 96.0, 70.0, 12.0, 1.0), &paint, FillRule::Winding, Transform::identity(), None);
    Arc::new(p)
}

struct Opts {
    dark: bool,
    accent: Accent,
    glass: Glass,
    sunset: bool,
    analog: bool,
    seconds: bool,
    playing: bool,
    city: bool,
    hover: Option<(Kind, Action)>,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { dark: true, accent: Accent::Blue, glass: Glass::Frosted, sunset: true, analog: false, seconds: false, playing: true, city: true, hover: None }
    }
}

fn weather_data() -> Weather {
    let d = |wd, code, max, min| Day { weekday: wd, code, max, min };
    Weather {
        temp: 17.0,
        feels: 15.6,
        code: 2,
        is_day: true,
        days: vec![d(4, 2, 19.0, 6.0), d(5, 61, 16.0, 7.0), d(6, 3, 15.0, 5.0), d(0, 0, 18.0, 4.0), d(1, 95, 14.0, 6.0), d(2, 71, 9.0, 1.0)],
    }
}

/// Draws a whole desktop at scale `s` and returns it with where each widget's window went.
fn scene(o: &Opts, s: f32, te: &mut TextEngine) -> (Pixmap, Vec<(Kind, R)>) {
    let (w, h) = ((1920.0 * s) as u32, (1080.0 * s) as u32);
    let mut desk = wallpaper(w, h, o.sunset);
    // The blurred copy of the wallpaper that frosted glass uses.
    let bw = BACKDROP_W;
    let bh = (bw as f32 * h as f32 / w as f32).round() as u32;
    let small = {
        let mut sm = Pixmap::new(bw, bh).unwrap();
        let k = bw as f32 / w as f32;
        let pat = Pattern::new(desk.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, Transform::from_scale(k, k));
        sm.fill_rect(Rect::from_xywh(0.0, 0.0, bw as f32, bh as f32).unwrap(), &Paint { shader: pat, ..Paint::default() }, Transform::identity(), None);
        sm
    };
    let backdrop = Backdrop::new(small, (0, 0, w as i32, h as i32));
    desktop_bits(&mut desk, s);

    let mut settings = Settings::default();
    settings.clock_analog = o.analog;
    settings.clock_seconds = o.seconds;
    settings.note = "Finish the lab report before Friday\nGym at 6 pm\nGroceries: milk, eggs, bread, mint".into();
    let theme = Theme::new(o.dark, o.accent, None, o.glass);
    let names = Names::default();
    let now = DateTime { year: 2026, month: 12, day: 18, hour: 9, minute: 41, second: 27, weekday: 4 };
    let sys = SysStats {
        cpu: 0.23,
        ram: 0.58,
        ram_used_gb: 9.2,
        ram_total_gb: 15.8,
        disk: Some((0.71, 136.0)),
        battery: Some((76, true)),
        uptime_secs: 3 * 3600 + 25 * 60,
        history: (0..HISTORY).map(|i| { let t = i as f32; 0.22 + 0.12 * (t * 0.35).sin() + 0.07 * (t * 1.7).cos() + if (28..33).contains(&i) { 0.18 } else { 0.0 } }).collect(),
    };
    let media = Media {
        title: "Golden Hour Drive".into(),
        artist: "Nadia & The Lanterns".into(),
        app: "Spotify".into(),
        playing: true,
        position: 83.0,
        duration: 214.0,
        can_prev: true,
        can_next: true,
        art: Some(art()),
    };
    let weather = if o.city {
        WeatherState::Ready { city: "Lahore".into(), w: weather_data(), age_min: 12 }
    } else {
        WeatherState::NoCity
    };
    let order = [Kind::Clock, Kind::Calendar, Kind::Music, Kind::Weather, Kind::System, Kind::Notes];
    let sizes: Vec<(i32, i32)> = order.iter().map(|k| {
        let (ww, wh) = window_size(*k, s);
        let m = (draw::MARGIN * s) as i32;
        (ww as i32 - 2 * m, wh as i32 - 2 * m)
    }).collect();
    let work = R::new(0, 0, w as i32, h as i32 - (48.0 * s) as i32);
    let pos = layout::arrange(work, &sizes, (24.0 * s) as i32, (16.0 * s) as i32);
    let mut placed = Vec::new();
    for (k, (px, py)) in order.iter().zip(pos) {
        let m = (draw::MARGIN * s) as i32;
        let (wx, wy) = (px - m, py - m);
        let (ww, wh) = window_size(*k, s);
        let mut win = Pixmap::new(ww, wh).unwrap();
        let hover = o.hover.filter(|h| h.0 == *k).map(|h| h.1);
        let view = View {
            settings: &settings,
            now,
            names: &names,
            h24: false,
            monday_first: true,
            cal_offset: 0,
            sys: &sys,
            media: if o.playing { Some(&media) } else { None },
            weather: &weather,
            hover,
        };
        Painter::default().paint(&mut win, *k, s, &theme, Some((&backdrop, 1)), (wx, wy), hover.is_some(), te, &view);
        desk.draw_pixmap(wx, wy, win.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        placed.push((*k, R::new(wx, wy, ww as i32, wh as i32)));
    }
    (desk, placed)
}

fn crop(p: &Pixmap, r: R, pad: i32) -> Pixmap {
    let r = R::new((r.x - pad).max(0), (r.y - pad).max(0), r.w + 2 * pad, r.h + 2 * pad);
    let w = r.w.min(p.width() as i32 - r.x) as u32;
    let h = r.h.min(p.height() as i32 - r.y) as u32;
    let mut out = Pixmap::new(w, h).unwrap();
    out.draw_pixmap(-r.x, -r.y, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    out
}

fn union(rs: &[R]) -> R {
    let x = rs.iter().map(|r| r.x).min().unwrap();
    let y = rs.iter().map(|r| r.y).min().unwrap();
    let r = rs.iter().map(|r| r.r()).max().unwrap();
    let b = rs.iter().map(|r| r.b()).max().unwrap();
    R::new(x, y, r - x, b - y)
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "previews".into());
    std::fs::create_dir_all(&out).unwrap();
    let mut te = TextEngine::new(fonts());
    let save = |p: &Pixmap, name: &str| {
        p.save_png(format!("{out}/{name}.png")).unwrap();
        println!("{name}");
    };

    // Whole desktops at normal size.
    let (d, _) = scene(&Opts::default(), 1.0, &mut te);
    save(&d, "01-desktop-dark-frosted");
    let (d, _) = scene(&Opts { dark: false, accent: Accent::Violet, sunset: false, ..Opts::default() }, 1.0, &mut te);
    save(&d, "02-desktop-light-frosted");
    let (d, _) = scene(&Opts { glass: Glass::Clear, accent: Accent::Teal, analog: true, seconds: true, ..Opts::default() }, 1.0, &mut te);
    save(&d, "03-desktop-clear-glass-analog");
    let (d, _) = scene(&Opts { glass: Glass::Solid, accent: Accent::Amber, ..Opts::default() }, 1.0, &mut te);
    save(&d, "04-desktop-solid");

    // Close-ups at 2x.
    let (d, placed) = scene(&Opts { hover: Some((Kind::Music, Action::PlayPause)), ..Opts::default() }, 2.0, &mut te);
    let pad = 40;
    let rect = |k: Kind| placed.iter().find(|p| p.0 == k).unwrap().1;
    let names = [
        (Kind::Clock, "10-clock"),
        (Kind::Calendar, "11-calendar"),
        (Kind::Music, "12-music-hover-play"),
        (Kind::Weather, "13-weather"),
        (Kind::System, "14-system"),
        (Kind::Notes, "15-notes"),
    ];
    for (k, n) in names {
        save(&crop(&d, rect(k), pad), n);
    }
    let (d, placed) = scene(&Opts { analog: true, seconds: true, playing: false, city: false, dark: false, sunset: false, accent: Accent::Pink, ..Opts::default() }, 2.0, &mut te);
    let rect = |k: Kind| placed.iter().find(|p| p.0 == k).unwrap().1;
    save(&crop(&d, rect(Kind::Clock), pad), "16-analog-clock-light");
    save(&crop(&d, rect(Kind::Music), pad), "17-music-nothing-playing-light");
    save(&crop(&d, rect(Kind::Weather), pad), "18-weather-before-city-light");
    let (d, placed) = scene(&Opts { accent: Accent::Green, ..Opts::default() }, 2.0, &mut te);
    let all: Vec<R> = placed.iter().map(|p| p.1).collect();
    let u = union(&all);
    let half = crop(&d, u, pad);
    // Shrink back to normal size so it isn't huge.
    let mut small = Pixmap::new(half.width() / 2, half.height() / 2).unwrap();
    let pat = Pattern::new(half.as_ref(), SpreadMode::Pad, FilterQuality::Bicubic, 1.0, Transform::from_scale(0.5, 0.5));
    small.fill_rect(Rect::from_xywh(0.0, 0.0, small.width() as f32, small.height() as f32).unwrap(), &Paint { shader: pat, ..Paint::default() }, Transform::identity(), None);
    save(&small, "05-all-widgets-green");
}
