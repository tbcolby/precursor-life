//! The engine for leaps: HashLife, Bill Gosper's idea of 1984.
//!
//! The universe is a square cut into four, each of them into four, down to
//! eight by eight cells. Squares that look the same are kept once, however often
//! they occur, and with each one goes what its middle will look like later.
//! What happened once never has to be worked out again, anywhere, at any time, so
//! a pattern with some order in it can be sent a million generations ahead in the
//! time others take for a hundred.
//!
//! Everything lives in a fixed number of nodes of 14 bytes. When they are used up,
//! those that nothing needs are collected. If that isn't enough, or if somebody
//! asks to stop, a step ends without having happened: the universe is always at
//! a whole generation.

use crate::field::SIDE;
use crate::pack::{Block, Bounds, Pack};
use crate::rule::{Rule, LIFE};

/// No node. The first one is never handed out.
const NONE: u16 = 0;
const HEADS: usize = 4096;
/// Squares that are remembered while a picture is drawn: 4 KB.
const KNOWN: usize = 32;
/// Squares are up to 2 to this many cells wide.
const TOP: u8 = 62;
/// Free nodes that are left when it is made small.
const SPARE: usize = 64;
/// From 2 to this many cells to a dot on, crowded places are gray. See [`Hash::squares`].
const GRAY: u8 = 4;
/// The order in which the dots of a spot appear as it gets lighter: from the middle.
#[rustfmt::skip]
const SPOT: [u16; 64] = [
    62, 52, 48, 32, 42, 46, 58, 60,
    54, 40, 26, 16, 22, 28, 34, 56,
    50, 24, 14, 10, 4, 12, 30, 44,
    36, 18, 8, 2, 0, 6, 20, 38,
    39, 21, 7, 1, 3, 9, 19, 37,
    45, 31, 13, 5, 11, 15, 25, 51,
    57, 35, 29, 23, 17, 27, 41, 55,
    61, 59, 47, 43, 33, 49, 53, 63,
];
/// The same for sixteen spots.
const SPOTS: [u16; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
/// Eight by eight cells: the four children are the cells themselves, 16 to a corner.
const LEAF: u8 = 3;

#[derive(Clone, Copy, Default)]
struct Node {
    /// Upper left, upper right, lower left, lower right.
    kid: [u16; 4],
    /// The middle, later. [`NONE`] if not known yet.
    later: u16,
    /// Next in the same row of the table, or in the list of free ones.
    next: u16,
    /// Its side is 2 to this many cells. 0 for a free node.
    level: u8,
    mark: bool,
}

pub const NODE_BYTES: usize = core::mem::size_of::<Node>();

/// Why a step didn't happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// More different squares than there is room for.
    Full,
    /// The work allowed was used up. What was found out is kept, so trying the
    /// same step again goes on from there.
    Tired,
    /// The universe would be wider than numbers here can say.
    Edge,
}

pub struct Hash {
    nodes: Vec<Node>,
    heads: Vec<u16>,
    free: u16,
    room: usize,
    empty: [u16; TOP as usize + 1],
    root: u16,
    rule: Rule,
    /// Steps are 2 to this many generations.
    speed: u8,
    /// What a step in progress still needs.
    held: Vec<u16>,
    /// Work left before it must stop, and work done in all: about one for every
    /// hundred instructions.
    left: u32,
    pub worked: u64,
    /// How often it collected, and how often it had to forget the future too.
    pub collected: u32,
    pub forgot: u32,
}

type Step<T> = Result<T, Stop>;

/// Rows of the table. Half as many are enough for few nodes.
fn rows(room: usize) -> usize { if room > HEADS { HEADS } else { HEADS / 2 } }

fn row(k: &[u16; 4], rows: usize) -> usize {
    let a = (k[0] as u32 | (k[1] as u32) << 16).wrapping_mul(0x9E37_79B1);
    let b = (k[2] as u32 | (k[3] as u32) << 16).wrapping_mul(0x85EB_CA77);
    let h = a.rotate_left(13) ^ b;
    (h ^ h >> 15) as usize & (rows - 1)
}

impl Hash {
    pub fn new(room: usize) -> Self {
        let room = room.clamp(256, u16::MAX as usize - 1);
        let mut nodes = vec![Node::default(); room];
        for (i, n) in nodes.iter_mut().enumerate() {
            n.next = if i + 1 < room { i as u16 + 1 } else { NONE };
        }
        let mut h = Self {
            nodes,
            heads: vec![NONE; rows(room)],
            free: 1,
            room: room - 1,
            empty: [NONE; TOP as usize + 1],
            root: NONE,
            rule: LIFE,
            speed: 0,
            held: Vec::with_capacity(256),
            left: 0,
            worked: 0,
            collected: 0,
            forgot: 0,
        };
        let mut e = h.find([0; 4], LEAF).unwrap_or(NONE);
        h.empty[LEAF as usize] = e;
        for l in LEAF + 1..=TOP {
            e = h.find([e; 4], l).unwrap_or(NONE);
            h.empty[l as usize] = e;
        }
        h.root = h.empty[4];
        h
    }

