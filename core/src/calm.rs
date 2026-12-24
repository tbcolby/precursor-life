//! No flashing.
//!
//! Fast flashing of a large area can cause seizures. The usual limit is three
//! flashes in any second (one flash is a change of brightness and back) over a
//! quarter of the view. Life can go over it easily: a field of blinkers, a fast
//! board, a key held down. So every picture goes through here on its way to the
//! screen. One that would go over the limit isn't shown: the one before stays
//! until enough time has passed. There is no switch for it.
//!
//! It looks twice. Squares of 32 dots flash if their brightness changes by a tenth.
//! Squares of 8 dots flash if it changes by half: that catches a field in which
//! large cells blink in turn, and which is equally bright all the time.
//!
//! A swap of a large part from light to dark, as between night and day, is stricter
//! still: once a second at most, however fast the keys come. The picture that waits is
//! drawn anew when its time comes, so it shows what was wanted last.

use crate::picture::Picture;

/// Changes of brightness in a second that are fine: three there and back.
const MOST: u32 = 6;
/// Time goes by in slots of this length, and no two pictures share one.
const SLOT_MS: u64 = 40;
/// Slots that are remembered. That is more than a second and a quarter, because one
/// picture can reach the screen late and the next one on time.
const SLOTS: u64 = 32;

/// Slots from one swap to the next: a second, and what one picture can be late by.
const SWAP: u64 = 1200 / SLOT_MS;
/// Dots of the 1024 in a large square that make it a swap: a third.
const THIRD: u16 = 340;

#[derive(Clone, Copy, Default)]
struct Swap {
    /// How dark it was after its last one.
    dark: u16,
    /// The slot from which on another one is fine.
    free: u32,
    /// The same after two in a second.
    calm: u32,
}

/// Swaps of the large squares.
#[derive(Default)]
struct Swaps(Vec<Swap>);

impl Swaps {
    fn again(&self, i: usize, dark: u16, slot: u64) -> bool {
        self.0.get(i).is_some_and(|s| s.dark.abs_diff(dark) >= THIRD && slot < s.free as u64)
    }

    /// Would an eighth of the screen swap a second time in a second? All of it needn't do so at once.
    fn too_soon(&self, dark: &[u16], slot: u64) -> bool {
        let lately = |i: usize| self.0.get(i).is_some_and(|s| slot < s.calm as u64);
        let again = (0..dark.len()).filter(|&i| self.again(i, dark[i], slot)).count();
        let before = (0..dark.len()).filter(|&i| lately(i) && !self.again(i, dark[i], slot)).count();
        again > 0 && (again + before) * 8 >= dark.len()
    }

    fn show(&mut self, dark: &[u16], slot: u64) {
        if self.0.len() != dark.len() {
            self.0 = dark.iter().map(|&dark| Swap { dark, ..Swap::default() }).collect();
        }
        for (i, &d) in dark.iter().enumerate() {
            let (again, free) = (self.again(i, d, slot), (slot + SWAP) as u32);
            let s = &mut self.0[i];
            if s.dark.abs_diff(d) >= THIRD {
                *s = Swap { dark: d, free, calm: if again { free } else { s.calm } };
            }
        }
    }
}

/// Squares of one size.
#[derive(Default)]
struct Layer {
    /// The brightest or darkest each has been since it last turned.
    peak: Vec<u16>,
    rising: Vec<bool>,
    /// A bit for every slot in which it turned, the lowest is now.
    turned: Vec<u32>,
}

impl Layer {
    /// Would too much of the picture flash? `by` dots make a change.
    fn too_much(&self, dark: &[u16], by: u16, slots: u32) -> bool {
        if self.peak.len() != dark.len() {
            return false;
        }
        let many = (0..dark.len())
            .filter(|&i| {
                let past = self.turned[i] << slots;
                past.count_ones() + self.turns(i, dark[i], by) as u32 > MOST
            })
            .count();
        // A quarter is the limit; a fifth leaves room for what lies between squares.
        many * 5 >= dark.len()
    }

    fn turns(&self, i: usize, d: u16, by: u16) -> bool { if self.rising[i] { self.peak[i] >= d + by } else { d >= self.peak[i] + by } }

    fn show(&mut self, dark: &[u16], by: u16, slots: u32) {
        if self.peak.len() != dark.len() {
            // The first change isn't noticed if it goes on the way it is thought to go: count one.
            *self = Self { peak: dark.to_vec(), rising: vec![false; dark.len()], turned: vec![1; dark.len()] };
            return;
        }
        for (i, &d) in dark.iter().enumerate() {
            self.turned[i] <<= slots;
            if self.turns(i, d, by) {
                self.turned[i] |= 1;
                self.rising[i] = !self.rising[i];
                self.peak[i] = d;
            } else if (d > self.peak[i]) == self.rising[i] {
                self.peak[i] = d;
            }
        }
    }
}

