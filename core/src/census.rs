//! The microscope: what is on the board? Everything is cut into things, each of them
//! runs alone on a small board, and what it does is measured. A name comes from the
//! library, whichever way round the thing lies and whatever moment it is in. What
//! makes no sense alone is put together with what it touches: so parts become guns.
//!
//! It works in small pieces, so that keys are never late.

use crate::known::KNOWN;
use crate::library::Fact;
use crate::pack::{Bounds, Pack};
use crate::rule::{Rule, LIFE};
use crate::slide::{Slide, AROUND, SIDE};

/// Generations after which something alone should be itself again.
const LONGEST: u32 = 200;
/// If parts were missing, it is complete after this many.
const WHOLE: u32 = 48;
/// The longest beat of a gun that is looked for, and generations it is watched.
const BEAT: usize = 130;
const WATCH: usize = 560;
/// Generations in which parts have to meet to belong together.
const MEET: u32 = 150;
/// More things than this get no place of their own, only a count.
const PLACES: usize = 600;
/// Things of more cells, or wider, are a crowd.
const CROWD: usize = 900;
const WIDE: i32 = 100;
/// Parts of one thing, and how often it is tried.
const PARTS: usize = 12;
const TRIES: usize = 24;
/// Work for that in all, in hundreds of instructions: three seconds.
const LONG: u32 = 3_000_000;

/// Around what is in view, so that nothing in it is seen without its other half.
pub const MARGIN: i64 = 24;

/// Cells beside each other, from wherever the first one is.
type Cells = Vec<(i32, i32)>;

/// All things that are alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// The number of the library's machine.
    pub name: Option<u16>,
    /// What it does if it is left alone. `None`: it goes on changing.
    pub fact: Option<Fact>,
    /// Cells of the first one.
    pub cells: u32,
    pub count: u32,
    /// The same for all turns and moments. 0 for what goes on changing, [`EDGE`] for what
    /// lies at an edge.
    id: u64,
}

const EDGE: u64 = 1;

impl Kind {
    /// The same for all turns and moments.
    pub fn id(&self) -> u64 { self.id }

    /// It touches the edge of its world: there it does other things than alone.
    pub fn at_the_edge(&self) -> bool { self.id == EDGE }
}

/// One of them, and the box around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thing {
    pub x: i64,
    pub y: i64,
    pub w: u16,
    pub h: u16,
    pub kind: u16,
    /// Where one of its cells is, from the corner.
    seed: (u16, u16),
    /// Another one lies so close that it looks like one.
    close: bool,
}

impl Thing {
    /// Is it as large as this?
    fn is(&self, s: &Shape) -> bool { (self.w as i32, self.h as i32) == (s.w, s.h) }
}

/// Parts that are being put together.
struct Group {
    parts: Vec<usize>,
    /// The restless one it began with.
    first: usize,
}

pub struct Census {
    cells: Pack,
    /// Cells that were counted, a bit for each, block by block.
    seen: Vec<u64>,
    block: usize,
    /// Things and kinds so far.
    pub things: Vec<Thing>,
    pub kinds: Vec<Kind>,
    /// Shapes that came up already.
    known: Vec<(u64, u16)>,
    /// Restless ones that are still to be looked at.
    left: Vec<usize>,
    /// More parts of a thing: its number, and one of their cells.
    parts: Vec<(usize, i64, i64)>,
    /// Only what is in here is listed, and only this much around it is known.
    only: Option<Bounds>,
    /// The world ends here.
    walls: Option<(i64, i64)>,
    group: Option<Group>,
    slide: Slide,
    rule: Rule,
    /// There were more things than places.
    pub more: bool,
    pub done: bool,
    /// Work, in hundreds of instructions, and what is left for putting parts together.
    spent: u32,
    room: u32,
}

/// Where a shape is, what it is, and what it is whichever way round.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub n: u32,
    pub id: u64,
    pub any: u64,
}

