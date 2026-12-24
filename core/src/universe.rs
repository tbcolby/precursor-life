//! A universe: its cells, its age, its past, and the choice between two engines.
//!
//! The field goes from generation to generation and is good at chaos. The
//! quadtree leaps, and is good at order. Which of them will be quicker nobody can
//! tell beforehand, so it is tried: the quadtree gets a small budget, what it
//! achieved is compared with what the field needs, and the better one goes on.
//! When the field goes on, the quadtree gets another, larger chance later,
//! because chaos often leaves order behind.

use std::rc::Rc;

use crate::field::{Edge, Field, Full, Walls};
use crate::grid::{Grid, LAYERS};
use crate::hash::{Hash, Stop};
use crate::pack::{Block, Bounds, Pack};
use crate::rule::{Rule, LIFE};
use crate::watch::{Outcome, Watch};

/// Tiles of the field and nodes of the quadtree: 117 and 134 KB, never both at once.
pub const TILES: usize = 352;
pub const NODES: usize = 8_200;
/// How much memory it may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub tiles: usize,
    pub nodes: usize,
    /// Bytes for the past.
    pub past: usize,
}

pub const WIDE_ROOM: Room = Room { tiles: TILES, nodes: NODES, past: 24 * 1024 };
/// While something else needs memory too: 50 to 70 KB less.
pub const SNUG_ROOM: Room = Room { tiles: 128, nodes: 2800, past: 6 * 1024 };

/// Nodes while it rests: 42 KB.
const RESTING: usize = 3_000;
/// Blocks that are handed from one to the other at most.
const BLOCKS: usize = crate::rle::MOST;
/// Generations from one snapshot to the next while going step by step.
const MARK_EVERY: u64 = 64;
/// What the field needs for a tile and for a generation, in the units the quadtree
/// counts in: a hundred instructions. Measured in an emulator.
const TILE_UNITS: u64 = 35;
const STEP_UNITS: u64 = 100;
/// And for a generation of the grid.
const GRID_UNITS: u64 = 2000;
/// One piece of work in the quadtree.
const NODE_UNITS: u64 = 3;
/// A way that costs the field less than this is walked: 50 ms.
pub const SHORT: u64 = 50_000;

// There is only ever one of these, so a box would save nothing.
#[allow(clippy::large_enum_variant)]
enum Space {
    Field(Field),
    Hash(Hash),
    /// More than two kinds of cells.
    Grid(Grid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Field,
    Hash,
}

/// What came of [`Universe::run`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    There,
    /// Not there yet: call it again.
    OnTheWay,
    /// It can't go on: there is no room for what comes next.
    Stuck,
}

/// How the two engines did lately.
#[derive(Clone, Debug, Default)]
struct Tuner {
    /// The quadtree may take steps of 2 to this many generations.
    reach: u8,
    /// Units left in the present trial or walk, and what the last trial was allowed.
    left: u64,
    allowance: u64,
    /// The field walks until `left` is used up.
    walking: bool,
    /// What the present trial has cost and brought.
    cost: u64,
    gained: u64,
    /// Tired in a row at the same step.
    slow: u32,
    /// What a generation costs in the field, in units.
    field: u64,
    /// The pattern doesn't fit in the quadtree.
    unfit: bool,
    /// Nor, or instead, in the field.
    big: bool,
}

/// How it goes on at the moment, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    /// Generation by generation: the way is short.
    Steps,
    /// So many generations at a time.
    Leaps(u64),
    /// Leaps were tried, and steps are faster: there is too much chaos.
    Chaos,
    /// There are too many different squares for leaps.
    Crowded,
    /// Leaps need a universe without walls.
    Walls,
}

/// How to make generation 0 again when it is too big to keep.
pub type Make = Rc<dyn Fn(usize) -> Option<Hash>>;

pub struct Universe {
    space: Option<Space>,
    age: u64,
    /// Generation 0, if it is small enough to keep, or how to make it.
    start: Option<Pack>,
    make: Option<Make>,
    walls: Option<Walls>,
    rule: Rule,
    /// Snapshots, oldest first.
    past: Vec<(u64, Pack)>,
    watch: Watch,
    tuner: Tuner,
    /// The engine that did the last work.
    engine: Engine,
    gait: Gait,
    /// It stopped because it is wider than 64 bits can say.
    wide: bool,
    /// See [`SHORT`]. Tests make it small to see both engines at work.
    pub short: u64,
    room: Room,
    /// Nothing for the quadtree to find: it is asked only if the field gets too small.
    pub plain: bool,
    /// Counted when it was last asked, for the quadtree.
    counted: Option<(u64, u64)>,
}

