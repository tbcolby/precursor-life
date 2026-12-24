//! Rules worth a look, each with a beginning that shows what it can do. A line of
//! `worlds.txt` is `name|rule|edge|beginning|a few words`: the beginning is cells, or
//! how many of a hundred are alive.

use precursor_appkit_core::entropy::{below, SimRng};

use crate::grid::{HIGH, WIDE};
use crate::pack::Pack;
use crate::rle::{self, Board};
use crate::rule::Rule;

const TEXT: &str = include_str!("worlds.txt");

#[derive(Clone, Copy)]
pub struct World {
    pub name: &'static str,
    pub rule: Rule,
    /// Without one it has no end.
    pub edge: bool,
    begin: &'static str,
    pub about: &'static str,
}

pub fn all() -> impl Iterator<Item = World> {
    TEXT.lines().filter_map(|l| {
        let mut p = l.split('|');
        let (name, rule) = (p.next()?, Rule::read(p.next()?).ok()?);
        Some(World { name, rule, edge: p.next()? != "none", begin: p.next()?, about: p.next()? })
    })
}

pub fn get(i: usize) -> Option<World> { all().nth(i) }

/// The name of a rule, if it has one here.
pub fn name_of(r: Rule) -> Option<&'static str> { all().find(|w| w.rule == r).map(|w| w.name) }

/// The size of a world for a rule.
pub fn board(rule: Rule) -> Board { Board { w: WIDE, h: HIGH, rule } }

/// A world full of random cells, `part` of a hundred alive.
pub fn soup(part: u32, seed: u32) -> Pack {
    let mut rng = SimRng::new(seed);
    Pack::from_cells((0..WIDE * HIGH).filter(|_| below(&mut rng, 100).is_ok_and(|v| v < part)).map(|i| (i % WIDE, i / WIDE)))
}

impl World {
    pub fn cells(&self, seed: u32) -> Pack {
        if let Ok(part) = self.begin.parse() {
            // Without an edge a smaller piece will do.
            return if self.edge { soup(part, seed) } else { Pack::from_cells(soup(part, seed).cells().filter(|(x, y)| (40..120).contains(x) && (50..150).contains(y))) };
        }
        let p = rle::body(self.begin, None, (0, 0), 2).unwrap_or_default();
        match p.bounds() {
            // Without an edge: around the middle.
            Some(b) if !self.edge => p.moved(WIDE / 2 - (b.x0 + b.x1 + 1) as i32 / 2, HIGH / 2 - (b.y0 + b.y1 + 1) as i32 / 2),
            _ => p,
        }
    }
}
