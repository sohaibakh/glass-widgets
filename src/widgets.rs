//! Each widget's content, drawn on top of its glass panel.

use crate::data::*;
use crate::draw::{Align, Canvas};
use crate::icons;
use crate::settings::{Kind, Settings};
use crate::text::{TextEngine, Weight};
use crate::theme::{Rgba, Theme};
use std::f32::consts::{FRAC_PI_2, PI};

pub const WIDTH: f32 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Prev,
    PlayPause,
    Next,
    Seek(f32),
    CalPrev,
    CalNext,
    CalToday,
    SetCity,
    EditNote,
}

impl Action {
    pub fn same(&self, o: &Action) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Button {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: Action,
}

impl Button {
    pub fn hit(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

/// Everything a widget may show.
pub struct View<'a> {
    pub settings: &'a Settings,
    pub now: DateTime,
    pub names: &'a Names,
    pub h24: bool,
    pub monday_first: bool,
    pub cal_offset: i32,
    pub sys: &'a SysStats,
    pub media: Option<&'a Media>,
    pub weather: &'a WeatherState,
    pub hover: Option<Action>,
}

/// Panel size in widget units.
pub fn size(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Clock => (WIDTH, 150.0),
        Kind::Calendar => (WIDTH, 292.0),
        Kind::Music => (WIDTH, 150.0),
        Kind::System => (WIDTH, 170.0),
        Kind::Weather => (WIDTH, 214.0),
        Kind::Notes => (WIDTH, 170.0),
    }
}

pub fn draw(kind: Kind, c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View) -> Vec<Button> {
    let mut b = Vec::new();
    match kind {
        Kind::Clock => {
            if v.settings.clock_analog {
                analog(c, te, th, v)
            } else {
                clock(c, te, th, v)
            }
        }
        Kind::Calendar => calendar(c, te, th, v, &mut b),
        Kind::Music => music(c, te, th, v, &mut b),
        Kind::System => system(c, te, th, v),
        Kind::Weather => weather(c, te, th, v, &mut b),
        Kind::Notes => notes(c, te, th, v, &mut b),
    }
    b
}

fn hovered(v: &View, a: Action) -> bool {
    v.hover.map(|h| h.same(&a)).unwrap_or(false)
}

fn with_alpha(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], ((c[3] as u32 * a as u32) / 255) as u8]
}

// ----- clock -----

fn clock(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View) {
    let t = &v.now;
    let wd = v.names.days[t.weekday as usize % 7].to_uppercase();
    c.text(te, &wd, 22.0, 38.0, 13.0, Weight::Semibold, th.accent(), 256.0, Align::Left);
    let (time, sfx) = time_text(t, v.h24, v.names);
    let mut x = 20.0;
    x += c.text(te, &time, x, 102.0, 64.0, Weight::Light, th.text(), 256.0, Align::Left);
    if v.settings.clock_seconds {
        x += c.text(te, &format!(":{:02}", t.second), x + 1.0, 102.0, 30.0, Weight::Light, th.text3(), 80.0, Align::Left) + 1.0;
    }
    if !sfx.is_empty() {
        c.text(te, &sfx, x + 7.0, 102.0, 17.0, Weight::Semibold, th.text2(), 60.0, Align::Left);
    }
    let date = format!("{} {} {}", t.day, v.names.months[(t.month as usize + 11) % 12], t.year);
    c.text(te, &date, 22.0, 130.0, 15.0, Weight::Regular, th.text2(), 256.0, Align::Left);
}