impl Universe {
    pub fn new() -> Self {
        Self {
            space: None,
            age: 0,
            start: Some(Pack::default()),
            make: None,
            gait: Gait::Steps,
            wide: false,
            walls: None,
            rule: LIFE,
            past: Vec::new(),
            watch: Watch::default(),
            tuner: Tuner::default(),
            engine: Engine::Field,
            short: SHORT,
            room: WIDE_ROOM,
            plain: false,
            counted: None,
        }
    }

    /// The rule for what begins next.
    pub fn set_rule(&mut self, r: Rule) { self.rule = r; }

    pub fn rule(&self) -> Rule { self.rule }

    /// Generation 0 of something new. False if it is too big: then it is empty here.
    /// With more than two kinds of cells the world always has the size of a [`Grid`].
    pub fn begin(&mut self, cells: Pack, walls: Option<Walls>) -> bool {
        let walls = if self.rule.kinds > 2 { Some(Grid::new(self.rule, walls.map_or(Edge::Torus, |w| w.edge)).walls()) } else { walls };
        // The old one goes first: there is no room for two.
        *self = Self { walls, rule: self.rule, short: self.short, room: self.room, ..Self::new() };
        self.space = self.hold(&cells);
        let ok = self.space.is_some();
        if ok {
            self.start = Some(cells);
            self.look();
        }
        ok
    }

    /// Generation 0 in the quadtree.
    pub fn from_hash(h: Hash) -> Self {
        let mut u = Self { start: h.pack(BLOCKS), space: Some(Space::Hash(h)), ..Self::new() };
        u.look();
        u
    }

    fn made(&self, make: &Make) -> Option<Space> {
        let mut h = make(self.room.nodes).filter(|_| self.rule.kinds == 2)?;
        h.set_rule(self.rule);
        Some(Space::Hash(h))
    }

    /// Nothing is here any more, and nothing is held.
    pub fn clear(&mut self) { *self = Self { rule: self.rule, short: self.short, room: self.room, ..Self::new() }; }

    /// Generation 0 of something that only the quadtree can hold.
    pub fn begin_with(&mut self, make: Make) -> bool {
        *self = Self { rule: self.rule, short: self.short, room: self.room, start: None, make: Some(make.clone()), ..Self::new() };
        self.space = self.made(&make);
        self.look();
        self.space.is_some()
    }

    fn hold(&self, p: &Pack) -> Option<Space> {
        // A world of the grid's size has its edges in reach all the time: the field would
        // take five times as long.
        let same = |w: Walls| (w.w, w.h) == (crate::grid::WIDE, crate::grid::HIGH);
        if self.rule.kinds > 2 || self.walls.is_some_and(same) {
            return Some(Space::Grid(Grid::from_pack(p, self.rule, self.walls.map_or(Edge::Torus, |w| w.edge))));
        }
        if let Ok(f) = Field::from_pack(p, self.room.tiles) {
            return Some(self.field(f));
        }
        if self.walls.is_some() {
            return None;
        }
        self.tree_of(p)
    }

    fn field(&self, mut f: Field) -> Space {
        f.set_rule(self.rule);
        f.set_walls(self.walls);
        Space::Field(f)
    }

    fn tree_of(&self, p: &Pack) -> Option<Space> {
        let mut h = Hash::from_pack(p, self.room.nodes).ok()?;
        h.set_rule(self.rule);
        Some(Space::Hash(h))
    }

    fn look(&mut self) {
        let n = self.population();
        self.watch.see(self.age, n);
    }

    pub fn age(&self) -> u64 { self.age }

    pub fn walls(&self) -> Option<Walls> { self.walls }

    pub fn engine(&self) -> Engine { self.engine }

    pub fn gait(&self) -> Gait { self.gait }

    /// If it is stuck: because of numbers, not memory?
    pub fn too_wide(&self) -> bool { self.wide }

    pub fn start(&self) -> Option<&Pack> { self.start.as_ref() }

    pub fn is_empty(&self) -> bool {
        match &self.space {
            Some(Space::Field(f)) => f.population() == 0,
            Some(Space::Hash(h)) => h.is_empty(),
            // Somebody may still be fading.
            Some(Space::Grid(g)) => g.population() == 0 && g.pack().is_empty(),
            None => true,
        }
    }

