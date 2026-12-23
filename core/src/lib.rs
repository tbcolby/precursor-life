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
mod patterns;
mod watch;
pub use best::{Best, CHALLENGE_CELLS};
pub use patterns::{Pattern, PATTERNS};
pub use watch::{Outcome, Watch};

/// Default grid: 4x4-pixel cells, 336 x 416 px.
pub const GRID_W: usize = 84;
pub const GRID_H: usize = 104;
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

/// A Life grid with two persistent buffers (no allocation per generation).
pub struct Life {
    w: usize,
    h: usize,
    cells: Vec<u8>,
    next: Vec<u8>,
    edge: Edge,
    generation: u32,
    population: u32,
    /// Indices that changed state in the most recent [`step`](Life::step).
    changed: Vec<u32>,
    watch: Watch,
}

impl Life {
    pub fn new(edge: Edge) -> Self { Self::with_size(GRID_W, GRID_H, edge) }

    pub fn with_size(w: usize, h: usize, edge: Edge) -> Self {
        let (w, h) = (w.max(3), h.max(3));
        Self {
            w,
            h,
            cells: vec![0; w * h],
            next: vec![0; w * h],
            edge,
            generation: 0,
            population: 0,
            changed: Vec::new(),
            watch: Watch::default(),
        }
    }

    pub fn width(&self) -> usize { self.w }
    pub fn height(&self) -> usize { self.h }
    pub fn generation(&self) -> u32 { self.generation }
    pub fn population(&self) -> u32 { self.population }
    pub fn edge(&self) -> Edge { self.edge }
    pub fn set_edge(&mut self, edge: Edge) {
        self.edge = edge;
        self.watch.forget();
    }

    /// How this run ended, once it has died out or started to repeat.
    pub fn outcome(&self) -> Option<Outcome> { self.watch.outcome() }

    /// Cells whose state changed in the last step, as `(x, y, now_alive)`.
    pub fn changed(&self) -> impl Iterator<Item = (usize, usize, bool)> + '_ {
        self.changed.iter().map(|&i| {
            let i = i as usize;
            (i % self.w, i / self.w, self.cells[i] == 1)
        })
    }

    /// Alive cells in row `y` as `(start_x, len)` runs.
    pub fn row_runs(&self, y: usize) -> Vec<(usize, usize)> {
        let mut runs = Vec::new();
        let row = &self.cells[y * self.w..(y + 1) * self.w];
        let mut x = 0;
        while x < self.w {
            if row[x] == 1 {
                let start = x;
                while x < self.w && row[x] == 1 {
                    x += 1;
                }
                runs.push((start, x - start));
            } else {
                x += 1;
            }
        }
        runs
    }

    pub fn get(&self, x: usize, y: usize) -> bool { x < self.w && y < self.h && self.cells[y * self.w + x] == 1 }

    pub fn set(&mut self, x: usize, y: usize, alive: bool) {
        if x < self.w && y < self.h {
            let i = y * self.w + x;
            match (self.cells[i] == 1, alive) {
                (false, true) => self.population += 1,
                (true, false) => self.population -= 1,
                _ => return,
            }
            self.cells[i] = alive as u8;
            self.watch.flip(i);
            self.watch.forget();
        }
    }

    pub fn toggle(&mut self, x: usize, y: usize) { self.set(x, y, !self.get(x, y)); }

    pub fn clear(&mut self) {
        self.cells.fill(0);
        self.generation = 0;
        self.population = 0;
        self.changed.clear();
        self.watch.clear();
    }

    /// A copy of the cells, for [`restore`](Life::restore).
    pub fn snapshot(&self) -> Vec<u8> { self.cells.clone() }

    /// Put a [`snapshot`](Life::snapshot) back as generation 0.
    pub fn restore(&mut self, cells: &[u8]) {
        self.clear();
        for (i, &c) in cells.iter().enumerate().take(self.w * self.h) {
            if c == 1 {
                self.set(i % self.w, i / self.w, true);
            }
        }
    }

    /// Live neighbours of `(x, y)` under the current edge rule.
    pub fn neighbours(&self, x: usize, y: usize) -> u8 {
        let (rows, cols) = (self.axis(y, self.h), self.axis(x, self.w));
        let mut n = 0;
        for (ri, r) in rows.iter().enumerate() {
            for (ci, c) in cols.iter().enumerate() {
                if let (Some(r), Some(c)) = (r, c) {
                    if (ri, ci) != (1, 1) {
                        n += self.cells[r * self.w + c];
                    }
                }
            }
        }
        n
    }

    /// Indices `[before, self, after]` along an axis of length `len`;
    /// `None` where the edge is dead. No `%` or division.
    fn axis(&self, p: usize, len: usize) -> [Option<usize>; 3] {
        let before = if p > 0 {
            Some(p - 1)
        } else if self.edge == Edge::Wrap {
            Some(len - 1)
        } else {
            None
        };
        let after = if p + 1 < len {
            Some(p + 1)
        } else if self.edge == Edge::Wrap {
            Some(0)
        } else {
            None
        };
        [before, Some(p), after]
    }

    /// Advance one generation.
    pub fn step(&mut self) {
        self.changed.clear();
        self.watch.before_step();
        let mut pop = 0;
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let alive = self.cells[i] == 1;
                let lives = next_state(alive, self.neighbours(x, y));
                self.next[i] = lives as u8;
                pop += lives as u32;
                if lives != alive {
                    self.changed.push(i as u32);
                    self.watch.flip(i);
                }
            }
        }
        core::mem::swap(&mut self.cells, &mut self.next);
        self.population = pop;
        self.generation += 1;
        self.watch.after_step(self.generation, pop);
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
        for i in 0..self.cells.len() {
            // SimRng never fails; with a failing source the grid stays empty.
            if below(rng, 100).map(|v| v < density).unwrap_or(false) {
                self.set(i % self.w, i / self.w, true);
            }
        }
    }

    /// Replace the grid with a random square in the middle, `size` cells
    /// wide, mirrored left-right, top-bottom and across the diagonals. The
    /// rule treats all directions alike, so it unfolds like a snowflake.
    pub fn snowflake<E: Entropy>(&mut self, rng: &mut E, size: usize, density: u32) {
        self.clear();
        let half = (size / 2).min(self.w / 2).min(self.h / 2);
        let (cx, cy) = (self.w / 2, self.h / 2);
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
        self.stamp(pattern, self.w / 2, self.h / 2);
    }
}

#[cfg(test)]
mod tests;