#[derive(Default)]
pub struct Calm {
    small: Layer,
    large: Layer,
    swaps: Swaps,
    /// The slot of the last picture.
    slot: Option<u64>,
}

impl Calm {
    /// May this picture be shown at this time? If the answer is yes it counts
    /// as shown.
    pub fn allow(&mut self, picture: &Picture, now_ms: u64) -> bool {
        let slot = now_ms / SLOT_MS;
        let slots = match self.slot {
            Some(s) if s >= slot => return false,
            Some(s) => (slot - s).min(SLOTS - 1) as u32,
            None => 1,
        };
        if self.slot.is_some_and(|s| slot - s >= SLOTS) {
            self.small.turned.fill(0);
            self.large.turned.fill(0);
        }
        let mut dark = Vec::new();
        picture.squares(&mut dark);
        let small: Vec<u16> = dark.iter().map(|&d| d as u16).collect();
        let across = (picture.size().0 as usize).div_ceil(8);
        let wide = across.div_ceil(4);
        let mut large = vec![0u16; wide * (dark.len() / across).div_ceil(4)];
        for (i, d) in small.iter().enumerate() {
            large[i / across / 4 * wide + i % across / 4] += d;
        }
        if self.small.too_much(&small, 32, slots) || self.large.too_much(&large, 100, slots) || self.swaps.too_soon(&large, slot) {
            return false;
        }
        self.small.show(&small, 32, slots);
        self.large.show(&large, 100, slots);
        self.swaps.show(&large, slot);
        self.slot = Some(slot);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{area, Ink};

    fn stripes(dark: bool, part: i32) -> Picture {
        let mut p = Picture::new(336, 503);
        if dark {
            p.fill(area(0, 0, 336, 503 / part), Ink::Dark);
        }
        p
    }

    /// A chessboard and its opposite: always equally bright.
    fn chess(odd: bool, side: i32) -> Picture {
        let mut p = Picture::new(336, 503);
        for y in 0..503 / side {
            (0..336 / side).filter(|x| (x + y) % 2 == odd as i32).for_each(|x| p.fill(area(x * side, y * side, side, side), Ink::Dark));
        }
        p
    }

    /// The two in turn, every `ms`, for ten seconds: how many changes got through.
    fn shown(ms: u64, a: &Picture, b: &Picture) -> usize {
        let (mut c, mut last) = (Calm::default(), 2);
        (0..10_000 / ms).filter(|i| c.allow(if i % 2 == 0 { a } else { b }, i * ms) && std::mem::replace(&mut last, i % 2) != i % 2).count()
    }

    #[test]
    fn a_large_area_never_flashes() {
        for ms in [20, 50, 100, 150] {
            for part in [1, 2, 3] {
                let n = shown(ms, &stripes(true, part), &stripes(false, part));
                assert!(n <= 10, "{ms} ms, 1/{part}: {n}");
            }
            for side in [8, 16] {
                let n = shown(ms, &chess(true, side), &chess(false, side));
                assert!(n <= 62, "{ms} ms, squares of {side}: {n}");
            }
        }
    }

    #[test]
    fn slow_changes_and_small_ones_are_free() {
        assert_eq!(shown(1250, &stripes(true, 1), &stripes(false, 1)), 8);
        assert_eq!(shown(50, &stripes(true, 16), &stripes(false, 16)), 200);
        // So fine that it looks gray.
        assert_eq!(shown(50, &chess(true, 3), &chess(false, 3)), 200);
    }

    /// Each picture may reach the screen up to a quarter of a second late.
    #[test]
    fn late_pictures_do_not_add_up_to_a_flash() {
        for step in [20, 50, 90, 130, 170] {
            let mut c = Calm::default();
            let (mut seen, mut last, mut x) = (Vec::<u64>::new(), None, 7u64);
            for i in 0..2_000 {
                let (dark, at) = (i % 2 == 0, i * step);
                if c.allow(&stripes(dark, 1), at) && last != Some(dark) {
                    x = x * 1_103_515_245 % 2_147_483_647;
                    let due = at + x % 235;
                    seen.push(seen.last().map_or(due, |&l| due.max(l)));
                    last = Some(dark);
                }
            }
            // The first picture is no change.
            let most = seen[1..].iter().map(|&t| seen[1..].iter().filter(|&&u| u >= t && u < t + 1000).count()).max();
            assert!(most <= Some(MOST as usize), "{step}: {most:?}");
        }
    }
}
