//! What a universe can begin with.

use precursor_appkit_core::entropy::{below, SimRng};

use crate::pack::Pack;
use crate::patterns::{Pattern, PATTERNS};
use crate::rle::{Board, BOARD};

/// Random soup: how many cells of a hundred are alive.
const SOUP: u32 = 25;
/// Snowflake: width of the square it fills, and its cells of a hundred.
const FLAKE_SIZE: i32 = 44;
const FLAKE: u32 = 32;

#[derive(Clone, PartialEq, Eq)]
pub enum Start {
    /// Five cells, and then the camera pulls back.
    Film,
    Snowflake,
    Soup,
    Pattern(usize),
    /// Drawn by hand.
    Drawing(Pack, Board),
}

impl Start {
    pub fn name(&self) -> &'static str {
        match self {
            Start::Film => "Five cells",
            Start::Snowflake => "Snowflake",
            Start::Soup => "Random soup",
            Start::Pattern(i) => PATTERNS[*i].name,
            Start::Drawing(..) => "Your drawing",
        }
    }

    pub fn about(&self) -> &'static str {
        match self {
            Start::Film => "the R-pentomino, 1970",
            Start::Snowflake => "a new one every day",
            Start::Soup => "a quarter of the cells alive",
            Start::Pattern(i) => PATTERNS[*i].about,
            Start::Drawing(..) => "made by hand",
        }
    }

    pub fn board(&self) -> Board {
        match self {
            Start::Drawing(_, b) => *b,
            _ => BOARD,
        }
    }

    /// Its cells. The middle of the board is the middle of everything.
    pub fn cells(&self, seed: u32) -> Pack {
        let mid = (BOARD.w / 2, BOARD.h / 2);
        match self {
            Start::Film => pattern(&PATTERNS[3]).moved(mid.0, mid.1),
            Start::Pattern(i) => pattern(&PATTERNS[*i]).moved(mid.0, mid.1),
            Start::Drawing(p, _) => p.clone(),
            Start::Soup => {
                let mut rng = SimRng::new(seed);
                let all = (0..BOARD.w * BOARD.h).filter(|_| below(&mut rng, 100).is_ok_and(|v| v < SOUP));
                Pack::from_cells(all.map(|i| (i % BOARD.w, i / BOARD.w)).collect::<Vec<_>>())
            }
            Start::Snowflake => Pack::from_cells(snowflake(seed, mid)),
        }
    }
}

/// A square that is the same in all eight directions. The rule treats them alike,
/// so it unfolds like a snowflake.
fn snowflake(seed: u32, (cx, cy): (i32, i32)) -> Vec<(i32, i32)> {
    let mut rng = SimRng::new(seed);
    let mut out = Vec::new();
    for a in 0..FLAKE_SIZE / 2 {
        for b in a..FLAKE_SIZE / 2 {
            if !below(&mut rng, 100).is_ok_and(|v| v < FLAKE) {
                continue;
            }
            for (dx, dy) in [(a, b), (b, a)] {
                for x in [cx + dx, cx - 1 - dx] {
                    out.extend([(x, cy + dy), (x, cy - 1 - dy)]);
                }
            }
        }
    }
    out
}

/// A pattern with its middle at 0, 0.
pub fn pattern(p: &Pattern) -> Pack {
    let at = |i: usize| ((i % p.width) as i32 - (p.width / 2) as i32, (i / p.width) as i32 - (p.height / 2) as i32);
    Pack::from_cells(p.cells.iter().enumerate().filter(|c| *c.1 == 1).map(|(i, _)| at(i)))
}
