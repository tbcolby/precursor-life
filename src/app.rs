//! Life shell: keys, pump speed, changed-cell drawing. The B3/S23 engine,
//! edge rules, patterns and seeding are in `life-core`.

use gam::menu::Point;
use gam::PixelColor;
use life_core::{Edge, Life, PATTERNS, RANDOM_DENSITY};
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;

/// Pixels per cell edge.
const CELL: isize = 4;
const SPEED_MIN: usize = 50;
const SPEED_MAX: usize = 1000;
const SPEED_STEP: usize = 50;

#[derive(PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Select,
    Running,
    Editor,
}

/// What the grid was started from (so R can reset it).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Pattern(usize),
    Random,
    Empty,
}

pub struct App {
    screen: Screen,
    trng: Trng,
    life: Life,
    view: View,
    list: ListState,
    visible: usize,
    start: Start,
    paused: bool,
    speed_ms: usize,
    cursor: (usize, usize),
}

impl App {
    pub fn new(screen: Screen, trng: Trng) -> Self {
        Self {
            screen,
            trng,
            life: Life::new(Edge::Wrap),
            view: View::Select,
            list: ListState::default(),
            visible: 1,
            start: Start::Random,
            paused: false,
            speed_ms: 200,
            cursor: (life_core::GRID_W / 2, life_core::GRID_H / 2),
        }
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// True while generations are advancing (the pump runs only then).
    pub fn animating(&self) -> bool { self.view == View::Running && !self.paused }

    pub fn interval_ms(&self) -> usize { self.speed_ms }

    fn entries() -> usize { PATTERNS.len() + 2 }

    fn begin(&mut self, start: Start) {
        self.start = start;
        self.reset();
        self.paused = false;
        self.view = View::Running;
    }

    fn reset(&mut self) {
        match self.start {
            Start::Pattern(i) => self.life.load_pattern(&PATTERNS[i]),
            Start::Random => {
                // Cosmetic randomness: the seed is from the TRNG, the board from SimRng.
                let seed = self.trng.try_u32().unwrap_or(0x1234_5678);
                self.life.randomise(&mut precursor_appkit::entropy::SimRng::new(seed), RANDOM_DENSITY);
            }
            Start::Empty => self.life.clear(),
        }
    }

    fn open_editor(&mut self, paused_after: bool) {
        self.paused = paused_after;
        self.view = View::Editor;
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.view {
            View::Select => match key {
                Key::Up => self.list.step(-1, Self::entries(), self.visible),
                Key::Down => self.list.step(1, Self::entries(), self.visible),
                Key::Enter => match self.list.selected {
                    i if i < PATTERNS.len() => self.begin(Start::Pattern(i)),
                    i if i == PATTERNS.len() => self.begin(Start::Random),
                    _ => {
                        self.start = Start::Empty;
                        self.reset();
                        self.open_editor(true);
                    }
                },
                Key::Char('w' | 'W') => self.life.set_edge(self.life.edge().toggle()),
                k if k.is_back() => return Action::Leave,
                _ => {}
            },
            View::Running => match key {
                Key::Char(' ') => self.paused = !self.paused,
                Key::Enter if self.paused => self.life.step(),
                Key::Right => self.speed_ms = self.speed_ms.saturating_sub(SPEED_STEP).max(SPEED_MIN),
                Key::Left => self.speed_ms = (self.speed_ms + SPEED_STEP).min(SPEED_MAX),
                Key::Char('r' | 'R') => self.reset(),
                Key::Char('e' | 'E') => self.open_editor(self.paused),
                Key::Char('w' | 'W') => self.life.set_edge(self.life.edge().toggle()),
                k if k.is_back() => self.view = View::Select,
                _ => {}
            },
            View::Editor => {
                let (w, h) = (self.life.width(), self.life.height());
                let (x, y) = &mut self.cursor;
                match key {
                    Key::Up => *y = y.saturating_sub(1),
                    Key::Down => *y = (*y + 1).min(h - 1),
                    Key::Left => *x = x.saturating_sub(1),
                    Key::Right => *x = (*x + 1).min(w - 1),
                    Key::Enter | Key::Char(' ') => self.life.toggle(*x, *y),
                    Key::Char('c' | 'C') => self.life.clear(),
                    // F1 runs; Backspace/F4 leave the editor keeping the pause state.
                    Key::F(1) => {
                        self.paused = false;
                        self.view = View::Running;
                    }
                    k if k.is_back() => self.view = View::Running,
                    _ => {}
                }
            }
        }
        Action::Stay
    }

    pub fn on_foreground(&mut self) { self.screen.refresh_size(); }

    /// One generation, drawing only the cells that changed.
    pub fn on_tick(&mut self) {
        if !self.animating() {
            return;
        }
        self.life.step();
        let (dark, light): (Vec<_>, Vec<_>) = self.life.changed().partition(|&(_, _, alive)| alive);
        self.screen.fill_rects(dark.iter().map(|&(x, y, _)| self.cell_rect(x, y)), PixelColor::Dark);
        self.screen.fill_rects(light.iter().map(|&(x, y, _)| self.cell_rect(x, y)), PixelColor::Light);
        self.draw_status();
        self.screen.flush();
    }

    fn origin_x(&self) -> isize { ((self.screen.size().x - self.life.width() as isize * CELL) / 2).max(0) }

    fn cell_rect(&self, x: usize, y: usize) -> (Point, Point) {
        let tl = Point::new(self.origin_x() + x as isize * CELL, y as isize * CELL);
        (tl, Point::new(tl.x + CELL - 1, tl.y + CELL - 1))
    }

    fn draw_status(&self) {
        let hint = match self.view {
            View::Running if self.paused => "paused  ␣ run  ⏎ step  e edit  r reset  ⌫ back",
            View::Running => "␣ pause  ←→ speed  e edit  r reset  ⌫ back",
            _ => "",
        };
        self.screen.footer(&format!(
            "g{} p{} {}ms {}  {}",
            self.life.generation(),
            self.life.population(),
            self.speed_ms,
            self.life.edge().label(),
            hint
        ));
    }

    fn draw_grid(&self) {
        let rects: Vec<(Point, Point)> = (0..self.life.height())
            .flat_map(|y| {
                self.life.row_runs(y).into_iter().map(move |(x, len)| (x, y, len))
            })
            .map(|(x, y, len)| {
                let tl = Point::new(self.origin_x() + x as isize * CELL, y as isize * CELL);
                (tl, Point::new(tl.x + len as isize * CELL - 1, tl.y + CELL - 1))
            })
            .collect();
        self.screen.fill_rects(rects, PixelColor::Dark);
    }

    pub fn draw(&mut self) {
        self.screen.clear();
        match self.view {
            View::Select => {
                let top = self.screen.header(&format!("Life  {}", self.life.edge().label()));
                let bottom = self.screen.footer("↑↓ pick  ⏎ start  w edge  ⌫ quit");
                let mut items: Vec<String> = PATTERNS.iter().map(|p| p.name.to_string()).collect();
                items.push("Random".into());
                items.push("Empty (editor)".into());
                self.visible = self.screen.list(top, bottom, &items, &self.list);
            }
            View::Running => {
                self.draw_grid();
                self.draw_status();
            }
            View::Editor => {
                self.draw_grid();
                let (tl, br) = self.cell_rect(self.cursor.0, self.cursor.1);
                // Cursor: a frame one cell wider than the cell, so it shows on live and dead cells.
                self.screen.frame(Point::new(tl.x - 2, tl.y - 2), Point::new(br.x + 2, br.y + 2), 1);
                self.screen.footer(&format!(
                    "edit ({},{}) p{}  arrows move  ⏎ toggle  c clear  F1 run  ⌫ back",
                    self.cursor.0,
                    self.cursor.1,
                    self.life.population()
                ));
            }
        }
        self.screen.flush();
    }
}