fn mix(a: i32, b: i32) -> u64 {
    let v = ((a as u32 as u64) << 16 | b as u32 as u64).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (v ^ v >> 29).wrapping_mul(0xBF58_476D_1CE4_E5B9)
}

/// The box around cells: left, top, right, bottom.
fn around(cells: impl Iterator<Item = (i32, i32)>) -> Option<(i32, i32, i32, i32)> {
    cells.fold(None, |b, (x, y)| Some(b.map_or((x, y, x, y), |(l, t, r, d): (i32, i32, i32, i32)| (l.min(x), t.min(y), r.max(x), d.max(y)))))
}

impl Shape {
    pub fn of(cells: impl Iterator<Item = (i32, i32)> + Clone) -> Option<Shape> {
        let (l, t, r, d) = around(cells.clone())?;
        let (mut n, mut all) = (0, [0u64; 8]);
        for (x, y) in cells {
            n += 1;
            let (a, b, c, e) = (x - l, r - x, y - t, d - y);
            for (sum, (p, q)) in all.iter_mut().zip([(a, c), (b, c), (a, e), (b, e), (c, a), (c, b), (e, a), (e, b)]) {
                *sum = sum.wrapping_add(mix(p, q));
            }
        }
        Some(Shape { x: l, y: t, w: r - l + 1, h: d - t + 1, n, id: all[0], any: all.into_iter().min()? })
    }
}

/// What something does that was watched alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub fact: Fact,
    /// The same for all turns and moments.
    pub id: u64,
    /// Cells that were missing: sparks it has thrown off and does without.
    pub missing: Cells,
}

/// Put cells into the middle of a slide.
fn lay(s: &mut Slide, cells: &[(i32, i32)]) -> Option<(i32, i32)> {
    let (l, t, r, d) = around(cells.iter().copied())?;
    if r - l >= WIDE || d - t >= WIDE {
        return None;
    }
    let by = (SIDE / 2 - (l + r + 1) / 2, SIDE / 2 - (t + d + 1) / 2);
    s.clear();
    cells.iter().for_each(|(x, y)| {
        s.set(x + by.0, y + by.1, true);
    });
    Some(by)
}

/// Is it itself again some time? Then what it is.
pub fn alone(s: &mut Slide, cells: &[(i32, i32)], spent: &mut u32) -> Option<Found> {
    let by = lay(s, cells)?;
    let first = Shape::of(s.cells())?;
    let (mut like, mut from) = (first, 0);
    let mut fact = None;
    for g in 1..=LONGEST {
        *spent += s.cost();
        if s.step() {
            return None;
        }
        let n = s.population();
        if n == 0 || n > 3 * first.n + 60 {
            return None;
        }
        if n != like.n && g != WHOLE {
            continue;
        }
        *spent += n * 5;
        let now = Shape::of(s.cells())?;
        if now.id == like.id && (now.w, now.h) == (like.w, like.h) {
            fact = Some((g - from, now.x - like.x, now.y - like.y));
            break;
        }
        if g == WHOLE {
            (like, from) = (now, g);
        }
    }
    let (round, dx, dy) = fact?;
    // Once more, for the smallest of all its shapes.
    lay(s, cells)?;
    let mut missing = Vec::new();
    if from > 0 {
        // The same moment, when it is complete.
        let times = from.div_ceil(round);
        for _ in 0..times * round {
            s.step();
            *spent += s.cost();
        }
        let back = (times as i32 * dx + by.0, times as i32 * dy + by.1);
        if !cells.iter().all(|c| s.get(c.0 + back.0, c.1 + back.1)) {
            return None;
        }
        missing = s.cells().map(|(x, y)| (x - back.0, y - back.1)).filter(|c| !cells.contains(c)).collect();
    }
    let mut id = Shape::of(s.cells())?.any;
    let fact = match (round, dx, dy) {
        (1, 0, 0) => Fact::Still,
        (_, 0, 0) => Fact::Again(round),
        _ => Fact::Flies(round, dx.unsigned_abs(), dy.unsigned_abs()),
    };
    for _ in 1..round {
        s.step();
        let now = Shape::of(s.cells())?;
        *spent += s.cost() + now.n * 5;
        id = id.min(now.any);
    }
    Some(Found { fact, id, missing })
}

