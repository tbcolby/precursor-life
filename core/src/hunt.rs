//! The hunt: small random boards, one after the other, each run on a small board of its
//! own until it repeats. What is left goes under the microscope, and everything that
//! beats or flies is kept. Nobody has to watch.

use crate::census::Census;
use crate::known::KNOWN;
use crate::library::Fact;
use crate::pack::Pack;
use crate::rle;
use crate::slide::{Slide, SIDE};
use precursor_appkit_core::entropy::{below, SimRng};

/// A board that hasn't settled after so many generations is given up.
const LONGEST: u32 = 3000;
/// A board is this wide at most.
const SIZE: u32 = 20;
/// Kinds that are kept.
pub const KINDS: usize = 48;
/// Things of more cells aren't kept.
const LARGE: usize = 400;

/// Something that beats or flies, and how often it was there.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Find {
    /// The same for all turns and moments.
    id: u64,
    /// It repeats after so many generations, and is then this far away.
    pub round: u32,
    pub by: (u32, u32),
    pub count: u32,
    /// On which board it was first.
    pub first: u64,
    /// One of them, as RLE.
    cells: String,
}

impl Find {
    pub fn fact(&self) -> Fact {
        match self.by {
            (0, 0) => Fact::Again(self.round),
            (x, y) => Fact::Flies(self.round, x, y),
        }
    }

    /// The number of the library's machine.
    pub fn name(&self) -> Option<usize> { KNOWN.iter().find(|k| k.0 == self.id).map(|k| k.1 as usize) }

    pub fn pack(&self) -> Pack { rle::body(&self.cells, None, (0, 0), 2).unwrap_or_default().centred() }

    /// Is what was read from the shelf in order?
    fn sound(&self) -> bool { self.count > 0 && self.round > 1 && self.cells.len() < 4000 && rle::body(&self.cells, None, (0, 0), 2).is_ok_and(|p| !p.is_empty()) }

    /// Those without a name first, then those with a long beat, then rare ones.
    fn rank(&self) -> (bool, bool, std::cmp::Reverse<u32>, u32) { (self.name().is_some(), self.by != (0, 0), std::cmp::Reverse(self.round), self.count) }
}

/// What is kept of it.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Bag {
    pub version: u32,
    /// Boards so far.
    pub boards: u64,
    pub finds: Vec<Find>,
}

impl Bag {
    pub fn read(bytes: &[u8]) -> Option<Bag> { serde_json::from_slice::<Bag>(bytes).ok().filter(|b| b.version == 1 && b.finds.len() <= KINDS && b.finds.iter().all(Find::sound)) }

    /// One more. True if it wasn't there before.
    fn put(&mut self, id: u64, fact: Fact, cells: &[(i32, i32)]) -> bool {
        if let Some(f) = self.finds.iter_mut().find(|f| f.id == id) {
            f.count = f.count.saturating_add(1);
            return false;
        }
        let (round, by) = match fact {
            Fact::Again(p) => (p, (0, 0)),
            Fact::Flies(p, x, y) => (p, (x, y)),
            _ => return false,
        };
        let mut text = String::new();
        if cells.is_empty() || cells.len() > LARGE || rle::write_body(&Pack::from_cells(cells.iter().copied()).centred(), crate::rule::LIFE, &mut text).is_err() {
            return false;
        }
        let new = Find { id, round, by, count: 1, first: self.boards, cells: text };
        if self.finds.len() >= KINDS {
            // Something plain has to go, but never for something plainer.
            let last = self.finds.iter().enumerate().max_by_key(|(_, f)| (f.round == 2, f.rank())).map(|(i, f)| (i, f.round));
            match last {
                Some((i, 2)) if round > 2 => _ = self.finds.remove(i),
                _ => return false,
            }
        }
        self.finds.push(new);
        true
    }

    /// The best first.
    pub fn sort(&mut self) { self.finds.sort_by_key(Find::rank); }
}

/// What it is busy with.
enum Busy {
    Nothing,
    /// Running, at this generation; how it was at an earlier one.
    Board { at: u32, mark: (u32, u64) },
    Looking(Box<Census>),
}

