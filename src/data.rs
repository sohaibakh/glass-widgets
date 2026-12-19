//! What the widgets show: the date and time, the system, music and weather.
//! Everything here is plain data, so the drawing code and tests don't need
//! Windows.

use std::sync::Arc;
use tiny_skia::Pixmap;

/// Local date and time. `weekday` is 0 for Monday up to 6 for Sunday.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub weekday: u32,
}

/// Month and day names, from Windows' language settings.
#[derive(Clone, Debug)]
pub struct Names {
    pub months: [String; 12],
    /// Monday first.
    pub days: [String; 7],
    /// Monday first, short ("Mon").
    pub days_short: [String; 7],
    pub am: String,
    pub pm: String,
}

impl Default for Names {
    fn default() -> Names {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        Names {
            months: s(&["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"])
                .try_into()
                .unwrap(),
            days: s(&["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]).try_into().unwrap(),
            days_short: s(&["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]).try_into().unwrap(),
            am: "AM".into(),
            pm: "PM".into(),
        }
    }
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
    }
}

/// 0 = Monday ... 6 = Sunday.
pub fn weekday(y: i32, m: u32, d: u32) -> u32 {
    // Sakamoto's method gives 0 = Sunday.
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    let w = (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7);
    ((w + 6) % 7) as u32
}

/// Moves a (year, month) by a number of months.
pub fn add_months(y: i32, m: u32, by: i32) -> (i32, u32) {
    let total = y * 12 + (m as i32 - 1) + by;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32)
}

/// One cell of the month grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub day: u32,
    pub in_month: bool,
    pub today: bool,
    /// 0 = Monday ... 6 = Sunday
    pub weekday: u32,
}

/// Six weeks of days for a month view, starting on Monday or Sunday.
pub fn month_grid(y: i32, m: u32, monday_first: bool, today: Option<(i32, u32, u32)>) -> Vec<Cell> {
    let first = weekday(y, m, 1);
    let lead = if monday_first { first } else { (first + 1) % 7 };
    let (py, pm) = add_months(y, m, -1);
    let (ny, nm) = add_months(y, m, 1);
    let prev_len = days_in_month(py, pm);
    let len = days_in_month(y, m);
    let mut out = Vec::with_capacity(42);
    for i in 0..42u32 {
        let (cy, cm, d, inm) = if i < lead {
            (py, pm, prev_len - lead + 1 + i, false)
        } else if i - lead < len {
            (y, m, i - lead + 1, true)
        } else {
            (ny, nm, i - lead - len + 1, false)
        };
        let wd = if monday_first { i % 7 } else { (i + 6) % 7 };
        out.push(Cell { day: d, in_month: inm, today: today == Some((cy, cm, d)), weekday: wd });
    }
    out
}

/// "9:05" and "PM", or "21:05" and "".
pub fn time_text(t: &DateTime, h24: bool, names: &Names) -> (String, String) {
    if h24 {
        (format!("{}:{:02}", t.hour, t.minute), String::new())
    } else {
        let h = match t.hour % 12 {
            0 => 12,
            h => h,
        };
        (format!("{}:{:02}", h, t.minute), if t.hour < 12 { names.am.clone() } else { names.pm.clone() })
    }
}

// ----- system -----

#[derive(Clone, Debug, Default)]
pub struct SysStats {
    /// 0..1
    pub cpu: f32,
    pub ram: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    /// Used part of the system drive, 0..1, and free space.
    pub disk: Option<(f32, f32)>,
    /// Percent and whether it's charging.
    pub battery: Option<(u8, bool)>,
    pub uptime_secs: u64,
    /// Recent CPU readings, oldest first.
    pub history: Vec<f32>,
}

pub const HISTORY: usize = 45;

pub fn uptime_text(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 {
        format!("Up {d} d {h} h")
    } else if h > 0 {
        format!("Up {h} h {m} min")
    } else {
        format!("Up {m} min")
    }
}

// ----- music -----

#[derive(Clone)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    /// Seconds into the song now.
    pub position: f32,
    pub duration: f32,
    pub can_prev: bool,
    pub can_next: bool,
    pub art: Option<Arc<Pixmap>>,
}

