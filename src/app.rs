//! Life shell: keys, pump speed, changed-cell drawing. The B3/S23 engine,
//! edge rules, patterns and seeding are in `life-core`.

use gam::menu::Point;
use gam::{GlyphStyle, PixelColor};
use life_core::{next_state, Best, Edge, Life, CHALLENGE_CELLS, FLAKE_DENSITY, FLAKE_SIZE, PATTERNS, RANDOM_DENSITY};
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::{Screen, MARGIN};
use precursor_appkit::store::Store;

/// Pixels per cell edge.
const CELL: isize = 4;
const SPEED_MIN: usize = 50;
const SPEED_MAX: usize = 1000;
const SPEED_STEP: usize = 50;
/// PDDB dictionary and key for the records.
const DICT: &str = "life";
const BEST_KEY: &str = "best";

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

/// What the grid was started from (so R can start it again).
#[derive(Clone, PartialEq, Eq)]
enum Start {
    Snowflake,
    Random,
    Pattern(usize),
    /// Drawn by hand: the cells as they were when the editor was left.
    Drawing(Vec<u8>),
}

impl Start {
    fn name(&self) -> &'static str {
        match self {
            Start::Snowflake => "Snowflake",
            Start::Random => "Random soup",
            Start::Pattern(i) => PATTERNS[*i].name,
            Start::Drawing(_) => "Your drawing",
        }
    }

    fn about(&self) -> &'static str {
        match self {
            Start::Snowflake => "a new one every time",
            Start::Random => "a quarter of the cells alive",
            Start::Pattern(i) => PATTERNS[*i].about,
            Start::Drawing(_) => "made by hand",
        }
    }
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
    /// The drawing changed since the editor was opened.
    edited: bool,
    /// Live cells this run began with.
    began_with: u32,
    store: Store,
    best: Best,
    /// False if the stored records couldn't be read: then they aren't overwritten.
    can_save: bool,
    /// This run set a record.
    record: bool,
}