    pub fn from_pack(p: &Pack, room: usize) -> Step<Self> {
        let mut h = Self::new(room);
        for b in p.blocks() {
            h.put(b)?;
        }
        Ok(h)
    }

    /// Memory it holds.
    pub fn bytes(&self) -> usize { self.nodes.len() * NODE_BYTES + self.heads.len() * 2 }

    pub fn nodes(&self) -> (usize, usize) { (self.nodes.len() - 1 - self.room, self.nodes.len() - 1) }

    fn node(&self, i: u16) -> &Node { &self.nodes[i as usize] }

    fn kids(&self, i: u16) -> [u16; 4] { self.nodes[i as usize].kid }

    fn level(&self) -> u8 { self.node(self.root).level }

    pub fn is_empty(&self) -> bool { self.root == self.empty[self.level() as usize] }

    // ---- the table ----------------------------------------------------------

    /// The node with these children, made if it isn't there.
    fn find(&mut self, kid: [u16; 4], level: u8) -> Step<u16> {
        self.worked += 1;
        let r = row(&kid, self.heads.len());
        let mut i = self.heads[r];
        while i != NONE {
            let n = &self.nodes[i as usize];
            if n.kid == kid && n.level == level {
                return Ok(i);
            }
            i = n.next;
        }
        if self.free == NONE {
            let n = self.held.len();
            if level > LEAF {
                self.held.extend(kid);
            }
            let r = self.collect();
            self.held.truncate(n);
            r?;
        }
        let i = self.free;
        let next = self.heads[r];
        self.free = self.node(i).next;
        self.nodes[i as usize] = Node { kid, later: NONE, next, level, mark: false };
        self.heads[r] = i;
        self.room -= 1;
        Ok(i)
    }

    fn mark(&mut self, i: u16, future: bool) {
        let n = &mut self.nodes[i as usize];
        if i == NONE || n.mark {
            return;
        }
        n.mark = true;
        let (kid, level, later) = (n.kid, n.level, n.later);
        if level > LEAF {
            kid.into_iter().for_each(|k| self.mark(k, future));
        }
        if future {
            self.mark(later, true);
        }
    }

    /// Free what nothing needs. First everything that is known about the future of
    /// what is needed is kept; if that is too much, only what is there now.
    fn collect(&mut self) -> Step<()> {
        self.collected += 1;
        for future in [true, false] {
            self.forgot += !future as u32;
            self.mark(self.root, future);
            for l in 0..self.empty.len() {
                self.mark(self.empty[l], false);
            }
            for i in 0..self.held.len() {
                self.mark(self.held[i], future);
            }
            self.heads.fill(NONE);
            (self.free, self.room) = (NONE, 0);
            for i in (1..self.nodes.len()).rev() {
                let n = self.nodes[i];
                if n.mark {
                    let r = row(&n.kid, self.heads.len());
                    self.nodes[i] = Node { next: self.heads[r], ..n };
                    self.heads[r] = i as u16;
                } else {
                    self.nodes[i] = Node { next: self.free, ..Node::default() };
                    self.free = i as u16;
                    self.room += 1;
                }
            }
            // Futures that were not kept.
            for i in 1..self.nodes.len() {
                let later = self.nodes[i].later;
                if later != NONE && !self.nodes[later as usize].mark {
                    self.nodes[i].later = NONE;
                }
            }
            self.nodes.iter_mut().for_each(|n| n.mark = false);
            self.worked += self.nodes.len() as u64;
            if self.room * 4 >= self.nodes.len() {
                return Ok(());
            }
        }
        // Less than a tenth free: it would do nothing but collect.
        if self.room * 10 < self.nodes.len() {
            Err(Stop::Full)
        } else {
            Ok(())
        }
    }

    /// Keep only what is there now, in as few nodes as that takes, for a time when the
    /// memory is needed elsewhere. False if it takes more than `most`: then nothing
    /// changed. See [`grow`](Self::grow).
    pub fn shrink(&mut self, most: usize) -> bool {
        self.held.clear();
        let mut keep: Vec<u16> = self.empty[LEAF as usize..].to_vec();
        keep.extend(self.there());
        keep.sort_unstable();
        keep.dedup();
        if keep.len() + SPARE > most {
            return false;
        }
        // In order: a node only ever moves down, to a place that has been read already.
        let place = |i: u16| keep.binary_search(&i).map_or(NONE, |n| n as u16 + 1);
        for (n, &i) in keep.iter().enumerate() {
            let old = self.nodes[i as usize];
            let kid = if old.level > LEAF { old.kid.map(place) } else { old.kid };
            self.nodes[n + 1] = Node { kid, later: NONE, next: NONE, ..old };
        }
        self.root = place(self.root);
        self.empty.iter_mut().for_each(|e| *e = place(*e));
        self.nodes.truncate(keep.len() + 1);
        self.nodes.shrink_to_fit();
        self.link(rows(keep.len() + SPARE));
        (self.free, self.room) = (NONE, 0);
        self.grow(keep.len() + SPARE);
        true
    }

