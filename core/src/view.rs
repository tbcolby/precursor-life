//! What part of the universe shows, how large, and drawing it.

use crate::field::Edge;
use crate::pack::Bounds;
use crate::picture::{area, Area, Ink, Picture};
use crate::universe::Universe;

/// Dots for a cell when looking closely.
const CLOSE: [i32; 8] = [1, 2, 3, 4, 6, 8, 12, 16];
/// Closest and farthest.
pub const NEAR: i8 = CLOSE.len() as i8 - 1;
/// Farther out the edges of the screen would no longer fit in 64 bits.
pub const FAR: i8 = -54;
/// From this size on empty cells can keep a footprint.
const PRINTS: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// The cell in the middle.
    pub x: i64,
    pub y: i64,
    /// 0 and more: a cell is [`CLOSE`] dots wide. Less: a dot is 2, 4, 8 cells wide.
    pub zoom: i8,
}

impl Default for View {
    fn default() -> Self { Self { x: 0, y: 0, zoom: 5 } }
}

impl View {
    /// Dots a cell is wide, at least one.
    pub fn dots(&self) -> i32 { if self.zoom >= 0 { CLOSE[self.zoom as usize] } else { 1 } }

    /// How many cells it is so many dots down.
    pub fn down(&self, dots: i32) -> i64 { ((dots / self.dots()) as i64) << self.coarse() }

    /// A dot is 2 to this many cells wide.
    pub fn coarse(&self) -> u32 { (-self.zoom).max(0) as u32 }

    /// Dots of the map a screen of this size takes, and the map dot at its top left.
    fn frame(&self, w: i32, h: i32) -> (i32, i32, i64, i64) {
        let d = self.dots();
        let (mw, mh) = ((w + d - 1) / d, (h + d - 1) / d);
        (mw, mh, (self.x >> self.coarse()) - (mw / 2) as i64, (self.y >> self.coarse()) - (mh / 2) as i64)
    }

    /// The cells on a screen of this size.
    pub fn cells(&self, w: i32, h: i32) -> Bounds {
        let (mw, mh, x, y) = self.frame(w, h);
        let c = self.coarse();
        Bounds { x0: x << c, y0: y << c, x1: ((x + mw as i64) << c) - 1, y1: ((y + mh as i64) << c) - 1 }
    }

    /// Where a cell is on the screen, if a cell is a dot or more.
    pub fn place(&self, w: i32, h: i32, x: i64, y: i64) -> Option<Area> {
        let (mw, mh, x0, y0) = self.frame(w, h);
        let (x, y) = ((x >> self.coarse()) - x0, (y >> self.coarse()) - y0);
        let d = self.dots();
        ((0..mw as i64).contains(&x) && (0..mh as i64).contains(&y)).then(|| area(x as i32 * d, y as i32 * d, d, d))
    }

    /// Where a box of cells is on the screen. `None` if none of it is.
    pub fn around(&self, w: i32, h: i32, b: &Bounds) -> Option<Area> {
        let (_, _, x0, y0) = self.frame(w, h);
        let at = |v: i64, o: i64| (((v >> self.coarse()) - o).clamp(-9999, 9999)) as i32 * self.dots();
        let a = Area { x0: at(b.x0, x0), y0: at(b.y0, y0), x1: at(b.x1, x0) + self.dots(), y1: at(b.y1, y0) + self.dots() };
        (a.x1 > 0 && a.y1 > 0 && a.x0 < w && a.y0 < h).then_some(a)
    }

    /// The cell at a dot of the screen.
    pub fn cell_at(&self, w: i32, h: i32, px: i32, py: i32) -> (i64, i64) {
        let (_, _, x0, y0) = self.frame(w, h);
        ((x0 + px.div_euclid(self.dots()) as i64) << self.coarse(), (y0 + py.div_euclid(self.dots()) as i64) << self.coarse())
    }

    /// Look somewhere else, by parts of a screen of `w` by `h`: an eighth for 1.
    pub fn shift(&mut self, w: i32, h: i32, dx: i32, dy: i32) {
        let step = |size: i32| (((size / 8 / self.dots()).max(1)) as i64) << self.coarse();
        let far = 1i64 << 61;
        (self.x, self.y) = ((self.x + step(w) * dx as i64).clamp(-far, far), (self.y + step(w.min(h)) * dy as i64).clamp(-far, far));
    }

    pub fn zoom_by(&mut self, by: i8) { self.zoom = (self.zoom + by).clamp(FAR, NEAR); }