fn analog(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View) {
    let t = &v.now;
    let (cx, cy, r) = (80.0, 75.0, 55.0);
    c.circle(cx, cy, r, th.faint());
    for i in 0..60 {
        let a = i as f32 / 60.0 * 2.0 * PI - FRAC_PI_2;
        let major = i % 15 == 0;
        let hour = i % 5 == 0;
        if !hour {
            let rr = r - 5.0;
            c.circle(cx + a.cos() * rr, cy + a.sin() * rr, 0.7, th.text3());
            continue;
        }
        let (len, w, col) = if major { (9.0, 2.6, th.text()) } else { (6.0, 1.8, th.text2()) };
        c.line(cx + a.cos() * (r - 5.0 - len), cy + a.sin() * (r - 5.0 - len), cx + a.cos() * (r - 5.0), cy + a.sin() * (r - 5.0), w, col);
    }
    let secs = if v.settings.clock_seconds { t.second as f32 } else { 0.0 };
    let m = t.minute as f32 + secs / 60.0;
    let h = (t.hour % 12) as f32 + m / 60.0;
    let hand = |c: &mut Canvas, frac: f32, len: f32, tail: f32, w: f32, col: Rgba| {
        let a = frac * 2.0 * PI - FRAC_PI_2;
        c.line(cx - a.cos() * tail, cy - a.sin() * tail, cx + a.cos() * len, cy + a.sin() * len, w, col);
    };
    hand(c, h / 12.0, r * 0.5, 0.0, 5.0, th.text());
    hand(c, m / 60.0, r * 0.76, 0.0, 3.2, th.text());
    if v.settings.clock_seconds {
        hand(c, secs / 60.0, r * 0.84, r * 0.18, 1.4, th.accent());
    }
    c.circle(cx, cy, 4.2, th.accent());
    c.circle(cx, cy, 1.6, th.text());

    let x = 158.0;
    let wd = v.names.days[t.weekday as usize % 7].to_uppercase();
    c.text(te, &wd, x, 46.0, 13.0, Weight::Semibold, th.accent(), 128.0, Align::Left);
    let (time, sfx) = time_text(t, v.h24, v.names);
    let w = c.text(te, &time, x - 1.0, 92.0, 40.0, Weight::Light, th.text(), 128.0, Align::Left);
    if !sfx.is_empty() {
        c.text(te, &sfx, x + w + 4.0, 92.0, 14.0, Weight::Semibold, th.text2(), 40.0, Align::Left);
    }
    let date = format!("{} {}", t.day, v.names.months[(t.month as usize + 11) % 12]);
    c.text(te, &date, x, 118.0, 15.0, Weight::Regular, th.text2(), 128.0, Align::Left);
}

// ----- calendar -----

fn calendar(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View, b: &mut Vec<Button>) {
    let (y, m) = add_months(v.now.year, v.now.month, v.cal_offset);
    let month = &v.names.months[(m as usize + 11) % 12];
    let w = c.text(te, month, 20.0, 42.0, 19.0, Weight::Semibold, th.text(), 170.0, Align::Left);
    c.text(te, &y.to_string(), 20.0 + w + 6.0, 42.0, 19.0, Weight::Regular, th.text2(), 80.0, Align::Left);
    if v.cal_offset != 0 {
        // A small dot by the title says it isn't this month; the title goes back.
        c.circle(20.0 + w + 6.0 + te.measure(&y.to_string(), 19.0, Weight::Regular) + 9.0, 36.0, 3.0, th.accent());
        b.push(Button { x: 12.0, y: 18.0, w: 190.0, h: 32.0, action: Action::CalToday });
    }
    for (i, (x, a)) in [(232.0, Action::CalPrev), (266.0, Action::CalNext)].into_iter().enumerate() {
        if hovered(v, a) {
            c.circle(x, 35.0, 14.0, th.hover());
        }
        icons::chevron(c, x, 35.0, 13.0, i == 0, th.text2());
        b.push(Button { x: x - 16.0, y: 19.0, w: 32.0, h: 32.0, action: a });
    }

    let (gx, cell, top, row_h) = (14.0, 272.0 / 7.0, 86.0, 33.0);
    for i in 0..7 {
        let d = if v.monday_first { i } else { (i + 6) % 7 };
        let letter: String = v.names.days_short[d].chars().take(if v.names.days_short[d].chars().count() > 3 { 2 } else { 1 }).collect();
        let col = th.text3();
        c.text(te, &letter.to_uppercase(), gx + cell * (i as f32 + 0.5), 74.0, 11.5, Weight::Semibold, col, cell, Align::Center);
    }
    let today = if v.cal_offset == 0 { Some((v.now.year, v.now.month, v.now.day)) } else { None };
    let grid = month_grid(y, m, v.monday_first, today);
    // Drop a sixth row that is all next month.
    let rows = if grid[35..].iter().all(|c| !c.in_month) { 5 } else { 6 };
    for (i, cellv) in grid.iter().enumerate().take(rows * 7) {
        let (col_i, row) = ((i % 7) as f32, (i / 7) as f32);
        let cx = gx + cell * (col_i + 0.5);
        let cy = top + row * row_h + row_h / 2.0;
        let label = cellv.day.to_string();
        if cellv.today {
            c.circle(cx, cy, 14.5, th.accent());
            c.text(te, &label, cx, cy + 5.0, 14.0, Weight::Semibold, th.on_accent(), cell, Align::Center);
            continue;
        }
        let colr = if !cellv.in_month {
            with_alpha(th.text3(), 150)
        } else if cellv.weekday >= 5 {
            th.text2()
        } else {
            th.text()
        };
        c.text(te, &label, cx, cy + 5.0, 14.0, Weight::Regular, colr, cell, Align::Center);
    }
}