    /// Has a cell died and not gone yet?
    pub fn fades(&self, x: i64, y: i64) -> bool { matches!(&self.space, Some(Space::Grid(g)) if g.kind(x, y) > 1) }

    pub fn population(&mut self) -> u64 {
        match &self.space {
            Some(Space::Field(f)) => f.population(),
            Some(Space::Grid(g)) => g.population(),
            Some(Space::Hash(h)) => {
                let n = match self.counted {
                    Some((g, n)) if g == self.age => n,
                    _ => h.population(),
                };
                self.counted = Some((self.age, n));
                n
            }
            None => 0,
        }
    }

    pub fn bounds(&self) -> Option<Bounds> {
        match self.space.as_ref()? {
            Space::Field(f) => f.bounds(),
            Space::Hash(h) => h.bounds(),
            Space::Grid(g) => all_of(g),
        }
    }

    /// The box around the most of it, without a few that got away.
    pub fn body(&self) -> Option<Bounds> {
        match self.space.as_ref()? {
            Space::Field(f) => f.body(),
            Space::Hash(h) => h.body(),
            Space::Grid(g) => all_of(g),
        }
    }

    pub fn get(&self, x: i64, y: i64) -> bool {
        match &self.space {
            Some(Space::Field(f)) => f.get(x, y),
            Some(Space::Hash(h)) => h.get(x, y),
            Some(Space::Grid(g)) => g.kind(x, y) == 1,
            None => false,
        }
    }

    /// What became of this run, if it is past that point.
    pub fn outcome(&self) -> Option<Outcome> { self.watch.outcome().filter(|o| self.age >= o.at()) }

    /// Is [`Outcome::at`] the true beginning, or was it only noticed then?
    pub fn seen_whole(&self) -> bool { self.watch.whole() }

    /// Memory held for cells and the past.
    pub fn bytes(&self) -> usize {
        let space = match &self.space {
            Some(Space::Field(f)) => f.bytes(),
            Some(Space::Hash(h)) => h.bytes(),
            Some(Space::Grid(g)) => g.bytes(),
            None => 0,
        };
        space + self.start.as_ref().map_or(0, Pack::bytes) + self.past.iter().map(|p| p.1.bytes()).sum::<usize>()
    }

    /// All cells, if there are not too many.
    pub fn pack(&self) -> Option<Pack> {
        match self.space.as_ref() {
            Some(Space::Field(f)) => f.pack_within(BLOCKS),
            Some(Space::Hash(h)) => h.pack(BLOCKS),
            Some(Space::Grid(g)) => Some(g.pack()),
            None => Some(Pack::default()),
        }
    }

    /// Everything as a quadtree, if it fits in one. The universe stays as it is.
    pub fn with_tree<T>(&mut self, f: impl FnOnce(&Hash) -> T) -> Option<T> {
        let ok = self.use_hash();
        match &self.space {
            Some(Space::Hash(h)) if ok => Some(f(h)),
            _ => None,
        }
    }

    /// Make do with less memory from now on, or take more. False if what is there needs
    /// more than that: then nothing changes, except that the past may be gone.
    pub fn have(&mut self, room: Room) -> bool {
        let before = std::mem::replace(&mut self.room, room);
        self.trim();
        if room.tiles > before.tiles {
            self.tuner.big = false;
        }
        let ok = match &mut self.space {
            Some(Space::Field(f)) => {
                f.keep_to(room.tiles) || {
                    // It has to move to a smaller one.
                    let p = f.pack();
                    self.space = None;
                    let moved = Field::from_pack(&p, room.tiles);
                    let ok = moved.is_ok();
                    self.space = moved.or_else(|_| Field::from_pack(&p, before.tiles)).ok().map(|f| self.field(f));
                    ok
                }
            }
            Some(Space::Hash(h)) if room.nodes < before.nodes => h.shrink(room.nodes),
            _ => true,
        };
        if !ok {
            self.room = before;
        }
        ok
    }

    pub fn room(&self) -> Room { self.room }

    /// Is it in the quadtree now?
    pub fn in_tree(&self) -> bool { matches!(self.space, Some(Space::Hash(_))) }