    /// The closest zoom, no closer than `most`, at which a box takes no more than `part` percent of the screen.
    fn fitting(b: &Bounds, w: i32, h: i32, part: u64, most: i8) -> i8 {
        let fits = |zoom: i8| {
            let v = View { zoom, ..View::default() };
            let across = |cells: u64, dots: i32| ((cells >> v.coarse()) * v.dots() as u64) * 100 <= dots as u64 * part;
            across(b.width(), w) && across(b.height(), h)
        };
        (FAR..=most).rev().find(|&z| fits(z)).unwrap_or(FAR)
    }

    /// See all of a box, comfortably.
    pub fn show(&mut self, b: &Bounds, w: i32, h: i32, most: i8) {
        self.zoom = Self::fitting(b, w, h, 80, most);
        (self.x, self.y) = (b.x0 + (b.width() / 2) as i64, b.y0 + (b.height() / 2) as i64);
    }

    /// See all of a box, as large as it goes.
    pub fn show_all(&mut self, b: &Bounds, w: i32, h: i32, most: i8) {
        self.zoom = Self::fitting(b, w, h, 100, most);
        (self.x, self.y) = (b.x0 + (b.width() / 2) as i64, b.y0 + (b.height() / 2) as i64);
    }

    /// Keep a changing box on the screen, moving as rarely as possible. True if it moved.
    pub fn follow(&mut self, b: &Bounds, w: i32, h: i32, most: i8) -> bool {
        let c = self.cells(w, h);
        let (mx, my) = ((c.width() / 20) as i64, (c.height() / 20) as i64);
        let out = b.x0 < c.x0 + mx || b.y0 < c.y0 + my || b.x1 > c.x1 - mx || b.y1 > c.y1 - my;
        let small = Self::fitting(b, w, h, 34, most) > self.zoom;
        if out || small {
            self.show(b, w, h, if out { self.zoom.min(most) } else { most });
        }
        out || small
    }

    /// What a dot or a cell on this screen means.
    pub fn scale_text(&self) -> String {
        match self.coarse() {
            0 if self.dots() == 1 => "one dot is one cell".into(),
            0 => format!("a cell is {} dots wide", self.dots()),
            c => format!("one dot is {} cells wide", crate::say::short(1u64 << c)),
        }
    }
}

/// Where life has been, as far as it was on the screen.
#[derive(Default)]
pub struct Trail {
    view: Option<View>,
    seen: Option<Picture>,
}

impl Trail {
    pub fn clear(&mut self) { *self = Self::default(); }

    fn add(&mut self, view: &View, map: &Picture) {
        let same = self.seen.as_ref().is_some_and(|s| s.size() == map.size());
        let seen = match (&mut self.seen, self.view) {
            (Some(s), Some(v)) if same && v == *view => s,
            (Some(s), Some(v)) if same && v.zoom == view.zoom => {
                // Moved along: take what is still on the screen.
                let mut n = Picture::new(map.size().0, map.size().1);
                let (dx, dy) = (view.x - v.x, view.y - v.y);
                for y in 0..map.size().1 {
                    for x in 0..map.size().0 {
                        let (ox, oy) = (x as i64 + dx, y as i64 + dy);
                        if ox >= 0 && oy >= 0 && ox < map.size().0 as i64 && oy < map.size().1 as i64 && s.get(ox as i32, oy as i32) {
                            n.dot(x, y, Ink::Dark);
                        }
                    }
                }
                *s = n;
                s
            }
            _ => self.seen.insert(Picture::new(map.size().0, map.size().1)),
        };
        self.view = Some(*view);
        for y in 0..map.size().1 {
            seen.row_mut(y).iter_mut().zip(map.row(y)).for_each(|(a, b)| *a |= b);
        }
    }
}