impl App {
    pub fn new(screen: Screen, trng: Trng) -> Self {
        let store = Store::open(DICT);
        let (best, can_save) = match store.load::<Best>(BEST_KEY) {
            Ok(b) => (b.unwrap_or_default(), true),
            Err(e) => {
                log::error!("couldn't read the records: {:?}", e);
                (Best::default(), false)
            }
        };
        Self {
            screen,
            trng,
            life: Life::new(Edge::Wrap),
            view: View::Select,
            list: ListState::default(),
            visible: 1,
            start: Start::Snowflake,
            paused: false,
            speed_ms: 100,
            cursor: (life_core::GRID_W / 2, life_core::GRID_H / 2),
            edited: false,
            began_with: 0,
            store,
            best,
            can_save,
            record: false,
        }
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// True while generations are advancing (the pump runs only then).
    pub fn animating(&self) -> bool { self.view == View::Running && !self.paused }

    pub fn interval_ms(&self) -> usize { self.speed_ms }

    fn entries() -> usize { PATTERNS.len() + 3 }

    fn begin(&mut self, start: Start) {
        self.start = start;
        self.reset();
        self.paused = false;
        self.view = View::Running;
    }

    /// Start again from generation 0: the same pattern or drawing, or a new
    /// random board.
    fn reset(&mut self) {
        // Cosmetic randomness: the seed is from the TRNG, the board from SimRng.
        let seed = self.trng.try_u32().unwrap_or(0x1234_5678);
        let mut rng = precursor_appkit::entropy::SimRng::new(seed);
        match &self.start {
            Start::Snowflake => self.life.snowflake(&mut rng, FLAKE_SIZE, FLAKE_DENSITY),
            Start::Random => self.life.randomise(&mut rng, RANDOM_DENSITY),
            Start::Pattern(i) => self.life.load_pattern(&PATTERNS[*i]),
            Start::Drawing(cells) => self.life.restore(cells),
        }
        self.began_with = self.life.population();
        self.record = false;
    }

    fn open_editor(&mut self) {
        self.edited = false;
        self.view = View::Editor;
    }

    /// Back to the running view. A changed board becomes a drawing: it starts
    /// at generation 0 and R brings it back.
    fn close_editor(&mut self) {
        if self.edited {
            self.start = Start::Drawing(self.life.snapshot());
            self.reset();
        }
        self.view = View::Running;
    }

    /// One generation, by the pump or by hand. True if the run just ended.
    fn advance(&mut self) -> bool {
        let before = self.life.outcome();
        self.life.step();
        let Some(o) = self.life.outcome().filter(|_| before.is_none()) else { return false };
        self.record = match self.start {
            Start::Snowflake | Start::Random => self.best.random_ended(o),
            Start::Drawing(_) => self.best.drawing_ended(self.began_with, o),
            Start::Pattern(_) => false,
        };
        if self.record && self.can_save {
            if let Err(e) = self.store.save(BEST_KEY, &self.best) {
                log::error!("couldn't save the records: {:?}", e);
            }
        }
        true
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.view {
            View::Select => match key {
                Key::Up => self.list.step(-1, Self::entries(), self.visible),
                Key::Down => self.list.step(1, Self::entries(), self.visible),
                Key::Enter => match self.list.selected {
                    0 => self.begin(Start::Snowflake),
                    1 => self.begin(Start::Random),
                    i if i < PATTERNS.len() + 2 => self.begin(Start::Pattern(i - 2)),
                    _ => {
                        // Your last drawing if there is one, else an empty board.
                        if !matches!(self.start, Start::Drawing(_)) {
                            self.start = Start::Drawing(Vec::new());
                        }
                        self.reset();
                        self.paused = true;
                        self.open_editor();
                    }
                },
                Key::Char('w' | 'W') => self.life.set_edge(self.life.edge().toggle()),
                k if k.is_back() => return Action::Leave,
                _ => {}
            },
            View::Running => match key {
                Key::Char(' ') => self.paused = !self.paused,
                Key::Enter if self.paused => {
                    self.advance();
                }
                Key::Right => self.speed_ms = self.speed_ms.saturating_sub(SPEED_STEP).max(SPEED_MIN),
                Key::Left => self.speed_ms = (self.speed_ms + SPEED_STEP).min(SPEED_MAX),
                Key::Char('r' | 'R') => self.reset(),
                Key::Char('e' | 'E') => self.open_editor(),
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
                    Key::Enter | Key::Char(' ') => {
                        self.life.toggle(*x, *y);
                        self.edited = true;
                    }
                    Key::Char('c' | 'C') => {
                        self.life.clear();
                        self.edited = true;
                    }
                    // F1 runs; Backspace/F4 leave the editor keeping the pause state.
                    Key::F(1) => {
                        self.close_editor();
                        self.paused = false;
                    }
                    k if k.is_back() => self.close_editor(),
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
        let ended = self.advance();
        let (dark, light): (Vec<_>, Vec<_>) = self.life.changed().partition(|&(_, _, alive)| alive);
        self.screen.fill_rects(dark.iter().map(|&(x, y, _)| self.cell_rect(x, y)), PixelColor::Dark);
        self.screen.fill_rects(light.iter().map(|&(x, y, _)| self.cell_rect(x, y)), PixelColor::Light);
        if ended {
            self.draw_panel();
        } else {
            self.draw_count();
        }
        self.screen.flush();
    }

    fn origin_x(&self) -> isize { ((self.screen.size().x - self.life.width() as isize * CELL) / 2).max(0) }

    fn cell_rect(&self, x: usize, y: usize) -> (Point, Point) {
        let tl = Point::new(self.origin_x() + x as isize * CELL, y as isize * CELL);
        (tl, Point::new(tl.x + CELL - 1, tl.y + CELL - 1))
    }

    /// Top of the text area under the board.
    fn panel_top(&self) -> isize { self.life.height() as isize * CELL + 2 }

    /// The line that changes every generation.
    fn draw_count(&self) {
        self.screen.text(
            self.panel_top() + 2,
            GlyphStyle::Regular,
            &format!("{} · gen {} · {} alive", self.start.name(), self.life.generation(), self.life.population()),
        );
    }

    /// The text under the board while running.
    fn draw_panel(&self) {
        self.clear_panel();
        self.draw_count();
        let news = match self.life.outcome() {
            Some(o) if self.record => format!("A new record! {}", o.text()),
            Some(o) => o.text(),
            None if self.life.population() == 0 => "Nobody here. Press e to draw.".into(),
            None => format!("{} · {} ms a step · {}", self.start.about(), self.speed_ms, self.life.edge().label()),
        };
        let go = if self.paused { "space run · ⏎ one step" } else { "space pause · ← slower → faster" };
        let mut y = self.panel_top() + 2 + self.screen.line_height(GlyphStyle::Regular);
        for line in [news.as_str(), go, "r start over · e draw · w edges · Backspace patterns"] {
            y += self.screen.text(y, GlyphStyle::Small, line);
        }
    }

    fn clear_panel(&self) {
        let (y, size) = (self.panel_top(), self.screen.size());
        self.screen.fill(Point::new(0, y), Point::new(size.x - 1, size.y - 1), PixelColor::Light);
        self.screen.line(Point::new(0, y), Point::new(size.x - 1, y));
    }

    /// The text under the board while drawing: what the rule will do to the
    /// cell under the cursor.
    fn draw_editor_panel(&self) {
        self.clear_panel();
        let (x, y) = self.cursor;
        let (alive, n) = (self.life.get(x, y), self.life.neighbours(x, y));
        let fate = match (alive, next_state(alive, n)) {
            (true, true) => "lives on",
            (true, false) => "will die",
            (false, true) => "will be born",
            (false, false) => "stays empty",
        };
        let count = self.life.population();
        let goal = if self.best.drawing > 0 {
            format!("Best with {CHALLENGE_CELLS} cells or fewer: {} generations ({} cells)", self.best.drawing, self.best.cells)
        } else {
            format!("Challenge: draw {CHALLENGE_CELLS} cells or fewer that last longest")
        };
        let mut ty = self.panel_top() + 2;
        ty += self.screen.text(ty, GlyphStyle::Regular, &format!("edit ({x},{y}) · {count} alive"));
        let here = format!("{} · {n} neighbour{} · {fate}", if alive { "alive" } else { "empty" }, if n == 1 { "" } else { "s" });
        for line in [here.as_str(), &goal, "arrows move · ⏎ cell · c clear · F1 run · Backspace done"] {
            ty += self.screen.text(ty, GlyphStyle::Small, line);
        }
    }

    /// A dark frame with a light one around it, so it shows on any board.
    fn draw_cursor(&self) {
        let (tl, br) = self.cell_rect(self.cursor.0, self.cursor.1);
        let ring = |d: isize, colour| {
            let (a, b) = (Point::new(tl.x - d, tl.y - d), Point::new(br.x + d, br.y + d));
            let sides = [
                (a, Point::new(b.x, a.y)),
                (Point::new(a.x, b.y), b),
                (a, Point::new(a.x, b.y)),
                (Point::new(b.x, a.y), b),
            ];
            self.screen.fill_rects(sides, colour);
        };
        for (d, colour) in
            [(1, PixelColor::Light), (2, PixelColor::Dark), (3, PixelColor::Dark), (4, PixelColor::Light)]
        {
            ring(d, colour);
        }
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
                let top = self.screen.header("Life");
                let bottom = self.screen.footer("↑↓ pick · ⏎ start · w edges · Backspace quit");
                let lh = self.screen.line_height(GlyphStyle::Small);
                let notes = bottom - 6 * lh;
                let mut items = vec![String::from("Snowflake"), "Random soup".into()];
                items.extend(PATTERNS.iter().map(|p| format!("{} · {}", p.name, p.about)));
                items.push("Draw your own".into());
                self.visible = self.screen.list(top, notes - 4, &items, &self.list);
                self.screen.line(Point::new(MARGIN, notes), Point::new(self.screen.size().x - MARGIN, notes));
                let record = match self.best.random {
                    0 => String::new(),
                    n => format!("Longest random run: {n} generations."),
                };
                self.screen.para(
                    notes + 4,
                    bottom,
                    GlyphStyle::Small,
                    &format!(
                        "A cell with two or three neighbours lives on. An empty square with exactly three comes alive. \
                         All the others die or stay empty. That is the whole game.\nEdges: {}.\n{record}",
                        match self.life.edge() {
                            Edge::Wrap => "wrap around, left meets right",
                            Edge::Dead => "dead, nothing lives beyond them",
                        }
                    ),
                );
            }
            View::Running => {
                self.draw_grid();
                self.draw_panel();
            }
            View::Editor => {
                self.draw_grid();
                self.draw_cursor();
                self.draw_editor_panel();
            }
        }
        self.screen.flush();
    }
}