    /// Have at least so many nodes.
    pub fn grow(&mut self, room: usize) {
        let from = self.nodes.len();
        if from >= room {
            return;
        }
        if rows(room) > self.heads.len() {
            self.link(rows(room));
        }
        self.nodes.reserve_exact(room - from);
        self.nodes.resize(room, Node::default());
        for i in (from..room).rev() {
            self.nodes[i].next = self.free;
            self.free = i as u16;
        }
        self.room += room - from;
    }

    /// The table anew, with so many rows.
    fn link(&mut self, rows: usize) {
        self.heads = Vec::new();
        self.heads.resize(rows, NONE);
        for i in 1..self.nodes.len() {
            // The free ones are in a list of their own.
            if self.nodes[i].level > 0 {
                let r = row(&self.nodes[i].kid, rows);
                self.nodes[i].next = self.heads[r];
                self.heads[r] = i as u16;
            }
        }
    }

    // ---- time ---------------------------------------------------------------

    /// The middle of the square made of these four, half as wide as it.
    fn middle(&mut self, k: [u16; 4], level: u8) -> Step<u16> {
        let [a, b, c, d] = k.map(|i| self.kids(i));
        self.find([a[3], b[2], c[1], d[0]], level - 1)
    }

    /// The middle of a square, 2 to the `level - 2` generations later or, if that
    /// is more, as many as a step has.
    fn later(&mut self, i: u16, level: u8) -> Step<u16> {
        if i == self.empty[level as usize] {
            return Ok(self.empty[level as usize - 1]);
        }
        let n = self.node(i);
        if n.later != NONE {
            return Ok(n.later);
        }
        let k = n.kid;
        if self.left == 0 {
            return Err(Stop::Tired);
        }
        let l = level - 1;
        let out = if level == 4 {
            self.left = self.left.saturating_sub(15);
            self.worked += 14;
            let q = k.map(|i| self.kids(i));
            let r = small(&q, 1 << self.speed.min(2), self.rule);
            self.find(r, LEAF)?
        } else {
            self.left = self.left.saturating_sub(12);
            let base = self.held.len();
            let r = self.halves(k, l);
            let r = r.and_then(|r| {
                let mut o = [NONE; 4];
                for (o, at) in o.iter_mut().zip([0, 1, 3, 4]) {
                    let four = [r[at], r[at + 1], r[at + 3], r[at + 4]];
                    *o = if self.speed >= l - 1 {
                        let n = self.find(four, l)?;
                        self.held.push(n);
                        self.later(n, l)?
                    } else {
                        self.middle(four, l)?
                    };
                    self.held.push(*o);
                }
                self.find(o, l)
            });
            self.held.truncate(base);
            r?
        };
        self.nodes[i as usize].later = out;
        Ok(out)
    }

    /// The nine overlapping squares half as wide, later.
    fn halves(&mut self, [a, b, c, d]: [u16; 4], l: u8) -> Step<[u16; 9]> {
        let [ka, kb, kc, kd] = [a, b, c, d].map(|i| self.kids(i));
        let nine = [
            None,
            Some([ka[1], kb[0], ka[3], kb[2]]),
            None,
            Some([ka[2], ka[3], kc[0], kc[1]]),
            Some([ka[3], kb[2], kc[1], kd[0]]),
            Some([kb[2], kb[3], kd[0], kd[1]]),
            None,
            Some([kc[1], kd[0], kc[3], kd[2]]),
            None,
        ];
        let corner = [a, 0, b, 0, 0, 0, c, 0, d];
        let mut out = [NONE; 9];
        for (j, kids) in nine.into_iter().enumerate() {
            let n = match kids {
                Some(k) => self.find(k, l)?,
                None => corner[j],
            };
            self.held.push(n);
            out[j] = self.later(n, l)?;
            self.held.push(out[j]);
        }
        Ok(out)
    }

    /// Follow another rule: then nothing is known any more.
    pub fn set_rule(&mut self, r: Rule) {
        if r != self.rule {
            self.rule = r;
            self.nodes.iter_mut().for_each(|n| n.later = NONE);
        }
    }

    pub fn rule(&self) -> Rule { self.rule }