/// The cells that show, one dot each (or many cells to a dot).
pub fn map(u: &Universe, view: &View, w: i32, h: i32) -> Picture {
    let (mw, mh, x0, y0) = view.frame(w, h);
    let c = view.coarse();
    let mut m = Picture::new(mw, mh);
    let near = |v: i64| v.clamp(-1 << 20, 1 << 20) as i32;
    let field = u.each_tile(|tx, ty, rows| {
        let (px, py) = (near((tx >> c) - x0), near((ty >> c) - y0));
        if px <= -32 || py <= -32 || px >= mw || py >= mh {
            return;
        }
        match c {
            0 => rows.iter().enumerate().filter(|r| *r.1 != 0).for_each(|(y, r)| m.bits_at(px, py + y as i32, *r, Ink::Dark)),
            1..=4 => rows.chunks(1 << c).enumerate().for_each(|(y, r)| {
                let bits = (0..c).fold(r.iter().fold(0, |a, b| a | b), |b, _| halve(b));
                if bits != 0 {
                    m.bits_at(px, py + y as i32, bits, Ink::Dark);
                }
            }),
            _ => m.dot(px, py, Ink::Dark),
        }
    });
    let done = field
        || u.each_picture(&view.cells(w, h), c as u8, &mut |x, y, rows| {
            let (px, py) = (near((x >> c) - x0), near((y >> c) - y0));
            rows.iter().enumerate().filter(|r| *r.1 != 0).for_each(|(y, r)| m.bits_at(px, py + y as i32, *r, Ink::Dark));
        });
    if !done {
        u.each_square(&view.cells(w, h), c as u8, &mut |x, y, bits| {
            let (px, py) = (near((x >> c) - x0), near((y >> c) - y0));
            match c {
                0..=2 => bits.to_le_bytes().chunks(1 << c).enumerate().for_each(|(y, r)| {
                    let bits = (0..c).fold(r.iter().fold(0, |a, b| a | *b as u32), |b, _| halve(b));
                    if bits != 0 {
                        m.bits_at(px, py + y as i32, bits, Ink::Dark);
                    }
                }),
                _ => m.dot(px, py, Ink::Dark),
            }
        });
    }
    m
}

/// Half as many bits: each says whether one of two was set.
fn halve(v: u32) -> u32 {
    let v = (v | v >> 1) & 0x5555_5555;
    let v = (v | v >> 1) & 0x3333_3333;
    let v = (v | v >> 2) & 0x0f0f_0f0f;
    let v = (v | v >> 4) & 0x00ff_00ff;
    (v | v >> 8) & 0xffff
}

/// How the universe is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Light cells on a dark sky.
    pub night: bool,
    pub trail: bool,
    /// Marks between the cells, to draw by.
    pub grid: bool,
}

/// Draw the universe into the top `h` rows of a picture. Returns what is seen, with a
/// dot for each cell or for many.
pub fn draw(p: &mut Picture, u: &Universe, view: &View, h: i32, style: Style, trail: &mut Trail) -> Picture {
    let w = p.size().0;
    let m = map(u, view, w, h);
    let d = view.dots();
    let (sky, ink) = if style.night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    p.fill(area(0, 0, w, h), sky);
    let to = |x: i32, y: i32, w: i32, h: i32| area(x * d, y * d, w, h);
    if d == 1 {
        for y in 0..h {
            let last = if w % 32 == 0 { !0 } else { (1u32 << (w % 32)) - 1 };
            let n = p.row(y).len();
            for (i, (a, b)) in p.row_mut(y).iter_mut().zip(m.row(y)).enumerate() {
                *a = if style.night { !b & if i + 1 == n { last } else { !0 } } else { *b };
            }
        }
    } else if d == 2 {
        // The usual size for a crowd: sixteen cells at once.
        for y in 0..m.size().1.min((h + 1) / 2) {
            for (i, word) in m.row(y).iter().enumerate().filter(|w| *w.1 != 0) {
                for (k, half) in [word & 0xffff, word >> 16].into_iter().enumerate() {
                    for row in y * 2..(y * 2 + 2).min(h) {
                        p.bits_at((i * 2 + k) as i32 * 32, row, apart(half) * 3, ink);
                    }
                }
            }
        }
    } else {
        let gap = (d >= 6) as i32;
        for y in 0..m.size().1.min((h + d - 1) / d) {
            let tall = (d - gap).min(h - y * d);
            for (i, word) in m.row(y).iter().enumerate() {
                let mut bits = *word;
                while bits != 0 {
                    let x = bits.trailing_zeros();
                    let n = if gap == 0 { (bits >> x).trailing_ones() } else { 1 };
                    bits &= if x + n >= 32 { 0 } else { !0 << (x + n) };
                    let a = to(i as i32 * 32 + x as i32, y, n as i32 * d - gap, tall);
                    p.fill(a, ink);
                    if d >= 12 {
                        // Round corners.
                        for (x, y) in [(a.x0, a.y0), (a.x1 - 1, a.y0), (a.x0, a.y1 - 1), (a.x1 - 1, a.y1 - 1)] {
                            if y < h {
                                p.dot(x, y, sky);
                            }
                        }
                    }
                }
            }
        }
    }
    fading(p, u, view, h, ink);
    if style.trail && d >= PRINTS {
        trail.add(view, &m);
        let size = 1 + (d >= 12) as i32;
        if let Some(s) = &trail.seen {
            for y in 0..m.size().1 {
                for (i, (seen, now)) in s.row(y).iter().zip(m.row(y)).enumerate() {
                    let mut bits = seen & !now;
                    while bits != 0 {
                        let x = i as i32 * 32 + bits.trailing_zeros() as i32;
                        bits &= bits - 1;
                        let a = to(x, y, 0, 0);
                        let mid = (d - 1) / 2;
                        if a.y0 + mid + size <= h {
                            p.fill(area(a.x0 + mid, a.y0 + mid, size, size), ink);
                        }
                    }
                }
            }
        }
    } else {
        trail.clear();
    }
    if style.grid && d >= 6 {
        for y in 1..=h / d {
            for x in 1..=w / d {
                if y * d - 1 < h {
                    p.dot(x * d - 1, y * d - 1, ink);
                }
            }
        }
    }
    if let Some(wall) = u.walls() {
        let (_, _, x0, y0) = view.frame(w, h);
        let c = view.coarse();
        let at = |v: i32, o: i64| (((v as i64) >> c) - o).clamp(-9999, 9999) as i32 * d;
        let a = Area { x0: at(0, x0) - 2, y0: at(0, y0) - 2, x1: at(wall.w, x0) + 1, y1: (at(wall.h, y0) + 1).min(h + 9) };
        // Dots where one can go through.
        let (across, down) = match wall.edge {
            Edge::Dead => (1, 1),
            Edge::Ring => (1, 3),
            Edge::Torus | Edge::Twisted => (3, 3),
        };
        frame_in(p, a, h, across, down, ink);
    }
    m
}

