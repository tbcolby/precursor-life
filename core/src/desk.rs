//! Everything between a key and a picture: which page is open, how fast time
//! goes, where the camera looks, what is kept.

use precursor_appkit_core::keys::Key;

use crate::best::Best;
use crate::pack::Pack;
use crate::patterns::PATTERNS;
use crate::pulse::Pulse;
use crate::rle::{self, Board};
use crate::starts::{self, Start};
use crate::field::Walls;
use crate::say;
use crate::universe::{Gait, Universe, Went};
use crate::view::{Trail, View as Eye, NEAR};

/// PDDB dictionary and keys.
pub const DICT: &str = "life";
const BEST: &str = "best";
const DRAWING: &str = "drawing";
const LOOKS: &str = "looks";

/// The sky's height in dots; what is below it is the panel.
pub const SKY: i32 = 412;
/// Generations and milliseconds of a picture. Digits 1 to 9 choose.
const SPEEDS: [(u64, usize); 9] = [(1, 1000), (1, 500), (1, 200), (1, 100), (2, 100), (4, 100), (8, 100), (16, 100), (32, 100)];
const USUAL: usize = 3;
/// `+` goes on from there: each time twice as fast, up to 2 to this many times.
const FASTER: usize = 50;
/// As far as time goes here.
const END: u64 = 1 << 60;
/// The longest leap there is a number for.
const FARTHEST: u64 = 1_000_000_000_000_000_000;
/// Work in one tick, in hundreds of instructions: 50 ms on the device.
const SLICE: u32 = 50_000;
/// How soon to go on when a tick wasn't enough.
const BUSY_MS: usize = 20;
/// The opening page: a picture this often, and rest after so many without a key.
const SHOW_MS: usize = 100;
const REST: u32 = 6000;
/// Pictures a message stays.
const SAY: u32 = 40;
/// Changes in the editor that can be undone, and the memory they may take.
const UNDO: usize = 40;
const UNDO_BYTES: usize = 24 * 1024;
/// With this many cells the trail starts switched off.
const CROWD: u64 = 1200;

/// The opening film: pictures, generations in each, the zoom at the end, a caption.
pub struct Film(&'static [(u32, u64, i8, &'static str)]);

pub const FILM: Film = Film(&[
    (10, 0, 6, "Five cells."),
    (20, 1, 6, "Three around an empty place: one is born."),
    (16, 2, 5, "With two or three neighbors a cell lives on."),
    (12, 4, 3, "That is the whole rule."),
    (12, 4, 1, "Nobody steers it."),
    (12, 4, -1, "And it isn't alone."),
    (30, 4, -11, "5,242,880 times five cells."),
    (30, 4, -11, ""),
    (45, 4, -11, "And together: five cells."),
]);

impl Film {
    pub fn long(&self) -> u32 { self.0.iter().map(|s| s.0).sum() }

    /// Picture `n`: generations to go on, zoom and caption. An empty one is the count.
    pub fn scene(&self, n: u32) -> (u64, i8, &'static str) {
        let (mut left, mut before) = (n, self.0[0].2);
        for &(long, pace, zoom, words) in self.0 {
            if left < long {
                // Evenly from the zoom before to this one.
                let part = (before as i32 - zoom as i32) * (left as i32 + 1) / long as i32;
                // Slowly at the very beginning.
                let pace = if pace == 1 { (left % 2 == 0) as u64 } else { pace };
                return (pace, (before as i32 - part) as i8, words);
            }
            (left, before) = (left - long, zoom);
        }
        let last = self.0[self.0.len() - 1];
        (last.1, last.2, last.3)
    }
}

/// Something that keeps bytes under names.
pub trait Shelf {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused>;
    /// All of it or, if that fails, none.
    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused>;
}

/// The shelf didn't do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The opening page: one thing after the other, alive.
    Show,
    Run,
    Draw,
    Keys,
    /// How far to leap.
    Leap,
}

/// What the camera keeps in view by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follow {
    Nothing,
    /// The most of it. What flies away may leave the screen.
    Body,
    Everything,
}

/// What stays as it was the last time.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Looks {
    version: u32,
    night: bool,
}

