//! Notices when a universe has run its course, from the number of its cells
//! alone. That number coming round again and again means that nothing new
//! happens, even while gliders fly on for ever; if it grows by the same amount
//! every round, something is being made.

/// Longest round it looks for.
pub const ROUND: usize = 60;
/// Generations a round has to hold before it is believed.
const SURE: u32 = 240;
const PAST: usize = 64;

/// What became of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nobody left since generation `at`.
    Died { at: u64 },
    /// Since generation `at` the count repeats every `period` generations.
    Settled { at: u64, period: u32 },
    /// Since generation `at` there are `by` more cells every `period` generations.
    Grows { at: u64, period: u32, by: u32 },
}

impl Outcome {
    /// Generations the run lasted, if it came to an end.
    pub fn lasted(self) -> Option<u64> {
        match self {
            Outcome::Died { at } | Outcome::Settled { at, .. } => Some(at),
            Outcome::Grows { .. } => None,
        }
    }

    pub fn at(self) -> u64 {
        match self {
            Outcome::Died { at } | Outcome::Settled { at, .. } | Outcome::Grows { at, .. } => at,
        }
    }

    /// One line for the screen.
    pub fn text(self) -> String {
        match self {
            Outcome::Died { at } => format!("All gone at generation {at}."),
            Outcome::Settled { at: 0, period: 1 } => "The count stays the same for ever.".into(),
            Outcome::Settled { at, period: 1 } => format!("Settled at {at}. The count stays the same."),
            Outcome::Settled { at: 0, period } => format!("The same again every {period} generations."),
            Outcome::Settled { at, period } => format!("Settled at {at}. The count repeats every {period}."),
            Outcome::Grows { period, by, .. } => format!("Never ends: {by} more cells every {period} generations."),
        }
    }
}

impl Outcome {
    /// The same for rules nobody knows as well as Life: only what has been seen.
    pub fn careful(self) -> String {
        match self {
            Outcome::Died { .. } => self.text(),
            Outcome::Settled { at, period: 1 } => format!("The count has stayed the same since {at}."),
            Outcome::Settled { at, period } => format!("The count has repeated every {period} since {at}."),
            Outcome::Grows { at, period, by } => format!("Since {at}: {by} more cells every {period} generations."),
        }
    }
}

pub struct Watch {
    /// The last populations; generation `g` is at `g % PAST`.
    past: [u32; PAST],
    /// For each round of 1 and more: generations it has held, and by how much the count grew.
    held: [(u32, i32); ROUND],
    /// The generation expected next, and how many have been seen in a row.
    next: u64,
    seen: u32,
    /// Was it watched from generation 0?
    whole: bool,
    outcome: Option<Outcome>,
}

impl Default for Watch {
    fn default() -> Self { Self { past: [0; PAST], held: [(0, 0); ROUND], next: 0, seen: 0, whole: true, outcome: None } }
}

impl Watch {
    pub fn outcome(&self) -> Option<Outcome> { self.outcome }

    /// Every generation's population, in order. After a gap it starts again.
    pub fn see(&mut self, generation: u64, population: u64) {
        if self.outcome.is_some() && generation != self.next {
            return; // going over it again
        }
        let now = population.min(u32::MAX as u64) as u32;
        if generation != self.next || self.seen == 0 {
            *self = Self { whole: generation == 0, outcome: self.outcome, ..Self::default() };
        }
        for (i, h) in self.held.iter_mut().enumerate().take(self.seen as usize) {
            let grew = now.wrapping_sub(self.past[(generation as usize).wrapping_sub(i + 1) % PAST]) as i32;
            *h = if h.0 > 0 && h.1 == grew { (h.0 + 1, grew) } else { (1, grew) };
        }
        self.past[generation as usize % PAST] = now;
        self.seen = self.seen.saturating_add(1);
        self.next = generation + 1;
        if now == 0 {
            self.outcome.get_or_insert(Outcome::Died { at: generation });
            return;
        }
        // Something came after all: two gliders far apart can take their time to meet.
        if let Some(Outcome::Settled { period, .. } | Outcome::Grows { period, .. }) = self.outcome {
            if self.held[period as usize - 1].0 == 1 && self.seen > ROUND as u32 {
                self.outcome = None;
            }
        }
        if self.outcome.is_none() {
            let round = (0..ROUND).find(|&i| self.held[i].0 >= SURE.max(4 * (i as u32 + 1)) && self.held[i].1 >= 0);
            if let Some(i) = round {
                let (n, by) = self.held[i];
                let period = i as u32 + 1;
                let at = (generation + 1).saturating_sub(n as u64 + period as u64);
                // If the beginning was missed it may have been so for longer.
                self.outcome = Some(if by == 0 { Outcome::Settled { at, period } } else { Outcome::Grows { at, period, by: by as u32 } });
            }
        }
    }

    /// Whether [`Outcome::at`] is the true beginning.
    pub fn whole(&self) -> bool { self.whole }
}