    /// Move what is kept into the smallest gaps, so that the large ones join.
    fn settle(&mut self) {
        self.start.iter_mut().chain(self.past.iter_mut().map(|p| &mut p.1)).for_each(Pack::settle);
    }

    /// Do something that needs one large piece of memory, with the engine out of the way.
    /// Where it stood is the largest gap there is. It comes back as it was.
    pub fn aside<T>(&mut self, make: impl FnOnce() -> T) -> T {
        match self.space.take() {
            Some(Space::Grid(g)) => {
                let (g, made) = g.aside(|| {
                    self.settle();
                    make()
                });
                self.space = Some(Space::Grid(g));
                made
            }
            Some(Space::Field(f)) => {
                let (mut p, tiles) = (f.pack(), f.most());
                drop(f);
                // It was made while the engine was there, so it may lie in the middle of its gap.
                p.settle();
                self.settle();
                let made = make();
                // It fitted before.
                self.space = Field::from_pack(&p, tiles).ok().map(|f| self.field(f));
                made
            }
            // A quadtree is as large as the gap it would leave.
            space => {
                self.space = space;
                make()
            }
        }
    }

    /// Give back the memory of the past. The way back then starts at generation 0.
    pub fn forget(&mut self) { self.past = Vec::new(); }

    /// Take as little memory as it can, until it goes on: only what is there now, in a
    /// quadtree. False if that is still a lot.
    pub fn rest(&mut self) -> bool {
        self.forget();
        self.small()
    }

    /// Less memory, with the past if that is possible. False if it is still a lot: then
    /// the past is gone.
    pub fn small(&mut self) -> bool {
        if let Some(Space::Grid(_)) = &self.space {
            return true;
        }
        // Not a large one first that is cut down then: there may be no gap for it.
        let nodes = self.room.nodes;
        self.room.nodes = nodes.min(RESTING);
        let tree = self.use_hash();
        self.room.nodes = nodes;
        let ok = tree
            && match &mut self.space {
                Some(Space::Hash(h)) => h.shrink(RESTING),
                _ => false,
            };
        if !ok {
            self.forget();
        }
        ok
    }

    /// Squares of a world with more than two kinds of cells, see [`Grid::each`].
    pub fn each_kind(&self, f: impl FnMut(i64, i64, &[[u32; 32]; LAYERS])) {
        if let Some(Space::Grid(g)) = &self.space {
            g.each(f);
        }
    }

    /// The cells in a box, if they take no more than `most` blocks.
    pub fn pack_in(&self, b: &Bounds, most: usize) -> Option<Pack> {
        let near = |v: i64| i32::try_from(v).is_ok();
        if !near(b.x0) || !near(b.y0) || !near(b.x1) || !near(b.y1) {
            return None;
        }
        let mut out = Vec::new();
        let inside = |x: i64, y: i64| x + 7 >= b.x0 && y + 7 >= b.y0 && x <= b.x1 && y <= b.y1;
        match self.space.as_ref()? {
            Space::Field(f) => f.each(|x, y, rows| {
                for (by, r) in rows.chunks(8).enumerate() {
                    for bx in 0..4 {
                        let (x, y) = (x + bx * 8, y + by as i64 * 8);
                        let bits = r.iter().enumerate().fold(0, |a, (i, r)| a | ((r >> (bx * 8) & 255) as u64) << (i * 8));
                        if bits != 0 && inside(x, y) && out.len() <= most {
                            out.push(Block { x: (x >> 3) as i32, y: (y >> 3) as i32, bits });
                        }
                    }
                }
            }),
            Space::Hash(h) => h.each(b.x0, b.y0, b.width() as i64, b.height() as i64, 0, &mut |x, y, bits| {
                if bits != 0 && out.len() <= most {
                    out.push(Block { x: (x >> 3) as i32, y: (y >> 3) as i32, bits });
                }
            }),
            Space::Grid(_) => return None,
        }
        (out.len() <= most).then(|| Pack::from_blocks(out))
    }

    /// See [`Field::each`] and [`Hash::each`].
    pub fn each_tile(&self, mut f: impl FnMut(i64, i64, &[u32; 32])) -> bool {
        if let Some(Space::Field(s)) = &self.space {
            s.each(f);
            return true;
        }
        if let Some(Space::Grid(g)) = &self.space {
            g.each(|x, y, l| f(x, y, &l[0]));
            return true;
        }
        self.space.is_none()
    }