pub struct Desk<S: Shelf> {
    shelf: S,
    pub universe: Universe,
    pub eye: Eye,
    pub trail: Trail,
    pub page: Page,
    /// Where the page of keys goes back to.
    behind: Page,
    pub start: Start,
    /// Random starts grow from this.
    seed: u32,
    /// Today's number, the same on every device; `None` if the clock isn't set.
    pub today: Option<u32>,
    /// Which of [`Desk::entries`] the opening page shows, and for how many pictures.
    pub choice: usize,
    pub shown: u32,
    quiet: u32,
    /// Walls, chosen with W: none, wrapped, dead.
    world: u8,
    pub paused: bool,
    pub speed: usize,
    /// The generation it is on its way to.
    pub goal: Option<u64>,
    /// Where that way began, for the bar.
    pub from: u64,
    pub stuck: bool,
    /// The camera moves by itself.
    pub follow: Follow,
    pub trailing: bool,
    pub night: bool,
    pub pulse: Pulse,
    pub best: Best,
    /// False if what is stored couldn't be read: then it isn't overwritten.
    keep_best: bool,
    keep_drawing: bool,
    pub drawing: Option<(Pack, Board)>,
    /// Live cells this run began with.
    pub began_with: u64,
    pub record: bool,
    pub cursor: (i32, i32),
    undo: Vec<Pack>,
    edited: bool,
    /// The last pattern dropped in the editor.
    pub dropped: Option<usize>,
    pub say: Option<(String, u32)>,
    /// Asks for new random numbers.
    dice: u32,
    /// The time, a moment ago and the generation then, and generations a second since.
    now: u64,
    mark: Option<(u64, u64)>,
    real: Option<f64>,
    /// How far L leaps, and whether it was typed.
    pub far: u64,
    typed: bool,
    /// On a leap: from which generation, and since when.
    leap: Option<(u64, u64)>,
}

impl<S: Shelf> Desk<S> {
    /// `seed` is any random number, `today` the number of the day.
    pub fn new(shelf: S, seed: u32, today: Option<u32>) -> Self {
        let (best, keep_best) = match shelf.read(BEST) {
            Ok(None) => (Best::default(), true),
            Ok(Some(b)) => match serde_json::from_slice(&b) {
                Ok(b) => (b, true),
                Err(_) => (Best::default(), false),
            },
            Err(Refused) => (Best::default(), false),
        };
        let (drawing, keep_drawing) = match shelf.read(DRAWING) {
            Ok(None) => (None, true),
            Ok(Some(b)) => {
                let d = core::str::from_utf8(&b).ok().and_then(rle::read_drawing);
                // Something unreadable is left alone: a later version may know better.
                let ok = d.is_some();
                (d, ok)
            }
            Err(Refused) => (None, false),
        };
        let looks = shelf.read(LOOKS).ok().flatten().and_then(|b| serde_json::from_slice::<Looks>(&b).ok());
        let mut d = Self {
            shelf,
            universe: Universe::new(),
            eye: Eye::default(),
            trail: Trail::default(),
            page: Page::Show,
            behind: Page::Show,
            start: Start::Film,
            seed,
            today,
            choice: 0,
            shown: 0,
            quiet: 0,
            world: 0,
            paused: false,
            speed: USUAL,
            goal: None,
            from: 0,
            stuck: false,
            follow: Follow::Body,
            trailing: false,
            night: looks.is_none_or(|l| l.night),
            pulse: Pulse::default(),
            best,
            keep_best,
            keep_drawing,
            drawing,
            began_with: 0,
            record: false,
            cursor: (0, 0),
            undo: Vec::new(),
            edited: false,
            dropped: None,
            say: None,
            dice: seed | 1,
            now: 0,
            mark: None,
            real: None,
            far: 1_000_000,
            typed: false,
            leap: None,
        };
        d.preview(0);
        d
    }

    // ---- time --------------------------------------------------------------------

