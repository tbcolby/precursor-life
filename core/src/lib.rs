//! Conway's Game of Life (B3/S23) for the Precursor app: grid engine with
//! explicit edge rules, pattern library, seeding and changed-cell tracking.
//! No Xous dependencies; everything runs under `cargo test`.
//!
//! The rule is fixed at B3/S23 (a dead cell with exactly 3 live neighbours is
//! born; a live cell with 2 or 3 survives). The edge is explicit: [`Edge::Wrap`]
//! is a torus, [`Edge::Dead`] treats everything outside the grid as dead
//! (so a Gosper gun's gliders leave instead of shooting the gun). [`Outcome`]
//! says when a run has died out or started to repeat.

use precursor_appkit_core::entropy::{below, Entropy};

mod best;
mod grid;
mod history;
mod numerals;
mod patterns;
mod pulse;
mod rle;
mod watch;
pub use best::{Best, CHALLENGE_CELLS};
pub use grid::{Grid, Runs};
pub use numerals::{number, star, DIGIT_H};
pub use patterns::{Pattern, PATTERNS};
use history::History;
pub use pulse::Pulse;
pub use rle::{from_rle, to_rle};
pub use watch::{Outcome, Watch};

/// The usual board: 4x4-pixel cells, 336 x 416 px.
pub const GRID_W: usize = 84;
pub const GRID_H: usize = 104;
/// The board for small patterns: 8x8-pixel cells in the same place.
pub const SMALL_W: usize = 42;
pub const SMALL_H: usize = 52;
/// Random fill density in percent.
pub const RANDOM_DENSITY: u32 = 25;
/// Snowflake start: width of the square it fills, and its fill density in percent.
pub const FLAKE_SIZE: usize = 44;
pub const FLAKE_DENSITY: u32 = 32;

/// What lies beyond the grid edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Opposite edges are neighbours (torus).
    Wrap,
    /// Cells outside the grid are always dead.
    Dead,
}

impl Edge {
    pub fn toggle(self) -> Edge {
        match self {
            Edge::Wrap => Edge::Dead,
            Edge::Dead => Edge::Wrap,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Edge::Wrap => "edges wrap",
            Edge::Dead => "dead edges",
        }
    }
}

/// The B3/S23 rule on a neighbour count.
pub fn next_state(alive: bool, neighbours: u8) -> bool { matches!((alive, neighbours), (true, 2) | (_, 3)) }

/// A board, its rule at the edge, how far it has come and the way back.
pub struct Life {
    grid: Grid,
    edge: Edge,
    generation: u32,
    /// The latest generation reached. Below it the run is being watched again.
    furthest: u32,
    population: u32,
    /// Cells that have been alive since this run began.
    trail: Vec<u32>,
    watch: Watch,
    history: History,
}

impl Life {
    pub fn new(edge: Edge) -> Self { Self::with_size(GRID_W, GRID_H, edge) }

    /// A board of 3 to 128 cells across.
    pub fn with_size(w: usize, h: usize, edge: Edge) -> Self {
        let grid = Grid::new(w.clamp(3, 128), h.max(3));
        Self {
            trail: vec![0; grid.words().len()],
            grid,
            edge,
            generation: 0,
            furthest: 0,
            population: 0,
            watch: Watch::default(),
            history: History::default(),
        }
    }

    /// An empty board of another size (or this one).
    pub fn resize(&mut self, w: usize, h: usize) {
        if (w, h) != (self.width(), self.height()) {
            self.grid = Grid::new(w.clamp(3, 128), h.max(3));
            self.trail = vec![0; self.grid.words().len()];
        }
        self.clear();
    }

    pub fn width(&self) -> usize { self.grid.width() }
    pub fn height(&self) -> usize { self.grid.height() }
    pub fn generation(&self) -> u32 { self.generation }
    pub fn population(&self) -> u32 { self.population }
    pub fn edge(&self) -> Edge { self.edge }
    pub fn set_edge(&mut self, edge: Edge) {
        self.edge = edge;
        self.forget();
    }