// ----- music -----

fn music(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View, b: &mut Vec<Button>) {
    let media = v.media;
    match media.and_then(|m| m.art.as_ref()) {
        Some(art) => c.image(art, 18.0, 18.0, 64.0, 64.0, 13.0),
        None => {
            c.rrect(18.0, 18.0, 64.0, 64.0, 13.0, th.faint());
            icons::note(c, 50.0, 50.0, 30.0, th.text3());
        }
    }
    let x = 96.0;
    let tw = 186.0;
    match media {
        Some(m) => {
            if !m.app.is_empty() {
                c.text(te, &m.app.to_uppercase(), x, 31.0, 11.0, Weight::Semibold, th.text3(), tw, Align::Left);
            }
            let title = if m.title.is_empty() { "Unknown title" } else { &m.title };
            c.text(te, title, x, 54.0, 16.0, Weight::Semibold, th.text(), tw, Align::Left);
            c.text(te, &m.artist, x, 74.0, 14.0, Weight::Regular, th.text2(), tw, Align::Left);
        }
        None => {
            c.text(te, "Nothing playing", x, 46.0, 16.0, Weight::Semibold, th.text(), tw, Align::Left);
            c.text(te, "Play music in any app", x, 67.0, 13.5, Weight::Regular, th.text2(), tw, Align::Left);
        }
    }
    // Progress.
    let (bx, by, bw) = (18.0, 98.0, 264.0);
    c.rrect(bx, by, bw, 4.0, 2.0, th.faint());
    if let Some(m) = media {
        if m.duration > 0.0 {
            let f = (m.position / m.duration).clamp(0.0, 1.0);
            c.rrect(bx, by, (bw * f).max(4.0), 4.0, 2.0, th.accent());
            if hovered(v, Action::Seek(0.0)) {
                c.circle(bx + bw * f, by + 2.0, 6.0, th.text());
            }
            c.text(te, &mmss(m.position), bx, 131.0, 11.5, Weight::Regular, th.text3(), 60.0, Align::Left);
            c.text(te, &format!("-{}", mmss(m.duration - m.position)), bx + bw, 131.0, 11.5, Weight::Regular, th.text3(), 60.0, Align::Right);
            b.push(Button { x: bx - 4.0, y: by - 9.0, w: bw + 8.0, h: 22.0, action: Action::Seek(0.0) });
        }
    }
    let active = media.is_some();
    let col = |on: bool| if on { th.text() } else { th.text3() };
    let cy = 126.0;
    let buttons = [
        (110.0, Action::Prev, media.map(|m| m.can_prev).unwrap_or(false)),
        (150.0, Action::PlayPause, active),
        (190.0, Action::Next, media.map(|m| m.can_next).unwrap_or(false)),
    ];
    for (bxp, a, on) in buttons {
        if on && hovered(v, a) {
            c.circle(bxp, cy, if a == Action::PlayPause { 19.0 } else { 16.0 }, th.hover());
        }
        match a {
            Action::Prev => icons::prev(c, bxp, cy, 14.0, col(on)),
            Action::Next => icons::next(c, bxp, cy, 14.0, col(on)),
            _ => {
                if media.map(|m| m.playing).unwrap_or(false) {
                    icons::pause(c, bxp, cy, 18.0, col(on))
                } else {
                    icons::play(c, bxp + 1.0, cy, 18.0, col(on))
                }
            }
        }
        if on {
            b.push(Button { x: bxp - 18.0, y: cy - 16.0, w: 36.0, h: 32.0, action: a });
        }
    }
}

// ----- system -----

fn level_colour(th: &Theme, f: f32) -> Rgba {
    if f > 0.92 {
        th.danger()
    } else if f > 0.8 {
        th.warn()
    } else {
        th.accent()
    }
}