    /// The shell says what time it is, before every tick and key.
    pub fn clock(&mut self, now_ms: u64) {
        self.now = now_ms;
        let age = self.universe.age();
        // How fast it really goes, measured over a second or more.
        match self.mark {
            Some((ms, from)) if now_ms >= ms && age >= from => {
                if now_ms - ms >= 1000 {
                    self.real = Some((age - from) as f64 * 1000.0 / (now_ms - ms) as f64);
                    self.mark = Some((now_ms, age));
                }
            }
            _ => (self.mark, self.real) = (Some((now_ms, age)), None),
        }
    }

    /// Something changed: what was measured before says nothing any more.
    fn measure_again(&mut self) { (self.mark, self.real) = (None, None); }

    /// Is [`tick`](Self::tick) needed?
    pub fn playing(&self) -> bool {
        match self.page {
            Page::Show => self.quiet < REST,
            Page::Run => self.goal.is_some() || (!self.paused && !self.stuck) || self.say.is_some(),
            Page::Draw => self.say.is_some(),
            Page::Keys | Page::Leap => false,
        }
    }

    /// Milliseconds from one tick to the next.
    pub fn interval_ms(&self) -> usize {
        match self.page {
            _ if self.goal.is_some() => BUSY_MS,
            Page::Run if !self.paused => self.rate().1,
            _ => SHOW_MS,
        }
    }

    /// One picture. True if there is something new to draw.
    pub fn tick(&mut self) -> bool {
        if !self.playing() {
            return false;
        }
        if let Some((_, left)) = &mut self.say {
            *left -= 1;
            if *left == 0 {
                self.say = None;
            }
        }
        match self.page {
            Page::Show => {
                self.quiet += 1;
                self.film();
            }
            Page::Run => {
                if self.goal.is_none() && !self.paused && !self.stuck {
                    // To a generation this many divide: then it can be reached in one leap.
                    let (n, age) = (self.rate().0, self.universe.age());
                    self.goal = Some((age / n + 1) * n);
                    if age >= END {
                        (self.goal, self.paused) = (None, true);
                        self.say("That is as far as time goes here.");
                    }
                }
                self.work();
            }
            _ => {}
        }
        true
    }

    /// Go on towards the goal, for one tick.
    fn work(&mut self) {
        let Some(to) = self.goal else { return };
        let before = self.universe.outcome().is_some();
        match self.universe.run(to, SLICE, |_, _| ()) {
            Went::There => self.goal = None,
            Went::OnTheWay => {}
            Went::Stuck => {
                (self.goal, self.stuck, self.paused) = (None, true, true);
            }
        }
        if self.goal.is_none() {
            self.pulse.push(self.universe.population());
            if let Some((from, since)) = self.leap.take().filter(|_| self.universe.age() == to) {
                let how = if matches!(self.universe.gait(), Gait::Leaps(_)) { "in leaps" } else { "step by step" };
                let took = say::span(self.now.saturating_sub(since));
                self.say(format!("{} generations {how}: {took}.", say::short(to - from)));
                self.say.iter_mut().for_each(|s| s.1 = SAY * 3);
            }
        }
        if !before && self.universe.seen_whole() {
            self.ended();
        }
        self.look();
    }

    /// Move the camera if it moves by itself.
    fn look(&mut self) {
        let b = match self.follow {
            Follow::Nothing => None,
            Follow::Body => self.universe.body(),
            Follow::Everything => self.universe.bounds(),
        };
        if let Some(b) = b {
            self.eye.follow(&b, crate::screens::WIDE, SKY, NEAR - 1);
        }
    }

    /// A run may just have come to an end: is it a record?
    fn ended(&mut self) {
        let Some(o) = self.universe.outcome() else { return };
        let new = match self.start {
            _ if self.page != Page::Run => false,
            Start::Snowflake | Start::Soup => self.best.random_ended(o),
            Start::Drawing(..) => self.best.drawing_ended(self.began_with, o),
            _ => false,
        };
        self.record |= new;
        if new && self.keep_best {
            if let Ok(b) = serde_json::to_vec(&self.best) {
                if self.shelf.write(BEST, &b).is_err() {
                    self.say("The record couldn't be saved.");
                }
            }
        }
    }

    pub fn say(&mut self, text: impl Into<String>) { self.say = Some((text.into(), SAY)); }

    // ---- beginning ---------------------------------------------------------------

    pub fn entries() -> usize { PATTERNS.len() + 4 }

