//! Life shell: keys, pump speed, drawing. The B3/S23 engine, edge rules,
//! patterns, seeding, the way back and the records are in `life-core`.

use gam::menu::Point;
use gam::{GlyphStyle, PixelColor};
use life_core::{
    from_rle, next_state, number, star, to_rle, Best, Edge, Life, Pulse, CHALLENGE_CELLS, FLAKE_DENSITY, FLAKE_SIZE, GRID_H,
    GRID_W, PATTERNS, RANDOM_DENSITY, SMALL_H, SMALL_W,
};
use precursor_appkit::date::Date;
use precursor_appkit::keys::Key;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::{Screen, MARGIN};
use precursor_appkit::store::Store;

/// The board in pixels, whatever the size of its cells.
const BOARD_W: isize = GRID_W as isize * 4;
const BOARD_H: isize = GRID_H as isize * 4;
/// Milliseconds a frame and generations a frame, slow to fast.
const SPEEDS: [(usize, u32); 9] =
    [(1000, 1), (500, 1), (250, 1), (150, 1), (100, 1), (60, 1), (60, 2), (60, 4), (60, 8)];
const USUAL_SPEED: usize = 4;
/// Generations of one key press that jumps ahead.
const LEAP: u32 = 100;
/// On the opening screen: how fast, how many ticks after the last key it moves on
/// to the next pattern by itself, and after how many it rests to save the battery.
const SHOW_MS: usize = 120;
const SHOW_NEXT: u32 = 200;
const SHOW_REST: u32 = 5000;
/// With this many cells the trail starts switched off.
const CROWD: u32 = 1200;
/// The population chart under the board.
const CHART_W: usize = 132;
const CHART_H: isize = 16;
/// Changes in the editor that can be undone.
const UNDO: usize = 30;
/// PDDB dictionary and keys.
const DICT: &str = "life";
const BEST_KEY: &str = "best";
const DRAWING_KEY: &str = "drawing";

#[derive(PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    /// The opening screen: one pattern at a time, alive.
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
    /// Drawn by hand: the board's size and its cells when the editor was left.
    Drawing(usize, usize, Vec<u32>),
}

impl Start {
    fn name(&self) -> &'static str {
        match self {
            Start::Snowflake => "Snowflake",
            Start::Random => "Random soup",
            Start::Pattern(i) => PATTERNS[*i].name,
            Start::Drawing(..) => "Your drawing",
        }
    }

    fn about(&self) -> &'static str {
        match self {
            Start::Snowflake => "a new one every time",
            Start::Random => "a quarter of the cells alive",
            Start::Pattern(i) => PATTERNS[*i].about,
            Start::Drawing(..) => "made by hand",
        }
    }
}