/// Does it stay as it is, beat for beat, and send something out every time?
pub fn gun(s: &mut Slide, cells: &[(i32, i32)], spent: &mut u32) -> Option<Found> {
    let by = lay(s, cells)?;
    let (l, t, r, d) = around(s.cells())?;
    let (l, t, r, d) = (l - 1, t - 1, r + 1, d + 1);
    let inside = |s: &Slide| s.cells().filter(|&(x, y)| x >= l && x <= r && y >= t && y <= d).fold(0u64, |a, (x, y)| a.wrapping_add(mix(x, y)));
    // What leaves goes at a quarter of light speed at least.
    let settled = 4 * (r - l).max(d - t) as usize;
    let mut was: Vec<u64> = Vec::with_capacity(WATCH);
    let mut all: Vec<u32> = Vec::with_capacity(WATCH);
    let (beat, at) = loop {
        let at = was.len();
        was.push(inside(s));
        let n = s.population();
        all.push(n + s.gone);
        *spent += s.cost() + n / 2;
        if at >= settled + 32 && at % 8 == 0 {
            let same = |p: usize| (0..p.max(32)).all(|k| at >= k + p + settled / 2 && was[at - k] == was[at - k - p]);
            if let Some(p) = (1..=BEAT).find(|p| same(*p)) {
                break (p, at);
            }
        }
        if at + 1 >= WATCH || n == 0 || n > 900 {
            return None;
        }
        s.step();
    };
    let more = all[at].checked_sub(all[at - beat]).filter(|m| *m > 0)?;
    // It has to be this very thing that beats, not what became of it.
    let when = at / beat * beat;
    lay(s, cells)?;
    for _ in 0..when {
        *spent += s.cost();
        s.step();
    }
    if !cells.iter().all(|(x, y)| s.get(x + by.0, y + by.1)) {
        return None;
    }
    let mut id = u64::MAX;
    for _ in 0..beat {
        let any = if s.rule == LIFE { without_gliders(s) } else { Shape::of(s.cells()).map(|s| s.any) };
        if let Some(any) = any {
            id = id.min(any);
        }
        *spent += 2 * s.cost() + s.population() * 30;
        s.step();
    }
    Some(Found { fact: Fact::Gun(beat as u32, more), id, missing: Vec::new() })
}

/// The shape of all that isn't a glider.
fn without_gliders(s: &Slide) -> Option<u64> {
    let mut rest: Cells = Vec::new();
    let mut left: Cells = s.cells().collect();
    while let Some(first) = left.pop() {
        let mut part = vec![first];
        let mut at = 0;
        while at < part.len() {
            let (x, y) = part[at];
            left.retain(|c| {
                let near = (c.0 - x).abs() <= 2 && (c.1 - y).abs() <= 2;
                if near {
                    part.push(*c);
                }
                !near
            });
            at += 1;
        }
        let glider = part.len() == 5 && Shape::of(part.iter().copied()).is_some_and(|s| GLIDER.contains(&s.any));
        if !glider {
            rest.extend(part);
        }
    }
    Shape::of(rest.into_iter()).map(|s| s.any)
}

/// The two shapes of a glider.
const GLIDER: [u64; 2] = crate::known::GLIDER;

impl Census {
    /// Of all these cells.
    pub fn new(cells: Pack) -> Self { Self::of(cells, None, None) }

    /// Under another rule. The library is for Life: then nothing has a name.
    pub fn by(mut self, r: Rule) -> Self {
        self.slide = Slide::by(r);
        self.rule = r;
        self
    }

