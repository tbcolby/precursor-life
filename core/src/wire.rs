//! Cells of a second kind: wire, and electrons on it. A wire cell becomes a head if one
//! or two of its eight neighbors are heads, a head becomes a tail, a tail is wire again.
//! That is the whole rule (WireWorld, by Brian Silverman). Only heads have anything to
//! do, so only they are looked at, and a board of four thousand cells goes on as fast as
//! the few dozen electrons on it let it.

use crate::pack::Pack;

pub const WIDE: i32 = 160;
pub const HIGH: i32 = 144;

const WIRE: u8 = 1;
const HEAD: u8 = 2;
const TAIL: u8 = 3;
/// Above the two bits for the kind: how many heads are around.
const ONE: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Empty,
    Wire,
    Head,
    Tail,
}

/// Every cell knows its neighbors: on a wire there are two or three of them, so an
/// electron costs that much and not eight looks around.
pub struct Board {
    /// Where the cells are, in reading order.
    places: Vec<u16>,
    kinds: Vec<u8>,
    /// The neighbors of cell `i` are `next[from[i]..from[i + 1]]`.
    from: Vec<u16>,
    next: Vec<u16>,
    heads: Vec<u16>,
    tails: Vec<u16>,
    near: Vec<u16>,
    pub age: u64,
}

fn place(x: i32, y: i32) -> Option<u16> { ((0..WIDE).contains(&x) && (0..HIGH).contains(&y)).then_some((y * WIDE + x) as u16) }

fn spot(p: u16) -> (i32, i32) { (p as i32 % WIDE, p as i32 / WIDE) }

impl Board {
    /// Wire everywhere here. What lies outside is left out, and so is more than there is
    /// room for.
    pub fn new(wires: &Pack) -> Board {
        const ROOM: usize = 8000;
        let mut places: Vec<u16> = wires.cells().filter_map(|(x, y)| place(x, y)).collect();
        places.sort_unstable();
        places.dedup();
        places.truncate(ROOM);
        places.shrink_to_fit();
        let around = |p: u16| {
            let (x, y) = spot(p);
            (0..9).filter(|i| *i != 4).filter_map(move |i| place(x + i % 3 - 1, y + i / 3 - 1))
        };
        let (mut from, mut next) = (Vec::with_capacity(places.len() + 1), Vec::new());
        from.push(0);
        for p in &places {
            next.extend(around(*p).filter_map(|q| places.binary_search(&q).ok()).map(|i| i as u16));
            from.push(next.len() as u16);
        }
        next.shrink_to_fit();
        Board { kinds: vec![WIRE; places.len()], places, from, next, heads: Vec::new(), tails: Vec::new(), near: Vec::new(), age: 0 }
    }

    fn find(&self, x: i32, y: i32) -> Option<usize> { self.places.binary_search(&place(x, y)?).ok() }

    pub fn at(&self, x: i32, y: i32) -> Cell {
        match self.find(x, y).map(|i| self.kinds[i]) {
            None => Cell::Empty,
            Some(WIRE) => Cell::Wire,
            Some(HEAD) => Cell::Head,
            _ => Cell::Tail,
        }
    }

    /// Put an electron on a wire. False if there is none, or one is there already.
    pub fn fire(&mut self, x: i32, y: i32) -> bool {
        let Some(i) = self.find(x, y).filter(|i| self.kinds[*i] == WIRE) else { return false };
        self.kinds[i] = HEAD;
        self.heads.push(i as u16);
        true
    }

    pub fn electrons(&self) -> usize { self.heads.len() }

    /// All cells there are, whatever is on them.
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ { self.places.iter().map(|p| spot(*p)) }

    pub fn heads(&self) -> impl Iterator<Item = (i32, i32)> + '_ { self.heads.iter().map(|i| spot(self.places[*i as usize])) }

    pub fn bytes(&self) -> usize {
        let words = [&self.places, &self.from, &self.next, &self.heads, &self.tails, &self.near];
        self.kinds.capacity() + 2 * words.iter().map(|v| v.capacity()).sum::<usize>()
    }

    /// One generation.
    pub fn step(&mut self) {
        let kinds = &mut self.kinds[..];
        for &h in &self.heads {
            let (a, b) = (self.from[h as usize] as usize, self.from[h as usize + 1] as usize);
            for &n in &self.next[a..b] {
                let kind = &mut kinds[n as usize];
                if *kind & 3 == WIRE {
                    if *kind == WIRE {
                        self.near.push(n);
                    }
                    *kind += ONE;
                }
            }
        }
        self.tails.iter().for_each(|t| kinds[*t as usize] = WIRE);
        self.heads.iter().for_each(|h| kinds[*h as usize] = TAIL);
        std::mem::swap(&mut self.tails, &mut self.heads);
        self.heads.clear();
        for n in self.near.drain(..) {
            let kind = &mut kinds[n as usize];
            *kind = if *kind < WIRE + 3 * ONE {
                self.heads.push(n);
                HEAD
            } else {
                WIRE
            };
        }
        self.age += 1;
    }
}
