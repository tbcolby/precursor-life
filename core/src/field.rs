//! The engine for chaos: a universe without edges, made of tiles of 32 by 32
//! cells that are there only where something lives.
//!
//! 32 cells are worked out at once. Every tile keeps two generations, the one
//! that shows and the one before. A tile that looks as it did two generations
//! ago, with all its neighbours, will do again what it did: its next generation
//! is already in the other half and costs nothing. So the still things and the
//! blinkers an explosion leaves behind are free, and the work goes where
//! something happens.

use crate::pack::{Block, Bounds, Pack};
use crate::rule::{Rule, LIFE};

pub const SIDE: usize = 32;
/// The tile that is always empty, and stands for every tile that isn't there.
const NONE: u16 = 0;
const HEADS: usize = 256;
/// Those of [`AROUND`] that share a side: up, left, right, down.
const SIDES: [usize; 4] = [1, 3, 4, 6];
/// And those that share only a corner: a single cell there matters if one cell can make another.
const CORNERS: [usize; 4] = [0, 2, 5, 7];
/// Around a tile: up left, up, up right, left, right, down left, down, down right.
const AROUND: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

struct Tile {
    x: i32,
    y: i32,
    cells: [[u32; SIDE]; 2],
    /// The tiles around it, see [`AROUND`].
    near: [u16; 8],
    /// The next one with the same place in the table of tiles, or in the list of free ones.
    next: u16,
    /// 0: as it was two generations ago. 2: touched from outside, so that
    /// the generation before is not where this one came from.
    fresh: u8,
    here: bool,
    /// Live cells in either generation.
    alive: [u16; 2],
    /// Sides with live cells at them, in either generation: a bit for each of [`SIDES`],
    /// and then for each of [`CORNERS`].
    edge: [u8; 2],
}

impl Tile {
    fn empty() -> Self {
        Self { x: 0, y: 0, cells: [[0; SIDE]; 2], near: [NONE; 8], next: NONE, fresh: 0, here: false, alive: [0; 2], edge: [0; 2] }
    }
}

fn edges(rows: &[u32; SIDE]) -> u8 {
    let sides = rows.iter().fold(0, |a, r| a | r);
    let corners = (rows[0] & 1 | (rows[0] >> 31) << 1 | (rows[31] & 1) << 2 | (rows[31] >> 31) << 3) as u8;
    (rows[0] != 0) as u8 | ((sides & 1) as u8) << 1 | ((sides >> 31) as u8) << 2 | ((rows[31] != 0) as u8) << 3 | corners << 4
}

/// Memory for one tile.
pub const TILE_BYTES: usize = core::mem::size_of::<Tile>();

/// No room for another tile. The universe is as it was before the step.
#[derive(Debug, PartialEq, Eq)]
pub struct Full;

/// What lies at the edge of a world that has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walls {
    /// From cell 0, 0.
    pub w: i32,
    pub h: i32,
    pub edge: Edge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// There is nothing beyond.
    Dead,
    /// Opposite edges touch.
    Torus,
    /// Left and right touch, and above and below there is nothing.
    Ring,
    /// Left and right touch, and above and below do so turned round: what leaves there on
    /// the left comes back on the right, mirrored. A Klein bottle.
    Twisted,
}

impl Walls {
    /// The cell that shows at a place outside.
    fn behind(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let out = !(0..self.h).contains(&y);
        let (u, v) = (x.rem_euclid(self.w), y.rem_euclid(self.h));
        match self.edge {
            Edge::Dead => None,
            Edge::Ring if out => None,
            Edge::Twisted if out => Some((self.w - 1 - u, v)),
            _ => Some((u, v)),
        }
    }
}

/// Tiles come 16 at a time, so that growing never needs one big piece of memory.
const SLAB: usize = 16;

pub struct Field {
    slabs: Vec<Box<[Tile]>>,
    /// Tiles handed out so far, and those that came back.
    used: usize,
    free: u16,
    most: usize,
    heads: [u16; HEADS],
    /// Which half of the tiles is now.
    now: usize,
    population: u32,
    walls: Option<Walls>,
    rule: Rule,
    /// Tiles worked out in the last step, and in all since the start.
    pub worked: u64,
    age: u32,
}

pub(crate) fn add3(a: u32, b: u32, c: u32) -> (u32, u32) { (a ^ b ^ c, (a & b) | (c & (a ^ b))) }