    /// Only what is in a box, of which [`MARGIN`] more on each side is there. Walls: how wide
    /// and high the world is, from 0, 0.
    pub fn of(cells: Pack, only: Option<Bounds>, walls: Option<(i64, i64)>) -> Self {
        Self {
            only,
            walls,
            parts: Vec::new(),
            seen: vec![0; cells.blocks().len()],
            cells,
            block: 0,
            things: Vec::new(),
            kinds: Vec::new(),
            known: Vec::new(),
            left: Vec::new(),
            group: None,
            slide: Slide::default(),
            rule: LIFE,
            more: false,
            done: false,
            spent: 0,
            room: LONG,
        }
    }

    /// Go on for about so many hundreds of instructions. True when all is known.
    pub fn work(&mut self, units: u32) -> bool {
        self.spent = 0;
        while !self.done && self.spent < units {
            self.spent += 5;
            let before = self.spent;
            if self.block < self.cells.blocks().len() {
                self.cut();
            } else if self.room == 0 {
                self.finish();
            } else if self.group.is_some() {
                self.put_together();
                self.room = self.room.saturating_sub(self.spent - before);
            } else if let Some(i) = self.left.pop() {
                // It may have become part of another meanwhile.
                if self.things[i].kind == self.restless() {
                    self.group = Some(Group { parts: vec![i], first: i });
                }
            } else {
                self.finish();
            }
        }
        self.done
    }

    /// Is it only what is in view?
    pub fn in_view(&self) -> bool { self.only.is_some() }

    /// How far it is, in percent.
    pub fn progress(&self) -> u32 {
        let cut = self.block * 70 / self.cells.blocks().len().max(1);
        if self.done { 100 } else { cut as u32 + (LONG - self.room) / (LONG / 29) }
    }

    /// Live and not yet marked so? Then mark it.
    fn take(&mut self, x: i64, y: i64, mark: bool) -> bool {
        let (Ok(bx), Ok(by)) = (i32::try_from(x >> 3), i32::try_from(y >> 3)) else { return false };
        let blocks = self.cells.blocks();
        let Ok(i) = blocks.binary_search_by_key(&(by, bx), |b| (b.y, b.x)) else { return false };
        let bit = 1u64 << ((y & 7) * 8 + (x & 7));
        if blocks[i].bits & bit == 0 || (self.seen[i] & bit != 0) == mark {
            return false;
        }
        self.seen[i] ^= bit;
        true
    }

    /// All that hangs together with this cell, from there. `None` if it is a crowd: then
    /// only the box around it and the number of its cells. All of it is marked.
    fn whole(&mut self, x: i64, y: i64, mark: bool) -> (Option<Cells>, (i32, i32, i32, i32), u32) {
        self.take(x, y, mark);
        let (mut out, mut at, mut n, mut b) = (vec![(0, 0)], 0, 1, (0, 0, 0, 0));
        let mut crowd = false;
        while at < out.len() {
            let (cx, cy) = out[at];
            at += 1;
            for (dx, dy) in AROUND {
                let (a, c) = (cx + dx, cy + dy);
                if self.take(x + a as i64, y + c as i64, mark) {
                    out.push((a, c));
                    n += 1;
                    b = (b.0.min(a), b.1.min(c), b.2.max(a), b.3.max(c));
                }
            }
            self.spent += 35;
            crowd |= n > CROWD;
            if crowd && at >= 256 {
                out.drain(..at);
                at = 0;
            }
        }
        ((!crowd).then_some(out), b, n as u32)
    }

    fn restless(&self) -> u16 { self.kinds.iter().position(|k| k.id == 0).map_or(u16::MAX, |k| k as u16) }

