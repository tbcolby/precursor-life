//! What a universe can begin with.

use precursor_appkit_core::entropy::{below, SimRng};

use std::rc::Rc;

use crate::machines::{self, Machine};
use crate::files::What;
use crate::hash::{Hash, Stop};
use crate::library;
use crate::pack::Pack;
use crate::patterns::{Pattern, PATTERNS};
use crate::puzzles::PUZZLES;
use crate::rle::{Board, BOARD};
use crate::rule::{Rule, LIFE};
use crate::worlds;

/// Random soup: how many cells of a hundred are alive.
const SOUP: u32 = 25;
/// Snowflake: width of the square it fills, and its cells of a hundred.
const FLAKE_SIZE: i32 = 44;
const FLAKE: u32 = 32;

#[derive(Clone, PartialEq, Eq)]
pub enum Start {
    /// Five cells, and then the camera pulls back. See [`giant`].
    Film,
    Snowflake,
    Soup,
    Pattern(usize),
    /// Drawn by hand.
    Drawing(Pack, Board),
    /// One of the library, see [`library`].
    Famous(usize),
    /// From a file, or from your own shelf.
    Mine(Rc<str>, What),
    /// Another rule with its own beginning, see [`worlds`].
    World(usize),
    /// Random cells under a rule you made.
    Own(Rule),
    /// Logic made of gliders: one of [`machines::BUILT`], or the one after them: yours.
    /// The seed says which switches are on.
    Wired(usize, Rc<Machine>),
    /// A puzzle, and all its cells with yours. See [`puzzles`](crate::puzzles).
    Puzzle(usize, Pack),
}

impl Start {
    pub fn name(&self) -> &str {
        match self {
            Start::Film => "Five cells",
            Start::Snowflake => "Snowflake",
            Start::Soup => "Random soup",
            Start::Pattern(i) => PATTERNS[*i].name,
            Start::Drawing(..) => "Your drawing",
            Start::Famous(i) => library::get(*i).map_or("", |m| m.name),
            Start::Mine(name, _) => name,
            Start::World(i) => worlds::get(*i).map_or("", |w| w.name),
            Start::Own(_) => "Your own rule",
            Start::Wired(i, _) => machines::BUILT.get(*i).map_or("Your own machine", |m| m.name),
            Start::Puzzle(i, _) => PUZZLES.get(*i).map_or("", |p| p.name),
        }
    }

    pub fn about(&self) -> &'static str {
        match self {
            Start::Film => "it starts small",
            Start::Snowflake => "a new one every day",
            Start::Soup => "a quarter of the cells alive",
            Start::Pattern(i) => PATTERNS[*i].about,
            Start::Drawing(..) => "made by hand",
            Start::Famous(i) => library::get(*i).map_or("", |m| m.about.trim_end_matches('.')),
            Start::Mine(..) => "from your own shelf",
            Start::World(i) => worlds::get(*i).map_or("", |w| w.about.trim_end_matches('.')),
            Start::Own(_) => "nobody may have seen this before",
            Start::Wired(i, _) => machines::BUILT.get(*i).map_or("wired by you", |m| m.about),
            Start::Puzzle(..) => "your try",
        }
    }

    pub fn board(&self) -> Board {
        match self {
            Start::Drawing(_, b) | Start::Mine(_, What::Cells(_, b)) => *b,
            Start::Mine(_, What::Tree(t)) => Board { rule: crate::files::rule_of(t), ..BOARD },
            Start::World(i) => worlds::board(worlds::get(*i).map_or(LIFE, |w| w.rule)),
            Start::Own(r) => worlds::board(*r),
            _ => BOARD,
        }
    }

    /// Its cells. The middle of the board is the middle of everything.
    /// Nothing for what only the quadtree can hold.
    pub fn cells(&self, seed: u32) -> Pack {
        let mid = (BOARD.w / 2, BOARD.h / 2);
        match self {
            Start::Film => pattern(&PATTERNS[3]).moved(mid.0, mid.1),
            Start::Pattern(i) => pattern(&PATTERNS[*i]).moved(mid.0, mid.1),
            Start::Drawing(p, _) | Start::Mine(_, What::Cells(p, _)) | Start::Puzzle(_, p) => p.clone(),
            Start::Mine(..) => Pack::default(),
            Start::Famous(i) => library::get(*i).map(|m| m.pack().moved(mid.0, mid.1)).unwrap_or_default(),
            Start::Soup => {
                let mut rng = SimRng::new(seed);
                let all = (0..BOARD.w * BOARD.h).filter(|_| below(&mut rng, 100).is_ok_and(|v| v < SOUP));
                Pack::from_cells(all.map(|i| (i % BOARD.w, i / BOARD.w)).collect::<Vec<_>>())
            }
            Start::Snowflake => Pack::from_cells(snowflake(seed, mid)),
            Start::World(i) => worlds::get(*i).map(|w| w.cells(seed)).unwrap_or_default(),
            Start::Own(_) => worlds::soup(20, seed),
            Start::Wired(_, m) => m.cells(seed as u8),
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

/// The film's five cells are one copy of many: they stand this far apart (2 to the
/// power), in a square of so many by so many (the same), and five of those squares
/// form the same five cells.
const APART: u8 = 7;
const SQUARE: u8 = 10;
/// Copies in all.
pub const COPIES: u64 = 5 << (2 * SQUARE);
/// The middle of one copy, in the middle of the middle square.
pub const COPY: i64 = -(1 << (APART + SQUARE - 1)) + (1 << (APART - 1));

/// 5,242,880 R-pentominoes. The quadtree keeps every different square once, so this
/// takes no more memory than a few of them.
pub fn giant(room: usize) -> Option<Hash> { giant_of(APART, SQUARE, room).ok()? }

/// The same with other measures, for tests.
pub fn giant_of(apart: u8, square: u8, room: usize) -> Result<Option<Hash>, Stop> {
    let half = 1i32 << (apart - 1);
    let one = Hash::from_pack(&pattern(&PATTERNS[3]).moved(half, half), 500)?;
    let mut lines = Vec::new();
    one.tree(|level, bits, kids| lines.push((level, bits, kids)));
    drop(one);
    // Everything is right of 0 and below: that quarter, then its upper left one, until
    // it is as large as the place for one copy.
    let mut quarter = 3;
    while let Some(&(level, _, kids)) = lines.last().filter(|l| l.0 > apart) {
        lines.truncate(kids[quarter] as usize);
        quarter = 0;
        debug_assert!(level > apart);
    }
    // Most of them are gone again, and their memory is needed.
    lines.shrink_to_fit();
    let mut level = lines.last().map_or(apart, |l| l.0);
    let mut add = |lines: &mut Vec<_>, kids: fn(u32) -> [u32; 4]| {
        let last = lines.len() as u32;
        level += 1;
        lines.push((level, 0, kids(last)));
        level
    };
    while lines.last().is_some_and(|l| l.0 < apart) {
        add(&mut lines, |n| [n, 0, 0, 0]);
    }
    for _ in 0..square {
        add(&mut lines, |n| [n; 4]);
    }
    // . # #
    // # # .
    // . # .
    let level = add(&mut lines, |n| [0, n, n, n]);
    let n = lines.len() as u32;
    lines.push((level, 0, [n - 1, 0, 0, 0]));
    lines.push((level, 0, [0, n - 1, 0, 0]));
    lines.push((level + 1, 0, [n, n + 1, n + 2, 0]));
    Hash::from_tree(room, lines)
}
