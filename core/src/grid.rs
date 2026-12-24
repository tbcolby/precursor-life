//! The engine for rules with more than two kinds of cells: a world of a fixed size,
//! kept as layers of bits. Such worlds seldom come to rest, so all of it is worked out
//! every time.

use crate::field::{add3, Edge, Walls};
use crate::pack::{Block, Bounds, Pack};
use crate::rule::Rule;

/// It fills the sky with cells of two dots.
pub const WIDE: i32 = 160;
pub const HIGH: i32 = 200;
const WORDS: usize = WIDE as usize / 32;
type Rows = [[u32; WORDS]; HIGH as usize];
/// In a [`Pack`] the layers lie below each other, this far apart.
pub const LAYER: i32 = 1024;
/// Who is alive, and three bits that say for how long one has been fading.
pub const LAYERS: usize = 4;

pub struct Grid {
    now: Box<[Rows; LAYERS]>,
    then: Box<[Rows; LAYERS]>,
    rule: Rule,
    edge: Edge,
    population: u32,
}

/// The box around all cells, whatever their kind.
pub fn flat(p: &Pack, rule: Rule) -> Option<Bounds> {
    if rule.kinds == 2 {
        return p.bounds();
    }
    p.cells().fold(None, |b: Option<Bounds>, (x, y)| {
        let (x, y) = (x as i64, y.rem_euclid(LAYER) as i64);
        let one = Bounds { x0: x, y0: y, x1: x, y1: y };
        Some(b.map_or(one, |b| b.with(one)))
    })
}

/// One cell of a [`Pack`]. False if it is outside.
fn put(to: &mut [Rows; LAYERS], (x, y): (i32, i32)) -> bool {
    let (layer, y) = (y.div_euclid(LAYER), y.rem_euclid(LAYER));
    let inside = (0..LAYERS as i32).contains(&layer) && (0..WIDE).contains(&x) && y < HIGH;
    if inside {
        to[layer as usize][y as usize][x as usize / 32] |= 1 << (x % 32);
    }
    inside
}