    /// See [`Hash::squares`].
    pub fn each_picture(&self, b: &Bounds, coarse: u8, f: &mut impl FnMut(i64, i64, &[u32; 32])) -> bool { matches!(&self.space, Some(Space::Hash(h)) if h.squares(b, coarse, f)) }

    pub fn each_square(&self, b: &Bounds, coarse: u8, f: &mut impl FnMut(i64, i64, u64)) {
        if let Some(Space::Hash(h)) = &self.space {
            h.each(b.x0, b.y0, b.width() as i64, b.height() as i64, coarse, f);
        }
    }

    // ---- drawing by hand ---------------------------------------------------------

    /// Change one cell. False if there is no room.
    pub fn set(&mut self, x: i32, y: i32, alive: bool) -> bool {
        if self.space.is_none() {
            self.space = self.hold(&Pack::default());
        }
        let ok = self.use_field()
            && match &mut self.space {
                Some(Space::Field(f)) => f.set(x, y, alive).is_ok(),
                Some(Space::Grid(g)) => {
                    g.set(x, y, alive);
                    true
                }
                _ => false,
            };
        self.rewritten();
        ok
    }

    /// Put other cells in place of all these. False if they don't fit: then nothing changed.
    pub fn replace(&mut self, cells: &Pack) -> bool {
        // There is no room for both, so the old one waits as blocks.
        let Some(before) = self.pack() else { return false };
        self.space = None;
        self.space = self.hold(cells);
        let ok = self.space.is_some();
        if !ok {
            self.space = self.hold(&before);
        }
        self.rewritten();
        ok
    }

    /// Put many cells at once, and take others away. The time stays as it is. False if
    /// there is no room for that: then nothing changes.
    pub fn change(&mut self, add: &[(i32, i32)], away: &[(i32, i32)]) -> bool {
        let Some(before) = self.pack() else { return false };
        let after = before.changed(add, away);
        self.space = None;
        self.space = self.hold(&after);
        let ok = self.space.is_some();
        if !ok {
            self.space = self.hold(&before);
        }
        self.rewritten();
        ok
    }

    /// Somebody interfered: past and future are no longer known.
    fn rewritten(&mut self) {
        self.past.clear();
        self.watch = Watch::default();
        self.tuner = Tuner::default();
        self.counted = None;
    }

    // ---- changing engines -----------------------------------------------------------

    /// False if it is too much for the field.
    fn use_field(&mut self) -> bool {
        match self.space.take() {
            Some(Space::Hash(h)) => {
                let Some(p) = h.pack(BLOCKS) else {
                    self.space = Some(Space::Hash(h));
                    return false;
                };
                // Give the memory back first.
                drop(h);
                match Field::from_pack(&p, self.room.tiles) {
                    Ok(f) => {
                        self.space = Some(self.field(f));
                        true
                    }
                    Err(Full) => {
                        self.space = self.tree_of(&p);
                        false
                    }
                }
            }
            s => {
                self.space = s;
                true
            }
        }
    }

    fn use_hash(&mut self) -> bool {
        match self.space.take() {
            Some(Space::Field(f)) => {
                let Some(p) = f.pack_within(BLOCKS) else {
                    self.space = Some(Space::Field(f));
                    return false;
                };
                drop(f);
                self.space = self.tree_of(&p);
                let ok = self.space.is_some();
                if !ok {
                    self.space = self.hold(&p);
                }
                ok
            }
            s => {
                let there = matches!(s, Some(Space::Hash(_)));
                self.space = s;
                there
            }
        }
    }

    // ---- time ------------------------------------------------------------------------

    /// Go on towards generation `to`, for about `units` of a hundred instructions.
    /// `note` gets the generations that were passed one by one.
    pub fn run(&mut self, to: u64, units: u32, mut note: impl FnMut(u64, u64)) -> Went {
        if self.age >= to || self.space.is_none() {
            self.age = self.age.max(to);
            return Went::There;
        }
        if self.is_empty() {
            self.age = to;
            return Went::There;
        }
        if let Some(Space::Hash(h)) = &mut self.space {
            h.grow(self.room.nodes);
        }
        // Been there: a snapshot saves the way.
        if let Some(i) = self.past.iter().rposition(|p| p.0 > self.age && p.0 <= to) {
            if let Some(s) = self.hold(&self.past[i].1) {
                self.age = self.past[i].0;
                self.space = Some(s);
            }
        }
        let mut units = units as u64;
        while self.age < to {
            if units == 0 {
                return Went::OnTheWay;
            }
            let used = match self.choose(to) {
                Engine::Field => self.walk(to, units, &mut note),
                Engine::Hash => self.leap(to, units),
            };
            match used {
                Some(u) => units = units.saturating_sub(u.max(1)),
                None => return Went::Stuck,
            }
        }
        Went::There
    }