    /// The kind of something found, a new one if there is none.
    fn kind(&mut self, found: Option<&Found>, cells: u32) -> u16 {
        let (fact, id) = (found.map(|f| f.fact), found.map_or(0, |f| f.id));
        if let Some(i) = self.kinds.iter().position(|k| k.id == id) {
            return i as u16;
        }
        let name = KNOWN.iter().find(|k| k.0 == id && fact.is_some() && self.rule == LIFE).map(|k| k.1);
        self.kinds.push(Kind { name, fact, cells, count: 0, id });
        self.kinds.len() as u16 - 1
    }

    /// The next thing.
    fn cut(&mut self) {
        let b = self.cells.blocks()[self.block];
        let left = b.bits & !self.seen[self.block];
        if left == 0 {
            self.block += 1;
            return;
        }
        let i = left.trailing_zeros() as i64;
        let (x, y) = (b.x as i64 * 8 + (i & 7), b.y as i64 * 8 + (i >> 3));
        let (cells, (l, t, r, d), n) = self.whole(x, y, true);
        // Half of it may be missing, or beyond the edge.
        let b = Bounds { x0: x + l as i64, y0: y + t as i64, x1: x + r as i64, y1: y + d as i64 };
        let close = |o: Bounds| b.x0 < o.x0 + 2 || b.y0 < o.y0 + 2 || b.x1 > o.x1 - 2 || b.y1 > o.y1 - 2;
        if let Some(o) = self.only {
            let all = Bounds { x0: o.x0 - MARGIN, y0: o.y0 - MARGIN, x1: o.x1 + MARGIN, y1: o.y1 + MARGIN };
            if close(all) || b.x1 < o.x0 || b.y1 < o.y0 || b.x0 > o.x1 || b.y0 > o.y1 {
                return;
            }
        }
        if self.walls.is_some_and(|(w, h)| close(Bounds { x0: 0, y0: 0, x1: w - 1, y1: h - 1 })) {
            let k = self.kind(Some(&Found { fact: Fact::Still, id: EDGE, missing: Vec::new() }), n);
            self.kinds[k as usize].fact = None;
            return self.place(x, y, (l, t, r, d), (0, 0), k, n, false);
        }
        let shape = cells.as_ref().and_then(|c| Shape::of(c.iter().copied()));
        let mut parts = Vec::new();
        let kind = match shape.and_then(|s| self.known.iter().find(|k| k.0 == s.id)) {
            Some(k) => k.1,
            None => {
                let long = shape.filter(|_| self.rule == LIFE).and_then(|s| KNOWN.iter().find(|k| k.0 == s.any));
                let long = long.and_then(|k| Some(Found { fact: crate::library::get(k.1 as usize)?.fact, id: k.0, missing: Vec::new() }));
                let long = long.filter(|f| matches!(f.fact, Fact::Lasts(..)));
                let found = cells.as_ref().filter(|_| long.is_none()).and_then(|c| alone(&mut self.slide, c, &mut self.spent)).filter(|f| f.missing.is_empty()).or(long);
                if found.as_ref().is_some_and(|f| !KNOWN.iter().any(|k| k.0 == f.id && self.rule == LIFE)) {
                    parts = self.split(cells.unwrap_or_default());
                }
                if parts.is_empty() {
                    let k = self.kind(found.as_ref(), n);
                    if let Some(s) = shape.filter(|_| self.known.len() < 256) {
                        self.known.push((s.id, k));
                    }
                    k
                } else {
                    0
                }
            }
        };
        for p in &parts {
            let found = alone(&mut self.slide, p, &mut self.spent);
            let k = self.kind(found.as_ref(), p.len() as u32);
            if let Some(b) = around(p.iter().copied()) {
                self.place(x, y, b, p[0], k, p.len() as u32, true);
            }
        }
        if parts.is_empty() {
            self.place(x, y, (l, t, r, d), (0, 0), kind, n, false);
        }
    }

