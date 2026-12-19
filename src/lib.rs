//! Glass Widgets: desktop widgets for Windows. This library holds the
//! drawing and logic, so it can be tested and previewed on any system;
//! src/win holds the Windows app.

pub mod data;
pub mod draw;
pub mod icons;
pub mod layout;
pub mod settings;
pub mod text;
pub mod theme;
pub mod widgets;

use draw::{Backdrop, Canvas, MARGIN};
use settings::Kind;
use text::TextEngine;
use theme::Theme;
use tiny_skia::Pixmap;
use widgets::{Button, View};

/// Window size in device pixels for a widget at scale `s`.
pub fn window_size(kind: Kind, s: f32) -> (u32, u32) {
    let (w, h) = widgets::size(kind);
    (((w + 2.0 * MARGIN) * s).ceil() as u32, ((h + 2.0 * MARGIN) * s).ceil() as u32)
}

#[derive(Clone, Copy, PartialEq)]
struct BaseKey {
    kind: Kind,
    s: u32,
    theme: Theme,
    backdrop: u64,
    win: (i32, i32),
    hovered: bool,
}

/// Draws one widget window. The glass panel underneath is kept and reused
/// until its look, size or place changes, so a clock tick only redraws the
/// text.
#[derive(Default)]
pub struct Painter {
    base: Option<(BaseKey, Pixmap)>,
}

impl Painter {
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        out: &mut Pixmap,
        kind: Kind,
        s: f32,
        theme: &Theme,
        backdrop: Option<(&Backdrop, u64)>,
        win: (i32, i32),
        hovered: bool,
        te: &mut TextEngine,
        view: &View,
    ) -> Vec<Button> {
        let (w, h) = widgets::size(kind);
        let frosted = theme.glass == settings::Glass::Frosted && backdrop.is_some();
        let key = BaseKey {
            kind,
            s: s.to_bits(),
            theme: *theme,
            backdrop: backdrop.map(|b| b.1).unwrap_or(0),
            win: if frosted { win } else { (0, 0) },
            hovered,
        };
        let fresh = matches!(&self.base, Some((k, p)) if *k == key && p.width() == out.width() && p.height() == out.height());
        if !fresh {
            let mut base = Pixmap::new(out.width(), out.height()).unwrap();
            draw::glass_panel(&mut base, s, w, h, theme, backdrop.map(|b| b.0), win, hovered);
            self.base = Some((key, base));
        }
        if let Some((_, base)) = &self.base {
            out.data_mut().copy_from_slice(base.data());
        }
        let mut c = Canvas { pix: out, s, ox: MARGIN * s, oy: MARGIN * s };
        widgets::draw(kind, &mut c, te, theme, view)
    }

    /// Frees the kept panel (it is rebuilt on the next draw).
    pub fn forget(&mut self) {
        self.base = None;
    }
}
