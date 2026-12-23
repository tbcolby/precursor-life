//! The records that are kept: the longest random run, and the ten-cell
//! challenge (who can draw the smallest thing that keeps going longest).

use serde::{Deserialize, Serialize};

use crate::Outcome;

/// A drawing of at most this many cells counts for the challenge.
pub const CHALLENGE_CELLS: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Best {
    pub version: u32,
    /// Generations the longest random board or snowflake lasted.
    pub random: u32,
    /// Generations the best small drawing lasted, and how many cells it had.
    pub drawing: u32,
    pub cells: u32,
}

impl Default for Best {
    fn default() -> Self { Self { version: 1, random: 0, drawing: 0, cells: 0 } }
}

impl Best {
    /// A random run ended. True if it is a new record.
    pub fn random_ended(&mut self, o: Outcome) -> bool {
        let new = o.lasted() > self.random;
        if new {
            self.random = o.lasted();
        }
        new
    }

    /// A drawing that began with `cells` live cells ended. True if it is a new
    /// record: it lasted longer, or as long with fewer cells.
    pub fn drawing_ended(&mut self, cells: u32, o: Outcome) -> bool {
        let n = o.lasted();
        let new = (1..=CHALLENGE_CELLS).contains(&cells)
            && n > 0
            && (n > self.drawing || (n == self.drawing && cells < self.cells));
        if new {
            (self.drawing, self.cells) = (n, cells);
        }
        new
    }
}