    /// Change the length of a step. What is known about squares too small to
    /// notice stays.
    fn set_speed(&mut self, speed: u8) {
        if speed != self.speed {
            let keep = speed.min(self.speed) + 2;
            self.nodes.iter_mut().filter(|n| n.level > keep).for_each(|n| n.later = NONE);
            self.worked += self.nodes.len() as u64 / 8;
            self.speed = speed;
        }
    }

    /// Put an empty border around the universe, which makes it twice as wide.
    fn pad(&mut self) -> Step<()> {
        let l = self.level();
        if l >= TOP {
            return Err(Stop::Edge);
        }
        let e = self.empty[l as usize - 1];
        let k = self.kids(self.root);
        let base = self.held.len();
        for (i, k) in k.into_iter().enumerate() {
            let mut q = [e; 4];
            q[3 - i] = k;
            match self.find(q, l) {
                Ok(n) => self.held.push(n),
                Err(s) => {
                    self.held.truncate(base);
                    return Err(s);
                }
            }
        }
        let q = [0, 1, 2, 3].map(|i| self.held[base + i]);
        let r = self.find(q, l + 1);
        self.held.truncate(base);
        self.root = r?;
        Ok(())
    }

    /// Is there nothing outside the middle half?
    fn slim(&self) -> bool {
        let e = self.empty[self.level() as usize - 2];
        let k = self.kids(self.root).map(|i| self.kids(i));
        (0..4).all(|i| (0..4).all(|j| j == 3 - i || k[i][j] == e))
    }

    /// Take away empty border.
    fn trim(&mut self) -> Step<()> {
        while self.level() > 5 && self.slim() {
            let l = self.level();
            self.root = self.middle(self.kids(self.root), l)?;
        }
        Ok(())
    }

    /// Go 2 to the `speed` generations ahead, doing no more than `work`. If the
    /// answer is an error nothing has happened, except that more may be known.
    pub fn step(&mut self, speed: u8, work: u32) -> Step<()> {
        self.left = work;
        self.held.clear();
        self.set_speed(speed);
        // A step that was stopped left its border.
        self.trim()?;
        // So wide that nothing gets out of the middle: with the live cells in the
        // middle quarter there is as much room again as the step can use.
        while self.level() < speed + 3 || !self.slim() {
            self.pad()?;
        }
        self.pad()?;
        let l = self.level();
        let r = self.later(self.root, l);
        self.held.clear();
        self.root = r?;
        self.trim()
    }

    // ---- cells ----------------------------------------------------------------

    pub fn get(&self, x: i64, y: i64) -> bool {
        let mut l = self.level();
        let half = 1i64 << (l - 1);
        if x < -half || y < -half || x >= half || y >= half {
            return false;
        }
        let (x, y) = ((x + half) as u64, (y + half) as u64);
        let mut k = self.kids(self.root);
        while l > LEAF {
            l -= 1;
            k = self.kids(k[((x >> l & 1) + 2 * (y >> l & 1)) as usize]);
        }
        k[((x >> 2 & 1) + 2 * (y >> 2 & 1)) as usize] >> ((x & 3) + 4 * (y & 3)) & 1 == 1
    }

    /// Add the cells of a block.
    fn put(&mut self, b: &Block) -> Step<()> {
        let reach = |b: i32| b.unsigned_abs() as u64 * 8 + 8;
        while 1u64 << (self.level() - 1) < reach(b.x).max(reach(b.y)) {
            self.pad()?;
        }
        let l = self.level();
        let half = 1i64 << (l - 1);
        let r = self.put_in(self.root, l, (b.x as i64 * 8 + half) as u64, (b.y as i64 * 8 + half) as u64, b.bits);
        self.held.clear();
        self.root = r?;
        Ok(())
    }

    fn put_in(&mut self, i: u16, l: u8, x: u64, y: u64, bits: u64) -> Step<u16> {
        let mut k = self.kids(i);
        if l == LEAF {
            quarters(bits).into_iter().zip(&mut k).for_each(|(a, k)| *k |= a);
        } else {
            let c = ((x >> (l - 1) & 1) + 2 * (y >> (l - 1) & 1)) as usize;
            k[c] = self.put_in(k[c], l - 1, x, y, bits)?;
        }
        self.find(k, l)
    }

    /// Squares that occur in the universe now, small ones first.
    fn there(&self) -> Vec<u16> {
        let mut all = vec![self.root];
        let mut seen = vec![0u32; self.nodes.len().div_ceil(32)];
        let mut at = 0;
        while at < all.len() {
            let n = self.node(all[at]);
            if n.level > LEAF {
                for k in n.kid {
                    let bit = 1 << (k % 32);
                    if seen[k as usize / 32] & bit == 0 {
                        seen[k as usize / 32] |= bit;
                        all.push(k);
                    }
                }
            }
            at += 1;
        }
        // Children always come after their parents, because all of one level do.
        all.reverse();
        all
    }

