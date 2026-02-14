//! Conway's Game of Life grid and simulation.

extern crate alloc;
use alloc::vec::Vec;

/// Grid dimensions — 4px cells on 336x456 content area = 84x114.
/// Use 2px cells for higher resolution: 168x228.
pub const GRID_W: usize = 84;
pub const GRID_H: usize = 114;
pub const CELL_SIZE: i16 = 4;

pub struct Grid {
    pub cells: Vec<bool>,
    pub width: usize,
    pub height: usize,
    pub generation: u32,
    pub population: u32,
}

impl Grid {
    pub fn new() -> Self {
        Self {
            cells: alloc::vec![false; GRID_W * GRID_H],
            width: GRID_W,
            height: GRID_H,
            generation: 0,
            population: 0,
        }
    }

    pub fn clear(&mut self) {
        for c in self.cells.iter_mut() { *c = false; }
        self.generation = 0;
        self.population = 0;
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        if x < self.width && y < self.height {
            self.cells[y * self.width + x]
        } else {
            false
        }
    }

    pub fn set(&mut self, x: usize, y: usize, alive: bool) {
        if x < self.width && y < self.height {
            self.cells[y * self.width + x] = alive;
        }
    }

    pub fn toggle(&mut self, x: usize, y: usize) {
        if x < self.width && y < self.height {
            let i = y * self.width + x;
            self.cells[i] = !self.cells[i];
        }
    }

    /// Count live neighbors (8-connected, toroidal wrap).
    fn neighbors(&self, x: usize, y: usize) -> u8 {
        let mut count = 0u8;
        for dy in [self.height - 1, 0, 1].iter() {
            for dx in [self.width - 1, 0, 1].iter() {
                if *dx == 0 && *dy == 0 { continue; }
                let nx = (x + *dx) % self.width;
                let ny = (y + *dy) % self.height;
                if self.cells[ny * self.width + nx] { count += 1; }
            }
        }
        count
    }

    /// Advance one generation using standard B3/S23 rules.
    pub fn step(&mut self) {
        let mut next = alloc::vec![false; self.width * self.height];
        let mut pop = 0u32;
        for y in 0..self.height {
            for x in 0..self.width {
                let n = self.neighbors(x, y);
                let alive = self.get(x, y);
                let lives = if alive { n == 2 || n == 3 } else { n == 3 };
                next[y * self.width + x] = lives;
                if lives { pop += 1; }
            }
        }
        self.cells = next;
        self.generation += 1;
        self.population = pop;
    }

    pub fn count_population(&mut self) {
        self.population = self.cells.iter().filter(|&&c| c).count() as u32;
    }
}

/// Pattern stamps.
pub struct Pattern {
    pub name: &'static str,
    pub width: usize,
    pub height: usize,
    pub cells: &'static [u8], // row-major, 1=alive
}

pub static PATTERNS: &[Pattern] = &[
    Pattern { name: "Glider", width: 3, height: 3, cells: &[
        0,1,0, 0,0,1, 1,1,1,
    ]},
    Pattern { name: "Blinker", width: 3, height: 1, cells: &[1,1,1] },
    Pattern { name: "Toad", width: 4, height: 2, cells: &[
        0,1,1,1, 1,1,1,0,
    ]},
    Pattern { name: "Beacon", width: 4, height: 4, cells: &[
        1,1,0,0, 1,1,0,0, 0,0,1,1, 0,0,1,1,
    ]},
    Pattern { name: "Pulsar", width: 13, height: 13, cells: &[
        0,0,1,1,1,0,0,0,1,1,1,0,0,
        0,0,0,0,0,0,0,0,0,0,0,0,0,
        1,0,0,0,0,1,0,1,0,0,0,0,1,
        1,0,0,0,0,1,0,1,0,0,0,0,1,
        1,0,0,0,0,1,0,1,0,0,0,0,1,
        0,0,1,1,1,0,0,0,1,1,1,0,0,
        0,0,0,0,0,0,0,0,0,0,0,0,0,
        0,0,1,1,1,0,0,0,1,1,1,0,0,
        1,0,0,0,0,1,0,1,0,0,0,0,1,
        1,0,0,0,0,1,0,1,0,0,0,0,1,
        1,0,0,0,0,1,0,1,0,0,0,0,1,
        0,0,0,0,0,0,0,0,0,0,0,0,0,
        0,0,1,1,1,0,0,0,1,1,1,0,0,
    ]},
    Pattern { name: "LWSS", width: 5, height: 4, cells: &[
        0,1,0,0,1, 1,0,0,0,0, 1,0,0,0,1, 1,1,1,1,0,
    ]},
    Pattern { name: "R-pentomino", width: 3, height: 3, cells: &[
        0,1,1, 1,1,0, 0,1,0,
    ]},
    Pattern { name: "Diehard", width: 8, height: 3, cells: &[
        0,0,0,0,0,0,1,0,
        1,1,0,0,0,0,0,0,
        0,1,0,0,0,1,1,1,
    ]},
    Pattern { name: "Acorn", width: 7, height: 3, cells: &[
        0,1,0,0,0,0,0,
        0,0,0,1,0,0,0,
        1,1,0,0,1,1,1,
    ]},
    Pattern { name: "Gosper Gun", width: 36, height: 9, cells: &[
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,0,1,0,0,0,0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0,0,0,0,0,1,1,0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,1,1,
        0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,1,0,0,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,1,1,
        1,1,0,0,0,0,0,0,0,0,1,0,0,0,0,0,1,0,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
        1,1,0,0,0,0,0,0,0,0,1,0,0,0,1,0,1,1,0,0,0,0,1,0,1,0,0,0,0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,0,1,0,0,0,0,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0,0,0,0,0,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    ]},
];

/// Stamp a pattern at (cx, cy) centered.
pub fn stamp_pattern(grid: &mut Grid, pattern: &Pattern, cx: usize, cy: usize) {
    let sx = cx.saturating_sub(pattern.width / 2);
    let sy = cy.saturating_sub(pattern.height / 2);
    for py in 0..pattern.height {
        for px in 0..pattern.width {
            if pattern.cells[py * pattern.width + px] == 1 {
                let x = (sx + px) % grid.width;
                let y = (sy + py) % grid.height;
                grid.set(x, y, true);
            }
        }
    }
    grid.count_population();
}

/// Fill grid with random cells using a simple LCG.
pub fn random_fill(grid: &mut Grid, seed: u32, density: u32) {
    let mut rng = seed;
    for y in 0..grid.height {
        for x in 0..grid.width {
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let val = (rng >> 16) & 0xFF;
            grid.set(x, y, val < density);
        }
    }
    grid.count_population();
}