fn head(x: i32, y: i32) -> usize { ((x as u32).wrapping_mul(0x9E37) ^ (y as u32).wrapping_mul(0x79B1)) as usize % HEADS }

impl Field {
    /// With room for `most` tiles.
    pub fn new(most: usize) -> Self {
        let mut f = Self {
            slabs: Vec::new(),
            used: 0,
            free: NONE,
            most: most.min(u16::MAX as usize - 1),
            heads: [NONE; HEADS],
            now: 0,
            population: 0,
            walls: None,
            rule: LIFE,
            worked: 0,
            age: 0,
        };
        f.grow();
        f.used = 1; // the empty one
        f
    }

    pub fn from_pack(p: &Pack, most: usize) -> Result<Self, Full> {
        let mut f = Self::new(most);
        for b in p.blocks() {
            f.put(b)?;
        }
        Ok(f)
    }

    fn grow(&mut self) { self.slabs.push((0..SLAB).map(|_| Tile::empty()).collect()); }

    fn at(&self, i: u16) -> &Tile { &self.slabs[i as usize / SLAB][i as usize % SLAB] }

    fn at_mut(&mut self, i: u16) -> &mut Tile { &mut self.slabs[i as usize / SLAB][i as usize % SLAB] }

    pub fn population(&self) -> u64 { self.population as u64 }

    /// Memory it holds.
    pub fn bytes(&self) -> usize { self.slabs.len() * SLAB * TILE_BYTES }

    /// Never have more than so many tiles. False if there are more already.
    pub fn keep_to(&mut self, most: usize) -> bool {
        let ok = self.slabs.len() * SLAB <= most.next_multiple_of(SLAB);
        if ok {
            self.most = most;
        }
        ok
    }

    /// Tiles it may have.
    pub fn most(&self) -> usize { self.most }

    pub fn set_rule(&mut self, r: Rule) {
        self.rule = r;
        self.wake();
    }

    pub fn set_walls(&mut self, w: Option<Walls>) {
        self.walls = w;
        if w.is_some() {
            self.cut();
            self.count();
        }
        self.wake();
    }

    /// Nothing can be taken from the generation before.
    fn wake(&mut self) { (1..self.used as u16).for_each(|i| self.at_mut(i).fresh = 2); }

    fn count(&mut self) {
        let mut all = 0;
        for i in 1..self.used as u16 {
            let now = self.now;
            let t = self.at_mut(i);
            t.alive[now] = t.cells[now].iter().map(|r| r.count_ones() as u16).sum();
            all += if t.here { t.alive[now] as u32 } else { 0 };
        }
        self.population = all;
    }

    fn find(&self, x: i32, y: i32) -> u16 {
        let mut i = self.heads[head(x, y)];
        while i != NONE {
            let t = self.at(i);
            if (t.x, t.y) == (x, y) {
                return i;
            }
            i = t.next;
        }
        NONE
    }

    /// The tile at this place, new if there is none.
    fn ensure(&mut self, x: i32, y: i32) -> Result<u16, Full> {
        let i = self.find(x, y);
        if i != NONE {
            return Ok(i);
        }
        let i = if self.free != NONE {
            let i = self.free;
            self.free = self.at(i).next;
            i
        } else {
            if self.used >= self.most {
                return Err(Full);
            }
            if self.used == self.slabs.len() * SLAB {
                self.grow();
            }
            self.used += 1;
            self.used as u16 - 1
        };
        let h = head(x, y);
        let mut t = Tile { x, y, next: self.heads[h], fresh: 2, here: true, ..Tile::empty() };
        for (k, (dx, dy)) in AROUND.into_iter().enumerate() {
            let n = self.find(x.wrapping_add(dx), y.wrapping_add(dy));
            t.near[k] = n;
            if n != NONE {
                self.at_mut(n).near[7 - k] = i;
            }
        }
        *self.at_mut(i) = t;
        self.heads[h] = i;
        Ok(i)
    }