/// Sixteen bits, each with a gap after it.
fn apart(bits: u32) -> u32 {
    let b = (bits | bits << 8) & 0x00ff_00ff;
    let b = (b | b << 4) & 0x0f0f_0f0f;
    let b = (b | b << 2) & 0x3333_3333;
    (b | b << 1) & 0x5555_5555
}

/// Cells that have died and still take up their place: the longer ago, the smaller.
fn fading(p: &mut Picture, u: &Universe, view: &View, h: i32, ink: Ink) {
    let last = u.rule().kinds as i32 - 2;
    let (w, d) = (p.size().0, view.dots());
    // From far away only those that live are seen.
    if last < 1 || view.coarse() > 0 || d < 2 {
        return;
    }
    let (_, _, x0, y0) = view.frame(w, h);
    u.each_kind(|tx, ty, [_, a, b, e]| {
        for y in 0..32 {
            let mut left = a[y] | b[y] | e[y];
            if d == 2 {
                // There is room for one size only.
                let (x, y) = (tx - x0, ty + y as i64 - y0);
                if left != 0 && y >= 0 && y * 2 < h as i64 {
                    p.bits_at(x as i32 * 2, y as i32 * 2, apart(left & 0xffff) * 3, ink);
                    p.bits_at(x as i32 * 2 + 32, y as i32 * 2, apart(left >> 16) * 3, ink);
                }
                continue;
            }
            if d < 6 {
                // A line for a stretch of them: less to paint than a square for each.
                let y = (ty + y as i64 - y0) as i32 * d + 1;
                while left != 0 && (0..h).contains(&y) {
                    let i = left.trailing_zeros();
                    let n = (left >> i).trailing_ones();
                    left &= if i + n >= 32 { 0 } else { !0 << (i + n) };
                    p.fill(area((tx + i as i64 - x0) as i32 * d, y, n as i32 * d, 1), ink);
                }
                continue;
            }
            while left != 0 {
                let i = left.trailing_zeros();
                left &= left - 1;
                let long = (a[y] >> i & 1) as i32 + 2 * (b[y] >> i & 1) as i32 + 4 * (e[y] >> i & 1) as i32;
                let side = (d * (last + 1 - long) / (last + 2)).max(1);
                let (x, y) = ((tx + i as i64 - x0) as i32 * d + (d - side) / 2, (ty + y as i64 - y0) as i32 * d + (d - side) / 2);
                if x >= 0 && y >= 0 && x + side <= w && y + side <= h {
                    p.fill(area(x, y, side, side), ink);
                }
            }
        }
    });
}

/// A frame of which nothing reaches below `h`; every so many dots.
fn frame_in(p: &mut Picture, a: Area, h: i32, across: i32, down: i32, ink: Ink) {
    let w = p.size().0;
    for y in [a.y0, a.y1 - 1].into_iter().filter(|y| (0..h).contains(y)) {
        (a.x0.max(0)..a.x1.min(w)).filter(|x| x % across == 0).for_each(|x| p.dot(x, y, ink));
    }
    for x in [a.x0, a.x1 - 1].into_iter().filter(|x| (0..w).contains(x)) {
        (a.y0.max(0)..a.y1.min(h)).filter(|y| y % down == 0).for_each(|y| p.dot(x, y, ink));
    }
}