    pub fn population(&self) -> u64 {
        let all = self.there();
        let mut at = vec![0u16; self.nodes.len()];
        let mut sums: Vec<u64> = vec![0];
        let cells = |k: &[u16; 4]| k.iter().map(|q| q.count_ones() as u64).sum::<u64>();
        for i in all {
            let n = self.node(i);
            if n.level > LEAF {
                let sum = n.kid.iter().fold(0u64, |a, &k| {
                    let kid = self.node(k);
                    a.saturating_add(if kid.level == LEAF { cells(&kid.kid) } else { sums[at[k as usize] as usize] })
                });
                at[i as usize] = sums.len() as u16;
                sums.push(sum);
            }
        }
        sums.last().copied().unwrap_or(0)
    }

    /// Where most of it is: a twelfth of the cells may be beyond, on every side.
    pub fn body(&self) -> Option<Bounds> {
        let all = self.bounds()?;
        // Cells below each node. Rounded: it is only for the camera.
        let mut below = vec![0f32; self.nodes.len()];
        for i in self.there() {
            let n = self.node(i);
            below[i as usize] = if n.level == LEAF {
                n.kid.iter().map(|q| q.count_ones() as f32).sum()
            } else {
                n.kid.iter().map(|k| below[*k as usize]).sum()
            };
        }
        let half = 1i64 << (self.level() - 1);
        // Halve again and again, and keep to the half in which the twelfth ends.
        let side = |across: bool, far: bool| {
            let (mut now, mut l, mut at) = (vec![(self.root, 1f32)], self.level(), 0i64);
            let mut spare = below[self.root as usize] / 12.0;
            while l > LEAF {
                l -= 1;
                let e = self.empty[l as usize];
                let pick = |second: bool| {
                    let mut v: Vec<(u16, f32)> = Vec::new();
                    for (n, times) in &now {
                        let k = self.kids(*n);
                        let two = if across { [k[second as usize], k[2 + second as usize]] } else { [k[2 * second as usize], k[1 + 2 * second as usize]] };
                        if v.len() + 2 > v.capacity() {
                            // Mostly many are the same: see to that before taking more memory.
                            once(&mut v);
                        }
                        v.extend(two.into_iter().filter(|&n| n != e).map(|n| (n, *times)));
                    }
                    once(&mut v);
                    v
                };
                let near = pick(far);
                let sum: f32 = near.iter().map(|(n, times)| below[*n as usize] * times).sum();
                let second = sum <= spare;
                if second {
                    spare -= sum;
                }
                now = if second { pick(!far) } else { near };
                at += ((second != far) as i64) << l;
            }
            at - half
        };
        let (x0, x1, y0, y1) = (side(true, false), side(true, true) + 7, side(false, false), side(false, true) + 7);
        let (mx, my) = ((x1 - x0) / 10, (y1 - y0) / 10);
        Some(Bounds { x0: all.x0.max(x0 - mx), y0: all.y0.max(y0 - my), x1: all.x1.min(x1 + mx), y1: all.y1.min(y1 + my) })
    }

    /// Different squares in the universe now: how much order there is.
    pub fn variety(&self) -> usize { self.there().len() }

    /// The box around everything alive.
    pub fn bounds(&self) -> Option<Bounds> {
        if self.is_empty() {
            return None;
        }
        let half = 1i64 << (self.level() - 1);
        // First line of cells from each side: `flip` says which way to look.
        let side = |across: bool, far: bool| {
            // Squares that touch the first line so far, all of one level.
            let (mut now, mut l, mut at) = (vec![self.root], self.level(), 0i64);
            while l > LEAF {
                l -= 1;
                let e = self.empty[l as usize];
                let pick = |second: bool| {
                    let mut v: Vec<u16> = Vec::new();
                    for n in &now {
                        let k = self.kids(*n);
                        let two = if across { [k[second as usize], k[2 + second as usize]] } else { [k[2 * second as usize], k[1 + 2 * second as usize]] };
                        v.extend(two.into_iter().filter(|&n| n != e));
                    }
                    v.sort_unstable();
                    v.dedup();
                    v
                };
                let near = pick(far);
                if near.is_empty() {
                    at += 1 << l;
                    now = pick(!far);
                } else {
                    now = near;
                }
            }
            let bits = now.iter().fold(0u64, |a, &n| a | whole(&self.kids(n)));
            let b = Block { x: 0, y: 0, bits }.bounds();
            at + match (across, far) {
                (true, false) => b.x0,
                (true, true) => 7 - b.x1,
                (false, false) => b.y0,
                (false, true) => 7 - b.y1,
            }
        };
        Some(Bounds {
            x0: side(true, false) - half,
            y0: side(false, false) - half,
            x1: half - 1 - side(true, true),
            y1: half - 1 - side(false, true),
        })
    }

