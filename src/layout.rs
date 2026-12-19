//! Where widgets go: first placement, tidy arranging and snapping while
//! dragging. Everything is in screen pixels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl R {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> R {
        R { x, y, w, h }
    }
    pub fn r(&self) -> i32 {
        self.x + self.w
    }
    pub fn b(&self) -> i32 {
        self.y + self.h
    }
    pub fn overlaps(&self, o: &R) -> bool {
        self.x < o.r() && o.x < self.r() && self.y < o.b() && o.y < self.b()
    }
    pub fn grow(&self, by: i32) -> R {
        R::new(self.x - by, self.y - by, self.w + 2 * by, self.h + 2 * by)
    }
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.r() && y < self.b()
    }
}

/// Finds a free spot for a panel of `w` x `h`, filling columns from the
/// right edge of the work area, top to bottom. `taken` are other panels.
pub fn free_spot(work: R, taken: &[R], w: i32, h: i32, margin: i32, gap: i32) -> (i32, i32) {
    let mut x = work.r() - margin - w;
    while x >= work.x + margin {
        let mut y = work.y + margin;
        while y + h <= work.b() - margin {
            let cand = R::new(x, y, w, h);
            if let Some(hit) = taken.iter().find(|t| t.grow(gap - 1).overlaps(&cand)) {
                y = hit.b() + gap;
                continue;
            }
            return (x, y);
        }
        x -= w + gap;
    }
    // The screen is full: stack on top of the first spot.
    (work.r() - margin - w, work.y + margin)
}

/// Lays out panels in tidy, evenly filled columns from the top-right
/// corner, in order.
pub fn arrange(work: R, sizes: &[(i32, i32)], margin: i32, gap: i32) -> Vec<(i32, i32)> {
    let avail = (work.h - 2 * margin).max(1);
    let total: i32 = sizes.iter().map(|s| s.1 + gap).sum::<i32>() - gap;
    let cols = ((total + avail - 1) / avail).max(1);
    let target = (total as f32 / cols as f32 * 1.15) as i32;
    let mut out = Vec::new();
    let (mut x, mut y, mut col_w, mut used) = (work.r() - margin, work.y + margin, 0, 0);
    for &(w, h) in sizes {
        let next = used + if used > 0 { gap } else { 0 } + h;
        if used > 0 && (next > target.max(h) || next > avail) {
            x -= col_w + gap;
            y = work.y + margin;
            col_w = 0;
            used = 0;
        }
        if used > 0 {
            y += gap;
            used += gap;
        }
        col_w = col_w.max(w);
        out.push((x - w, y));
        y += h;
        used += h;
    }
    out
}

/// Snaps a dragged panel to the screen's edges (keeping `margin` away) and
/// to the edges of other panels (keeping `gap` between them).
pub fn snap(p: R, others: &[R], work: R, margin: i32, gap: i32, reach: i32) -> (i32, i32) {
    let mut best_x: Option<(i32, i32)> = None; // (distance, new x)
    let mut best_y: Option<(i32, i32)> = None;
    let try_x = |target: i32, best: &mut Option<(i32, i32)>| {
        let d = (p.x - target).abs();
        if d <= reach && best.map(|b| d < b.0).unwrap_or(true) {
            *best = Some((d, target));
        }
    };
    try_x(work.x + margin, &mut best_x);
    try_x(work.r() - margin - p.w, &mut best_x);
    let try_y = |target: i32, best: &mut Option<(i32, i32)>| {
        let d = (p.y - target).abs();
        if d <= reach && best.map(|b| d < b.0).unwrap_or(true) {
            *best = Some((d, target));
        }
    };
    try_y(work.y + margin, &mut best_y);
    try_y(work.b() - margin - p.h, &mut best_y);
    for o in others {
        // Only line up with panels that are near on the other axis.
        let near_v = p.y < o.b() + reach * 3 && o.y < p.b() + reach * 3;
        let near_h = p.x < o.r() + reach * 3 && o.x < p.r() + reach * 3;
        if near_v {
            for t in [o.x, o.r() - p.w, o.r() + gap, o.x - gap - p.w] {
                let d = (p.x - t).abs();
                if d <= reach && best_x.map(|b| d < b.0).unwrap_or(true) {
                    best_x = Some((d, t));
                }
            }
        }
        if near_h {
            for t in [o.y, o.b() - p.h, o.b() + gap, o.y - gap - p.h] {
                let d = (p.y - t).abs();
                if d <= reach && best_y.map(|b| d < b.0).unwrap_or(true) {
                    best_y = Some((d, t));
                }
            }
        }
    }
    (best_x.map(|b| b.1).unwrap_or(p.x), best_y.map(|b| b.1).unwrap_or(p.y))
}

/// Keeps a panel at least partly on one of the screens; returns the moved
/// position if it had fallen off (a screen was unplugged, say).
pub fn keep_on_screen(p: R, works: &[R]) -> (i32, i32) {
    let (cx, cy) = p.center();
    if works.iter().any(|w| w.contains(cx, cy)) {
        return (p.x, p.y);
    }
    let Some(w) = works.first() else { return (p.x, p.y) };
    let x = p.x.clamp(w.x, (w.r() - p.w).max(w.x));
    let y = p.y.clamp(w.y, (w.b() - p.h).max(w.y));
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrange_fills_right_column_then_next() {
        let work = R::new(0, 0, 1920, 1040);
        let pos = arrange(work, &[(300, 150), (300, 292), (300, 150), (300, 214), (300, 170), (300, 170)], 24, 16);
        assert_eq!(pos[0], (1920 - 24 - 300, 24));
        assert_eq!(pos[1], (1596, 24 + 150 + 16));
        assert_eq!(pos[2], (1596, 24 + 150 + 16 + 292 + 16));
        // The rest go in a second column, so the two are about even.
        assert_eq!(pos[3], (1596 - 316, 24));
        assert_eq!(pos[5], (1280, 24 + 214 + 16 + 170 + 16));
        // A tall screen keeps them all in one column.
        let pos = arrange(R::new(0, 0, 1080, 1900), &[(300, 150), (300, 292), (300, 150)], 24, 16);
        assert!(pos.iter().all(|p| p.0 == 1080 - 24 - 300));
    }

    #[test]
    fn snaps_to_edge_and_neighbour() {
        let work = R::new(0, 0, 1920, 1040);
        let other = R::new(1000, 100, 300, 150);
        // Just under the other panel, slightly off: lines up and keeps the gap.
        let (x, y) = snap(R::new(1006, 262, 300, 150), &[other], work, 24, 16, 12);
        assert_eq!((x, y), (1000, 266));
        // Near the right edge of the screen.
        let (x, _) = snap(R::new(1590, 500, 300, 150), &[], work, 24, 16, 12);
        assert_eq!(x, 1596);
        // Far from everything: stays put.
        assert_eq!(snap(R::new(500, 500, 300, 150), &[other], work, 24, 16, 12), (500, 500));
    }

    #[test]
    fn lost_panel_comes_back() {
        let works = [R::new(0, 0, 1920, 1040)];
        assert_eq!(keep_on_screen(R::new(2500, 300, 300, 150), &works), (1620, 300));
        assert_eq!(keep_on_screen(R::new(100, 100, 300, 150), &works), (100, 100));
    }
}