    /// Give back tiles where nothing is and nothing was, and which nobody needs.
    fn tidy(&mut self) {
        for i in 1..self.used as u16 {
            let t = self.at(i);
            if !t.here || t.fresh != 0 || t.alive != [0, 0] {
                continue;
            }
            let (x, y, near, next) = (t.x, t.y, t.near, t.next);
            // Something may be born here if a neighbour has cells at our side.
            let needed = |(k, &side): (usize, &usize)| self.at(near[side]).edge.iter().any(|e| e >> (3 - k) & 1 == 1);
            let one = |(k, &c): (usize, &usize)| self.at(near[c]).edge.iter().any(|e| e >> (7 - k) & 1 == 1);
            if SIDES.iter().enumerate().any(needed) || self.rule.from_one() && CORNERS.iter().enumerate().any(one) {
                continue;
            }
            for (k, n) in near.into_iter().enumerate().filter(|n| n.1 != NONE) {
                self.at_mut(n).near[7 - k] = NONE;
            }
            let h = head(x, y);
            if self.heads[h] == i {
                self.heads[h] = next;
            } else {
                let mut j = self.heads[h];
                while self.at(j).next != i {
                    j = self.at(j).next;
                }
                self.at_mut(j).next = next;
            }
            let free = self.free;
            *self.at_mut(i) = Tile { next: free, ..Tile::empty() };
            self.free = i;
        }
    }

    pub fn get(&self, x: i64, y: i64) -> bool {
        let (Ok(tx), Ok(ty)) = (i32::try_from(x >> 5), i32::try_from(y >> 5)) else { return false };
        self.at(self.find(tx, ty)).cells[self.now][(y & 31) as usize] >> (x & 31) & 1 == 1
    }

    pub fn set(&mut self, x: i32, y: i32, alive: bool) -> Result<(), Full> {
        if self.get(x as i64, y as i64) == alive || self.walls.is_some_and(|w| x < 0 || y < 0 || x >= w.w || y >= w.h) {
            return Ok(());
        }
        let i = self.ensure(x >> 5, y >> 5)?;
        let now = self.now;
        let t = self.at_mut(i);
        t.cells[now][(y & 31) as usize] ^= 1 << (x & 31);
        t.fresh = 2;
        if alive {
            t.alive[now] += 1;
            self.population += 1;
        } else {
            t.alive[now] -= 1;
            self.population -= 1;
        }
        Ok(())
    }

    /// Add the cells of a block.
    fn put(&mut self, b: &Block) -> Result<(), Full> {
        let i = self.ensure(b.x >> 2, b.y >> 2)?;
        let now = self.now;
        let t = self.at_mut(i);
        let before = t.alive[now];
        for (k, row) in b.bits.to_le_bytes().into_iter().enumerate() {
            t.cells[now][(b.y & 3) as usize * 8 + k] |= (row as u32) << ((b.x & 3) * 8);
        }
        t.alive[now] = t.cells[now].iter().map(|r| r.count_ones() as u16).sum();
        t.fresh = 2;
        self.population += (t.alive[now] - before) as u32;
        Ok(())
    }

    fn tiles(&self) -> impl Iterator<Item = &Tile> { self.slabs.iter().flat_map(|s| s.iter()).take(self.used).filter(|t| t.here) }

    pub fn pack(&self) -> Pack { self.pack_within(usize::MAX).unwrap_or_default() }

    /// `None` if it takes more than `most` blocks.
    pub fn pack_within(&self, most: usize) -> Option<Pack> {
        let count = |t: &Tile| t.cells[self.now].chunks(8).map(|r| r.iter().fold(0, |a, b| a | b).to_le_bytes().iter().filter(|b| **b != 0).count()).sum::<usize>();
        let n = self.tiles().filter(|t| t.alive[self.now] > 0).map(count).sum();
        if n > most {
            return None;
        }
        let mut out = Vec::with_capacity(n);
        for t in self.tiles().filter(|t| t.alive[self.now] > 0) {
            for by in 0..4 {
                for bx in 0..4 {
                    let bits = (0..8).fold(0u64, |a, k| a | ((t.cells[self.now][by * 8 + k] >> (bx * 8) & 255) as u64) << (k * 8));
                    if bits != 0 {
                        out.push(Block { y: t.y * 4 + by as i32, x: t.x * 4 + bx, bits });
                    }
                }
            }
        }
        Some(Pack::from_blocks(out))
    }