    /// All live cells, unless there are more than `most` blocks of them or they are too far away.
    pub fn pack(&self, most: usize) -> Option<Pack> {
        let l = self.level();
        let half = 1i64 << (l - 1);
        // Counted first: a list that grows is there twice while it moves, and this comes
        // just when there is no memory to spare.
        let mut n = 0;
        self.count(self.root, most, &mut n)?;
        let mut out = Vec::with_capacity(n);
        self.blocks(self.root, l, -half, -half, most, &mut out)?;
        Some(Pack::from_blocks(out))
    }

    /// Blocks with something alive in them. `None` if there are more than `most`.
    fn count(&self, i: u16, most: usize, n: &mut usize) -> Option<()> {
        let l = self.node(i).level;
        if i == self.empty[l as usize] {
            return Some(());
        }
        if l == LEAF {
            *n += 1;
            return (*n <= most).then_some(());
        }
        self.kids(i).into_iter().try_for_each(|k| self.count(k, most, n))
    }

    fn blocks(&self, i: u16, l: u8, x: i64, y: i64, most: usize, out: &mut Vec<Block>) -> Option<()> {
        if i == self.empty[l as usize] {
            return Some(());
        }
        let k = self.kids(i);
        if l == LEAF {
            if out.len() == most {
                return None;
            }
            out.push(Block { x: i32::try_from(x >> 3).ok()?, y: i32::try_from(y >> 3).ok()?, bits: whole(&k) });
            return Some(());
        }
        let h = 1i64 << (l - 1);
        for (c, k) in k.into_iter().enumerate() {
            self.blocks(k, l - 1, x + (c as i64 & 1) * h, y + (c as i64 >> 1) * h, most, out)?;
        }
        Some(())
    }

    /// Hand over what lies in the box from `x`, `y`, `w` by `h` cells: squares of
    /// 2 to the `coarse` cells that have something alive in them (`coarse` 3 or
    /// more), with their cells if they are blocks of eight.
    pub fn each(&self, x: i64, y: i64, w: i64, h: i64, coarse: u8, f: &mut impl FnMut(i64, i64, u64)) {
        let l = self.level();
        let half = 1i64 << (l - 1);
        let to = Bounds { x0: x, y0: y, x1: x.saturating_add(w), y1: y.saturating_add(h) };
        // All of it lies around 0, across four squares of any size: split it at least once.
        self.look(self.root, l, (-half, -half), &to, coarse.min(l - 1).max(LEAF), f);
    }

    fn look(&self, i: u16, l: u8, (x, y): (i64, i64), to: &Bounds, coarse: u8, f: &mut impl FnMut(i64, i64, u64)) {
        let side = 1i64 << l;
        if i == self.empty[l as usize] || x >= to.x1 || y >= to.y1 || x + side <= to.x0 || y + side <= to.y0 {
            return;
        }
        let k = self.kids(i);
        if l <= coarse {
            return f(x, y, if l == LEAF { whole(&k) } else { !0 });
        }
        let h = side / 2;
        for (c, k) in k.into_iter().enumerate() {
            self.look(k, l - 1, (x + (c as i64 & 1) * h, y + (c as i64 >> 1) * h), to, coarse, f);
        }
    }

    /// The same for a picture: squares of 32 by 32 dots, a dot being 2 to the `coarse`
    /// cells. Squares that are alike are worked out once and handed over again and
    /// again. False if the universe is too small for them: then use [`each`](Self::each).
    ///
    /// A dot with anything alive in it is set. From far away a crowd would be one white
    /// area then, in which nothing moves. So where most dots are set they become spots
    /// as in a newspaper, larger where more is alive.
    pub fn squares(&self, b: &Bounds, coarse: u8, f: &mut impl FnMut(i64, i64, &[u32; 32])) -> bool {
        let (l, side) = (self.level(), coarse + 5);
        if l <= side {
            return false;
        }
        let half = 1i64 << (l - 1);
        let to = Bounds { x0: b.x0, y0: b.y0, x1: b.x1.saturating_add(1), y1: b.y1.saturating_add(1) };
        let mut known: Vec<(u16, [u32; 32])> = Vec::with_capacity(KNOWN);
        let mut next = 0;
        let crowd = if coarse >= GRAY { self.crowds() } else { Vec::new() };
        self.each_node(self.root, l, (-half, -half), &to, side, &mut |i, x, y| {
            let k = known.iter().position(|k| k.0 == i).unwrap_or_else(|| {
                let mut rows = [0; 32];
                self.paint(i, side, 0, 0, coarse, &mut rows);
                if !crowd.is_empty() && rows.iter().map(|r| r.count_ones()).sum::<u32>() > 16 {
                    self.spots(i, side, coarse, &crowd, &mut rows);
                }
                next = (next + 1) % KNOWN;
                if known.len() < KNOWN {
                    known.push((i, rows));
                    known.len() - 1
                } else {
                    known[next] = (i, rows);
                    next
                }
            });
            f(x, y, &known[k].1);
        });
        true
    }