    /// Things may lie so close that they look like one, and yet not know of each other.
    /// Then these are their cells; nothing if it is one.
    fn split(&mut self, cells: Cells) -> Vec<Cells> {
        // What touches, corners too.
        let mut left = cells;
        let mut pieces: Vec<Cells> = Vec::new();
        while let Some(first) = left.pop() {
            let mut p = vec![first];
            let mut at = 0;
            while at < p.len() {
                let (x, y) = p[at];
                at += 1;
                left.retain(|c| {
                    let near = (c.0 - x).abs() <= 1 && (c.1 - y).abs() <= 1;
                    if near {
                        p.push(*c);
                    }
                    !near
                });
            }
            pieces.push(p);
        }
        let mut out: Vec<Cells> = Vec::new();
        let (mut both, mut rest) = (Slide::by(self.rule), Slide::by(self.rule));
        while let Some(mut one) = pieces.pop() {
            while !pieces.is_empty() {
                let all: Cells = pieces.iter().flatten().chain(&one).copied().collect();
                let Some(by) = lay(&mut both, &all) else { break };
                self.slide.clear();
                rest.clear();
                one.iter().for_each(|c| _ = self.slide.set(c.0 + by.0, c.1 + by.1, true));
                pieces.iter().flatten().for_each(|c| _ = rest.set(c.0 + by.0, c.1 + by.1, true));
                let met = (0..64).find_map(|_| {
                    let d = both.differs(&self.slide, &rest);
                    self.spent += both.cost() * 3;
                    both.step();
                    self.slide.step();
                    rest.step();
                    d
                });
                let Some((x, y)) = met else { break };
                let far = |p: &Cells| p.iter().map(|c| (c.0 + by.0 - x).abs().max((c.1 + by.1 - y).abs())).min();
                let next = (0..pieces.len()).min_by_key(|&i| far(&pieces[i])).unwrap_or(0);
                one.extend(pieces.swap_remove(next));
            }
            out.push(one);
        }
        if out.len() > 1 { out } else { Vec::new() }
    }

    #[allow(clippy::too_many_arguments)]
    /// Give a thing its place. The box and one of its cells are seen from `x`, `y`.
    fn place(&mut self, x: i64, y: i64, (l, t, r, d): (i32, i32, i32, i32), seed: (i32, i32), kind: u16, n: u32, close: bool) {
        self.kinds[kind as usize].count += 1;
        if self.things.len() < PLACES {
            if self.kinds[kind as usize].id == 0 && self.left.len() < TRIES && n < CROWD as u32 {
                self.left.push(self.things.len());
            }
            let small = |v: i32| v.min(u16::MAX as i32) as u16;
            self.things.push(Thing { x: x + l as i64, y: y + t as i64, w: small(r - l + 1), h: small(d - t + 1), kind, seed: (small(seed.0 - l), small(seed.1 - t)), close });
        } else {
            self.more = true;
        }
    }

    /// Cells of a thing, from its corner.
    pub fn cells_of(&mut self, i: usize) -> Cells {
        let t = self.things[i];
        if t.w == 0 {
            return Vec::new();
        }
        let mut all = Vec::new();
        let seeds: Vec<(i64, i64)> = self.parts.iter().filter(|p| p.0 == i).map(|p| (p.1, p.2)).collect();
        for (x, y) in std::iter::once((t.x + t.seed.0 as i64, t.y + t.seed.1 as i64)).chain(seeds) {
            let (cells, ..) = self.whole(x, y, false);
            self.whole(x, y, true);
            let mut cells = cells.unwrap_or_default();
            if t.close {
                let first = cells.first().copied();
                cells = self.split(cells).into_iter().find(|p| first.is_some_and(|c| p.contains(&c))).unwrap_or_default();
            }
            let (dx, dy) = ((x - t.x) as i32, (y - t.y) as i32);
            all.extend(cells.into_iter().map(|(a, b)| (a + dx, b + dy)));
        }
        all
    }

