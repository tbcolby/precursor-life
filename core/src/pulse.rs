//! The number of cells over the last pictures, as the columns of a small chart
//! that is drawn like a heart monitor: each picture writes one column, and it
//! starts again at the left when the chart is full.

pub const WIDE: usize = 96;

pub struct Pulse {
    past: [f32; WIDE],
    /// Columns written, ever.
    n: usize,
    /// What a full column stands for.
    top: f32,
}

impl Default for Pulse {
    fn default() -> Self { Self { past: [0.0; WIDE], n: 0, top: 8.0 } }
}

impl Pulse {
    pub fn push(&mut self, population: u64) {
        let v = population as f32;
        self.past[self.n % WIDE] = v;
        self.n += 1;
        // At the start of every round the scale fits what the chart shows, so a
        // crowd at the beginning doesn't flatten the rest for ever.
        if v > self.top || self.n % WIDE == 0 {
            let most = self.past.iter().take(self.n).copied().fold(v, f32::max);
            self.top = (most * 1.25).max(8.0);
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
        let h = (self.past[x] / self.top * full as f32) as u32;
        Some(h.max((self.past[x] > 0.0) as u32).min(full))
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
        // Billions are still told apart.
        p = Pulse::default();
        (1..60).for_each(|i| p.push(i * 1_000_000_000_000));
        assert!(p.column(58, 32) > p.column(20, 32).map(|h| h + 5));
        p = Pulse::default();
        (0..WIDE).for_each(|_| p.push(0));
        assert!((0..WIDE).all(|x| p.column(x, 16).unwrap_or(0) == 0));
    }
}