    /// What was known about this run no longer holds.
    fn forget(&mut self) {
        self.watch.forget();
        self.history.clear();
        self.furthest = self.generation;
    }

    /// How this run ended, once it has died out or started to repeat.
    pub fn outcome(&self) -> Option<Outcome> { self.watch.outcome().filter(|_| self.generation == self.furthest) }

    /// Generations [`back`](Life::back) can go.
    pub fn can_go_back(&self) -> usize { self.history.steps() }

    /// Cells whose state changed in the last step, as `(x, y, now_alive)`.
    pub fn changed(&self) -> impl Iterator<Item = (usize, usize, bool)> + '_ {
        (0..self.height()).flat_map(move |y| {
            [true, false].into_iter().flat_map(move |alive| {
                self.changed_runs(y, alive).flat_map(move |(x, n)| (x..x + n).map(move |x| (x, y, alive)))
            })
        })
    }

    /// Cells of row `y` that were just born (`alive`) or just died, as `(x, length)` runs.
    pub fn changed_runs(&self, y: usize, alive: bool) -> Runs { self.grid.changed_runs(y, alive) }

    /// Alive cells in row `y` as `(start_x, len)` runs.
    pub fn row_runs(&self, y: usize) -> Runs { self.grid.live_runs(y) }

    /// Has this cell been alive since the run began?
    pub fn was_here(&self, x: usize, y: usize) -> bool {
        let stride = self.trail.len() / self.height();
        self.trail[y * stride + x / 32] >> (x % 32) & 1 == 1
    }

    pub fn get(&self, x: usize, y: usize) -> bool { self.grid.get(x, y) }

    pub fn set(&mut self, x: usize, y: usize, alive: bool) {
        if x < self.width() && y < self.height() && self.get(x, y) != alive {
            let (i, old, new) = self.grid.flip(x, y);
            self.watch.change(i, old, new);
            self.population = if alive { self.population + 1 } else { self.population - 1 };
            self.trail[i] |= new;
            self.forget();
        }
    }

    pub fn toggle(&mut self, x: usize, y: usize) { self.set(x, y, !self.get(x, y)); }

    pub fn clear(&mut self) {
        self.grid.clear();
        self.trail.fill(0);
        self.generation = 0;
        self.furthest = 0;
        self.population = 0;
        self.history.clear();
        self.watch.clear();
    }

    /// A copy of the cells, for [`restore`](Life::restore) on a board of this size.
    pub fn snapshot(&self) -> Vec<u32> { self.grid.words().to_vec() }

    /// Put a [`snapshot`](Life::snapshot) back as generation 0.
    pub fn restore(&mut self, cells: &[u32]) {
        self.clear();
        let stride = self.trail.len() / self.height();
        for y in 0..self.height() {
            for x in 0..self.width() {
                if cells.get(y * stride + x / 32).is_some_and(|w| w >> (x % 32) & 1 == 1) {
                    self.set(x, y, true);
                }
            }
        }
    }

    /// Live neighbours of `(x, y)` under the current edge rule.
    pub fn neighbours(&self, x: usize, y: usize) -> u8 {
        let near = |p: usize, d: isize, len: usize| match (p as isize + d, self.edge) {
            (-1, Edge::Wrap) => Some(len - 1),
            (-1, Edge::Dead) => None,
            (q, Edge::Wrap) if q as usize == len => Some(0),
            (q, _) => Some(q as usize), // beyond the board is dead
        };
        let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|&d| d != (0, 0));
        around
            .filter(|&(dx, dy)| match (near(x, dx, self.width()), near(y, dy, self.height())) {
                (Some(x), Some(y)) => self.get(x, y),
                _ => false,
            })
            .count() as u8
    }

    /// Advance one generation.
    pub fn step(&mut self) {
        let new = self.generation == self.furthest;
        if new {
            self.watch.before_step();
        }
        self.grid.step(1 << 3, 1 << 2 | 1 << 3, self.edge == Edge::Wrap);
        self.history.push(self.grid.diff());
        self.generation += 1;
        self.account();
        if new {
            self.furthest = self.generation;
            self.watch.after_step(self.generation, self.population);
        }
    }

    /// Bring the population and the fingerprint up to date with the grid's change.
    fn account(&mut self) {
        for (i, d) in self.grid.diff() {
            let now = self.grid.words()[i];
            self.population = self.population + (now & d).count_ones() - (!now & d).count_ones();
            self.watch.change(i, now ^ d, now);
            self.trail[i] |= now;
        }
    }

    /// Up to `n` generations at once, less if the run ends on the way.
    /// [`changed_runs`](Life::changed_runs) then covers all of them. `note` gets
    /// every generation's number and population.
    pub fn advance(&mut self, n: u32, mut note: impl FnMut(u32, u32)) {
        if n == 1 {
            self.step();
            return note(self.generation, self.population);
        }
        let before = self.snapshot();
        for _ in 0..n {
            let known = self.outcome().is_some();
            self.step();
            note(self.generation, self.population);
            if !known && self.outcome().is_some() {
                break;
            }
        }
        self.grid.diff_from(&before);
    }

    /// One generation back. False if the way back is no longer known.
    pub fn back(&mut self) -> bool {
        let Some(change) = self.history.pop() else { return false };
        self.grid.apply(change.into_iter());
        self.generation -= 1;
        self.account();
        true
    }

    /// Stamp `pattern` centred on `(cx, cy)`; cells off the grid are
    /// dropped. Existing live cells stay.
    pub fn stamp(&mut self, pattern: &Pattern, cx: usize, cy: usize) {
        let sx = cx as isize - (pattern.width / 2) as isize;
        let sy = cy as isize - (pattern.height / 2) as isize;
        for py in 0..pattern.height {
            for px in 0..pattern.width {
                let (x, y) = (sx + px as isize, sy + py as isize);
                if pattern.cells[py * pattern.width + px] == 1 && x >= 0 && y >= 0 {
                    self.set(x as usize, y as usize, true);
                }
            }
        }
    }

    /// Replace the grid with random cells at `density` percent.
    pub fn randomise<E: Entropy>(&mut self, rng: &mut E, density: u32) {
        self.clear();
        for i in 0..self.width() * self.height() {
            // SimRng never fails; with a failing source the grid stays empty.
            if below(rng, 100).map(|v| v < density).unwrap_or(false) {
                self.set(i % self.width(), i / self.width(), true);
            }
        }
    }

    /// Replace the grid with a random square in the middle, `size` cells
    /// wide, mirrored left-right, top-bottom and across the diagonals. The
    /// rule treats all directions alike, so it unfolds like a snowflake.
    pub fn snowflake<E: Entropy>(&mut self, rng: &mut E, size: usize, density: u32) {
        self.clear();
        let half = (size / 2).min(self.width() / 2).min(self.height() / 2);
        let (cx, cy) = (self.width() / 2, self.height() / 2);
        for a in 0..half {
            for b in a..half {
                if !below(rng, 100).map(|v| v < density).unwrap_or(false) {
                    continue;
                }
                for (dx, dy) in [(a, b), (b, a)] {
                    for x in [cx + dx, cx - 1 - dx] {
                        for y in [cy + dy, cy - 1 - dy] {
                            self.set(x, y, true);
                        }
                    }
                }
            }
        }
    }

    /// Start from a pattern (cleared first).
    pub fn load_pattern(&mut self, pattern: &Pattern) {
        self.clear();
        self.stamp(pattern, self.width() / 2, self.height() / 2);
    }
}

#[cfg(test)]
mod tests;