fn gb(v: f32) -> String {
    if v >= 100.0 {
        format!("{:.0} GB", v)
    } else {
        format!("{:.1} GB", v)
    }
}

fn system(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View) {
    let s = v.sys;
    c.text(te, "SYSTEM", 20.0, 31.0, 11.5, Weight::Semibold, th.text3(), 120.0, Align::Left);
    c.text(te, &uptime_text(s.uptime_secs), 280.0, 31.0, 11.5, Weight::Regular, th.text3(), 150.0, Align::Right);
    let mut rings: Vec<(String, String, f32, Rgba)> = vec![
        ("CPU".into(), String::new(), s.cpu, level_colour(th, s.cpu)),
        ("Memory".into(), format!("{:.0} of {:.0} GB", s.ram_used_gb, s.ram_total_gb), s.ram, level_colour(th, s.ram)),
    ];
    if let Some((used, free)) = s.disk {
        rings.push(("Drive C:".into(), format!("{} free", gb(free)), used, level_colour(th, used)));
    }
    if let Some((pct, charging)) = s.battery {
        let f = pct as f32 / 100.0;
        let col = if charging {
            th.good()
        } else if pct <= 15 {
            th.danger()
        } else {
            th.accent()
        };
        rings.push(("Battery".into(), if charging { "Charging".into() } else { "On battery".into() }, f, col));
    }
    let n = rings.len() as f32;
    let cy = 72.0;
    for (i, (label, detail, f, col)) in rings.iter().enumerate() {
        let cx = 10.0 + 280.0 / n * (i as f32 + 0.5);
        let r = 23.0;
        c.arc(cx, cy, r, 0.0, 2.0 * PI - 0.001, 5.0, th.faint());
        let f = f.clamp(0.0, 1.0);
        if f > 0.004 {
            c.arc(cx, cy, r, -FRAC_PI_2, 2.0 * PI * f, 5.0, *col);
        }
        c.text(te, &format!("{}%", (f * 100.0).round() as u32), cx, cy + 4.5, 13.0, Weight::Semibold, th.text(), 2.0 * r, Align::Center);
        c.text(te, label, cx, 116.0, 12.0, Weight::Semibold, th.text2(), 280.0 / n, Align::Center);
        if !detail.is_empty() {
            c.text(te, detail, cx, 130.0, 10.5, Weight::Regular, th.text3(), 280.0 / n - 2.0, Align::Center);
        }
    }
    // CPU over the last minute or so.
    let hist = &s.history;
    if hist.len() >= 2 {
        let (x0, x1, y0, y1) = (20.0, 280.0, 140.0, 160.0);
        let step = (x1 - x0) / (HISTORY - 1) as f32;
        let start = x1 - step * (hist.len() - 1) as f32;
        // Scale to the busiest moment so a quiet PC still shows a shape.
        let top = (hist.iter().cloned().fold(0.0f32, f32::max) * 1.15).clamp(0.25, 1.0);
        let pt = |i: usize| (start + step * i as f32, y1 - (y1 - y0) * (hist[i] / top).clamp(0.0, 1.0));
        let mut line = tiny_skia::PathBuilder::new();
        let mut area = tiny_skia::PathBuilder::new();
        area.move_to(start, y1);
        for i in 0..hist.len() {
            let (x, y) = pt(i);
            if i == 0 {
                line.move_to(x, y);
            } else {
                line.line_to(x, y);
            }
            area.line_to(x, y);
        }
        area.line_to(x1, y1);
        area.close();
        if let Some(p) = area.finish() {
            c.fill(&p, with_alpha(th.accent(), 60));
        }
        if let Some(p) = line.finish() {
            c.stroke(&p, 1.5, th.accent());
        }
    }
}

// ----- weather -----

fn temp(t: f32) -> String {
    format!("{}°", t.round() as i32)
}