    fn each_node(&self, i: u16, l: u8, (x, y): (i64, i64), to: &Bounds, end: u8, f: &mut impl FnMut(u16, i64, i64)) {
        let side = 1i64 << l;
        if i == self.empty[l as usize] || x >= to.x1 || y >= to.y1 || x + side <= to.x0 || y + side <= to.y0 {
            return;
        }
        if l == end {
            return f(i, x, y);
        }
        for (c, k) in self.kids(i).into_iter().enumerate() {
            self.each_node(k, l - 1, (x + (c as i64 & 1) * side / 2, y + (c as i64 >> 1) * side / 2), to, end, f);
        }
    }

    /// How many cells of a hundred are alive in each square there is, as the upper half of
    /// an `f32`: near enough.
    fn crowds(&self) -> Vec<u16> {
        let mut all = vec![0u16; self.nodes.len()];
        for i in self.there() {
            let n = self.node(i);
            let d = if n.level == LEAF {
                n.kid.iter().map(|q| q.count_ones()).sum::<u32>() as f32 / 64.0
            } else {
                n.kid.iter().map(|k| f32::from_bits((all[*k as usize] as u32) << 16)).sum::<f32>() / 4.0
            };
            all[i as usize] = (d.to_bits() >> 16) as u16;
        }
        all
    }

    /// Thin out the dots where they are crowded.
    fn spots(&self, i: u16, l: u8, coarse: u8, crowd: &[u16], rows: &mut [u32; 32]) {
        let of = |rows: &[u32; 32], x: usize, y: usize| (0..8).map(|j| (rows[y * 8 + j] >> (x * 8) & 255).count_ones()).sum::<u32>();
        // Crowded only if more than a quarter of eight by eight dots are set, and fully so from half on.
        let full: [u32; 16] = core::array::from_fn(|k| of(rows, k % 4, k / 4).saturating_sub(16).min(16) * 2);
        self.each_node(i, l, (0, 0), &Bounds { x0: 0, y0: 0, x1: 1 << l, y1: 1 << l }, coarse, &mut |n, x, y| {
            let (x, y) = ((x >> coarse) as usize, (y >> coarse) as usize);
            let full = full[y / 8 * 4 + x / 8];
            if full == 0 {
                return;
            }
            let light = (f32::from_bits((crowd[n as usize] as u32) << 16).sqrt() * 2560.0).min(960.0) as u32;
            let light = (1024 * (32 - full) + light * full) / 32;
            let at = SPOT[y % 8 * 8 + x % 8] * 16 + SPOTS[y / 8 * 4 + x / 8];
            if at as u32 >= light {
                rows[y] &= !(1 << x);
            }
        });
    }

    /// The dots of a square, from dot `x`, `y` on.
    fn paint(&self, i: u16, l: u8, x: usize, y: usize, coarse: u8, rows: &mut [u32; 32]) {
        if i == self.empty[l as usize] {
            return;
        }
        if l <= coarse {
            rows[y] |= 1 << x;
            return;
        }
        let k = self.kids(i);
        if l == LEAF {
            // 8 cells of a row at a time, 1, 2 or 4 cells to a dot.
            let bits = whole(&k).to_le_bytes();
            for (j, r) in bits.chunks(1 << coarse).enumerate() {
                let r = r.iter().fold(0, |a, b| a | b);
                let dots = (0..8 >> coarse).fold(0u32, |a, d| a | ((r >> (d << coarse) & ((1u16 << (1 << coarse)) - 1) as u8 != 0) as u32) << d);
                rows[y + j] |= dots << x;
            }
            return;
        }
        let h = 1 << (l - 1 - coarse);
        for (c, k) in k.into_iter().enumerate() {
            self.paint(k, l - 1, x + (c & 1) * h, y + (c >> 1) * h, coarse, rows);
        }
    }

    /// The tree, children first: `None` for an empty square. For macrocell files.
    /// `f` gets the level and either the cells or the numbers, from 1, of the
    /// children among those handed over; 0 is an empty one.
    pub fn tree(&self, mut f: impl FnMut(u8, u64, [u32; 4])) {
        let mut number = std::collections::BTreeMap::new();
        for i in self.there() {
            let n = self.node(i);
            if i == self.empty[n.level as usize] {
                continue;
            }
            if n.level == LEAF {
                f(LEAF, whole(&n.kid), [0; 4]);
            } else {
                f(n.level, 0, n.kid.map(|k| number.get(&k).copied().unwrap_or(0)));
            }
            number.insert(i, number.len() as u32 + 1);
        }
    }