pub struct Hunt {
    seed: u32,
    slide: Slide,
    busy: Busy,
    /// Boards since it began, and those that didn't settle.
    pub given_up: u32,
}

/// The cells of a board. Most are alike on both sides or in all directions: that is
/// where the rare things come from.
pub fn board(seed: u32) -> Vec<(i32, i32)> {
    let mut rng = SimRng::new(seed);
    let mut roll = |n: u32| below(&mut rng, n).unwrap_or(0);
    // The first numbers after a small seed are small ones.
    (0..4).for_each(|_| _ = roll(2));
    let (alike, odd, half) = (roll(5), roll(2) as i32, 4 + roll(SIZE / 2 - 3) as i32);
    let full = 30 + roll(30);
    let mut out = Vec::new();
    for y in 0..2 * half {
        for x in 0..2 * half {
            if roll(100) >= full {
                continue;
            }
            // From the middle; the other half is made of this one.
            let (x, y) = (x - half, y - half);
            let turn = |v: i32| -v - odd;
            match alike {
                0 => out.push((x, y)),
                1 if x <= 0 => out.extend([(x, y), (turn(x), y)]),
                2 if x <= 0 && y <= 0 => out.extend([(x, y), (turn(x), y), (x, turn(y)), (turn(x), turn(y))]),
                3 if x <= 0 && y <= 0 => out.extend([(x, y), (turn(y), x), (turn(x), turn(y)), (y, turn(x))]),
                4 if x <= 0 && y <= x => out.extend([(x, y), (turn(x), y), (x, turn(y)), (turn(x), turn(y)), (y, x), (turn(y), x), (y, turn(x)), (turn(y), turn(x))]),
                _ => {}
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

impl Hunt {
    pub fn new(seed: u32) -> Self { Self { seed, slide: Slide::default(), busy: Busy::Nothing, given_up: 0 } }

    /// The seed of the board it is busy with.
    pub fn seed(&self) -> u32 { self.seed }

    /// Go on for about so many hundreds of instructions. True if something new was found.
    pub fn work(&mut self, bag: &mut Bag, units: u32) -> bool {
        let (mut spent, mut new) = (0, false);
        while spent < units {
            match &mut self.busy {
                Busy::Nothing => {
                    self.seed = self.seed.wrapping_mul(0x9E37_79B1).wrapping_add(0x1234_5677);
                    self.slide.clear();
                    board(self.seed ^ self.seed >> 15).iter().for_each(|(x, y)| _ = self.slide.set(x + SIDE / 2, y + SIDE / 2, true));
                    bag.boards += 1;
                    self.busy = Busy::Board { at: 0, mark: (0, self.slide.mark()) };
                    spent += 1000;
                }
                Busy::Board { at, mark } => {
                    self.slide.step();
                    *at += 1;
                    spent += self.slide.cost();
                    let now = self.slide.mark();
                    let settled = now == mark.1;
                    if settled && *at - mark.0 > 1 {
                        self.busy = Busy::Looking(Box::new(Census::new(Pack::from_cells(self.slide.cells()))));
                    } else if settled || *at >= LONGEST {
                        // Nothing moves, or it takes too long.
                        self.given_up += !settled as u32;
                        self.busy = Busy::Nothing;
                    } else if at.is_power_of_two() || *at % 512 == 0 {
                        *mark = (*at, now);
                    }
                }
                Busy::Looking(c) => {
                    if c.work(units.saturating_sub(spent).max(1000)) {
                        for k in 0..c.kinds.len() {
                            let kind = c.kinds[k];
                            let Some(fact @ (Fact::Again(_) | Fact::Flies(..))) = kind.fact else { continue };
                            if let Some(i) = c.things.iter().position(|t| t.kind as usize == k) {
                                new |= bag.put(kind.id(), fact, &c.cells_of(i));
                            }
                        }
                        self.busy = Busy::Nothing;
                    }
                    spent += 1000;
                }
            }
        }
        if new {
            bag.sort();
        }
        new
    }
}