fn weather(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View, b: &mut Vec<Button>) {
    let (w, h) = size(Kind::Weather);
    let (city, wx, note) = match v.weather {
        WeatherState::NoCity => {
            icons::pin(c, w / 2.0, 70.0, 34.0, th.accent());
            c.text(te, "Set your city", w / 2.0, 120.0, 18.0, Weight::Semibold, th.text(), 260.0, Align::Center);
            c.text(te, "Click here to choose it.", w / 2.0, 143.0, 13.5, Weight::Regular, th.text2(), 260.0, Align::Center);
            c.text(te, "Free forecasts from Open-Meteo.", w / 2.0, 176.0, 11.5, Weight::Regular, th.text3(), 260.0, Align::Center);
            b.push(Button { x: 0.0, y: 0.0, w, h, action: Action::SetCity });
            return;
        }
        WeatherState::Loading { city } => (city, None, "Getting the forecast…".to_string()),
        WeatherState::Ready { city, w, age_min } => {
            let n = if *age_min > 90 { format!("Updated {} h ago", age_min / 60) } else { String::new() };
            (city, Some(w), n)
        }
        WeatherState::Failed { city, last } => (city, last.as_ref(), "Couldn't reach the weather service".to_string()),
    };
    icons::pin(c, 25.0, 27.0, 14.0, th.accent());
    c.text(te, city, 36.0, 32.0, 14.0, Weight::Semibold, th.text(), 170.0, Align::Left);
    let Some(wx) = wx else {
        c.text(te, &note, 20.0, 110.0, 15.0, Weight::Regular, th.text2(), 260.0, Align::Left);
        return;
    };
    let (kind, label) = sky(wx.code);
    c.text(te, label, 21.0, 53.0, 13.5, Weight::Regular, th.text2(), 180.0, Align::Left);
    c.text(te, &temp(wx.temp), 16.0, 112.0, 56.0, Weight::Light, th.text(), 170.0, Align::Left);
    icons::sky(c, 236.0, 58.0, 70.0, kind, wx.is_day, th.dark);
    if let Some(today) = wx.days.first() {
        c.text(te, &format!("H {}   L {}", temp(today.max), temp(today.min)), 280.0, 112.0, 13.5, Weight::Semibold, th.text2(), 130.0, Align::Right);
    }
    let sub = if note.is_empty() { format!("Feels like {}", temp(wx.feels)) } else { note };
    c.text(te, &sub, 21.0, 134.0, 12.0, Weight::Regular, th.text3(), 260.0, Align::Left);
    c.line(20.0, 148.0, 280.0, 148.0, 1.0, th.faint());
    let days: Vec<&Day> = wx.days.iter().skip(1).take(5).collect();
    let colw = 260.0 / 5.0;
    for (i, d) in days.iter().enumerate() {
        let cx = 20.0 + colw * (i as f32 + 0.5);
        c.text(te, &v.names.days_short[d.weekday as usize % 7], cx, 166.0, 11.5, Weight::Semibold, th.text3(), colw, Align::Center);
        icons::sky(c, cx, 181.0, 22.0, sky(d.code).0, true, th.dark);
        c.text(te, &format!("{} {}", temp(d.max), temp(d.min)), cx, 204.0, 11.5, Weight::Regular, th.text2(), colw, Align::Center);
    }
}

// ----- notes -----

fn notes(c: &mut Canvas, te: &mut TextEngine, th: &Theme, v: &View, b: &mut Vec<Button>) {
    let (w, h) = size(Kind::Notes);
    c.text(te, "NOTES", 20.0, 32.0, 11.5, Weight::Semibold, th.text3(), 120.0, Align::Left);
    if hovered(v, Action::EditNote) {
        c.circle(270.0, 27.0, 14.0, th.hover());
    }
    icons::pencil(c, 270.0, 27.0, 17.0, th.accent());
    b.push(Button { x: 252.0, y: 10.0, w: 36.0, h: 34.0, action: Action::EditNote });
    let text = v.settings.note.trim_end();
    if text.is_empty() {
        c.text(te, "Double-click to write a note.", 20.0, 62.0, 15.0, Weight::Regular, th.text3(), 260.0, Align::Left);
        return;
    }
    let (size, lh, first) = (15.0, 21.0, 60.0);
    let max_lines = (((h - 16.0) - first) / lh) as usize + 1;
    let lines = te.wrap(text, size, Weight::Regular, w - 40.0);
    for (i, l) in lines.iter().take(max_lines).enumerate() {
        let mut s = l.clone();
        if i + 1 == max_lines && lines.len() > max_lines {
            s.push_str(" …");
        }
        c.text(te, &s, 20.0, first + i as f32 * lh, size, Weight::Regular, th.text(), w - 40.0, Align::Left);
    }
}
