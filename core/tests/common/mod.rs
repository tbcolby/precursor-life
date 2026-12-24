//! Life done the plainest way there is, to hold the engines against.
#![allow(dead_code)]
use life_core::pack::Pack;
use std::collections::{BTreeMap, BTreeSet};

pub type Cells = BTreeSet<(i32, i32)>;

pub fn plain(c: &Cells) -> Cells {
    let mut n: BTreeMap<(i32, i32), u8> = BTreeMap::new();
    for &(x, y) in c {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx, dy) != (0, 0) {
                    *n.entry((x + dx, y + dy)).or_default() += 1;
                }
            }
        }
    }
    n.into_iter().filter(|&(p, k)| k == 3 || k == 2 && c.contains(&p)).map(|(p, _)| p).collect()
}

/// The same on a board with walls.
pub fn walled(c: &Cells, w: i32, h: i32, wrap: bool) -> Cells {
    let mut out = Cells::new();
    for y in 0..h {
        for x in 0..w {
            let mut n = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (a, b) = (x + dx, y + dy);
                    let p = if wrap { (a.rem_euclid(w), b.rem_euclid(h)) } else { (a, b) };
                    n += ((dx, dy) != (0, 0) && c.contains(&p)) as u8;
                }
            }
            if n == 3 || n == 2 && c.contains(&(x, y)) {
                out.insert((x, y));
            }
        }
    }
    out
}

pub fn cells(p: &Pack) -> Cells { p.cells().collect() }

pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) as u32) % n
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
