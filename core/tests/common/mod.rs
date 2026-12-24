//! Life done the plainest way there is, to hold the engines against.
#![allow(dead_code)]
use life_core::field::Edge;
use life_core::pack::Pack;
use life_core::rule::{Rule, LIFE};
use std::collections::{BTreeMap, BTreeSet};

pub type Cells = BTreeSet<(i32, i32)>;

pub fn plain(c: &Cells) -> Cells { plain_by(LIFE, c) }

/// One generation of any rule with two kinds of cells.
pub fn plain_by(r: Rule, c: &Cells) -> Cells {
    let mut n: BTreeMap<(i32, i32), u32> = c.iter().map(|&p| (p, 0)).collect();
    for &(x, y) in c {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx, dy) != (0, 0) {
                    *n.entry((x + dx, y + dy)).or_default() += 1;
                }
            }
        }
    }
    n.into_iter().filter(|&(p, k)| if c.contains(&p) { r.stays >> k & 1 == 1 } else { r.born >> k & 1 == 1 }).map(|(p, _)| p).collect()
}

/// Where a place outside of a world leads to.
pub fn beyond(edge: Edge, (x, y): (i32, i32), w: i32, h: i32) -> Option<(i32, i32)> {
    let up = y < 0 || y >= h;
    match edge {
        Edge::Dead => (x >= 0 && x < w && !up).then_some((x, y)),
        Edge::Ring => (!up).then_some(((x + w) % w, y)),
        Edge::Torus => Some(((x + w) % w, (y + h) % h)),
        Edge::Twisted if up => Some((w - 1 - (x + w) % w, (y + h) % h)),
        Edge::Twisted => Some(((x + w) % w, y)),
    }
}

/// The same on a board with edges, for any number of kinds: 1 is alive, more is fading.
pub fn walled(r: Rule, c: &BTreeMap<(i32, i32), u8>, w: i32, h: i32, edge: Edge) -> BTreeMap<(i32, i32), u8> {
    let mut out = BTreeMap::new();
    for y in 0..h {
        for x in 0..w {
            let around = (0..9).filter(|i| *i != 4).filter_map(|i| beyond(edge, (x + i % 3 - 1, y + i / 3 - 1), w, h));
            let n = around.filter(|p| c.get(p) == Some(&1)).count();
            let next = match c.get(&(x, y)).copied().unwrap_or(0) {
                0 => (r.born >> n & 1) as u8,
                1 if r.stays >> n & 1 == 1 => 1,
                k => (k + 1) % r.kinds,
            };
            if next > 0 {
                out.insert((x, y), next);
            }
        }
    }
    out
}

pub const EDGES: [Edge; 4] = [Edge::Dead, Edge::Torus, Edge::Ring, Edge::Twisted];

pub fn cells(p: &Pack) -> Cells { p.cells().collect() }

pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) as u32) % n
    }

    /// Any rule, but none that lights up the empty sky.
    pub fn rule(&mut self, kinds: u8) -> Rule {
        // Mostly those in which few neighbors don't make everything explode.
        let few = if self.roll(3) == 0 { 0x1fe } else { 0x1f8 };
        Rule { born: self.roll(512) as u16 & few, stays: self.roll(512) as u16, kinds }
    }

    /// A few random patches here and there.
    pub fn board(&mut self) -> Cells {
        let mut c = Cells::new();
        for _ in 0..1 + self.roll(4) {
            let (x, y) = (self.roll(90) as i32 - 45, self.roll(90) as i32 - 45);
            let (w, h, full) = (1 + self.roll(20), 1 + self.roll(20), 10 + self.roll(60));
            for dy in 0..h as i32 {
                for dx in 0..w as i32 {
                    if self.roll(100) < full {
                        c.insert((x + dx, y + dy));
                    }
                }
            }
        }
        c
    }
}

pub const fn seed(part: u64) -> u64 { 0x9E37_79B9_7F4A_7C15 ^ (part + 1).wrapping_mul(0xD1B5_4A32_D192_ED03) }