    /// The opening page goes round: the film, snowflake, soup, the patterns, your drawing.
    fn entry(&self, i: usize) -> Start {
        match i {
            0 => Start::Film,
            1 => Start::Snowflake,
            2 => Start::Soup,
            i if i < PATTERNS.len() + 3 => Start::Pattern(i - 3),
            _ => {
                let (p, b) = self.drawing.clone().unwrap_or((Pack::default(), rle::BOARD));
                Start::Drawing(p, b)
            }
        }
    }

    fn new_seed(&mut self) -> u32 {
        // Cosmetic randomness: the first number is a real one, the rest follow.
        self.dice = self.dice.wrapping_mul(0x9E37_79B1).wrapping_add(0x1234_5677);
        self.dice ^ self.dice >> 15
    }

    /// Show entry `i` on the opening page.
    fn preview(&mut self, i: usize) {
        (self.choice, self.shown, self.say) = (i, 0, None);
        self.start = self.entry(i);
        self.seed = match (&self.start, self.today) {
            (Start::Snowflake, Some(day)) => day.wrapping_mul(0x9E37_79B1),
            _ => self.new_seed(),
        };
        self.world = 0;
        self.again();
    }

    fn walls(&self) -> Option<Walls> {
        let b = self.start.board();
        (self.world > 0).then_some(Walls { w: b.w, h: b.h, wrap: self.world == 1 })
    }

    /// Start from generation 0 with the same cells.
    fn again(&mut self) {
        (self.leap, self.trailing) = (None, false);
        self.measure_again();
        if self.start == Start::Film && self.world == 0 {
            return self.again_giant();
        }
        let cells = self.start.cells(self.seed);
        let walls = self.walls();
        let mut eye = Eye::default();
        if let Some(w) = walls {
            eye.show(&crate::pack::Bounds { x0: 0, y0: 0, x1: w.w as i64 - 1, y1: w.h as i64 - 1 }, crate::screens::WIDE, SKY, NEAR);
        } else if let Some(b) = cells.bounds() {
            eye.show(&b, crate::screens::WIDE, SKY, NEAR - 1);
        } else {
            (eye.x, eye.y) = (rle::BOARD.w as i64 / 2, rle::BOARD.h as i64 / 2);
        }
        self.eye = eye;
        self.follow = if walls.is_none() { Follow::Body } else { Follow::Nothing };
        self.trail.clear();
        if !self.universe.begin(cells, walls) {
            self.say("That is too big for the memory here.");
        }
        self.began_with = self.universe.population();
        // In a crowd everybody has been everywhere.
        self.trailing = self.began_with < CROWD;
        self.pulse = Pulse::default();
        self.pulse.push(self.began_with);
        (self.record, self.stuck, self.goal) = (false, false, None);
    }

    // ---- the opening page ---------------------------------------------------------

    /// Generations for picture `n` of an entry: slow at first, so that one sees
    /// what happens, then twice as fast every second or so.
    fn pace(start: &Start, n: u32) -> u64 {
        let ramp = |still: u32, slow: u32, every: u32, most: u32| match n {
            n if n < still => 0,
            n if n < still + slow => (n % 3 == 0) as u64,
            n => 1 << ((n - still - slow) / every).min(most),
        };
        match start {
            Start::Film => FILM.scene(n).0,
            Start::Snowflake | Start::Soup => ramp(8, 0, 1000, 0),
            Start::Pattern(i) => match PATTERNS[*i].name {
                "Gosper Gun" => ramp(5, 30, 25, 2),
                "Acorn" => ramp(8, 15, 12, 4),
                "Diehard" | "R-pentomino" => ramp(8, 15, 40, 0),
                _ => (n % 2 == 0) as u64,
            },
            Start::Drawing(..) => (n >= 10) as u64,
        }
    }

    /// Pictures an entry stays.
    fn long(start: &Start) -> u32 {
        match start {
            Start::Film => FILM.long(),
            Start::Pattern(i) if matches!(PATTERNS[*i].name, "Gosper Gun" | "Acorn") => 220,
            _ => 120,
        }
    }