pub struct App {
    screen: Screen,
    trng: Trng,
    life: Life,
    view: View,
    /// Which pattern the opening screen shows: see [`App::entry`].
    choice: usize,
    /// Ticks since the last key on the opening screen.
    quiet: u32,
    start: Start,
    /// Random starts grow from this.
    seed: u32,
    /// Today's number, the same on every device; `None` if the clock isn't set.
    today: Option<u32>,
    paused: bool,
    speed: usize,
    pulse: Pulse,
    /// Show where life has been.
    trail: bool,
    cursor: (usize, usize),
    /// Boards before each change in the editor, newest last.
    undo: Vec<Vec<u32>>,
    /// The drawing changed since the editor was opened.
    edited: bool,
    /// The last pattern dropped in the editor.
    dropped: Option<usize>,
    /// Your saved drawing.
    drawing: Option<Start>,
    /// Live cells this run began with.
    began_with: u32,
    store: Store,
    best: Best,
    /// False if the stored records couldn't be read: then they aren't overwritten.
    can_save: bool,
    can_save_drawing: bool,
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
        let (drawing, can_save_drawing) = match store.read_bytes(DRAWING_KEY) {
            Ok(None) => (None, true),
            Ok(Some(b)) => {
                let read = from_rle(&String::from_utf8_lossy(&b)).map(|(w, h, cells)| {
                    let mut l = Life::with_size(w, h, Edge::Wrap);
                    cells.iter().for_each(|&(x, y)| l.set(x, y, true));
                    Start::Drawing(w, h, l.snapshot())
                });
                let fits = |s: &Start| matches!(s, Start::Drawing(w, h, _) if [(GRID_W, GRID_H), (SMALL_W, SMALL_H)].contains(&(*w, *h)));
                let read = read.filter(fits);
                if read.is_none() {
                    log::error!("the saved drawing makes no sense; the next one replaces it");
                }
                (read, true)
            }
            Err(e) => {
                log::error!("couldn't read the drawing: {:?}", e);
                (None, false)
            }
        };
        let today = llio::LocalTime::new().get_local_time_ms().map(|ms| Date::from_epoch_ms(ms).to_days() as u32);
        let mut app = Self {
            screen,
            trng,
            life: Life::new(Edge::Wrap),
            view: View::Select,
            choice: 0,
            quiet: 0,
            start: Start::Snowflake,
            seed: 0,
            today,
            paused: false,
            speed: USUAL_SPEED,
            pulse: Pulse::new(CHART_W),
            trail: false,
            cursor: (GRID_W / 2, GRID_H / 2),
            undo: Vec::new(),
            edited: false,
            dropped: None,
            drawing,
            began_with: 0,
            store,
            best,
            can_save,
            can_save_drawing,
            record: false,
        };
        app.preview(0);
        app
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// True while generations are advancing (the pump runs only then).
    pub fn animating(&self) -> bool {
        match self.view {
            View::Select => self.quiet < SHOW_REST,
            View::Running => !self.paused,
            View::Editor => false,
        }
    }

    pub fn interval_ms(&self) -> usize { if self.view == View::Select { SHOW_MS } else { SPEEDS[self.speed].0 } }

    fn entries() -> usize { PATTERNS.len() + 3 }

    /// The opening screen goes round: snowflake, soup, the patterns, your drawing.
    fn entry(&self, i: usize) -> Start {
        match i {
            0 => Start::Snowflake,
            1 => Start::Random,
            i if i < PATTERNS.len() + 2 => Start::Pattern(i - 2),
            _ => self.drawing.clone().unwrap_or(Start::Drawing(GRID_W, GRID_H, Vec::new())),
        }
    }

    fn new_seed(&mut self) -> u32 {
        // Cosmetic randomness: the seed is from the TRNG, the board from SimRng.
        self.trng.try_u32().unwrap_or(0x1234_5678)
    }

    /// Show entry `i` on the opening screen.
    fn preview(&mut self, i: usize) {
        self.choice = i;
        self.start = self.entry(i);
        self.seed = match (&self.start, self.today) {
            (Start::Snowflake, Some(day)) => day.wrapping_mul(0x9E37_79B1),
            _ => self.new_seed(),
        };
        self.reset();
    }

    fn browse(&mut self, delta: isize) {
        let n = Self::entries() as isize;
        self.preview((self.choice as isize + delta).rem_euclid(n) as usize);
    }

    /// Start again from generation 0 with the same seed.
    fn reset(&mut self) {
        let mut rng = precursor_appkit::entropy::SimRng::new(self.seed);
        let (w, h) = match &self.start {
            Start::Pattern(i) if PATTERNS[*i].small() => (SMALL_W, SMALL_H),
            Start::Drawing(w, h, _) => (*w, *h),
            _ => (GRID_W, GRID_H),
        };
        self.life.resize(w, h);
        match &self.start {
            Start::Snowflake => self.life.snowflake(&mut rng, FLAKE_SIZE, FLAKE_DENSITY),
            Start::Random => self.life.randomise(&mut rng, RANDOM_DENSITY),
            Start::Pattern(i) => self.life.load_pattern(&PATTERNS[*i]),
            Start::Drawing(_, _, cells) => self.life.restore(cells),
        }
        self.began_with = self.life.population();
        // In a crowd everybody has been everywhere.
        self.trail = self.began_with < CROWD;
        self.pulse.restart(self.began_with);
        self.record = false;
        self.cursor = (self.cursor.0.min(w - 1), self.cursor.1.min(h - 1));
    }