/// `None` if it takes more than `most` blocks. Counted first: a full world is a lot.
fn packed(all: &[Rows; LAYERS], most: usize) -> Option<Pack> {
    let any = |rows: &[[u32; WORDS]]| (0..WORDS).map(|x| rows.iter().fold(0, |a, r| a | r[x]).to_le_bytes().iter().filter(|b| **b != 0).count()).sum::<usize>();
    let n = all.iter().flat_map(|l| l.chunks(8)).map(any).sum();
    if n > most {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for (l, rows) in all.iter().enumerate() {
        for (y, rows) in rows.chunks(8).enumerate() {
            for x in 0..WIDE / 8 {
                let bits = rows.iter().enumerate().fold(0u64, |a, (k, r)| a | ((r[x as usize / 4] >> (x % 4 * 8) & 255) as u64) << (k * 8));
                if bits != 0 {
                    out.push(Block { y: (l as i32 * LAYER) / 8 + y as i32, x, bits });
                }
            }
        }
    }
    Some(Pack::from_blocks(out))
}

/// Cells of all layers in any order. `None` if one is outside.
pub fn gather(cells: impl Iterator<Item = (i32, i32)>) -> Option<Pack> {
    let mut all = empty();
    let mut inside = true;
    cells.for_each(|c| inside &= put(&mut all, c));
    if inside { packed(&all, usize::MAX) } else { None }
}

fn empty() -> Box<[Rows; LAYERS]> { vec![[[0; WORDS]; HIGH as usize]; LAYERS].try_into().unwrap_or_else(|_| unreachable!()) }

fn mirror(r: &[u32; WORDS]) -> [u32; WORDS] { core::array::from_fn(|i| r[WORDS - 1 - i].reverse_bits()) }

impl Grid {
    pub fn new(rule: Rule, edge: Edge) -> Self {
        Self { now: empty(), then: empty(), rule, edge, population: 0 }
    }

    pub fn walls(&self) -> Walls { Walls { w: WIDE, h: HIGH, edge: self.edge } }

    pub fn from_pack(p: &Pack, rule: Rule, edge: Edge) -> Self {
        let mut g = Self::new(rule, edge);
        p.cells().for_each(|c| {
            put(&mut g.now, c);
        });
        // Whatever it was made from: nobody is alive and fading, and nobody fades too long.
        for y in 0..HIGH as usize {
            for i in 0..WORDS {
                let [alive, a, b, c] = core::array::from_fn(|l| g.now[l][y][i]);
                let long = (0..32).filter(|k| (a >> k & 1) + 2 * (b >> k & 1) + 4 * (c >> k & 1) > rule.kinds as u32 - 2).fold(alive, |m, k| m | 1 << k);
                (1..LAYERS).for_each(|l| g.now[l][y][i] &= !long);
            }
        }
        g.count();
        g
    }

    pub fn pack(&self) -> Pack { self.pack_within(usize::MAX).unwrap_or_default() }

    /// `None` if it takes more than `most` blocks.
    pub fn pack_within(&self, most: usize) -> Option<Pack> { packed(&self.now, most) }

    /// Give back one of the two halves while `make` runs, the one further up in the memory:
    /// only the present counts between two generations.
    pub fn aside<T>(self, make: impl FnOnce() -> T) -> (Self, T) {
        let Self { mut now, mut then, rule, edge, population } = self;
        if now.as_ptr() > then.as_ptr() {
            *then = *now;
            core::mem::swap(&mut now, &mut then);
        }
        drop(then);
        let made = make();
        (Self { now, then: empty(), rule, edge, population }, made)
    }

    pub fn bytes(&self) -> usize { 2 * core::mem::size_of::<[Rows; LAYERS]>() }

    fn count(&mut self) { self.population = self.now[0].iter().flatten().map(|w| w.count_ones()).sum(); }

    pub fn population(&self) -> u64 { self.population as u64 }

    /// 0 for dead, 1 for alive, and then for how long it has been fading.
    pub fn kind(&self, x: i64, y: i64) -> u8 {
        if !(0..WIDE as i64).contains(&x) || !(0..HIGH as i64).contains(&y) {
            return 0;
        }
        let bit = |l: usize| (self.now[l][y as usize][x as usize / 32] >> (x % 32) & 1) as u8;
        let fading = bit(1) + 2 * bit(2) + 4 * bit(3);
        bit(0) + if fading > 0 { fading + 1 } else { 0 }
    }

    pub fn set(&mut self, x: i32, y: i32, alive: bool) {
        if (0..WIDE).contains(&x) && (0..HIGH).contains(&y) {
            let (i, bit) = (x as usize / 32, 1 << (x % 32));
            (0..LAYERS).for_each(|l| self.now[l][y as usize][i] &= !bit);
            self.now[0][y as usize][i] |= if alive { bit } else { 0 };
            self.count();
        }
    }

    /// Squares of 32 by 32: where they are, who is alive, and the three bits of who fades.
    pub fn each(&self, mut f: impl FnMut(i64, i64, &[[u32; 32]; LAYERS])) {
        for y in (0..HIGH as usize).step_by(32) {
            for i in 0..WORDS {
                let part = core::array::from_fn(|l| core::array::from_fn(|k| self.now[l].get(y + k).map_or(0, |r| r[i])));
                f(i as i64 * 32, y as i64, &part);
            }
        }
    }

    pub fn step(&mut self) {
        let (now, then, rule) = (&self.now, &mut self.then, self.rule);
        let touch = self.edge != Edge::Dead;
        let high = HIGH as usize;
        // A row of live cells, also from beyond the edge, with what is beside each of its words.
        let row = |y: usize| -> [(u32, u32, u32); WORDS] {
            // Counted from 1: 0 and the last one are outside.
            let r = match (y, self.edge) {
                (y, _) if y > 0 && y <= high => now[0][y - 1],
                (0, Edge::Torus) => now[0][high - 1],
                (0, Edge::Twisted) => mirror(&now[0][high - 1]),
                (_, Edge::Torus) => now[0][0],
                (_, Edge::Twisted) => mirror(&now[0][0]),
                _ => [0; WORDS],
            };
            core::array::from_fn(|i| {
                let l = if i > 0 { r[i - 1] } else if touch { r[WORDS - 1] } else { 0 };
                let e = if i + 1 < WORDS { r[i + 1] } else if touch { r[0] } else { 0 };
                (r[i] << 1 | l >> 31, r[i], r[i] >> 1 | e << 31)
            })
        };
        let (mut a, mut b) = (row(0), row(1));
        let last = rule.kinds as u32 - 2;
        let is = |bit: u32, v: u32| if last >> bit & 1 == 1 { v } else { !v };
        for y in 0..high {
            let c = row(y + 2);
            for i in 0..WORDS {
                let me = b[i].1;
                let (p, q, r) = (add3(a[i].0, a[i].1, a[i].2), add3(b[i].0, me, b[i].2), add3(c[i].0, c[i].1, c[i].2));
                let (n1, k) = add3(p.0, q.0, r.0);
                let (s, m) = add3(p.1, q.1, r.1);
                let (n2, m2) = (s ^ k, s & k);
                let (n4, n8) = (m ^ m2, m & m2);
                let alive = rule.next32(me, n1, n2, n4, n8);
                let [f1, f2, f3] = [now[1][y][i], now[2][y][i], now[3][y][i]];
                let fades = f1 | f2 | f3;
                then[0][y][i] = alive & !fades;
                // Fading goes on by one, up to the last, and begins with those that don't live on.
                let on = fades & !(is(0, f1) & is(1, f2) & is(2, f3));
                let begins = if last > 0 { me & !alive } else { 0 };
                then[1][y][i] = (!f1 & on) | begins;
                then[2][y][i] = (f2 ^ f1) & on;
                then[3][y][i] = (f3 ^ (f1 & f2)) & on;
            }
            (a, b) = (b, c);
        }
        core::mem::swap(&mut self.now, &mut self.then);
        self.count();
    }
}