    /// Build from the same: `lines` gives them in that order. The last is all.
    pub fn from_tree(room: usize, lines: impl IntoIterator<Item = (u8, u64, [u32; 4])>) -> Step<Option<Self>> {
        let mut h = Self::new(room);
        h.held.push(NONE);
        for (level, bits, kid) in lines {
            if !(LEAF..=TOP - 4).contains(&level) {
                return Err(Stop::Edge);
            }
            let n = if level == LEAF {
                h.find(quarters(bits), LEAF)?
            } else {
                let mut k = [NONE; 4];
                for (k, n) in k.iter_mut().zip(kid) {
                    let i = if n == 0 { h.empty[level as usize - 1] } else { h.held.get(n as usize).copied().unwrap_or(NONE) };
                    if i == NONE || h.node(i).level != level - 1 {
                        return Ok(None);
                    }
                    *k = i;
                }
                h.find(k, level)?
            };
            h.held.push(n);
        }
        let last = h.held.last().copied().unwrap_or(NONE);
        if last == NONE {
            return Ok(None);
        }
        h.root = last;
        while h.level() < 5 {
            // A root has grandchildren that are squares.
            let l = h.level();
            let e = h.empty[l as usize];
            // A single leaf or a 16 by 16: its middle stays at 0, 0 only if it is split.
            h.root = if l == LEAF {
                let k = h.kids(h.root);
                let mut q = [NONE; 4];
                for (i, q) in q.iter_mut().enumerate() {
                    let mut c = [0; 4];
                    c[3 - i] = k[i];
                    *q = h.find(c, LEAF)?;
                    h.held.push(*q);
                }
                h.find(q, 4)?
            } else {
                let _ = e;
                h.pad()?;
                h.root
            };
        }
        h.held.clear();
        Ok(Some(h))
    }

}

/// Eight rows of eight cells from four corners of 16.
fn whole(k: &[u16; 4]) -> u64 {
    let two = |a: u16, b: u16| {
        (0..4).fold(0u32, |all, r| all | ((a as u32 >> (4 * r) & 15) | (b as u32 >> (4 * r) & 15) << 4) << (8 * r))
    };
    two(k[0], k[1]) as u64 | (two(k[2], k[3]) as u64) << 32
}

fn quarters(bits: u64) -> [u16; 4] {
    let pick = |half: u32, by: u32| (0..4).fold(0u16, |all, r| all | ((half >> (8 * r + by) & 15) as u16) << (4 * r));
    let (up, down) = (bits as u32, (bits >> 32) as u32);
    [pick(up, 0), pick(up, 4), pick(down, 0), pick(down, 4)]
}

/// Each square once, with how many times it is there.
fn once(v: &mut Vec<(u16, f32)>) {
    v.sort_unstable_by_key(|n| n.0);
    v.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            a.1 += b.1;
        }
        same
    });
}

/// 16 by 16 cells, given as four leaves: the 8 by 8 in the middle after `gens`
/// generations, four at most.
fn small(q: &[[u16; 4]; 4], gens: u32, rule: Rule) -> [u16; 4] {
    let life = rule == LIFE;
    let mut rows = [0u32; 16];
    for (y, r) in rows.iter_mut().enumerate() {
        let (two, by) = (y / 8 * 2, 4 * (y % 4));
        let part = |c: u16| c as u32 >> by & 15;
        let k = y / 4 % 2 * 2;
        *r = part(q[two][k]) | part(q[two][k + 1]) << 4 | part(q[two + 1][k]) << 8 | part(q[two + 1][k + 1]) << 12;
    }
    for g in 0..gens as usize {
        // After every generation one more row and column on each side is not known.
        let sum = |c: u32| {
            let (l, r) = (c << 1, c >> 1);
            (l ^ c ^ r, (l & c) | (r & (l ^ c)))
        };
        let (mut a, mut b) = (sum(rows[g]), sum(rows[g + 1]));
        for y in g + 1..15 - g {
            let c = sum(rows[y + 1]);
            let n1 = a.0 ^ b.0 ^ c.0;
            let k = (a.0 & b.0) | (c.0 & (a.0 ^ b.0));
            let p = a.1 ^ b.1 ^ c.1;
            let m = (a.1 & b.1) | (c.1 & (a.1 ^ b.1));
            let (n2, m2) = (p ^ k, p & k);
            let (n4, n8) = (m ^ m2, m & m2);
            rows[y] = if life { !n8 & ((n1 & n2 & !n4) | (rows[y] & !n1 & !n2 & n4)) } else { rule.next32(rows[y], n1, n2, n4, n8) };
            (a, b) = (b, c);
        }
    }
    let pick = |y: usize, x: u32| (0..4).fold(0u16, |all, r| all | ((rows[y + r] >> x & 15) as u16) << (4 * r));
    [pick(4, 4), pick(4, 8), pick(8, 4), pick(8, 8)]
}

const _: () = assert!(SIDE == 32 && NODE_BYTES == 14);
