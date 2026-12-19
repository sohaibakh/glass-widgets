//! Settings, saved as JSON in %APPDATA%\GlassWidgets\settings.json.
//! Unknown or missing fields fall back to their defaults, so an older or
//! hand-edited file still loads.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Clock,
    Calendar,
    Music,
    System,
    Weather,
    Notes,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Clock, Kind::Calendar, Kind::Music, Kind::System, Kind::Weather, Kind::Notes];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Clock => "Clock",
            Kind::Calendar => "Calendar",
            Kind::Music => "Music",
            Kind::System => "System",
            Kind::Weather => "Weather",
            Kind::Notes => "Notes",
        }
    }

    pub fn index(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    MatchWindows,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    Windows,
    Blue,
    Violet,
    Teal,
    Pink,
    Amber,
    Green,
    Red,
}

impl Accent {
    pub const ALL: [Accent; 8] =
        [Accent::Windows, Accent::Blue, Accent::Violet, Accent::Teal, Accent::Pink, Accent::Amber, Accent::Green, Accent::Red];

    pub fn label(self) -> &'static str {
        match self {
            Accent::Windows => "Windows accent colour",
            Accent::Blue => "Blue",
            Accent::Violet => "Violet",
            Accent::Teal => "Teal",
            Accent::Pink => "Pink",
            Accent::Amber => "Amber",
            Accent::Green => "Green",
            Accent::Red => "Red",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Glass {
    /// The wallpaper behind, blurred: looks like frosted glass.
    Frosted,
    /// See-through tint.
    Clear,
    /// Nearly solid panel.
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.85,
            Size::Medium => 1.0,
            Size::Large => 1.2,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub on: bool,
    /// Top-left corner of the widget's window, in screen pixels. None until
    /// it has been placed.
    pub x: Option<i32>,
    pub y: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct City {
    pub name: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub accent: Accent,
    pub glass: Glass,
    pub size: Size,
    pub snap: bool,
    pub locked: bool,
    pub hidden: bool,
    pub clock: Place,
    pub calendar: Place,
    pub music: Place,
    pub system: Place,
    pub weather: Place,
    pub notes: Place,
    /// None follows Windows.
    pub clock_24h: Option<bool>,
    pub clock_seconds: bool,
    pub clock_analog: bool,
    /// None follows Windows.
    pub week_starts_monday: Option<bool>,
    pub music_hide_when_idle: bool,
    pub weather_city: Option<City>,
    pub fahrenheit: bool,
    pub note: String,
}

impl Default for Settings {
    fn default() -> Settings {
        let on = Place { on: true, x: None, y: None };
        Settings {
            theme: ThemeMode::MatchWindows,
            accent: Accent::Windows,
            glass: Glass::Frosted,
            size: Size::Medium,
            snap: true,
            locked: false,
            hidden: false,
            clock: on.clone(),
            calendar: on.clone(),
            music: on.clone(),
            system: on.clone(),
            weather: on.clone(),
            notes: on,
            clock_24h: None,
            clock_seconds: false,
            clock_analog: false,
            week_starts_monday: None,
            music_hide_when_idle: false,
            weather_city: None,
            fahrenheit: false,
            note: String::new(),
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn place(&self, k: Kind) -> &Place {
        match k {
            Kind::Clock => &self.clock,
            Kind::Calendar => &self.calendar,
            Kind::Music => &self.music,
            Kind::System => &self.system,
            Kind::Weather => &self.weather,
            Kind::Notes => &self.notes,
        }
    }

    pub fn place_mut(&mut self, k: Kind) -> &mut Place {
        match k {
            Kind::Clock => &mut self.clock,
            Kind::Calendar => &mut self.calendar,
            Kind::Music => &mut self.music,
            Kind::System => &mut self.system,
            Kind::Weather => &mut self.weather,
            Kind::Notes => &mut self.notes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults() {
        let s = Settings::parse(r#"{"accent":"Pink","clock":{"on":false}}"#);
        assert_eq!(s.accent, Accent::Pink);
        assert!(!s.clock.on);
        assert!(s.calendar.on);
        assert_eq!(s.glass, Glass::Frosted);
    }

    #[test]
    fn broken_file_gives_defaults() {
        assert_eq!(Settings::parse("not json"), Settings::default());
    }

    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.weather_city = Some(City { name: "Lahore".into(), country: "Pakistan".into(), lat: 31.5, lon: 74.3 });
        s.place_mut(Kind::Notes).x = Some(-300);
        s.note = "Buy milk\nCall Ali".into();
        assert_eq!(Settings::parse(&s.to_json()), s);
    }
}