    fn film(&mut self) {
        self.shown += 1;
        if self.goal.is_none() {
            if self.shown > Self::long(&self.start) {
                let mut next = (self.choice + 1) % Self::entries();
                if next + 1 == Self::entries() && self.drawing.is_none() {
                    next = 0;
                }
                return self.preview(next);
            }
            match Self::pace(&self.start, self.shown) {
                0 => return,
                n => self.goal = Some((self.universe.age() / n + 1) * n),
            }
        }
        self.work();
        self.stuck = false;
        if self.start == Start::Film {
            self.eye.zoom = FILM.scene(self.shown).1;
        }
    }

    fn show_key(&mut self, key: Key) -> Action {
        // A rested screen only wakes up.
        self.quiet = 0;
        let n = Self::entries();
        match key {
            Key::Up | Key::Left => self.preview((self.choice + n - 1) % n),
            Key::Down | Key::Right => self.preview((self.choice + 1) % n),
            Key::Enter | Key::Char(' ') => {
                if self.start_is_blank() {
                    self.paused = true;
                    self.open_editor();
                } else {
                    self.again();
                    (self.page, self.paused, self.speed) = (Page::Run, false, USUAL);
                }
            }
            Key::Char('e' | 'E' | 'd' | 'D') => {
                if self.start == Start::Film {
                    // One copy is enough to draw in.
                    self.start = Start::Pattern(3);
                }
                self.again();
                self.paused = true;
                self.open_editor();
            }
            Key::Char('r' | 'R') => {
                self.seed = self.new_seed();
                self.shown = 0;
                self.again();
            }
            Key::Char('n' | 'N') => self.turn_night(),
            Key::Char('?') => self.open_keys(),
            k if k.is_back() => return Action::Leave,
            _ => {}
        }
        Action::Stay
    }

    pub fn start_is_blank(&self) -> bool { matches!(&self.start, Start::Drawing(p, _) if p.is_empty()) }

    fn turn_night(&mut self) {
        self.night = !self.night;
        if let Ok(b) = serde_json::to_vec(&Looks { version: 1, night: self.night }) {
            // It is only a look: not worth a word if it can't be kept.
            self.shelf.write(LOOKS, &b).ok();
        }
    }

    fn open_keys(&mut self) { (self.behind, self.page) = (self.page, Page::Keys); }

