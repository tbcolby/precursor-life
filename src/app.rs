//! State machine for Conway's Life.
//! States: PatternSelect, Running, Editor

extern crate alloc;
use crate::grid::{self, Grid, PATTERNS, GRID_W, GRID_H};

const KEY_UP: char = '\u{F700}';
const KEY_DOWN: char = '\u{F701}';
const KEY_LEFT: char = '\u{F702}';
const KEY_RIGHT: char = '\u{F703}';
const KEY_ENTER: char = '\u{000D}';
const KEY_BACKSPACE: char = '\u{0008}';
const KEY_MENU: char = '\u{2234}';

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppState { PatternSelect, Running, Editor }

pub struct LifeApp {
    pub state: AppState,
    pub needs_redraw: bool,
    pub grid: Grid,
    pub paused: bool,
    pub speed: u32,        // ms between ticks
    pub pattern_cursor: usize,
    pub edit_x: usize,
    pub edit_y: usize,
    pub seed: u32,
}

impl LifeApp {
    pub fn new(seed: u32) -> Self {
        Self {
            state: AppState::PatternSelect,
            needs_redraw: true,
            grid: Grid::new(),
            paused: false,
            speed: 200,
            pattern_cursor: 0,
            edit_x: GRID_W / 2,
            edit_y: GRID_H / 2,
            seed,
        }
    }

    pub fn tick(&mut self) {
        if self.state == AppState::Running && !self.paused {
            self.grid.step();
            self.needs_redraw = true;
        }
    }

    pub fn handle_key(&mut self, key: char) -> bool {
        self.needs_redraw = true;
        match self.state {
            AppState::PatternSelect => self.key_select(key),
            AppState::Running => self.key_running(key),
            AppState::Editor => self.key_editor(key),
        }
    }

    fn key_select(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => return false,
            KEY_UP => { if self.pattern_cursor > 0 { self.pattern_cursor -= 1; } }
            KEY_DOWN => { if self.pattern_cursor < PATTERNS.len() { self.pattern_cursor += 1; } } // +1 for "Random" and "Empty"
            KEY_ENTER => {
                self.grid.clear();
                if self.pattern_cursor < PATTERNS.len() {
                    grid::stamp_pattern(&mut self.grid, &PATTERNS[self.pattern_cursor], GRID_W / 2, GRID_H / 2);
                } else if self.pattern_cursor == PATTERNS.len() {
                    // Random fill
                    self.seed = self.seed.wrapping_mul(1103515245).wrapping_add(12345);
                    grid::random_fill(&mut self.grid, self.seed, 64); // ~25% density
                }
                // else: Empty grid
                self.paused = false;
                self.state = AppState::Running;
            }
            'e' | 'E' => {
                self.grid.clear();
                self.edit_x = GRID_W / 2;
                self.edit_y = GRID_H / 2;
                self.state = AppState::Editor;
            }
            _ => {}
        }
        true
    }

    fn key_running(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => { self.state = AppState::PatternSelect; }
            ' ' => { self.paused = !self.paused; }
            KEY_ENTER => {
                // Single step when paused
                if self.paused { self.grid.step(); }
            }
            KEY_RIGHT => { if self.speed > 50 { self.speed -= 50; } }
            KEY_LEFT => { if self.speed < 1000 { self.speed += 50; } }
            'r' | 'R' => {
                // Reset
                self.grid.clear();
                if self.pattern_cursor < PATTERNS.len() {
                    grid::stamp_pattern(&mut self.grid, &PATTERNS[self.pattern_cursor], GRID_W / 2, GRID_H / 2);
                }
            }
            'e' | 'E' => {
                self.paused = true;
                self.edit_x = GRID_W / 2;
                self.edit_y = GRID_H / 2;
                self.state = AppState::Editor;
            }
            _ => {}
        }
        true
    }

    fn key_editor(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => { self.state = AppState::Running; self.paused = false; }
            KEY_UP => { if self.edit_y > 0 { self.edit_y -= 1; } }
            KEY_DOWN => { if self.edit_y < GRID_H - 1 { self.edit_y += 1; } }
            KEY_LEFT => { if self.edit_x > 0 { self.edit_x -= 1; } }
            KEY_RIGHT => { if self.edit_x < GRID_W - 1 { self.edit_x += 1; } }
            KEY_ENTER | ' ' => {
                self.grid.toggle(self.edit_x, self.edit_y);
                self.grid.count_population();
            }
            KEY_BACKSPACE => {
                // Start running from editor
                self.grid.count_population();
                self.paused = false;
                self.state = AppState::Running;
            }
            'c' | 'C' => { self.grid.clear(); }
            _ => {}
        }
        true
    }
}
