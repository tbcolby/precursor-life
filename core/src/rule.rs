//! Which rule a universe follows: with how many live neighbors a cell is born, with how
//! many it lives on, and whether it dies at once or fades first.

/// Kinds of cells at most: dead, alive, and six that fade.
pub const KINDS: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// A bit for every number of neighbors, 0 to 8.
    pub born: u16,
    pub stays: u16,
    /// Dead and alive are two. With more, a cell that doesn't live on goes through the
    /// others first; there nothing can be born, and it doesn't count as a neighbor.
    pub kinds: u8,
}

/// Conway's.
pub const LIFE: Rule = Rule { born: 1 << 3, stays: 1 << 2 | 1 << 3, kinds: 2 };

impl Default for Rule {
    fn default() -> Self { LIFE }
}

impl Rule {
    /// `B3/S23`, `23/3` and `S23/B3` are the same, and a third part says how many kinds
    /// there are. Err: why not, in a sentence.
    pub fn read(text: &str) -> Result<Rule, String> {
        let r: String = text.trim().to_ascii_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
        // A size after a colon says how large its world is.
        let r = r.split(':').next().unwrap_or("");
        if r.is_empty() || r == "LIFE" || r == "B3S23" {
            return Ok(LIFE);
        }
        let shown: String = r.chars().map(|c| if c.is_ascii_graphic() { c } else { '?' }).take(20).collect();
        let no = || format!("This pattern is for a rule that doesn't run here: {shown}.");
        let digits = |s: &str| s.chars().try_fold(0u16, |a, c| c.to_digit(9).map(|d| a | 1 << d));
        let mut parts = r.split('/');
        let (a, b, c) = (parts.next().unwrap_or(""), parts.next().ok_or_else(no)?, parts.next());
        // Without letters what lives on comes first.
        let (born, stays) = match (a.strip_prefix('B'), b.strip_prefix('S'), a.strip_prefix('S'), b.strip_prefix('B')) {
            (Some(b), Some(s), ..) | (.., Some(s), Some(b)) => (b, s),
            _ => (b, a),
        };
        let kinds = c.map_or(Ok(2), |c| c.trim_start_matches(['C', 'G']).parse::<u32>().map_err(|_| no()))?;
        let (Some(born), Some(stays), None) = (digits(born), digits(stays), parts.next()) else { return Err(no()) };
        if born & 1 == 1 {
            return Err(format!("With the rule {shown} the whole empty sky would light up at once. That isn't done here."));
        }
        if !(2..=KINDS as u32).contains(&kinds) {
            return Err(format!("The rule {shown} has {kinds} kinds of cells. From 2 to {KINDS} run here."));
        }
        Ok(Rule { born, stays, kinds: kinds as u8 })
    }

    pub fn text(&self) -> String {
        let digits = |m: u16| (0..9).filter(|d| m >> d & 1 == 1).map(|d| d.to_string()).collect::<String>();
        let more = if self.kinds > 2 { format!("/{}", self.kinds) } else { String::new() };
        format!("B{}/S{}{more}", digits(self.born), digits(self.stays))
    }

    /// Will a cell be alive?
    pub fn next(&self, alive: bool, neighbors: u32) -> bool { (if alive { self.stays } else { self.born }) >> neighbors & 1 == 1 }

    /// Can a single cell make another one?
    pub fn from_one(&self) -> bool { self.born & 2 != 0 }

    /// The same for 32 cells at once. The other four are the bits of a number: how many of
    /// the nine cells, a cell and its neighbors, are alive.
    #[inline(always)]
    pub fn next32(&self, me: u32, n1: u32, n2: u32, n4: u32, n8: u32) -> u32 {
        let mut out = 0;
        // With the cell itself the number is one more.
        let (born, stays) = (self.born as u32, (self.stays as u32) << 1);
        let mut left = born | stays;
        while left != 0 {
            let n = left.trailing_zeros();
            left &= left - 1;
            let is = |bit: u32, v: u32| if n >> bit & 1 == 1 { v } else { !v };
            let who = (me & (stays >> n & 1).wrapping_neg()) | (!me & (born >> n & 1).wrapping_neg());
            out |= is(0, n1) & is(1, n2) & is(2, n4) & is(3, n8) & who;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_read_and_written() {
        for (text, same) in [
            ("B3/S23", "B3/S23"), ("b3/s23", "B3/S23"), ("23/3", "B3/S23"), ("S23/B3", "B3/S23"), ("", "B3/S23"), (" B3 / S23:T100,50", "B3/S23"),
            ("B36/S23", "B36/S23"), ("23/36", "B36/S23"), ("B2/S", "B2/S"), ("/2", "B2/S"), ("/2/3", "B2/S/3"), ("345/2/4", "B2/S345/4"),
            ("B2/S345/C4", "B2/S345/4"), ("B3/S012345678", "B3/S012345678"), ("B/S", "B/S"),
        ] {
            assert_eq!(Rule::read(text).map(|r| r.text()), Ok(same.to_string()), "{text}");
        }
        for (text, why) in [("B03/S23", "light up"), ("B3/S29", "doesn't run"), ("WireWorld", "doesn't run"), ("B3", "doesn't run"), ("B2/S/25", "25 kinds"), ("B2/S/1", "1 kinds"), ("B3/S23/3/4", "doesn't run"), ("B2-a/S12", "doesn't run")] {
            let e = Rule::read(text).unwrap_err();
            assert!(e.contains(why), "{text}: {e}");
        }
    }

    #[test]
    fn all_32_at_once_is_the_same_as_one() {
        let mut seed = 77u32;
        for _ in 0..400 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let r = Rule { born: (seed >> 8) as u16 & 0x1fe, stays: (seed >> 17) as u16 & 0x1ff, kinds: 2 };
            for me in 0..2 {
                for n in 0..9u32 {
                    let bit = |k: u32| ((n + me) >> k & 1).wrapping_neg();
                    let all = r.next32(me.wrapping_neg(), bit(0), bit(1), bit(2), bit(3));
                    assert_eq!(all, (r.next(me == 1, n) as u32).wrapping_neg());
                }
            }
        }
    }
}