        /// The box around the most of it, without a few gliders that got away.
    pub fn body(&self) -> Option<Bounds> {
        let all = self.bounds()?;
        let spare = self.population / 12;
        // Where that many cells are beyond, from either side.
        let trim = |place: fn(&Tile) -> i32| {
            let mut v: Vec<(i32, u32)> = self.tiles().map(|t| (place(t), t.alive[self.now] as u32)).filter(|t| t.1 > 0).collect();
            v.sort_unstable();
            let edge = |v: &mut dyn Iterator<Item = &(i32, u32)>| {
                let (mut n, mut at) = (0, 0);
                for t in v {
                    (n, at) = (n + t.1, t.0 as i64);
                    if n > spare {
                        break;
                    }
                }
                at
            };
            (edge(&mut v.iter()) * 32, edge(&mut v.iter().rev()) * 32 + 31)
        };
        let ((x0, x1), (y0, y1)) = (trim(|t| t.x), trim(|t| t.y));
        let (mx, my) = ((x1 - x0) / 10, (y1 - y0) / 10);
        Some(Bounds { x0: all.x0.max(x0 - mx), y0: all.y0.max(y0 - my), x1: all.x1.min(x1 + mx), y1: all.y1.min(y1 + my) })
    }

    pub fn bounds(&self) -> Option<Bounds> {
        let mut all: Option<Bounds> = None;
        for t in self.tiles().filter(|t| t.alive[self.now] > 0) {
            let (x, y) = (t.x as i64 * 32, t.y as i64 * 32);
            // Tiles well inside can't change the box.
            if all.is_some_and(|a| a.x0 <= x && a.y0 <= y && a.x1 >= x + 31 && a.y1 >= y + 31) {
                continue;
            }
            let rows = &t.cells[self.now];
            let columns = rows.iter().fold(0, |a, r| a | r);
            let y0 = rows.iter().position(|r| *r != 0).unwrap_or(0) as i64;
            let y1 = rows.iter().rposition(|r| *r != 0).unwrap_or(0) as i64;
            let b = Bounds { x0: x + columns.trailing_zeros() as i64, x1: x + 31 - columns.leading_zeros() as i64, y0: y + y0, y1: y + y1 };
            all = Some(all.map_or(b, |a| a.with(b)));
        }
        all
    }

    /// Tiles with live cells: their place in cells, and their rows.
    pub fn each(&self, mut f: impl FnMut(i64, i64, &[u32; SIDE])) {
        self.tiles().filter(|t| t.alive[self.now] > 0).for_each(|t| f(t.x as i64 * 32, t.y as i64 * 32, &t.cells[self.now]));
    }

    /// One generation.
    pub fn step(&mut self) -> Result<(), Full> {
        if self.age % 32 == 31 {
            self.tidy();
        }
        // What comes in from the opposite edge has to be there before room is made: something
        // may be born from it where there is no tile yet.
        if let Some(w) = self.walls {
            self.wake();
            if w.edge != Edge::Dead {
                self.border(w).inspect_err(|_| self.cut())?;
            }
        }
        // Room for what may be born outside. A birth there needs three cells at
        // the edge between them, so a tile that has any looks after its own sides;
        // corners come from the tiles beside.
        for round in 0..2 {
            let r = self.make_room();
            if round == 1 {
                r.inspect_err(|_| self.cut())?;
            } else if r.is_ok() {
                break;
            } else {
                self.tidy();
            }
        }
        let (now, then, walled) = (self.now, 1 - self.now, self.walls.is_some());
        // Which tiles stir. Looked up first: a tile must not see that its neighbour is done.
        let (mut population, mut worked) = (0u32, 0);
        let mut stir = [0u32; 64];
        let stirs = |f: &Self, i: usize| f.at(i as u16).fresh != 0;
        let mut set = Vec::new();
        let bits: &mut [u32] = if self.used <= 2048 {
            &mut stir
        } else {
            set.resize(self.used.div_ceil(32), 0);
            &mut set
        };
        for i in 1..self.used {
            if stirs(self, i) {
                bits[i / 32] |= 1 << (i % 32);
            }
        }
        let on = |i: u16| bits[i as usize / 32] >> (i % 32) & 1 == 1;
        for i in 1..self.used as u16 {
            let t = self.at(i);
            if !t.here {
                continue;
            }
            if !on(i) && !t.near.iter().any(|&n| on(n)) {
                population += t.alive[then] as u32;
                continue;
            }
            worked += 1;
            let mut next = [0u32; SIDE];
            let any = self.next_of(t, now, &mut next);
            let t = self.at_mut(i);
            let changed = if any || walled || t.alive[then] != 0 { next != t.cells[then] } else { false };
            if changed {
                t.cells[then] = next;
                t.alive[then] = next.iter().map(|r| r.count_ones() as u16).sum();
                t.edge[then] = edges(&next);
            }
            t.fresh = (changed || t.fresh == 2) as u8;
            population += t.alive[then] as u32;
        }
        self.now = then;
        self.population = population;
        self.worked += worked;
        self.age = self.age.wrapping_add(1);
        if self.walls.is_some() {
            self.cut();
            self.count();
        }
        Ok(())
    }