    /// Is what we have by now a thing of its own? If not, add what it meets first.
    fn put_together(&mut self) {
        let Some(mut g) = self.group.take() else { return };
        let o = self.things[g.first];
        let mut cells: Cells = Vec::new();
        for i in 0..g.parts.len() {
            let t = self.things[g.parts[i]];
            let (dx, dy) = ((t.x - o.x) as i32, (t.y - o.y) as i32);
            cells.extend(self.cells_of(g.parts[i]).into_iter().map(|(x, y)| (x + dx, y + dy)));
        }
        let mut slide = std::mem::replace(&mut self.slide, Slide::by(self.rule));
        let mut found = alone(&mut slide, &cells, &mut self.spent);
        if let Some(f) = found.take_if(|f| !f.missing.is_empty()) {
            // Is what was missing there, as things of its own?
            let mut left = f.missing.len();
            let mut more = Vec::new();
            for i in 0..self.things.len() {
                if self.things[i].w == 0 || g.parts.contains(&i) {
                    continue;
                }
                let (dx, dy) = (self.things[i].x - o.x, self.things[i].y - o.y);
                if dx.abs() + dy.abs() > 2 * SIDE as i64 {
                    continue;
                }
                let part: Cells = self.cells_of(i).into_iter().map(|(x, y)| (x + dx as i32, y + dy as i32)).collect();
                if !part.is_empty() && part.iter().all(|c| f.missing.contains(c)) {
                    left -= part.len();
                    more.push(i);
                }
            }
            if left == 0 {
                g.parts.extend(more);
                cells.extend(&f.missing);
                found = Some(f);
            }
        }
        // A gun of parts that aren't guns.
        if found.is_none() && cells.len() < 400 {
            found = gun(&mut slide, &cells, &mut self.spent);
        }
        if let Some(f) = found {
            self.slide = slide;
            return self.unite(&g, f, &cells);
        }
        // All that is around, with it and without it.
        let Some(by) = lay(&mut slide, &cells) else { return self.slide = slide };
        let (mut rest, mut both) = (Slide::by(self.rule), Slide::by(self.rule));
        let (x0, y0) = (o.x - by.0 as i64, o.y - by.1 as i64);
        for b in self.cells.blocks() {
            let (bx, by) = (b.x as i64 * 8 - x0, b.y as i64 * 8 - y0);
            if bx <= -8 || by <= -8 || bx >= SIDE as i64 || by >= SIDE as i64 {
                continue;
            }
            for i in (0..64).filter(|i| b.bits >> i & 1 == 1) {
                let (x, y) = (bx as i32 + i % 8, by as i32 + i / 8);
                both.set(x, y, true);
                if !slide.get(x, y) {
                    rest.set(x, y, true);
                }
            }
        }
        self.spent += self.cells.blocks().len() as u32 / 4;
        let mut met = None;
        for _ in 0..MEET {
            if let Some(d) = both.differs(&slide, &rest) {
                met = Some(d);
                break;
            }
            self.spent += slide.cost() + rest.cost() + both.cost();
            slide.step();
            rest.step();
            both.step();
        }
        self.slide = slide;
        let Some((x, y)) = met else { return };
        let (x, y) = (x as i64 + x0, y as i64 + y0);
        let far = |t: &Thing| (t.x - x).max(x - t.x - t.w as i64 + 1).max(t.y - y).max(y - t.y - t.h as i64 + 1).max(0);
        let next = (0..self.things.len()).filter(|i| self.things[*i].w > 0 && !g.parts.contains(i)).min_by_key(|&i| far(&self.things[i]));
        if let Some(i) = next.filter(|_| g.parts.len() < PARTS && cells.len() < 500) {
            g.parts.push(i);
            self.group = Some(g);
        }
    }