pub fn mmss(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Short, friendly app name from a media session's app id.
pub fn pretty_app_name(id: &str) -> String {
    let lower = id.to_lowercase();
    let known = [
        ("spotify", "Spotify"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("opera", "Opera"),
        ("zunemusic", "Media Player"),
        ("zunevideo", "Films & TV"),
        ("vlc", "VLC"),
        ("itunes", "iTunes"),
        ("applemusic", "Apple Music"),
        ("youtube", "YouTube"),
        ("deezer", "Deezer"),
        ("tidal", "TIDAL"),
        ("foobar", "foobar2000"),
        ("musicbee", "MusicBee"),
        ("aimp", "AIMP"),
    ];
    for (k, v) in known {
        if lower.contains(k) {
            return v.to_string();
        }
    }
    let base = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let base = base.split('!').next().unwrap_or(base);
    let base = base.trim_end_matches(".exe").trim_end_matches(".EXE");
    let base = base.split('_').next().unwrap_or(base);
    let base = base.rsplit('.').next().unwrap_or(base);
    let mut c = base.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ----- weather -----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
}

/// Open-Meteo uses the WMO weather codes.
pub fn sky(code: i32) -> (Sky, &'static str) {
    match code {
        0 => (Sky::Clear, "Clear"),
        1 => (Sky::Clear, "Mostly clear"),
        2 => (Sky::PartlyCloudy, "Partly cloudy"),
        3 => (Sky::Cloudy, "Cloudy"),
        45 | 48 => (Sky::Fog, "Fog"),
        51 | 53 | 55 => (Sky::Drizzle, "Drizzle"),
        56 | 57 => (Sky::Drizzle, "Freezing drizzle"),
        61 => (Sky::Rain, "Light rain"),
        63 => (Sky::Rain, "Rain"),
        65 => (Sky::Rain, "Heavy rain"),
        66 | 67 => (Sky::Rain, "Freezing rain"),
        71 => (Sky::Snow, "Light snow"),
        73 => (Sky::Snow, "Snow"),
        75 => (Sky::Snow, "Heavy snow"),
        77 => (Sky::Snow, "Snow grains"),
        80 | 81 => (Sky::Rain, "Showers"),
        82 => (Sky::Rain, "Heavy showers"),
        85 | 86 => (Sky::Snow, "Snow showers"),
        95 => (Sky::Storm, "Thunderstorm"),
        96 | 99 => (Sky::Storm, "Storm with hail"),
        _ => (Sky::Cloudy, "—"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    /// 0 = Monday
    pub weekday: u32,
    pub code: i32,
    pub max: f32,
    pub min: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub code: i32,
    pub is_day: bool,
    pub days: Vec<Day>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WeatherState {
    NoCity,
    Loading { city: String },
    Ready { city: String, w: Weather, age_min: u32 },
    Failed { city: String, last: Option<Weather> },
}

/// Reads Open-Meteo's forecast answer.
pub fn parse_forecast(json: &str) -> Option<Weather> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let cur = v.get("current")?;
    let f = |o: &serde_json::Value, k: &str| o.get(k).and_then(|x| x.as_f64());
    let temp = f(cur, "temperature_2m")? as f32;
    let feels = f(cur, "apparent_temperature").map(|x| x as f32).unwrap_or(temp);
    let code = f(cur, "weather_code").unwrap_or(3.0) as i32;
    let is_day = f(cur, "is_day").map(|x| x > 0.5).unwrap_or(true);
    let mut days = Vec::new();
    if let Some(d) = v.get("daily") {
        let arr = |k: &str| d.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let (times, codes, maxs, mins) = (arr("time"), arr("weather_code"), arr("temperature_2m_max"), arr("temperature_2m_min"));
        for i in 0..times.len().min(codes.len()).min(maxs.len()).min(mins.len()) {
            let t = times[i].as_str().unwrap_or("");
            let parts: Vec<i32> = t.split('-').filter_map(|p| p.parse().ok()).collect();
            if parts.len() != 3 {
                continue;
            }
            let (Some(max), Some(min)) = (maxs[i].as_f64(), mins[i].as_f64()) else { continue };
            days.push(Day {
                weekday: weekday(parts[0], parts[1] as u32, parts[2] as u32),
                code: codes[i].as_f64().unwrap_or(3.0) as i32,
                max: max as f32,
                min: min as f32,
            });
        }
    }
    Some(Weather { temp, feels, code, is_day, days })
}

/// Reads Open-Meteo's place search answer: the first match.
pub fn parse_place(json: &str) -> Option<crate::settings::City> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let r = v.get("results")?.as_array()?.first()?;
    let name = r.get("name")?.as_str()?.to_string();
    let country = r.get("country").and_then(|x| x.as_str()).unwrap_or("").to_string();
    Some(crate::settings::City { name, country, lat: r.get("latitude")?.as_f64()?, lon: r.get("longitude")?.as_f64()? })
}

/// Encodes a city name for a web address.
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn forecast_path(lat: f64, lon: f64, fahrenheit: bool) -> String {
    format!(
        "/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,apparent_temperature,weather_code,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=6{}",
        if fahrenheit { "&temperature_unit=fahrenheit" } else { "" }
    )
}

pub fn place_path(name: &str) -> String {
    format!("/v1/search?name={}&count=1&language=en&format=json", url_encode(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays() {
        assert_eq!(weekday(2026, 12, 18), 4); // Friday
        assert_eq!(weekday(2024, 2, 29), 3); // Thursday
        assert_eq!(weekday(2000, 1, 1), 5); // Saturday
        assert_eq!(weekday(2027, 1, 3), 6); // Sunday
    }

    #[test]
    fn month_lengths_and_moves() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(add_months(2026, 12, 1), (2027, 1));
        assert_eq!(add_months(2026, 1, -1), (2025, 12));
        assert_eq!(add_months(2026, 5, -17), (2024, 12));
    }

    #[test]
    fn grid_monday_and_sunday() {
        // December 2026 starts on a Tuesday.
        let g = month_grid(2026, 12, true, Some((2026, 12, 18)));
        assert_eq!(g.len(), 42);
        assert_eq!((g[0].day, g[0].in_month), (30, false));
        assert_eq!((g[1].day, g[1].in_month), (1, true));
        assert!(g.iter().filter(|c| c.today).count() == 1);
        assert_eq!(g.iter().find(|c| c.today).unwrap().weekday, 4);
        let s = month_grid(2026, 12, false, None);
        assert_eq!((s[2].day, s[2].in_month), (1, true));
        assert_eq!(s[0].weekday, 6);
        assert_eq!(g.iter().filter(|c| c.in_month).count(), 31);
    }

    #[test]
    fn times() {
        let n = Names::default();
        let t = DateTime { hour: 0, minute: 5, ..Default::default() };
        assert_eq!(time_text(&t, false, &n), ("12:05".into(), "AM".into()));
        let t = DateTime { hour: 21, minute: 7, ..Default::default() };
        assert_eq!(time_text(&t, false, &n), ("9:07".into(), "PM".into()));
        assert_eq!(time_text(&t, true, &n), ("21:07".into(), "".into()));
        assert_eq!(mmss(83.4), "1:23");
        assert_eq!(mmss(3725.0), "1:02:05");
        assert_eq!(uptime_text(90061), "Up 1 d 1 h");
        assert_eq!(uptime_text(3720), "Up 1 h 2 min");
    }

    #[test]
    fn forecast_parses() {
        let j = r#"{"current":{"temperature_2m":17.4,"apparent_temperature":15.9,"weather_code":2,"is_day":1},
          "daily":{"time":["2026-12-18","2026-12-19"],"weather_code":[2,61],"temperature_2m_max":[19.0,16.5],"temperature_2m_min":[6.1,7.0]}}"#;
        let w = parse_forecast(j).unwrap();
        assert_eq!(w.code, 2);
        assert!(w.is_day);
        assert_eq!(w.days.len(), 2);
        assert_eq!(w.days[1].weekday, 5);
        assert_eq!(sky(w.days[1].code).0, Sky::Rain);
        assert!(parse_forecast("{}").is_none());
    }

    #[test]
    fn place_parses_and_encodes() {
        let j = r#"{"results":[{"name":"Islamabad","latitude":33.72,"longitude":73.04,"country":"Pakistan"}]}"#;
        let c = parse_place(j).unwrap();
        assert_eq!(c.name, "Islamabad");
        assert_eq!(c.country, "Pakistan");
        assert!(parse_place(r#"{"generationtime_ms":0.2}"#).is_none());
        assert_eq!(url_encode(" São Paulo "), "S%C3%A3o%20Paulo");
        assert!(place_path("New York").contains("name=New%20York"));
    }

    #[test]
    fn app_names() {
        assert_eq!(pretty_app_name("Spotify.exe"), "Spotify");
        assert_eq!(pretty_app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Media Player");
        assert_eq!(pretty_app_name("C:\\Apps\\coolplayer.exe"), "Coolplayer");
    }
}