    fn open_editor(&mut self) {
        self.edited = false;
        self.undo.clear();
        self.dropped = None;
        self.cursor = (self.life.width() / 2, self.life.height() / 2);
        self.view = View::Editor;
    }

    /// Back to the running view. A changed board becomes your drawing: it is
    /// kept, starts at generation 0, and R brings it back.
    fn close_editor(&mut self) {
        if self.edited {
            self.keep_drawing();
            self.reset();
        }
        self.view = View::Running;
    }

    fn keep_drawing(&mut self) {
        self.edited = false;
        self.start = Start::Drawing(self.life.width(), self.life.height(), self.life.snapshot());
        self.drawing = Some(self.start.clone());
        if self.can_save_drawing {
            if let Err(e) = self.store.write_bytes(DRAWING_KEY, to_rle(&self.life).as_bytes()) {
                log::error!("couldn't save the drawing: {:?}", e);
            }
        }
    }

    /// Another app comes to the front: don't lose what is being drawn.
    pub fn on_background(&mut self) {
        if self.view == View::Editor && self.edited {
            self.keep_drawing();
        }
    }

    /// Before a change in the editor.
    fn remember(&mut self) {
        if self.undo.len() == UNDO {
            self.undo.remove(0);
        }
        self.undo.push(self.life.snapshot());
        self.edited = true;
    }

    /// Generations by the pump or by hand. Returns true if everything under the
    /// board has to be drawn again.
    fn advance(&mut self, n: u32) -> bool {
        let before = self.life.outcome();
        let (mut fresh, pulse) = (false, &mut self.pulse);
        self.life.advance(n, |g, alive| fresh |= pulse.set(g, alive));
        if fresh {
            self.draw_chart();
        }
        let Some(o) = self.life.outcome().filter(|_| before.is_none()) else { return false };
        if self.view == View::Select {
            return true;
        }
        let new = match self.start {
            Start::Snowflake | Start::Random => self.best.random_ended(o),
            Start::Drawing(..) => self.best.drawing_ended(self.began_with, o),
            Start::Pattern(_) => false,
        };
        self.record |= new;
        if new && self.can_save {
            if let Err(e) = self.store.save(BEST_KEY, &self.best) {
                log::error!("couldn't save the records: {:?}", e);
            }
        }
        true
    }

    fn back(&mut self) {
        if self.life.back() {
            self.pulse.set(self.life.generation(), self.life.population());
        }
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.view {
            View::Select => {
                // A rested screen only wakes up.
                self.quiet = 0;
                match key {
                    Key::Up | Key::Left => self.browse(-1),
                    Key::Down | Key::Right => self.browse(1),
                    Key::Enter | Key::Char(' ') => {
                        self.reset();
                        self.view = View::Running;
                        self.paused = false;
                        if matches!(&self.start, Start::Drawing(_, _, c) if c.is_empty()) {
                            self.paused = true;
                            self.open_editor();
                        }
                    }
                    Key::Char('e' | 'E') => {
                        self.reset();
                        self.paused = true;
                        self.open_editor();
                    }
                    Key::Char('r' | 'R') => {
                        self.seed = self.new_seed();
                        self.reset();
                    }
                    Key::Char('w' | 'W') => self.life.set_edge(self.life.edge().toggle()),
                    k if k.is_back() => return Action::Leave,
                    _ => {}
                }
            }
            View::Running => match key {
                Key::Char(' ') => self.paused = !self.paused,
                Key::Left if self.paused => self.back(),
                Key::Right | Key::Enter if self.paused => {
                    self.advance(1);
                }
                Key::Up => {
                    self.advance(LEAP);
                }
                Key::Right => self.speed = (self.speed + 1).min(SPEEDS.len() - 1),
                Key::Left => self.speed = self.speed.saturating_sub(1),
                Key::Char('r' | 'R') => {
                    if matches!(self.start, Start::Snowflake | Start::Random) {
                        self.seed = self.new_seed();
                    }
                    self.reset();
                }
                Key::Char('e' | 'E') => self.open_editor(),
                Key::Char('t' | 'T') => self.trail = !self.trail,
                Key::Char('w' | 'W') => self.life.set_edge(self.life.edge().toggle()),
                k if k.is_back() => {
                    if matches!(self.start, Start::Drawing(..)) {
                        self.choice = Self::entries() - 1;
                    }
                    self.quiet = 0;
                    self.view = View::Select;
                }
                _ => {}
            },
            View::Editor => self.editor_key(key),
        }
        Action::Stay
    }

