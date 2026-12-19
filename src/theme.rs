//! Colours for the dark and light looks and the accent colours.

use crate::settings::{Accent, Glass};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub accent: [u8; 3],
    pub glass: Glass,
}

pub type Rgba = [u8; 4];

impl Theme {
    pub fn new(dark: bool, accent: Accent, windows_accent: Option<[u8; 3]>, glass: Glass) -> Theme {
        Theme { dark, accent: accent_rgb(accent, windows_accent, dark), glass }
    }

    pub fn text(&self) -> Rgba {
        if self.dark {
            [255, 255, 255, 250]
        } else {
            [18, 20, 28, 245]
        }
    }

    pub fn text2(&self) -> Rgba {
        if self.dark {
            [255, 255, 255, 180]
        } else {
            [18, 20, 28, 170]
        }
    }

    pub fn text3(&self) -> Rgba {
        if self.dark {
            [255, 255, 255, 115]
        } else {
            [18, 20, 28, 110]
        }
    }

    /// Faint fill for tracks, button backs and empty rings.
    pub fn faint(&self) -> Rgba {
        if self.dark {
            [255, 255, 255, 34]
        } else {
            [18, 20, 28, 26]
        }
    }

    pub fn hover(&self) -> Rgba {
        if self.dark {
            [255, 255, 255, 40]
        } else {
            [18, 20, 28, 30]
        }
    }

    pub fn accent(&self) -> Rgba {
        [self.accent[0], self.accent[1], self.accent[2], 255]
    }

    /// Readable text on top of the accent colour.
    pub fn on_accent(&self) -> Rgba {
        let [r, g, b] = self.accent;
        let lum = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        if lum > 170.0 {
            [20, 20, 24, 255]
        } else {
            [255, 255, 255, 255]
        }
    }

    /// The colour laid over the glass.
    pub fn tint(&self) -> Rgba {
        match (self.glass, self.dark) {
            (Glass::Frosted, true) => [16, 18, 26, 92],
            (Glass::Frosted, false) => [250, 250, 253, 120],
            (Glass::Clear, true) => [14, 16, 24, 118],
            (Glass::Clear, false) => [255, 255, 255, 86],
            (Glass::Solid, true) => [26, 28, 36, 242],
            (Glass::Solid, false) => [246, 246, 249, 244],
        }
    }

    pub fn warn(&self) -> Rgba {
        [255, 170, 40, 255]
    }

    pub fn danger(&self) -> Rgba {
        [255, 80, 70, 255]
    }

    pub fn good(&self) -> Rgba {
        [52, 199, 89, 255]
    }
}

pub fn accent_rgb(a: Accent, windows: Option<[u8; 3]>, dark: bool) -> [u8; 3] {
    let pick = |d: [u8; 3], l: [u8; 3]| if dark { d } else { l };
    match a {
        Accent::Windows => match windows {
            Some(c) => readable(c, dark),
            None => pick([10, 132, 255], [0, 110, 230]),
        },
        Accent::Blue => pick([10, 132, 255], [0, 110, 230]),
        Accent::Violet => pick([191, 90, 242], [150, 60, 210]),
        Accent::Teal => pick([64, 200, 224], [0, 140, 170]),
        Accent::Pink => pick([255, 55, 120], [225, 30, 100]),
        Accent::Amber => pick([255, 170, 20], [210, 120, 0]),
        Accent::Green => pick([48, 209, 88], [20, 150, 60]),
        Accent::Red => pick([255, 69, 58], [215, 40, 35]),
    }
}

/// Windows accent colours can be very dark or very pale; nudge them so they
/// read on the glass.
pub fn readable(c: [u8; 3], dark: bool) -> [u8; 3] {
    let lum = |c: [u8; 3]| 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    let mut c = c;
    for _ in 0..12 {
        let l = lum(c);
        if dark && l < 110.0 {
            c = c.map(|v| (v as f32 + (255.0 - v as f32) * 0.15) as u8);
        } else if !dark && l > 150.0 {
            c = c.map(|v| (v as f32 * 0.85) as u8);
        } else {
            break;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_windows_accent_gets_lighter() {
        let c = accent_rgb(Accent::Windows, Some([0, 40, 90]), true);
        assert!(c[2] > 90);
        let c = accent_rgb(Accent::Windows, Some([250, 240, 200]), false);
        assert!(c[0] < 250);
        assert_eq!(accent_rgb(Accent::Blue, None, true), [10, 132, 255]);
    }
}