    fn make_room(&mut self) -> Result<(), Full> {
        for i in 1..self.used as u16 {
            let t = self.at(i);
            let mut edge = t.edge[self.now];
            if t.fresh == 2 {
                edge = edges(&t.cells[self.now]);
                let now = self.now;
                self.at_mut(i).edge[now] = edge;
            }
            if edge == 0 {
                continue;
            }
            let more = if self.rule.from_one() { &CORNERS[..] } else { &[] };
            let t = self.at(i);
            let (x, y, near) = (t.x, t.y, t.near);
            for (_, k) in SIDES.iter().chain(more).copied().enumerate().filter(|&(s, k)| edge >> s & 1 == 1 && near[k] == NONE) {
                self.ensure(x + AROUND[k].0, y + AROUND[k].1)?;
            }
        }
        Ok(())
    }

    /// The next generation of a tile. False if it and all that touches it is empty.
    fn next_of(&self, t: &Tile, now: usize, next: &mut [u32; SIDE]) -> bool {
        let [ul, up, ur, left, right, dl, down, dr] = t.near.map(|n| &self.at(n).cells[now]);
        let sum = |l: u32, c: u32, r: u32| add3(c << 1 | l >> 31, c, c >> 1 | r << 31);
        let mine = &t.cells[now];
        let mut a = sum(ul[31], up[31], ur[31]);
        let mut b = sum(left[0], mine[0], right[0]);
        let (mut any, rule, life) = (0, self.rule, self.rule == LIFE);
        for y in 0..SIDE {
            let c = if y == 31 { sum(dl[0], down[0], dr[0]) } else { sum(left[y + 1], mine[y + 1], right[y + 1]) };
            if a.0 | a.1 | b.0 | b.1 | c.0 | c.1 != 0 {
                // The sum of all nine: three, or four with the cell itself alive.
                let (n1, k) = add3(a.0, b.0, c.0);
                let (p, m) = add3(a.1, b.1, c.1);
                let (n2, m2) = (p ^ k, p & k);
                let (n4, n8) = (m ^ m2, m & m2);
                next[y] = if life { !n8 & ((n1 & n2 & !n4) | (mine[y] & !n1 & !n2 & n4)) } else { rule.next32(mine[y], n1, n2, n4, n8) };
                any |= next[y];
            }
            (a, b) = (b, c);
        }
        any != 0
    }

    /// Cells just outside the walls are what is at the opposite edge.
    fn border(&mut self, w: Walls) -> Result<(), Full> {
        let place = |f: &mut Self, x: i32, y: i32| {
            if w.behind(x, y).is_some_and(|(x, y)| f.get(x as i64, y as i64)) {
                let i = f.ensure(x >> 5, y >> 5)?;
                let now = f.now;
                f.at_mut(i).cells[now][(y & 31) as usize] |= 1 << (x & 31);
            }
            Ok(())
        };
        for x in -1..=w.w {
            place(self, x, -1)?;
            place(self, x, w.h)?;
        }
        for y in 0..w.h {
            place(self, -1, y)?;
            place(self, w.w, y)?;
        }
        self.wake();
        Ok(())
    }

    /// Nothing lives outside the walls.
    fn cut(&mut self) {
        let Some(w) = self.walls else { return };
        let now = self.now;
        for i in 1..self.used as u16 {
            let t = self.at_mut(i);
            // Columns of this tile that are inside.
            let (l, r) = ((-t.x * 32).clamp(0, 32), (w.w - t.x * 32).clamp(0, 32));
            let keep = if l >= r { 0 } else { (!0u32 << l) & (!0u32 >> (32 - r)) };
            for (y, row) in t.cells[now].iter_mut().enumerate() {
                let y = t.y * 32 + y as i32;
                *row &= if (0..w.h).contains(&y) { keep } else { 0 };
            }
        }
    }
}