    /// These parts are one thing.
    fn unite(&mut self, g: &Group, found: Found, cells: &Cells) {
        let kind = self.kind(Some(&found), cells.len() as u32);
        self.kinds[kind as usize].count += 1;
        for &i in &g.parts {
            if i != g.first {
                let t = self.things[i];
                self.parts.push((g.first, t.x + t.seed.0 as i64, t.y + t.seed.1 as i64));
            }
            let t = &mut self.things[i];
            self.kinds[t.kind as usize].count -= 1;
            t.w = 0;
        }
        let Some((l, t, r, d)) = around(cells.iter().copied()) else { return };
        let first = &mut self.things[g.first];
        let seed = ((first.seed.0 as i32 - l) as u16, (first.seed.1 as i32 - t) as u16);
        *first = Thing { x: first.x + l as i64, y: first.y + t as i64, w: (r - l + 1) as u16, h: (d - t + 1) as u16, kind, seed, close: false };
    }

    /// Put the list in order: what is rare and does much comes first.
    fn finish(&mut self) {
        let rank = |k: &Kind| match k.fact {
            Some(Fact::Gun(p, _)) => (0, u32::MAX - p),
            Some(Fact::Flies(..)) => (1, u32::MAX - k.cells),
            Some(Fact::Again(p)) => (2, u32::MAX - p),
            Some(Fact::Still) => (4, 0),
            Some(_) => (3, 0),
            None => (5, 0),
        };
        let mut order: Vec<usize> = (0..self.kinds.len()).filter(|&i| self.kinds[i].count > 0).collect();
        order.sort_by_key(|&i| (rank(&self.kinds[i]), u32::MAX - self.kinds[i].count));
        let gone = |i: usize| self.things[..i].iter().filter(|t| t.w == 0).count();
        let parts: Vec<_> = self.parts.iter().filter(|p| self.things[p.0].w > 0).map(|p| (p.0 - gone(p.0), p.1, p.2)).collect();
        self.parts = parts;
        self.things.retain(|t| t.w > 0);
        for t in &mut self.things {
            t.kind = order.iter().position(|i| *i == t.kind as usize).unwrap_or(0) as u16;
        }
        self.kinds = order.iter().map(|&i| self.kinds[i]).collect();
        (self.known, self.left) = (Vec::new(), Vec::new());
        self.done = true;
    }
}

/// Names for everything in the library that is itself again: written into `known.rs`.
pub fn table() -> Vec<(u64, u16)> {
    let (mut s, mut out) = (Slide::default(), Vec::new());
    for (i, m) in crate::library::all().enumerate() {
        let cells: Cells = m.pack().cells().collect();
        let found = match m.fact {
            Fact::Gun(..) => gun(&mut s, &cells, &mut 0),
            _ => alone(&mut s, &cells, &mut 0),
        };
        if let Fact::Lasts(..) = m.fact {
            // The beginning of something long.
            let mut c = Census::new(m.pack());
            c.cut();
            out.extend(Shape::of(cells.iter().copied()).filter(|s| c.things.len() == 1 && c.things[0].is(s)).map(|s| (s.any, i as u16)));
            continue;
        }
        let Some(f) = found.filter(|f| f.fact == m.fact) else { continue };
        out.push((f.id, i as u16));
        // It may do the same without some of its parts, and which are missed can depend on
        // the moment.
        let (Fact::Again(p) | Fact::Gun(p, _)) = m.fact else { continue };
        lay(&mut s, &cells);
        let mut forms = Vec::new();
        for _ in 0..p {
            let mut c = Census::new(Pack::from_cells(s.cells()));
            while !c.work(u32::MAX) {}
            forms.extend(c.kinds.iter().filter(|k| k.fact == Some(m.fact) && k.cells * 2 > cells.len() as u32 && k.name.is_none_or(|n| n == i as u16)).map(|k| k.id));
            s.step();
        }
        forms.sort_unstable();
        forms.dedup();
        out.extend(forms.into_iter().filter(|id| *id != f.id).map(|id| (id, i as u16)));
    }
    out
}
