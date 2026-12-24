//! The number of cells over the last pictures, as the columns of a small chart
//! that is drawn like a heart monitor: each picture writes one column, and it
//! starts again at the left when the chart is full.

pub const WIDE: usize = 96;

pub struct Pulse {
    past: [u32; WIDE],
    /// Columns written, ever.
    n: usize,
    /// What a full column stands for.
    top: u32,
}

impl Default for Pulse {
    fn default() -> Self { Self { past: [0; WIDE], n: 0, top: 8 } }
}

impl Pulse {
    pub fn push(&mut self, population: u64) {
        let v = population.min(u32::MAX as u64) as u32;
        self.past[self.n % WIDE] = v;
        self.n += 1;
        // At the start of every round the scale fits what the chart shows, so a
        // crowd at the beginning doesn't flatten the rest for ever.
        if v > self.top || self.n % WIDE == 0 {
            let most = self.past.iter().take(self.n).copied().max().unwrap_or(v);
            self.top = most.saturating_add(most / 4).max(8);
        }
    }

    /// Height of column `x` out of `full`, or `None` if nothing is there: not yet, or
    /// in the gap in front of the newest one. Life of any size shows at least one dot.
    pub fn column(&self, x: usize, full: u32) -> Option<u32> {
        let at = self.n % WIDE;
        // One count alone is no curve.
        if self.n < 2 || x >= self.n.min(WIDE) || (self.n >= WIDE && (x + WIDE - at) % WIDE < 3) {
            return None;
        }
        Some((self.past[x] as u64 * full as u64).div_ceil(self.top as u64).min(full as u64) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_scales_wraps_and_never_hides_a_survivor() {
        let mut p = Pulse::default();
        assert_eq!(p.column(0, 16), None);
        p.push(1000);
        (0..200).for_each(|_| p.push(3));
        assert_eq!((0..WIDE).filter(|&x| p.column(x, 16).is_none()).count(), 3);
        assert!((0..WIDE).filter_map(|x| p.column(x, 16)).all(|h| (1..=16).contains(&h)));
        assert!(p.column(0, 16) > Some(3), "the crowd at the beginning is forgotten");
        p.push(u64::MAX);
        assert!((0..WIDE).filter_map(|x| p.column(x, 16)).all(|h| h <= 16));
        p = Pulse::default();
        (0..WIDE).for_each(|_| p.push(0));
        assert!((0..WIDE).all(|x| p.column(x, 16).unwrap_or(0) == 0));
    }
}