    fn choose(&mut self, to: u64) -> Engine {
        if self.walls.is_some() {
            return Engine::Field;
        }
        if self.plain && !self.tuner.big {
            return Engine::Field;
        }
        let far = to - self.age;
        let t = &mut self.tuner;
        if t.field == 0 {
            // Before anything was measured.
            t.field = match &self.space {
                Some(Space::Field(f)) => STEP_UNITS + f.population() / 8 * TILE_UNITS,
                _ => 1000,
            };
        }
        // A short way isn't worth a trial, and the field sees every generation of it.
        if !t.big && far.saturating_mul(t.field) < self.short {
            return Engine::Field;
        }
        if t.walking && t.left == 0 {
            (t.walking, t.cost, t.gained) = (false, 0, 0);
            t.left = t.allowance;
        }
        if t.unfit {
            return Engine::Field;
        }
        if t.allowance == 0 {
            t.allowance = 6000;
            t.left = t.allowance;
            t.reach = 3;
        }
        if t.walking {
            return Engine::Field;
        }
        Engine::Hash
    }

    /// The field, step by step. `None` if there is no room and the quadtree has none either.
    fn walk(&mut self, to: u64, units: u64, note: &mut impl FnMut(u64, u64)) -> Option<u64> {
        if !self.use_field() {
            // It has grown too big for the field: the quadtree has to do it.
            self.tuner.walking = false;
            self.tuner.big = true;
            self.tuner.left = self.tuner.left.max(6000);
            return (!self.tuner.unfit).then_some(1);
        }
        let mut used = 0;
        let from = self.age;
        while self.age < to && used < units {
            let f = match &mut self.space {
                Some(Space::Field(f)) => f,
                Some(Space::Grid(g)) => {
                    g.step();
                    used += GRID_UNITS;
                    self.age += 1;
                    let n = g.population();
                    self.watch.see(self.age, n);
                    note(self.age, n);
                    if self.age % (4 * MARK_EVERY) == 0 {
                        self.remember();
                    }
                    continue;
                }
                _ => break,
            };
            let before = f.worked;
            if f.step().is_err() {
                self.tuner.walking = false;
                self.tuner.big = true;
                self.tuner.left = self.tuner.left.max(6000);
                if self.tuner.unfit || self.walls.is_some() {
                    return None;
                }
                // It may fit there: big, but in good order.
                return Some(used + 1).filter(|_| self.use_hash());
            }
            used += STEP_UNITS + (f.worked - before) * TILE_UNITS;
            self.age += 1;
            let n = f.population();
            self.watch.see(self.age, n);
            note(self.age, n);
            if self.age % MARK_EVERY == 0 {
                self.remember();
            }
        }
        self.engine = Engine::Field;
        self.gait = match () {
            _ if self.walls.is_some() => Gait::Walls,
            _ if self.tuner.unfit => Gait::Crowded,
            _ if self.tuner.walking => Gait::Chaos,
            _ => Gait::Steps,
        };
        let t = &mut self.tuner;
        t.left = t.left.saturating_sub(used);
        t.field = (used / (self.age - from).max(1)).max(1);
        Some(used)
    }