    fn editor_key(&mut self, key: Key) {
        let (w, h) = (self.life.width(), self.life.height());
        let (x, y) = &mut self.cursor;
        match key {
            Key::Up => *y = y.saturating_sub(1),
            Key::Down => *y = (*y + 1).min(h - 1),
            Key::Left => *x = x.saturating_sub(1),
            Key::Right => *x = (*x + 1).min(w - 1),
            Key::Enter | Key::Char(' ') => {
                self.remember();
                self.life.toggle(self.cursor.0, self.cursor.1);
            }
            Key::Char('c' | 'C') => {
                self.remember();
                self.life.clear();
            }
            Key::Char(d @ '0'..='9') => {
                let i = (d as usize - '0' as usize + 9) % 10;
                if let Some(p) = PATTERNS.get(i) {
                    self.remember();
                    self.life.stamp(p, self.cursor.0, self.cursor.1);
                    self.dropped = Some(i);
                }
            }
            Key::Char('u' | 'U') => {
                if let Some(b) = self.undo.pop() {
                    self.life.restore(&b);
                }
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

    pub fn on_foreground(&mut self) { self.screen.refresh_size(); }

    /// One frame, drawing only the cells that changed.
    pub fn on_tick(&mut self) {
        if !self.animating() {
            return;
        }
        if self.view == View::Select {
            self.quiet += 1;
            if self.quiet % SHOW_NEXT == 0 {
                self.browse(1);
                self.draw();
                return;
            }
            self.advance(1);
            self.draw_changes();
        } else {
            let news = self.advance(SPEEDS[self.speed].1);
            self.draw_changes();
            if news {
                self.draw_panel();
            } else {
                self.draw_counters();
            }
        }
        self.screen.flush();
    }

    // ---- the board ---------------------------------------------------------

    fn cell(&self) -> isize { BOARD_H / self.life.height() as isize }

    fn origin_x(&self) -> isize { ((self.screen.size().x - BOARD_W) / 2).max(0) }

    /// `len` cells from `(x, y)` to the right.
    fn run_rect(&self, x: usize, y: usize, len: usize) -> (Point, Point) {
        let c = self.cell();
        let tl = Point::new(self.origin_x() + x as isize * c, y as isize * c);
        (tl, Point::new(tl.x + len as isize * c - 1, tl.y + c - 1))
    }

    /// The footprint an empty cell keeps if something lived there.
    fn print_rect(&self, x: usize, y: usize) -> (Point, Point) {
        let ((tl, _), c) = (self.run_rect(x, y, 1), self.cell());
        let a = Point::new(tl.x + c / 2 - 1, tl.y + c / 2 - 1);
        (a, Point::new(a.x + c / 8, a.y + c / 8))
    }

    fn draw_changes(&self) {
        for y in 0..self.life.height() {
            let rects = |alive| self.life.changed_runs(y, alive).map(|(x, n)| self.run_rect(x, y, n));
            self.screen.fill_rects(rects(false), PixelColor::Light);
            if self.trail {
                let died = self.life.changed_runs(y, false).flat_map(|(x, n)| x..x + n);
                self.screen.fill_rects(died.map(|x| self.print_rect(x, y)), PixelColor::Dark);
            }
            self.screen.fill_rects(rects(true), PixelColor::Dark);
        }
    }

    fn draw_grid(&self) {
        for y in 0..self.life.height() {
            self.screen.fill_rects(self.life.row_runs(y).map(|(x, n)| self.run_rect(x, y, n)), PixelColor::Dark);
            if self.trail && self.view != View::Editor {
                let empty = (0..self.life.width()).filter(|&x| self.life.was_here(x, y) && !self.life.get(x, y));
                self.screen.fill_rects(empty.map(|x| self.print_rect(x, y)), PixelColor::Dark);
            }
        }
    }

    // ---- under the board ----------------------------------------------------

    fn panel_top(&self) -> isize { BOARD_H + 1 }

    fn clear_panel(&self) {
        let (y, size) = (self.panel_top(), self.screen.size());
        self.screen.fill(Point::new(0, y), Point::new(size.x - 1, size.y - 1), PixelColor::Light);
        self.screen.line(Point::new(0, y), Point::new(size.x - 1, y));
    }

    fn draw_number(&self, n: u32, x: isize) {
        let y = self.panel_top() + 6;
        self.screen.fill(Point::new(x, y), Point::new(x + 59, y + 13), PixelColor::Light);
        let r = number(n, (x as i32, y as i32), 2);
        self.rects(r);
    }

    fn rects(&self, r: Vec<(i32, i32, i32, i32)>) {
        let p = |x: i32, y: i32| Point::new(x as isize, y as isize);
        self.screen.fill_rects(r.into_iter().map(|(a, b, c, d)| (p(a, b), p(c, d))), PixelColor::Dark);
    }

    /// Generation, population and the newest columns of the chart.
    fn draw_counters(&self) {
        self.draw_number(self.life.generation(), 34);
        self.draw_number(self.life.population(), 136);
        let (now, fresh) = (self.life.generation() as usize, SPEEDS[self.speed].1 as usize);
        for g in (now + 1).saturating_sub(fresh)..=now {
            self.draw_column(g % CHART_W);
        }
        // A gap in front of the newest column.
        for g in now + 1..now + 4 {
            let (a, b) = self.column_box(g % CHART_W);
            self.screen.fill(a, b, PixelColor::Light);
        }
    }

    fn column_box(&self, x: usize) -> (Point, Point) {
        let (left, top) = (self.screen.size().x - MARGIN - CHART_W as isize, self.panel_top() + 5);
        (Point::new(left + x as isize, top), Point::new(left + x as isize, top + CHART_H - 1))
    }

    fn draw_column(&self, x: usize) {
        let (a, b) = self.column_box(x);
        self.screen.fill(a, b, PixelColor::Light);
        if let Some(n @ 1..) = self.pulse.column(x, CHART_H as usize) {
            self.screen.fill(Point::new(a.x, b.y + 1 - n as isize), b, PixelColor::Dark);
        }
    }

    fn draw_chart(&self) {
        if self.view == View::Running {
            (0..CHART_W).for_each(|x| self.draw_column(x));
        }
    }

    /// Small text lines from `y` on, one under the other.
    fn lines(&self, mut y: isize, lines: &[&str]) {
        for line in lines {
            y += self.screen.text(y, GlyphStyle::Small, line);
        }
    }

    /// The text under the board while running.
    fn draw_panel(&self) {
        self.clear_panel();
        let top = self.panel_top();
        let label = |x: isize, w: isize, t: &str| {
            self.screen.text_in(Point::new(x, top + 7), Point::new(x + w, top + 22), GlyphStyle::Small, t);
        };
        label(MARGIN, 26, "gen");
        label(102, 32, "alive");
        self.draw_chart();
        self.draw_counters();
        let news = match self.life.outcome() {
            Some(o) if self.record => format!("A new record! {}", o.text()),
            Some(o) => o.text(),
            None if self.life.population() == 0 => "Nobody here. Press e to draw.".into(),
            None => format!("{}: {}", self.start.name(), self.start.about()),
        };
        let starred = self.record && self.life.outcome().is_some();
        // A star in front, for a record.
        let x = if starred { MARGIN + 17 } else { MARGIN };
        let (y, h) = (top + 23, self.screen.line_height(GlyphStyle::Regular));
        self.screen.text_in(Point::new(x, y), Point::new(self.screen.size().x - MARGIN, y + h), GlyphStyle::Regular, &news);
        if starred {
            self.rects(star((MARGIN as i32 + 1, y as i32 + 2), 1));
        }
        let (ms, n) = SPEEDS[self.speed];
        let keys = if self.paused {
            "← back in time · → forward · space run on".to_string()
        } else {
            format!("space pause · ←→ speed ({} a second) · ↑ leap", 1000 * n as usize / ms)
        };
        let edge = match self.life.edge() {
            Edge::Wrap => "w wrap",
            Edge::Dead => "w dead edge",
        };
        self.lines(y + h, &[&keys, &format!("r again · e draw · t trail · {edge} · Backspace")]);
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
        let goal = match self.dropped {
            Some(i) => format!("{}: {}", PATTERNS[i].name, PATTERNS[i].about),
            None if self.best.drawing > 0 => {
                format!("Best with {CHALLENGE_CELLS} cells or fewer: {} generations ({} cells)", self.best.drawing, self.best.cells)
            }
            None => format!("Challenge: draw {CHALLENGE_CELLS} cells or fewer that last longest"),
        };
        let here =
            format!("{count} alive · {n} neighbour{} here: {fate}", if n == 1 { "" } else { "s" });
        let mut ty = self.panel_top() + 3;
        ty += self.screen.text(ty, GlyphStyle::Regular, &here);
        self.lines(ty, &[
            &goal,
            "arrows move · ⏎ cell · 1 to 9 drop a pattern",
            "u undo · c clear · F1 run · Backspace done",
        ]);
    }

    /// The text under the board on the opening screen.
    fn draw_choice(&self) {
        self.clear_panel();
        let (top, w) = (self.panel_top(), self.screen.size().x);
        let line = |y: isize, h: isize, style, text: &str| {
            self.screen.text_centered(Point::new(24, y), Point::new(w - 25, y + h), style, text);
        };
        let empty = self.life.population() == 0 && self.life.generation() == 0;
        let (name, about) = match &self.start {
            Start::Drawing(..) if empty => ("Draw your own", "a few cells are enough to start something"),
            Start::Snowflake if self.today.is_some() => ("Snowflake", "today's, the same for everyone"),
            s => (s.name(), s.about()),
        };
        let about = match (&self.start, self.best.random, self.best.drawing) {
            (Start::Random, n @ 1.., _) => format!("{about} · longest run {n}"),
            (Start::Drawing(..), _, n @ 1..) => format!("best with {CHALLENGE_CELLS} cells or fewer: {n} generations"),
            _ => about.to_string(),
        };
        line(top + 5, 20, GlyphStyle::Bold, name);
        line(top + 23, 14, GlyphStyle::Small, &about);
        // An arrow at each side, and where in the round this one is.
        for k in 0..8 {
            for x in [10 + k, w - 11 - k] {
                self.screen.fill(Point::new(x, top + 15 - k), Point::new(x, top + 15 + k), PixelColor::Dark);
            }
        }
        let n = Self::entries() as isize;
        for i in 0..n {
            let x = w / 2 - n * 5 + i * 10 + 3;
            let r = if i == self.choice as isize { 2 } else { 0 };
            self.screen.fill(Point::new(x - r, top + 42 - r), Point::new(x + r + 1, top + 43 + r), PixelColor::Dark);
        }
        line(top + 51, 14, GlyphStyle::Small, "The rule: 2 or 3 neighbours live on, 3 are born.");
        let last = Point::new(MARGIN, top + 68);
        let keys = match &self.start {
            Start::Drawing(..) if empty => "←→ choose · ⏎ draw · Backspace leave",
            Start::Snowflake | Start::Random => "←→ choose · ⏎ watch · r another · Backspace leave",
            _ => "←→ choose · ⏎ watch · e change it · Backspace leave",
        };
        self.screen.text_in(last, Point::new(w - MARGIN, last.y + 16), GlyphStyle::Small, keys);
    }

    /// A dark frame with a light one around it, so it shows on any board.
    fn draw_cursor(&self) {
        let (tl, br) = self.run_rect(self.cursor.0, self.cursor.1, 1);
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

    pub fn draw(&mut self) {
        self.screen.clear();
        self.draw_grid();
        match self.view {
            View::Select => self.draw_choice(),
            View::Running => self.draw_panel(),
            View::Editor => {
                self.draw_cursor();
                self.draw_editor_panel();
            }
        }
        self.screen.flush();
    }
}