    // ---- keys ----------------------------------------------------------------------

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.page {
            Page::Show => return self.show_key(key),
            Page::Run => self.run_key(key),
            Page::Draw => self.draw_key(key),
            Page::Leap => self.leap_key(key),
            Page::Keys => self.page = self.behind,
        }
        Action::Stay
    }

    /// Move the camera or change how things look. True if the key was for that.
    fn eye_key(&mut self, key: Key) -> bool {
        let w = crate::screens::WIDE;
        match key {
            Key::Char('z' | 'Z') => self.eye.zoom_by(1),
            Key::Char('x' | 'X') => self.eye.zoom_by(-1),
            Key::Char('f' | 'F') => {
                if let Some(b) = self.universe.bounds() {
                    self.eye.show(&b, w, SKY, NEAR - 1);
                }
                self.follow = Follow::Everything;
                return true;
            }
            Key::Char('n' | 'N') => {
                self.turn_night();
                return true;
            }
            _ => return false,
        }
        self.follow = Follow::Nothing;
        true
    }

    fn run_key(&mut self, key: Key) {
        self.say = None;
        if self.goal.is_some() && self.leap.take().is_some() {
            // Any key stops a leap, and does nothing else.
            self.goal = None;
            return self.say(format!("Stopped on the way, at {}.", say::short(self.universe.age())));
        }
        if self.eye_key(key) {
            return;
        }
        let w = crate::screens::WIDE;
        let now = self.universe.age();
        let mut shift = |dx, dy| {
            self.eye.shift(w, SKY, dx, dy);
            self.follow = Follow::Nothing;
        };
        match key {
            Key::Left => shift(-1, 0),
            Key::Right => shift(1, 0),
            Key::Up => shift(0, -1),
            Key::Down => shift(0, 1),
            Key::Char(' ') | Key::Enter => {
                if self.stuck {
                    self.say("There is no room to go on. R starts again.");
                } else if self.goal.is_some() && self.paused {
                    // On a long way: stop here.
                    self.goal = None;
                } else {
                    self.paused = !self.paused;
                    self.goal = None;
                }
            }
            Key::Char(',') => self.go_to(self.goal.unwrap_or(now).saturating_sub(1)),
            Key::Char('.') => self.go_to(self.goal.unwrap_or(now) + 1),
            Key::Char('<') => self.go_to(self.goal.unwrap_or(now).saturating_sub(100)),
            Key::Char('>') => self.go_to(self.goal.unwrap_or(now) + 100),
            Key::Char(d @ '1'..='9') => {
                self.speed = d as usize - '1' as usize;
                self.goal = None;
                self.paused = self.stuck;
            }
            Key::Char('+' | '=') => {
                self.speed = (self.speed + 1).min(SPEEDS.len() - 1 + FASTER);
                self.goal = None;
                self.measure_again();
            }
            Key::Char('-') => {
                self.speed = self.speed.saturating_sub(1);
                self.goal = None;
                self.measure_again();
            }
            Key::Char('r' | 'R') => {
                if matches!(self.start, Start::Snowflake | Start::Soup) {
                    self.seed = self.new_seed();
                }
                self.again();
                self.paused = false;
            }
            Key::Char('w' | 'W') => {
                self.world = (self.world + 1) % 3;
                self.again();
                self.say(match self.world {
                    0 => "No edges. Started again.",
                    1 => "The edges touch now. Started again.",
                    _ => "Walls now, dead outside. Started again.",
                });
            }
            Key::Char('l' | 'L') => {
                (self.page, self.goal, self.paused) = (Page::Leap, None, true);
                self.typed = false;
            }
            Key::Char('t' | 'T') => self.trailing = !self.trailing,
            Key::Char('e' | 'E' | 'd' | 'D') => self.open_editor(),
            Key::Char('?') => self.open_keys(),
            k if k.is_back() => {
                if matches!(self.start, Start::Drawing(..)) {
                    self.choice = Self::entries() - 1;
                }
                self.page = Page::Show;
                self.quiet = 0;
                self.preview(self.choice);
            }
            _ => {}
        }
    }

    /// How far to leap.
    fn leap_key(&mut self, key: Key) {
        match key {
            Key::Left => self.far = (self.far / 10).max(1),
            Key::Right => self.far = self.far.saturating_mul(10).min(FARTHEST),
            Key::Up => self.far = self.far.saturating_mul(2).min(FARTHEST),
            Key::Down => self.far = (self.far / 2).max(1),
            Key::Char(c @ '0'..='9') => {
                let before = if self.typed { self.far } else { 0 };
                self.far = before.saturating_mul(10).saturating_add(c as u64 - '0' as u64).min(FARTHEST);
                self.typed = true;
            }
            Key::Enter | Key::Char('l' | 'L' | ' ') => {
                self.page = Page::Run;
                let now = self.universe.age();
                if self.far == 0 {
                    return;
                }
                if self.stuck {
                    return self.say("There is no room to go on. R starts again.");
                }
                if now + self.far > END {
                    return self.say("Time doesn't go that far here.");
                }
                self.leap = Some((now, self.now));
                self.measure_again();
                self.go_to(now + self.far);
            }
            Key::Char('n' | 'N') => self.turn_night(),
            Key::Char('?') => self.open_keys(),
            k if k.is_back() => self.page = Page::Run,
            _ => {}
        }
    }

    /// Be at generation `to`, forward or back, and stop there.
    pub fn go_to(&mut self, to: u64) {
        self.paused = true;
        let now = self.universe.age();
        if to < now {
            if !self.universe.back(to) {
                return self.say("The way back is not known.");
            }
            self.stuck = false;
        } else if self.stuck {
            return;
        }
        self.from = now;
        self.goal = Some(to);
        // What is quick is done at once.
        self.work();
    }

    /// The film's universe, seen from close to one of its millions of copies.
    fn again_giant(&mut self) {
        self.universe.begin_with(starts::giant);
        self.eye = Eye { x: starts::COPY, y: starts::COPY, zoom: NEAR - 1 };
        (self.follow, self.began_with) = (Follow::Nothing, self.universe.population());
        self.trail.clear();
        self.pulse = Pulse::default();
        self.pulse.push(self.began_with);
        (self.record, self.stuck, self.goal) = (false, false, None);
    }

    // ---- drawing by hand -------------------------------------------------------------

    fn open_editor(&mut self) {
        self.goal = None;
        self.follow = Follow::Nothing;
        let near = |v: i64| i32::try_from(v).ok().filter(|v| v.abs() < 1 << 20);
        if self.universe.pack().is_none() {
            self.paused = true;
            return self.say(if self.start == Start::Film { "Too big to draw in. R-pentomino is one alone." } else { "Too big to draw in. Go back with < first." });
        }
        let (Some(x), Some(y)) = (near(self.eye.x), near(self.eye.y)) else {
            self.paused = true;
            return self.say("Too far out to draw. F shows everything.");
        };
        self.eye.zoom = self.eye.zoom.clamp(4, NEAR);
        self.cursor = (x, y);
        (self.edited, self.dropped, self.page) = (false, None, Page::Draw);
        self.undo.clear();
    }

    /// Back to the running page. What was changed becomes your drawing: it is
    /// kept, starts at generation 0, and R brings it back.
    fn close_editor(&mut self) {
        if self.edited {
            self.keep_drawing();
            let (eye, world) = (self.eye, self.world);
            self.again();
            (self.eye, self.world) = (eye, world);
            self.follow = if self.world == 0 { Follow::Body } else { Follow::Nothing };
        }
        self.page = Page::Run;
        self.undo = Vec::new();
    }

    fn keep_drawing(&mut self) {
        self.edited = false;
        let cells = self.universe.pack().unwrap_or_default();
        let board = self.start.board();
        let text = rle::drawing(&cells, board);
        self.drawing = Some((cells.clone(), board));
        self.start = Start::Drawing(cells, board);
        if !self.keep_drawing {
            self.say("Not saved: there is a drawing here that this version can't read.");
        } else if self.shelf.write(DRAWING, text.as_bytes()).is_err() {
            self.say("Your drawing couldn't be saved.");
        }
    }

    /// Another app comes to the front: don't lose what is being drawn.
    pub fn on_background(&mut self) {
        if self.page == Page::Draw && self.edited {
            self.keep_drawing();
        }
    }

    /// Before a change in the editor.
    fn remember(&mut self) {
        self.undo.push(self.universe.pack().unwrap_or_default());
        while self.undo.len() > UNDO || self.undo.len() > 1 && self.undo.iter().map(Pack::bytes).sum::<usize>() > UNDO_BYTES {
            self.undo.remove(0);
        }
        self.edited = true;
    }

    fn draw_key(&mut self, key: Key) {
        if matches!(key, Key::Char('z' | 'Z' | 'x' | 'X')) {
            self.eye_key(key);
            self.eye.zoom = self.eye.zoom.max(2);
            return self.keep_cursor_in();
        }
        let (x, y) = self.cursor;
        let far = 1 << 20;
        let mut to = |dx: i32, dy: i32| self.cursor = ((x + dx).clamp(-far, far), (y + dy).clamp(-far, far));
        match key {
            Key::Up => to(0, -1),
            Key::Down => to(0, 1),
            Key::Left => to(-1, 0),
            Key::Right => to(1, 0),
            Key::Enter | Key::Char(' ') => {
                self.remember();
                let on = !self.universe.get(x as i64, y as i64);
                if !self.universe.set(x, y, on) {
                    self.say("No room for more.");
                }
            }
            Key::Char('c' | 'C') => {
                self.remember();
                self.universe.replace(&Pack::default());
            }
            Key::Char(d @ '0'..='9') => {
                let i = (d as usize - '0' as usize + 9) % 10;
                if let (Some(p), Some(now)) = (PATTERNS.get(i), self.universe.pack()) {
                    self.remember();
                    if self.universe.replace(&now.with(&starts::pattern(p).moved(x, y))) {
                        self.dropped = Some(i);
                    } else {
                        self.say("No room for more.");
                    }
                }
            }
            Key::Char('u' | 'U') => {
                if let Some(b) = self.undo.pop() {
                    self.universe.replace(&b);
                }
            }
            Key::Char('n' | 'N') => self.turn_night(),
            Key::Char('?') => self.open_keys(),
            // F1 runs; Backspace and F4 go back as it was, paused or not.
            Key::F(1) => {
                self.close_editor();
                self.paused = false;
            }
            k if k.is_back() => self.close_editor(),
            _ => {}
        }
        self.keep_cursor_in();
    }

    /// The camera goes where the cursor goes.
    fn keep_cursor_in(&mut self) {
        if self.page != Page::Draw {
            return;
        }
        let c = self.eye.cells(crate::screens::WIDE, SKY);
        let (x, y) = (self.cursor.0 as i64, self.cursor.1 as i64);
        let part = |a: i64, b: i64| ((b - a) / 8).max(1);
        let (ex, ey) = (part(c.x0, c.x1), part(c.y0, c.y1));
        self.eye.x += (x - (c.x1 - ex)).max(0) - ((c.x0 + ex) - x).max(0);
        self.eye.y += (y - (c.y1 - ey)).max(0) - ((c.y0 + ey) - y).max(0);
    }

    /// Live neighbors of a cell.
    pub fn neighbors(&self, x: i32, y: i32) -> u32 {
        let near = |i: i64| self.universe.get(x as i64 + i % 3 - 1, y as i64 + i / 3 - 1) as u32;
        (0..9).filter(|i| *i != 4).map(near).sum()
    }

    // ---- for a page with a mouse ---------------------------------------------------------

    /// A finger or a mouse at a dot of the screen: 0 puts a cell or takes it away, 1 is
    /// a long press, 2 is moving with the button down. True if it meant something.
    pub fn touch(&mut self, x: i32, y: i32, kind: u32) -> bool {
        if self.page != Page::Draw || !(0..SKY).contains(&y) || !(0..crate::screens::WIDE).contains(&x) {
            return false;
        }
        let (a, b) = self.eye.cell_at(crate::screens::WIDE, SKY, x, y);
        let at = (a as i32, b as i32);
        if kind == 1 || (kind == 2 && self.cursor == at) {
            return true;
        }
        self.cursor = at;
        self.on_key(Key::Enter);
        true
    }

    /// What is going on, as JSON.
    pub fn peek(&mut self) -> String {
        format!(
            r#"{{"name":"{}","generation":{},"population":{},"paused":{},"drawing":{},"engine":"{}","view":"{}"}}"#,
            self.start.name(),
            self.universe.age(),
            self.universe.population(),
            self.paused,
            self.page == Page::Draw,
            match self.universe.engine() {
                crate::universe::Engine::Field => "field",
                crate::universe::Engine::Hash => "quadtree",
            },
            self.eye.scale_text()
        )
    }

    /// Generations a picture, and milliseconds a picture.
    pub fn rate(&self) -> (u64, usize) {
        match SPEEDS.get(self.speed) {
            Some(s) => *s,
            None => {
                let last = SPEEDS[SPEEDS.len() - 1];
                (last.0 << (self.speed + 1 - SPEEDS.len()), last.1)
            }
        }
    }

    /// Generations a second it is asked for, and what it really does if that is much less.
    pub fn speeds(&self) -> (u64, Option<u64>) {
        let (n, ms) = self.rate();
        let asked = (n as u128 * 1000 / ms as u128) as u64;
        (asked, self.real.filter(|r| *r < asked as f64 * 0.6 && self.goal.is_some() && !self.paused).map(|r| r as u64))
    }

    /// On a leap: percent of the way, and milliseconds it will still take.
    pub fn progress(&self) -> Option<(u32, Option<u64>)> {
        let ((from, _), to) = (self.leap?, self.goal?);
        let (gone, all) = (self.universe.age() - from, (to - from).max(1));
        let left = self.real.filter(|r| *r > 0.0).map(|r| ((all - gone) as f64 * 1000.0 / r) as u64);
        Some(((gone as u128 * 100 / all as u128) as u32, left))
    }

    pub fn world(&self) -> u8 { self.world }

    pub fn shelf(&self) -> &S { &self.shelf }
}