    /// One step of the quadtree, or part of one.
    fn leap(&mut self, to: u64, units: u64) -> Option<u64> {
        if !self.use_hash() {
            self.tuner.unfit = true;
            self.tuner.walking = true;
            return matches!(self.space, Some(Space::Field(_))).then_some(1);
        }
        let far = to - self.age;
        let t = &mut self.tuner;
        // Steps that fit, from ages they divide: then more of them are alike.
        let fits = 63 - far.leading_zeros() as u8;
        let speed = t.reach.min(fits).min(if self.age == 0 { 63 } else { self.age.trailing_zeros() as u8 }).min(56);
        let Some(Space::Hash(h)) = &mut self.space else { return None };
        let before = h.worked;
        let allowed = (units.min(t.left) / NODE_UNITS).clamp(1, u32::MAX as u64) as u32;
        let r = h.step(speed, allowed);
        let used = (h.worked - before).max(1) * NODE_UNITS;
        t.cost += used;
        t.left = t.left.saturating_sub(used);
        match r {
            Ok(()) => {
                self.age += 1 << speed;
                t.gained += 1 << speed;
                t.slow = 0;
                if speed == t.reach {
                    t.reach += 1;
                }
                self.engine = Engine::Hash;
                self.gait = Gait::Leaps(1 << speed);
            }
            Err(Stop::Tired) => t.slow += 1,
            Err(Stop::Full) if speed > 0 => (t.reach, t.slow) = (speed - 1, 0),
            Err(Stop::Full) => {
                // Not even one generation: only the field can go on.
                t.unfit = true;
                t.walking = true;
                return self.use_field().then_some(used);
            }
            Err(Stop::Edge) => {
                self.wide = true;
                return None;
            }
        }
        if t.slow > 60 {
            // This step may never end: collecting throws away what it needs.
            (t.reach, t.slow) = (speed.saturating_sub(1), 0);
        }
        if t.left == 0 {
            // Was it worth it?
            let better = t.gained > 0 && t.cost / t.gained < t.field;
            t.allowance = (t.allowance * 2).min(4_000_000);
            t.left = t.allowance;
            if better || !self.fits_field() {
                (self.tuner.cost, self.tuner.gained) = (0, 0);
            } else {
                self.tuner.walking = true;
                self.tuner.left = self.tuner.allowance * 2;
                self.tuner.reach = 3;
            }
        }
        if r.is_ok() && speed >= 6 {
            self.remember();
        }
        Some(used)
    }

    fn fits_field(&self) -> bool {
        match &self.space {
            Some(Space::Hash(h)) => h.pack(BLOCKS).is_some(),
            _ => true,
        }
    }

    /// Keep a snapshot of now.
    fn remember(&mut self) {
        if self.past.iter().any(|p| p.0 == self.age) {
            return;
        }
        let most = self.room.past / 4 / core::mem::size_of::<Block>();
        let p = match &self.space {
            Some(Space::Field(f)) => f.pack_within(most),
            Some(Space::Hash(h)) => h.pack(most),
            Some(Space::Grid(g)) => g.pack_within(most),
            None => None,
        };
        let Some(p) = p else { return };
        let i = self.past.partition_point(|q| q.0 < self.age);
        self.past.insert(i, (self.age, p));
        self.trim();
    }

    /// Too much past: forget where the snapshots are closest together, for how long ago it was.
    fn trim(&mut self) {
        while self.past.iter().map(|p| p.1.bytes()).sum::<usize>() > self.room.past {
            let last = self.past.last().map_or(0, |p| p.0);
            let worth = |i: usize| {
                let before = if i == 0 { 0 } else { self.past[i - 1].0 };
                let gap = self.past[i + 1].0 - before;
                (gap as u128) * 1000 / (last - self.past[i].0 + MARK_EVERY) as u128
            };
            let Some(i) = (0..self.past.len().saturating_sub(1)).min_by_key(|&i| worth(i)) else { break };
            self.past.remove(i);
        }
    }

    /// Go back to the last snapshot before generation `to`. [`run`](Self::run) does the
    /// rest of the way. False if there is none.
    pub fn back(&mut self, to: u64) -> bool {
        if to >= self.age {
            return true;
        }
        let i = self.past.partition_point(|p| p.0 <= to);
        if let (0, Some(make)) = (i, self.make.clone()) {
            self.space = None;
            (self.space, self.age, self.counted) = (self.made(&make), 0, None);
            self.tuner = Tuner::default();
            return self.space.is_some();
        }
        let (age, p) = match (i, &self.start) {
            (1.., _) => (self.past[i - 1].0, &self.past[i - 1].1),
            (_, Some(p)) => (0, p),
            _ => return false,
        };
        let p = p.clone();
        self.space = None;
        let Some(s) = self.hold(&p) else { return false };
        (self.space, self.age, self.counted) = (Some(s), age, None);
        self.tuner = Tuner::default();
        true
    }
}

/// The whole world of a grid.
fn all_of(g: &Grid) -> Option<Bounds> {
    let w = g.walls();
    Some(Bounds { x0: 0, y0: 0, x1: w.w as i64 - 1, y1: w.h as i64 - 1 })
}

impl Default for Universe {
    fn default() -> Self { Self::new() }
}
