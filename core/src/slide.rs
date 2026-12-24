//! A small board to look at one thing alone: 160 by 160 cells. What comes to its edge
//! is taken away, so that a glider on its way out leaves nothing behind.

use crate::rule::{Rule, LIFE};

pub const SIDE: i32 = 160;
const WORDS: usize = SIDE as usize / 32;
type Rows = Box<[[u32; WORDS]; SIDE as usize]>;

pub struct Slide {
    now: Rows,
    then: Rows,
    /// Rows that may have something in them.
    from: usize,
    to: usize,
    /// Cells that were taken away at the edge.
    pub gone: u32,
    pub rule: Rule,
}

/// Sum of three bits, thirty-two times.
fn add3(a: u32, b: u32, c: u32) -> (u32, u32) { (a ^ b ^ c, (a & b) | (c & (a ^ b))) }

impl Default for Slide {
    fn default() -> Self { Self { now: Box::new([[0; WORDS]; SIDE as usize]), then: Box::new([[0; WORDS]; SIDE as usize]), from: 0, to: 0, gone: 0, rule: LIFE } }
}

impl Slide {
    pub fn by(rule: Rule) -> Self { Self { rule, ..Self::default() } }

    pub fn clear(&mut self) {
        self.now.fill([0; WORDS]);
        (self.from, self.to, self.gone) = (0, 0, 0);
    }

    pub fn get(&self, x: i32, y: i32) -> bool { (0..SIDE).contains(&x) && (0..SIDE).contains(&y) && self.now[y as usize][x as usize / 32] >> (x % 32) & 1 == 1 }

    /// False if it is outside.
    pub fn set(&mut self, x: i32, y: i32, alive: bool) -> bool {
        if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&y) {
            return false;
        }
        let (word, bit) = (&mut self.now[y as usize][x as usize / 32], 1 << (x % 32));
        *word = if alive { *word | bit } else { *word & !bit };
        let y = y as usize;
        (self.from, self.to) = if self.from == self.to { (y, y + 1) } else { (self.from.min(y), self.to.max(y + 1)) };
        true
    }

    /// Live cells, row by row.
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32)> + Clone + '_ {
        (self.from..self.to).flat_map(move |y| {
            self.now[y].iter().enumerate().flat_map(move |(i, w)| {
                let mut w = *w;
                std::iter::from_fn(move || {
                    let x = (w != 0).then(|| w.trailing_zeros())?;
                    w &= w - 1;
                    Some((i as i32 * 32 + x as i32, y as i32))
                })
            })
        })
    }

    /// A number that is the same only if all cells are, as good as surely.
    pub fn mark(&self) -> u64 {
        let all = self.now[self.from..self.to].iter().enumerate().flat_map(|(y, r)| r.iter().map(move |w| (y, *w)));
        all.fold(self.from as u64, |m, (y, w)| (m.rotate_left(5) ^ w as u64 ^ (y as u64) << 40).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    pub fn population(&self) -> u32 { self.now[self.from..self.to].iter().flatten().map(|w| w.count_ones()).sum() }

    /// A cell in which this isn't both of these together.
    pub fn differs(&self, a: &Slide, b: &Slide) -> Option<(i32, i32)> {
        let from = self.from.min(a.from).min(b.from);
        (from..self.to.max(a.to).max(b.to)).find_map(|y| {
            (0..WORDS).find_map(|i| {
                let d = self.now[y][i] ^ (a.now[y][i] | b.now[y][i]);
                (d != 0).then(|| (i as i32 * 32 + d.trailing_zeros() as i32, y as i32))
            })
        })
    }

    /// What a step costs, in hundreds of instructions.
    pub fn cost(&self) -> u32 { (self.to - self.from + 2) as u32 * 2 + 20 }

    /// One generation. True if something came to the edge and was taken away.
    pub fn step(&mut self) -> bool {
        self.then.fill([0; WORDS]);
        let (from, to) = (self.from.max(2) - 1, (self.to + 1).min(SIDE as usize - 1));
        let sum = |r: &[u32; WORDS], i: usize| {
            let (l, m, h) = (if i > 0 { r[i - 1] } else { 0 }, r[i], if i + 1 < WORDS { r[i + 1] } else { 0 });
            add3(m << 1 | l >> 31, m, m >> 1 | h << 31)
        };
        let (mut first, mut last, life) = (usize::MAX, 0, self.rule == LIFE);
        for y in from..to {
            for i in 0..WORDS {
                let (a, b, c) = (sum(&self.now[y - 1], i), sum(&self.now[y], i), sum(&self.now[y + 1], i));
                if a.0 | a.1 | b.0 | b.1 | c.0 | c.1 == 0 {
                    continue;
                }
                let me = self.now[y][i];
                let (n1, k) = add3(a.0, b.0, c.0);
                let (p, m) = add3(a.1, b.1, c.1);
                let (n2, n4, n8) = (p ^ k, m ^ (p & k), m & p & k);
                let next = if life { !n8 & ((n1 & n2 & !n4) | (me & !n1 & !n2 & n4)) } else { self.rule.next32(me, n1, n2, n4, n8) };
                if next != 0 {
                    self.then[y][i] = next;
                    (first, last) = (first.min(y), y + 1);
                }
            }
        }
        std::mem::swap(&mut self.now, &mut self.then);
        (self.from, self.to) = if last == 0 { (0, 0) } else { (first, last) };
        self.sweep()
    }

    /// Take away what touches the edge, with all that hangs together with it.
    fn sweep(&mut self) -> bool {
        const NEAR: usize = 3;
        let mut any = false;
        loop {
            let side = SIDE as usize;
            let edge = (self.from..self.to).find_map(|y| {
                let r = &self.now[y];
                let inside = y >= NEAR && y < side - NEAR;
                let (l, h) = if inside { (r[0] & 7, r[WORDS - 1] & !0 << 29) } else { (r[0], r[WORDS - 1]) };
                match (l, h) {
                    (0, 0) if inside => None,
                    (0, 0) => (1..WORDS - 1).find(|&i| r[i] != 0).map(|i| (i as i32 * 32 + r[i].trailing_zeros() as i32, y as i32)),
                    (0, h) => Some((SIDE - 32 + h.trailing_zeros() as i32, y as i32)),
                    (l, _) => Some((l.trailing_zeros() as i32, y as i32)),
                }
            });
            let Some(seed) = edge else { return any };
            any = true;
            let mut open = vec![seed];
            self.set(seed.0, seed.1, false);
            while let Some((x, y)) = open.pop() {
                self.gone += 1;
                for (dx, dy) in AROUND {
                    if self.get(x + dx, y + dy) {
                        self.set(x + dx, y + dy, false);
                        open.push((x + dx, y + dy));
                    }
                }
            }
        }
    }
}

/// Cells so close that something may be born between two of them: within two of each other.
pub const AROUND: [(i32, i32); 24] = {
    let (mut all, mut i, mut n) = ([(0, 0); 24], 0, 0);
    while i < 25 {
        if i != 12 {
            all[n] = (i % 5 - 2, i / 5 - 2);
            n += 1;
        }
        i += 1;
    }
    all
};
