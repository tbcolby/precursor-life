//! Everything between a key and a picture: which page is open, how fast time
//! goes, where the camera looks, what is kept.

use std::rc::Rc;

use precursor_appkit_core::keys::Key;

use crate::away::Goods;
use crate::best::Best;
use crate::census::{Census, MARGIN};
use crate::files::{self, Kind, What};
use crate::grid::{HIGH, WIDE};
use crate::library::{self, Fact};
use crate::machines::{Does, Machine, Part, Way, BEAT, BUILT, FAR, PARTS, STEP, TURN};
use crate::pack::{Bounds, Pack};
use crate::patterns::PATTERNS;
use crate::pulse::Pulse;
use crate::rle::{self, Board};
use crate::glass::Glass;
use crate::rule::{Rule, LIFE};
use crate::sound::{Score, Settings, FASTEST, LOUDEST};
use crate::starts::{self, Start};
use crate::field::{Edge, Walls};
use crate::say;
use crate::universe::{Gait, Universe, Went, SNUG_ROOM, WIDE_ROOM};
use crate::view::{Trail, View as Eye, NEAR};
use crate::worlds;

/// PDDB dictionary and keys.
pub const DICT: &str = "life";
const BEST: &str = "best";
const DRAWING: &str = "drawing";
const LOOKS: &str = "looks";
/// The rule you made, as text.
const RULE: &str = "rule";
/// Volume and tempo, as JSON.
const SOUND: &str = "sound";
/// The machine you wired, as text.
const MACHINE: &str = "machine";
/// The list of your own shelf. Each thing on it is under its own key.
const MINE: &str = "mine";
const TOO_BIG: &str = "That is too big for the memory here.";

/// The computer made of cells.
mod compute;
/// Puzzles and the hunt.
mod play;

/// The sky's height in dots; what is below it is the panel.
pub const SKY: i32 = 412;
/// What W goes through, after no edges at all.
const EDGES: [Edge; 4] = [Edge::Torus, Edge::Dead, Edge::Ring, Edge::Twisted];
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
/// And while painting alone takes most of the time: rather fewer generations than fewer
/// pictures.
const THIN: u32 = 15_000;
/// Closer than this a world full of life is shown, three dots a cell and a part of it: all of
/// it would take a quarter of a second to paint.
const CROWDED: i8 = 2;
/// How soon to go on when a tick wasn't enough.
const BUSY_MS: usize = 20;
/// So many pictures in a row that had to wait are no accident.
const HELD: u32 = 4;
/// The opening page: a picture this often, and rest after so many without a key.
const SHOW_MS: usize = 100;
const REST: u32 = 6000;
/// Pictures a message stays.
const SAY: u32 = 40;
/// Changes in the editor that can be undone, and the memory they may take.
const UNDO: usize = 40;
const UNDO_BYTES: usize = 24 * 1024;
/// Things on your own shelf at most.
const SHELF: usize = 100;
/// Blocks the microscope looks at if there is too much for all of it.
const IN_VIEW: usize = 900;
/// Letters in a name and in a search.
const LETTERS: usize = 28;
/// Dots at the top that the library's list takes from the sky.
pub const LIST: i32 = 146;
/// Rows in it.
pub const ROWS: usize = 8;
/// With this many cells the trail starts switched off.
const CROWD: u64 = 1200;

/// The opening film: pictures, generations in each, the zoom at the end, a caption.
pub struct Film(&'static [(u32, u64, i8, &'static str)]);

pub const FILM: Film = Film(&[
    (10, 0, 6, "Five cells."),
    (20, 1, 6, "Three around an empty place: one is born."),
    (16, 2, 5, "With two or three neighbors it lives on. Else it dies."),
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
                // One size has so many single dots that the device would need most of a second to
                // paint them.
                let zoom = match before as i32 - part {
                    -5 => -6,
                    z => z as i8,
                };
                return (pace, zoom, words);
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
    fn remove(&mut self, key: &str) -> Result<(), Refused>;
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
    /// Look for a machine and see it at work.
    Library,
    /// A name for what goes on your shelf.
    Name,
    /// Files to and from another computer.
    Door,
    /// What is on the board?
    Scope,
    /// Other rules, each of them alive.
    Rules,
    /// Make one.
    Make,
    /// How loud, and how fast.
    Sound,
    /// Logic made of gliders.
    Machines,
    /// Take one apart, or wire your own.
    Bench,
    /// Something to solve.
    Puzzles,
    /// Your cells for it.
    Place,
    /// Looking for things that beat.
    Hunt,
    /// Programs for the computer made of cells.
    Programs,
    /// One of them at work.
    Compute,
    /// Type your own.
    Type,
}

/// What a rule on that page begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum With {
    /// What shows best what it does.
    Its,
    Soup,
    /// What was on the board before.
    Yours,
}

/// Where to go back to from something that was taken out alone.
struct Lent {
    start: Start,
    seed: u32,
    world: u8,
    age: u64,
    home: Page,
    rule: Rule,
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

/// Your own shelf.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Mine {
    version: u32,
    /// The number the next thing gets.
    next: u32,
    all: Vec<Own>,
}

/// One thing on it, under the key `mine-` and its number.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Own {
    id: u32,
    name: String,
    /// Is it a macrocell file? Otherwise it is kept like your drawing.
    tree: bool,
}

/// Something in the library's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The number of a [`library::Machine`].
    Famous(u16),
    /// On your own shelf, by its number there.
    Mine(u32),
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
    /// Where the running page goes back to.
    home: Page,
    mine: Mine,
    keep_mine: bool,
    /// What is looked for, what was found, and which of it is chosen.
    pub find: String,
    pub hits: Vec<Pick>,
    pub at: usize,
    /// F2 was pressed once: the next one takes the thing off the shelf.
    pub sure: bool,
    /// See the method of this name.
    trouble: Option<&'static str>,
    /// The name that is being typed.
    pub name: String,
    /// The door: its address, or why it can't be opened. `None` until the shell says so.
    pub door: Option<Result<String, String>>,
    /// Somebody has looked at its page.
    pub visited: bool,
    /// The microscope, which of its kinds is chosen, and which of that kind.
    pub census: Option<Census>,
    pub kind: usize,
    pub one: Option<usize>,
    /// The rule everything goes by, and the one you made last.
    pub rule: Rule,
    pub own: Rule,
    keep_rule: bool,
    /// Which rule is chosen, and what it begins with. The one after all others is your own.
    pub world_at: usize,
    pub with: With,
    /// While making one: the row, and the place in it.
    pub digit: (usize, usize),
    /// What was on the board before the page of rules.
    before: Option<Lent>,
    /// Is the sound on? It never is when the app opens.
    pub loud: bool,
    pub sound: Settings,
    keep_sound: bool,
    /// What there is to hear, from the last picture.
    pub score: Score,
    /// The step that is heard now, for the line. The shell says so.
    pub beat: usize,
    /// Nothing here can play it.
    pub mute: bool,
    /// While the sound is on there are more ticks than pictures: not before this time.
    due: u64,
    /// There wasn't enough memory for the beginning: try once more.
    once_more: bool,
    /// Generations whose picture had to wait because it would flash: the last one, when,
    /// and how many in a row.
    held: (u64, u64, u32),
    /// Until when to say that pictures come in strips.
    strips: u64,
    /// Where the camera was before.
    eye_before: (Eye, Follow),
    lent: Option<Lent>,
    /// Which machine is chosen; the one after all others is yours.
    pub wired_at: usize,
    pub wires: Machine,
    keep_wires: bool,
    /// The switches that are on, one bit for each, and those that wait for their moment.
    pub on: u8,
    turning: u8,
    /// When one was turned last.
    pub turned: u64,
    /// The bench: where the hand is, in steps, and which way the next part looks.
    pub hand: (i32, i32),
    pub way: Way,
    wires_before: Vec<Machine>,
    pub puzzling: play::Puzzling,
    pub hunting: play::Hunting,
    pub computing: compute::Computing,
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
        let (mine, keep_mine) = match shelf.read(MINE) {
            Ok(None) => (Mine { version: 1, ..Mine::default() }, true),
            // A later version may write more than this one understands.
            Ok(Some(b)) => match serde_json::from_slice::<Mine>(&b) {
                Ok(m) if m.version == 1 => (m, true),
                _ => (Mine::default(), false),
            },
            Err(Refused) => (Mine::default(), false),
        };
        let (puzzling, hunting) = (play::Puzzling::load(&shelf), play::Hunting::load(&shelf));
        let computing = compute::Computing::load(&shelf);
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
            home: Page::Show,
            mine,
            keep_mine,
            find: String::new(),
            hits: Vec::new(),
            at: 0,
            sure: false,
            trouble: None,
            name: String::new(),
            door: None,
            visited: false,
            census: None,
            kind: 0,
            one: None,
            rule: LIFE,
            own: Rule::read("B23/S/4").unwrap_or(LIFE),
            keep_rule: true,
            world_at: 0,
            with: With::Its,
            digit: (0, 3),
            before: None,
            loud: false,
            sound: Settings::default(),
            keep_sound: true,
            score: Score::default(),
            beat: 0,
            mute: false,
            due: 0,
            once_more: false,
            held: (0, 0, 0),
            strips: 0,
            eye_before: (Eye::default(), Follow::Body),
            lent: None,
            wired_at: 0,
            wires: Machine::default(),
            keep_wires: true,
            on: 0,
            turning: 0,
            turned: 0,
            hand: (0, 0),
            way: Way::Se,
            wires_before: Vec::new(),
            puzzling,
            hunting,
            computing,
        };
        match d.shelf.read(RULE) {
            Ok(None) => {}
            Ok(Some(b)) => match std::str::from_utf8(&b).ok().filter(|t| !t.is_empty()).and_then(|t| Rule::read(t).ok()) {
                Some(r) => d.own = r,
                None => d.keep_rule = false,
            },
            Err(Refused) => d.keep_rule = false,
        }
        match d.shelf.read(MACHINE) {
            Ok(None) => {}
            Ok(Some(b)) => match std::str::from_utf8(&b).ok().filter(|t| !t.is_empty()).and_then(Machine::read) {
                Some(m) => d.wires = m,
                None => d.keep_wires = false,
            },
            Err(Refused) => d.keep_wires = false,
        }
        match d.shelf.read(SOUND) {
            Ok(None) => {}
            Ok(Some(b)) => match serde_json::from_slice::<Settings>(&b) {
                Ok(s) if s.version == 1 => d.sound = s.within(),
                _ => d.keep_sound = false,
            },
            Err(Refused) => d.keep_sound = false,
        }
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
            Page::Show | Page::Library | Page::Rules | Page::Make | Page::Machines | Page::Programs => self.quiet < REST,
            Page::Sound | Page::Hunt => true,
            Page::Run => self.goal.is_some() || (!self.paused && !self.stuck) || self.say.is_some(),
            Page::Draw | Page::Bench | Page::Puzzles | Page::Place => self.say.is_some(),
            Page::Compute => !self.paused || self.say.is_some(),
            Page::Keys | Page::Leap | Page::Name | Page::Type => false,
            // Somebody may be at the door.
            Page::Door => true,
            Page::Scope => self.census.as_ref().is_some_and(|c| !c.done) || self.say.is_some(),
        }
    }

    /// Milliseconds from one tick to the next.
    pub fn interval_ms(&self) -> usize {
        let ms = self.pace_ms();
        // The line moves by itself.
        if self.sounding() {
            // And the universe keeps its own time.
            let left = self.due.saturating_sub(self.now) as usize;
            ms.min(left).min(self.sound.step_ms() as usize / 3).max(BUSY_MS)
        } else {
            ms
        }
    }

    /// Does it sound now? Only while something lives on the screen, or while one
    /// chooses how loud.
    pub fn sounding(&self) -> bool {
        self.loud
            && match self.page {
                Page::Sound => true,
                Page::Run => self.goal.is_some() || !(self.paused || self.stuck),
                _ => self.sings() && self.playing(),
            }
    }

    /// Is this a page with sound?
    pub fn sings(&self) -> bool { matches!(self.page, Page::Show | Page::Run | Page::Library | Page::Rules | Page::Make | Page::Sound | Page::Machines) }

    /// What came of the picture: did it have to wait, or not all of it fit? See `glass`.
    pub fn pictured(&mut self, glass: &Glass) {
        let age = self.universe.age();
        if glass.in_strips() {
            self.strips = self.now + 3000;
        }
        if glass.flashes() && self.held.0 != age && !self.flashes() {
            let n = if self.now < self.held.1 + 2000 { self.held.2 + 1 } else { 1 };
            self.held = (age, self.now, n);
        }
    }

    /// This world would flash: only every second generation is worth a picture. In most
    /// that flash light and dark take turns, and then it is still.
    pub fn flashes(&self) -> bool { self.held.2 >= HELD }

    /// Is there too much to paint for one picture?
    pub fn in_strips(&self) -> bool { self.now < self.strips }

    /// The same without sound.
    fn pace_ms(&self) -> usize {
        match self.page {
            _ if self.goal.is_some() => BUSY_MS,
            Page::Scope if self.census.as_ref().is_some_and(|c| !c.done) => BUSY_MS,
            Page::Door => 300,
            Page::Run | Page::Sound if !self.paused => self.rate().1,
            _ => SHOW_MS,
        }
    }

    /// One picture. True if there is something new to draw.
    pub fn tick(&mut self) -> bool {
        if !self.playing() || self.page == Page::Door {
            return false;
        }
        if self.goal.is_none() && self.sounding() {
            if self.now < self.due {
                return false;
            }
            let ms = self.pace_ms() as u64;
            // Late ones are made up for, unless it is by more than one.
            self.due = if self.now > self.due + ms { self.now } else { self.due } + ms;
        }
        if std::mem::take(&mut self.once_more) {
            self.again();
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
            Page::Library | Page::Rules | Page::Make | Page::Machines => {
                self.quiet += 1;
                self.live();
            }
            Page::Run | Page::Sound => {
                if self.turning != 0 && self.universe.age() % BEAT == TURN {
                    self.turn_switches();
                }
                if self.goal.is_none() && !self.paused && !self.stuck {
                    // To a generation this many divide: then it can be reached in one leap.
                    let (n, age) = (self.rate().0, self.universe.age());
                    self.goal = Some((age / n + 1) * n);
                    if self.turning != 0 {
                        let moment = (age + BEAT - 1 - TURN) / BEAT * BEAT + TURN;
                        self.goal = self.goal.map(|g| g.min(moment.max(age + 1)));
                    }
                    if age >= END {
                        (self.goal, self.paused) = (None, true);
                        self.say("That is as far as time goes here.");
                    }
                }
                self.work();
            }
            Page::Hunt => self.hunt(),
            Page::Programs => {
                self.quiet += 1;
                self.compute();
            }
            Page::Compute if !self.paused => self.compute(),
            Page::Scope => {
                if self.census.as_mut().is_some_and(|c| !c.done && c.work(SLICE)) {
                    self.see_kind();
                }
            }
            _ => {}
        }
        true
    }

    /// Go on towards the goal, for one tick.
    fn work(&mut self) {
        let Some(to) = self.goal else { return };
        let before = self.universe.outcome().is_some();
        // An answer is waited for: five or six pictures a second are enough.
        let news = self.page == Page::Run && self.rate().0 >= 16 && self.answer_in() > 0;
        let slice = if news { 2 * SLICE } else if self.in_strips() && self.leap.is_none() { THIN } else { SLICE };
        let way = self.stop_before(to);
        let went = self.universe.run(way, slice, |_, _| ());
        if self.loud && self.machine().is_some() && self.universe.in_tree() {
            // A large machine would crawl in there.
            return self.no_room_for_sound();
        }
        match went {
            Went::There if way < to => {}
            Went::There => self.goal = None,
            Went::OnTheWay => {}
            // The sound's memory may be enough.
            Went::Stuck if self.loud => return self.no_room_for_sound(),
            Went::Stuck => {
                (self.goal, self.stuck, self.paused) = (None, true, true);
            }
        }
        self.judge();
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
            // Under the library's list there is less sky.
            let list = if self.listed() { LIST } else { 0 };
            self.eye.y += self.eye.down(list / 2);
            self.eye.follow(&b, crate::screens::WIDE, SKY - list, NEAR - 1);
            self.eye.y -= self.eye.down(list / 2);
        }
    }

    /// A run may just have come to an end: is it a record?
    fn ended(&mut self) {
        let Some(o) = self.universe.outcome() else { return };
        let new = match self.start {
            _ if !matches!(self.page, Page::Run | Page::Sound) || self.rule != LIFE => false,
            Start::Snowflake | Start::Soup => self.best.random_ended(o),
            Start::Drawing(..) => self.best.drawing_ended(self.began_with, o),
            _ => false,
        };
        self.record |= new;
        if new && self.keep_best {
            if let Ok(b) = serde_json::to_vec(&self.best) {
                if self.shelf.write(BEST, &b).is_err() {
                    self.trouble("The record couldn't be saved.");
                }
            }
        }
    }

    /// Something couldn't be saved. That is said on whatever page the key leads to.
    fn trouble(&mut self, text: &'static str) {
        self.say(text);
        self.trouble = Some(text);
    }

    /// See [`Universe::aside`]. All that stays for long and came after the engine moves
    /// too: one piece in the middle makes two gaps of the large one.
    pub fn aside<T>(&mut self, make: impl FnOnce() -> T) -> T {
        let mut universe = std::mem::take(&mut self.universe);
        let made = universe.aside(|| {
            self.settle();
            make()
        });
        self.universe = universe;
        made
    }

    /// Move what is kept into the smallest gaps there are in memory.
    fn settle(&mut self) {
        fn again<T: Clone>(it: &mut T) { *it = it.clone(); }
        again(&mut self.hunting.bag.finds);
        self.puzzling.settle();
        again(&mut self.computing.yours);
        again(&mut self.wires);
        again(&mut self.wires_before);
        self.drawing.iter_mut().map(|d| &mut d.0).chain(self.undo.iter_mut()).for_each(Pack::settle);
        again(&mut self.mine.all);
        // The text of a large file would need a gap of its own.
        if !matches!(self.start, Start::Mine(_, What::Tree(_))) {
            again(&mut self.start);
        }
        again(&mut self.hits);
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
        self.lent = None;
        (self.choice, self.shown, self.say) = (i, 0, None);
        self.start = self.entry(i);
        self.seed = match (&self.start, self.today) {
            (Start::Snowflake, Some(day)) => day.wrapping_mul(0x9E37_79B1),
            _ => self.new_seed(),
        };
        self.world = 0;
        self.rule = self.start.board().rule;
        self.again();
    }

    fn walls(&self) -> Option<Walls> {
        let b = if self.rule.kinds > 2 { worlds::board(self.rule) } else { self.start.board() };
        let edge = *EDGES.get((self.world as usize).checked_sub(1)?)?;
        Some(Walls { w: b.w, h: b.h, edge })
    }

    /// Start from generation 0 with the same cells.
    fn again(&mut self) {
        (self.leap, self.trailing) = (None, false);
        self.measure_again();
        self.universe.set_rule(self.rule);
        // Those that fade have a world with edges.
        self.world = self.world.max((self.rule.kinds > 2) as u8);
        if self.start == Start::Film && self.world == 0 {
            return self.again_giant();
        }
        if let Start::Mine(_, What::Tree(text)) = &self.start {
            if self.rule.kinds == 2 {
                return self.again_tree(text.clone());
            }
            self.say("This one is too big for a world with edges.");
        }
        let cells = self.centered(self.start.cells(self.seed));
        let walls = self.walls();
        let mut eye = Eye::default();
        if let Some(w) = walls {
            eye.show_all(&Bounds { x0: 0, y0: 0, x1: w.w as i64 - 1, y1: w.h as i64 - 1 }, crate::screens::WIDE, SKY, NEAR);
            if self.rule != LIFE {
                eye.zoom = eye.zoom.max(CROWDED);
            }
        } else if let Some(b) = cells.bounds() {
            eye.show(&b, crate::screens::WIDE, SKY, NEAR - 1);
        } else {
            (eye.x, eye.y) = (rle::BOARD.w as i64 / 2, rle::BOARD.h as i64 / 2);
        }
        self.eye = eye;
        self.follow = self.usual_follow(walls.is_none());
        if !self.universe.begin(cells, walls) {
            self.too_big();
        }
        // On that lattice no two squares are alike, and for a puzzle every generation counts.
        self.universe.plain = self.machine().is_some() || self.trial().is_some();
        self.puzzling.verdict = None;
        self.begun();
        // In a crowd everybody has been everywhere.
        self.trailing = self.began_with < CROWD;
        self.below_the_list();
    }

    /// In the library the middle is lower: a list is above.
    fn below_the_list(&mut self) {
        if !self.listed() {
            return;
        }
        if let Some(w) = self.universe.walls() {
            (self.eye.x, self.eye.y, self.eye.zoom) = (w.w as i64 / 2, w.h as i64 / 2, if self.rule == LIFE { 1 } else { CROWDED });
            self.eye.y -= self.eye.down(LIST / 2);
        } else if let Some(b) = self.universe.bounds() {
            self.eye.show(&b, crate::screens::WIDE, SKY - LIST, NEAR - 1);
            self.eye.y -= self.eye.down(LIST / 2);
        }
    }

    /// Is there a list over the upper part of the sky?
    pub fn listed(&self) -> bool { matches!(self.page, Page::Library | Page::Rules | Page::Make | Page::Machines | Page::Puzzles | Page::Hunt) }

    /// Cells made for one size of board, in the middle of the one there is.
    fn centered(&self, p: Pack) -> Pack {
        let b = self.start.board();
        if self.rule.kinds == 2 || b.rule.kinds > 2 || (b.w, b.h) == (WIDE, HIGH) {
            return p;
        }
        p.moved((WIDE - b.w) / 2, (HIGH - b.h) / 2)
    }

    fn begun(&mut self) {
        self.trail.clear();
        self.began_with = self.universe.population();
        self.pulse = Pulse::default();
        self.pulse.push(self.began_with);
        (self.record, self.stuck, self.goal, self.held) = (false, false, None, (0, 0, 0));
        (self.turning, self.turned) = (0, 0);
    }

    /// Under other rules it is mostly the whole that is worth seeing.
    fn usual_follow(&self, endless: bool) -> Follow {
        match () {
            _ if !endless => Follow::Nothing,
            _ if self.rule == LIFE => Follow::Body,
            _ => Follow::Everything,
        }
    }

    /// Something that only the quadtree can hold.
    fn again_tree(&mut self, text: Rc<str>) {
        self.world = 0;
        self.universe.clear();
        self.settle();
        if !self.universe.begin_with(Rc::new(move |room| files::tree(&text, room))) {
            self.too_big();
        }
        self.eye = Eye::default();
        if let Some(b) = self.universe.bounds() {
            self.eye.show(&b, crate::screens::WIDE, SKY, NEAR - 1);
        }
        self.follow = self.usual_follow(true);
        self.begun();
        self.below_the_list();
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
            Start::Drawing(..) | Start::Mine(..) | Start::Own(_) => (n >= 10) as u64,
            Start::World(_) => ramp(8, 0, 60, 1),
            Start::Wired(..) => 1 << (n / 30).min(5),
            Start::Puzzle(..) => 0,
            Start::Famous(i) => match library::get(*i).map(|m| m.fact) {
                None | Some(Fact::Still) => 0,
                Some(Fact::Again(p)) if p < 10 => (n % 2 == 0) as u64,
                Some(Fact::Again(_) | Fact::Flies(..)) => 1,
                Some(Fact::Meets(..)) => ramp(8, 0, 1000, 0),
                Some(_) => ramp(8, 15, 30, 3),
            },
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

    /// The chosen machine lives below the list.
    fn live(&mut self) {
        self.shown = self.shown.saturating_add(1);
        if self.goal.is_none() {
            match Self::pace(&self.start, self.shown) {
                0 => return,
                _ if self.flashes() && self.shown % 2 == 1 => return,
                n if self.flashes() => self.goal = Some((self.universe.age() / 2 / n + 1) * 2 * n),
                n => self.goal = Some((self.universe.age() / n + 1) * n),
            }
        }
        self.work();
        self.stuck = false;
    }

    // ---- sound ------------------------------------------------------------------------

    /// There was no room to begin.
    fn too_big(&mut self) {
        if self.loud {
            self.no_room_for_sound();
            // Not now: the sound still has its memory.
            self.once_more = true;
        } else {
            self.say(TOO_BIG);
        }
    }

    fn no_room_for_sound(&mut self) {
        self.turn_loud(false);
        self.say("Sound off: this takes all the memory there is.");
    }

    fn turn_loud(&mut self, on: bool) {
        // The sound needs memory of its own.
        self.loud = on && self.universe.have(SNUG_ROOM);
        self.due = 0;
        if on && !self.loud {
            self.say("There is too much here for sound as well.");
        }
        if !on {
            self.universe.have(WIDE_ROOM);
        }
    }

    fn open_sound(&mut self) {
        (self.page, self.goal, self.leap) = (Page::Sound, None, None);
        if !self.loud {
            self.turn_loud(true);
        }
    }

    fn sound_key(&mut self, key: Key) {
        let s = &mut self.sound;
        match key {
            Key::Up => s.volume = (s.volume + 1).min(LOUDEST),
            Key::Down => s.volume = s.volume.saturating_sub(1).max(1),
            Key::Right => s.tempo = (s.tempo + 1).min(FASTEST),
            Key::Left => s.tempo = s.tempo.saturating_sub(1).max(1),
            Key::Char(' ' | 'p' | 'P') => return self.turn_loud(!self.loud),
            Key::Char('?') => return self.open_keys(),
            Key::Enter => self.page = Page::Run,
            k if k.is_back() => self.page = Page::Run,
            k => {
                self.eye_key(k);
                return;
            }
        }
        self.say = None;
        if self.page == Page::Sound && self.keep_sound {
            let kept = serde_json::to_vec(&self.sound).is_ok_and(|b| self.shelf.write(SOUND, &b).is_ok());
            if !kept {
                self.trouble("This couldn't be saved.");
            }
        }
    }

    // ---- other rules -----------------------------------------------------------------

    /// Rules on that page: one more than there are is your own.
    pub fn worlds() -> usize { worlds::all().count() + 1 }

    fn lend(&self) -> Lent {
        Lent { start: self.start.clone(), seed: self.seed, world: self.world, age: self.universe.age(), home: self.home, rule: self.rule }
    }

    fn open_rules(&mut self) {
        self.before = (self.page == Page::Run && !self.start_is_blank()).then(|| self.lend());
        if self.before.is_none() && self.with == With::Yours {
            self.with = With::Its;
        }
        (self.lent, self.goal, self.leap) = (None, None, None);
        self.show_rule(Page::Rules);
    }

    /// The chosen rule, alive.
    fn show_rule(&mut self, page: Page) {
        (self.page, self.quiet, self.shown, self.say) = (page, 0, 0, None);
        let world = worlds::get(self.world_at);
        self.seed = self.new_seed();
        self.rule = world.map_or(self.own, |w| w.rule);
        self.world = world.is_none_or(|w| w.edge) as u8;
        self.start = match (self.with, &self.before) {
            (With::Yours, Some(b)) => {
                self.world = if self.rule.kinds > 2 { 1 } else { b.world };
                b.start.clone()
            }
            (With::Its, _) if world.is_some() => Start::World(self.world_at),
            _ => Start::Own(self.rule),
        };
        self.again();
        self.trailing = false;
    }

    fn rules_key(&mut self, key: Key) {
        let n = Self::worlds();
        match key {
            Key::Up => self.world_at = (self.world_at + n - 1) % n,
            Key::Down => self.world_at = (self.world_at + 1) % n,
            Key::Left | Key::Right => {
                let all: &[With] = if self.before.is_some() { &[With::Its, With::Soup, With::Yours] } else { &[With::Its, With::Soup] };
                let at = all.iter().position(|w| *w == self.with).unwrap_or(0);
                self.with = all[(at + if key == Key::Left { all.len() - 1 } else { 1 }) % all.len()];
            }
            Key::Char('r' | 'R') => {}
            Key::Enter if self.world_at + 1 == n => return self.show_rule(Page::Make),
            Key::Enter => return self.run_rule(),
            Key::Char('e' | 'E') => {
                // Make your own from this one.
                (self.own, self.world_at) = (self.rule, n - 1);
                return self.own_changed();
            }
            Key::Char('n' | 'N') => return self.turn_night(),
            Key::Char('?') => return self.open_keys(),
            k if k.is_back() => {
                if let Some(b) = self.before.take() {
                    self.page = Page::Run;
                    return self.bring_back(b);
                }
                self.page = Page::Show;
                return self.preview(self.choice);
            }
            _ => return,
        }
        self.show_rule(Page::Rules);
    }

    fn run_rule(&mut self) {
        (self.page, self.home, self.paused, self.speed) = (Page::Run, Page::Rules, false, USUAL);
        self.again();
    }

    /// The first number of neighbors that can be chosen in a row, and the last.
    pub fn digits(row: usize) -> (usize, usize) { [(1, 8), (0, 8), (2, 8)][row.min(2)] }

    fn make_key(&mut self, key: Key) {
        let (row, at) = self.digit;
        let (from, to) = Self::digits(row);
        match key {
            Key::Up | Key::Down => {
                let row = (row + if key == Key::Up { 2 } else { 1 }) % 3;
                let (from, to) = Self::digits(row);
                self.digit = (row, if row == 2 { self.own.kinds as usize } else { at.clamp(from, to) });
                self.quiet = 0;
                return;
            }
            Key::Left | Key::Right => {
                let at = if key == Key::Left { at.max(from + 1) - 1 } else { (at + 1).min(to) };
                (self.digit.1, self.quiet) = (at, 0);
                if row < 2 || at as u8 == self.own.kinds {
                    return;
                }
                self.own.kinds = at as u8;
            }
            Key::Char(' ') if row < 2 => self.turn_digit(row, at),
            Key::Char(d @ '0'..='8') => {
                let d = d as usize - '0' as usize;
                if !(from..=to).contains(&d) {
                    return self.say(if row == 0 { "With none, all the empty sky would light up." } else { "From 2 to 8 kinds." });
                }
                self.digit.1 = d;
                if row == 2 { self.own.kinds = d as u8 } else { self.turn_digit(row, d) }
            }
            Key::Char('r' | 'R') => return self.show_rule(Page::Make),
            Key::Enter => return self.run_rule(),
            Key::Char('n' | 'N') => return self.turn_night(),
            Key::Char('?') => return self.open_keys(),
            k if k.is_back() => return self.show_rule(Page::Rules),
            _ => return,
        }
        self.own_changed();
    }

    /// Keep your own rule, and show what it does.
    fn own_changed(&mut self) {
        self.show_rule(Page::Make);
        if !self.keep_rule {
            self.trouble("Not saved: the rule that is kept can't be read.");
        } else if self.shelf.write(RULE, self.own.text().as_bytes()).is_err() {
            self.trouble("Your rule couldn't be saved.");
        }
    }

    fn turn_digit(&mut self, row: usize, d: usize) {
        let bits = if row == 0 { &mut self.own.born } else { &mut self.own.stays };
        *bits ^= 1 << d;
    }

    // ---- machines made of gliders ---------------------------------------------------

    /// The machine on the board, if it is one.
    pub fn machine(&self) -> Option<&Machine> { if let Start::Wired(_, m) = &self.start { Some(m) } else { None } }

    /// The page of machines, with the chosen one at work.
    fn show_machine(&mut self) {
        (self.page, self.quiet, self.shown, self.say, self.sure) = (Page::Machines, 0, 0, None, false);
        (self.lent, self.leap, self.rule, self.world, self.on) = (None, None, LIFE, 0, 0);
        self.set_machine();
        self.again();
    }

    fn set_machine(&mut self) {
        let m = BUILT.get(self.wired_at).map_or_else(|| self.wires.clone(), |b| b.machine());
        (self.start, self.seed) = (Start::Wired(self.wired_at, Rc::new(m)), self.on as u32);
    }

    fn machines_key(&mut self, key: Key) {
        let n = BUILT.len() + 1;
        match key {
            Key::Up => self.wired_at = (self.wired_at + n - 1) % n,
            Key::Down => self.wired_at = (self.wired_at + 1) % n,
            Key::Enter if self.wired_at + 1 < n || !self.wires.parts.is_empty() => {
                (self.page, self.home, self.paused, self.speed) = (Page::Run, Page::Machines, false, USUAL + 2);
                return self.again();
            }
            Key::Enter | Key::Char('e' | 'E') => return self.take_apart(),
            Key::Char('n' | 'N') => return self.turn_night(),
            Key::Char('?') => return self.open_keys(),
            k if k.is_back() => {
                self.page = Page::Show;
                return self.preview(self.choice);
            }
            _ => return,
        }
        self.show_machine();
    }

    /// The switches that were pressed, now that no glider is in a mouth.
    fn turn_switches(&mut self) {
        let turning = std::mem::take(&mut self.turning);
        let Some(m) = self.machine() else { return };
        let (mut close, mut open) = (Vec::new(), Vec::new());
        for p in m.parts.iter().filter(|p| matches!(p.does, Does::Input(i, _) if turning >> i & 1 == 1)) {
            if p.shoots(self.on) { &mut open } else { &mut close }.extend(p.mouth());
        }
        self.turned = self.universe.age();
        self.goal = None;
        if !self.universe.change(&close, &open) {
            self.on ^= turning;
            self.say(TOO_BIG);
        }
    }

    /// Generations until the answer is there, 0 if it is.
    pub fn answer_in(&self) -> u64 {
        let wait = self.machine().map_or(0, |m| m.settles());
        if self.turning != 0 { wait } else { (self.turned + wait).saturating_sub(self.universe.age()) }
    }

    /// Any machine on the bench. A change makes it yours.
    fn take_apart(&mut self) {
        let Some(m) = self.machine().cloned() else { return };
        if m != self.wires && !self.wires.parts.is_empty() && !std::mem::replace(&mut self.sure, true) {
            return self.say("Your own machine would go. E again does it.");
        }
        (self.sure, self.wires_before) = (false, Vec::new());
        if m != self.wires {
            self.wires_before.push(std::mem::take(&mut self.wires));
        }
        self.wires = m;
        self.hand = self.wires.parts.first().map_or((0, 0), |p| (p.x, p.y));
        self.on_the_bench();
    }

    fn on_the_bench(&mut self) {
        let eye = self.eye;
        let first = self.page != Page::Bench;
        (self.page, self.wired_at, self.on) = (Page::Bench, BUILT.len(), 0);
        self.set_machine();
        self.again();
        (self.paused, self.follow, self.trailing) = (true, Follow::Nothing, false);
        self.eye = if first { Eye { x: 0, y: 0, zoom: 0 } } else { eye };
        self.keep_hand_in();
    }

    /// The camera follows the hand.
    fn keep_hand_in(&mut self) {
        let (x, y) = ((self.hand.0 * STEP) as i64, (self.hand.1 * STEP) as i64);
        let (wide, high) = (self.eye.down(crate::screens::WIDE / 2 - 40), self.eye.down(SKY / 2 - 40));
        self.eye.x = self.eye.x.clamp(x - wide, x + wide);
        self.eye.y = self.eye.y.clamp(y - high, y + high);
    }

    /// The part under the hand.
    pub fn part(&self) -> Option<usize> { self.wires.parts.iter().position(|p| (p.x, p.y) == self.hand) }

    fn put_part(&mut self, kind: Does) {
        let at = self.part();
        let old = at.map(|i| self.wires.parts[i]);
        let kind = match (old.map(|p| p.does), kind) {
            (Some(Does::Input(a, not)), Does::Input(b, _)) if a == b => Does::Input(a, !not),
            _ => kind,
        };
        let part = Part { does: kind, way: old.map_or(self.way, |p| p.way), x: self.hand.0, y: self.hand.1 };
        self.change_wires(at, Some(part));
    }

    /// Take one away, and put another. If there is no room nothing changes.
    fn change_wires(&mut self, away: Option<usize>, part: Option<Part>) {
        let mut next = self.wires.clone();
        if let Some(i) = away {
            next.parts.remove(i);
        }
        if let Some(p) = part {
            if !next.fits(&p) {
                return self.say(if next.parts.len() >= PARTS { "That is as many parts as there can be." } else { "Too close to another part. Move a step away." });
            }
            next.parts.push(p);
        }
        self.wires_before.push(std::mem::replace(&mut self.wires, next));
        if self.wires_before.len() > UNDO {
            self.wires_before.remove(0);
        }
        self.wires_changed();
    }

    fn wires_changed(&mut self) {
        self.on_the_bench();
        let text = self.wires.text();
        if !self.keep_wires {
            self.trouble("Not saved: the machine that is kept can't be read.");
        } else if self.shelf.write(MACHINE, text.as_bytes()).is_err() {
            self.trouble("Your machine couldn't be saved.");
        } else if let Some(i) = self.part().filter(|i| self.wires.runs_into(*i)) {
            let s = if self.wires.parts[i].is_gun() { "Its gliders run into another part." } else { "Gliders run into it from the side." };
            self.say(s);
        }
    }

    fn bench_key(&mut self, key: Key) {
        self.say = None;
        let (x, y) = self.hand;
        let mut to = |x: i32, y: i32| {
            self.hand = (x.clamp(-FAR, FAR), y.clamp(-FAR, FAR));
            self.keep_hand_in();
        };
        match key {
            Key::Left => to(x - 1, y),
            Key::Right => to(x + 1, y),
            Key::Up => to(x, y - 1),
            Key::Down => to(x, y + 1),
            Key::Char('g' | 'G') => self.put_part(Does::Gun),
            Key::Char(c @ ('a'..='c' | 'A'..='C')) => self.put_part(Does::Input(c.to_ascii_lowercase() as u8 - b'a', false)),
            Key::Char('o' | 'O') => self.put_part(Does::Eater),
            Key::Char('l' | 'L') => self.put_part(Does::Lamp),
            Key::Char('t' | 'T' | ' ') => match self.part() {
                Some(i) => {
                    let p = self.wires.parts[i];
                    self.way = p.way.next();
                    self.change_wires(Some(i), Some(Part { way: self.way, ..p }));
                }
                None => self.way = self.way.next(),
            },
            Key::Char('d' | 'D' | '0') => match self.part() {
                Some(i) => self.change_wires(Some(i), None),
                None => self.say("Nothing here to take away."),
            },
            Key::Char('u' | 'U') => match self.wires_before.pop() {
                Some(m) => {
                    self.wires = m;
                    self.wires_changed();
                }
                None => self.say("Nothing to undo."),
            },
            Key::Char('z' | 'Z') => {
                self.eye.zoom = (self.eye.zoom + 1).min(2);
                self.keep_hand_in();
            }
            Key::Char('x' | 'X') => {
                self.eye.zoom = (self.eye.zoom - 1).max(-1);
                self.keep_hand_in();
            }
            Key::Char('n' | 'N') => self.turn_night(),
            Key::Char('?') => self.open_keys(),
            Key::Enter if self.wires.parts.is_empty() => self.say("Put a gun first: G."),
            Key::Enter => {
                (self.page, self.home, self.paused, self.speed) = (Page::Run, Page::Machines, false, USUAL + 2);
                self.again();
            }
            k if k.is_back() => self.show_machine(),
            _ => {}
        }
    }

    // ---- the library --------------------------------------------------------------

    fn open_library(&mut self) {
        self.find.clear();
        self.at = 0;
        self.search();
    }

    /// Look again, and show what is chosen.
    fn search(&mut self) {
        (self.page, self.quiet, self.sure) = (Page::Library, 0, false);
        let mine = self.mine.all.iter().rev().filter(|o| library::name_fits(&o.name, &self.find)).map(|o| Pick::Mine(o.id));
        self.hits = mine.chain(library::find(&self.find).into_iter().map(Pick::Famous)).collect();
        self.at = self.at.min(self.hits.len().saturating_sub(1));
        self.choose();
    }

    fn choose(&mut self) {
        self.lent = None;
        (self.shown, self.say, self.world, self.goal) = (0, None, 0, None);
        let start = match self.hits.get(self.at) {
            None => Some(Start::Drawing(Pack::default(), rle::BOARD)),
            Some(Pick::Famous(i)) => Some(Start::Famous(*i as usize)),
            Some(Pick::Mine(id)) => self.fetch(*id),
        };
        match start {
            Some(s) => {
                self.start = s;
                self.rule = self.start.board().rule;
                self.again();
            }
            None => {
                (self.start, self.rule) = (Start::Drawing(Pack::default(), rle::BOARD), LIFE);
                self.again();
                self.say("This one can't be read. It is left as it is.");
            }
        }
    }

    /// The name of something in the list, and a word about it.
    pub fn pick(&self, p: Pick) -> (&str, String) {
        match p {
            Pick::Famous(i) => library::get(i as usize).map_or(("", String::new()), |m| (m.name, m.fact.short())),
            Pick::Mine(id) => (self.mine.all.iter().find(|o| o.id == id).map_or("", |o| &o.name), "yours".into()),
        }
    }

    fn library_key(&mut self, key: Key) {
        self.quiet = 0;
        let (n, sure) = (self.hits.len(), std::mem::take(&mut self.sure));
        let at = self.at;
        let to = |d: &mut Self, at: usize| {
            d.at = at;
            d.choose();
        };
        match key {
            _ if n == 0 && matches!(key, Key::Up | Key::Down | Key::Left | Key::Right | Key::Enter | Key::F(1 | 2)) => {}
            Key::Up => to(self, (at + n - 1) % n),
            Key::Down => to(self, (at + 1) % n),
            Key::Left => to(self, at.saturating_sub(ROWS)),
            Key::Right => to(self, (at + ROWS).min(n - 1)),
            Key::Enter => {
                self.home = Page::Library;
                (self.page, self.paused, self.speed) = (Page::Run, false, USUAL);
                let say = self.say.take();
                self.again();
                self.say = self.say.take().or(say);
            }
            Key::F(1) => self.open_door(),
            Key::F(2) => match self.hits[self.at] {
                Pick::Famous(_) => self.say("This one stays. Only your own can be thrown away."),
                Pick::Mine(id) if sure => self.throw_away(id),
                Pick::Mine(_) => self.sure = true,
            },
            Key::Backspace if !self.find.is_empty() => {
                self.find.pop();
                self.search();
            }
            k if k.is_back() => {
                self.page = Page::Show;
                self.preview(self.choice);
            }
            Key::Char(c) if (c.is_ascii_graphic() || c == ' ') && self.find.len() < LETTERS => {
                self.find.push(c);
                self.at = 0;
                self.search();
            }
            _ => {}
        }
    }

    // ---- the microscope --------------------------------------------------------------

    fn open_scope(&mut self) {
        if self.rule.kinds > 2 {
            (self.goal, self.leap) = (None, None);
            return self.say("The microscope is for worlds in which nothing fades.");
        }
        (self.goal, self.paused, self.leap) = (None, true, None);
        let walls = self.walls().map(|w| (w.w as i64, w.h as i64));
        let all = if self.universe.small() { self.universe.pack() } else { None };
        let census = match all {
            Some(p) => Some(Census::of(p, None, walls)),
            None => {
                let b = self.eye.cells(crate::screens::WIDE, SKY);
                let wide = Bounds { x0: b.x0 - MARGIN, y0: b.y0 - MARGIN, x1: b.x1 + MARGIN, y1: b.y1 + MARGIN };
                self.universe.pack_in(&wide, IN_VIEW).map(|p| Census::of(p, Some(b), walls))
            }
        };
        if census.is_none() {
            return self.say("Too much at once. Go closer with Z, and try again.");
        }
        (self.census, self.kind, self.one, self.page) = (census.map(|c| c.by(self.rule)), 0, None, Page::Scope);
        self.eye_before = (self.eye, self.follow);
    }

    /// All of the chosen kind, or the chosen one, in the sky below the list.
    fn see_kind(&mut self) {
        let Some(c) = &self.census else { return };
        let mine = c.things.iter().filter(|t| t.kind as usize == self.kind);
        let show = |t: &crate::census::Thing| Bounds { x0: t.x, y0: t.y, x1: t.x + t.w as i64 - 1, y1: t.y + t.h as i64 - 1 };
        let (b, most) = match self.one.and_then(|i| c.things.get(i)) {
            // With what is around it.
            Some(t) => {
                let b = show(t);
                (Some(Bounds { x0: b.x0 - 6, y0: b.y0 - 6, x1: b.x1 + 6, y1: b.y1 + 6 }), NEAR - 1)
            }
            None => (mine.map(show).reduce(Bounds::with), 4),
        };
        if let Some(b) = b {
            self.eye.show(&b, crate::screens::WIDE, SKY - LIST, most);
            self.eye.y -= self.eye.down(LIST / 2);
        }
        self.follow = Follow::Nothing;
    }

    fn scope_key(&mut self, key: Key) {
        self.say = None;
        let Some(c) = &self.census else { return self.page = Page::Run };
        let n = c.kinds.len();
        if key.is_back() || matches!(key, Key::Char('i' | 'I')) {
            (self.census, self.page) = (None, Page::Run);
            (self.eye, self.follow) = self.eye_before;
            return;
        }
        if key == Key::Char('?') {
            return self.open_keys();
        }
        if !c.done || n == 0 {
            if matches!(key, Key::Char('n' | 'N')) {
                self.turn_night();
            }
            return;
        }
        match key {
            Key::Up | Key::Down => {
                self.kind = (self.kind + if key == Key::Up { n - 1 } else { 1 }) % n;
                self.one = None;
                self.see_kind();
            }
            Key::Left | Key::Right => {
                let of: Vec<usize> = (0..c.things.len()).filter(|&i| c.things[i].kind as usize == self.kind).collect();
                let at = self.one.and_then(|o| of.iter().position(|i| *i == o));
                let next = match (at, key) {
                    (None, Key::Right) => 0,
                    (None, _) => of.len().saturating_sub(1),
                    (Some(a), Key::Right) => (a + 1) % of.len(),
                    (Some(a), _) => (a + of.len() - 1) % of.len(),
                };
                self.one = of.get(next).copied();
                self.see_kind();
            }
            Key::Enter => self.take_out(),
            Key::Char('f' | 'F') => {
                self.one = None;
                self.see_kind();
            }
            _ => drop(self.eye_key(key)),
        }
    }

    /// The chosen thing alone in a universe of its own.
    fn take_out(&mut self) {
        let Some(c) = &mut self.census else { return };
        let Some(i) = self.one.or_else(|| c.things.iter().position(|t| t.kind as usize == self.kind)) else { return };
        let (cells, kind) = (c.cells_of(i), c.kinds[self.kind]);
        if cells.is_empty() {
            return self.say("This one is too big to take out.");
        }
        let (w, h) = (c.things[i].w as i32, c.things[i].h as i32);
        let p = Pack::from_cells(cells).moved(-w / 2, -h / 2);
        let name = kind.name.and_then(|n| library::get(n as usize)).map_or("One alone", |m| m.name);
        self.census = None;
        // From something taken out, the way back leads to where all began.
        if self.lent.is_none() {
            self.lent = Some(self.lend());
        }
        (self.start, self.world) = (Start::Mine(name.into(), What::Cells(p, Board { rule: self.rule, ..rle::BOARD })), 0);
        (self.page, self.paused, self.speed) = (Page::Run, false, USUAL);
        self.again();
        self.say("Alone. Backspace goes back to where it was.");
    }

    /// Back from something taken out: the same board, at the same generation.
    fn give_back(&mut self) {
        if let Some(l) = self.lent.take() {
            self.bring_back(l);
        }
    }

    fn bring_back(&mut self, l: Lent) {
        (self.start, self.seed, self.world, self.home, self.rule) = (l.start, l.seed, l.world, l.home, l.rule);
        self.again();
        self.go_to(l.age);
    }

    // ---- your own shelf -------------------------------------------------------------

    fn own_key(id: u32) -> String { format!("{MINE}-{id}") }

    fn fetch(&self, id: u32) -> Option<Start> {
        let own = self.mine.all.iter().find(|o| o.id == id)?;
        let bytes = self.shelf.read(&Self::own_key(id)).ok()??;
        let what = if own.tree {
            files::read(&bytes).ok()?.what
        } else {
            let (p, b) = rle::read_drawing(std::str::from_utf8(&bytes).ok()?)?;
            What::Cells(p, b)
        };
        Some(Start::Mine(own.name.as_str().into(), what))
    }

    /// Put something on the shelf. The list is written last: if anything fails before,
    /// all that was there is still there. Err: why not.
    fn put(&mut self, name: &str, tree: bool, text: &str) -> Result<String, &'static str> {
        if !self.keep_mine {
            return Err("Not kept: there is a shelf here that this version can't read.");
        }
        if self.mine.all.len() >= SHELF {
            return Err("Not kept: your shelf is full. F2 in the library throws away.");
        }
        let taken = |n: &str| self.mine.all.iter().any(|o| o.name == n);
        let name = match name.trim() {
            "" => "No name",
            n => n,
        };
        // A second one of the same name gets a number.
        let name = std::iter::once(name.to_string()).chain((2..).map(|i| format!("{name} {i}"))).find(|n| !taken(n)).unwrap_or_default();
        let mut mine = self.mine.clone();
        let id = mine.next;
        mine.next += 1;
        mine.all.push(Own { id, name: name.clone(), tree });
        let kept = self.shelf.write(&Self::own_key(id), text.as_bytes()).is_ok() && self.keep_list(&mine);
        if !kept {
            self.shelf.remove(&Self::own_key(id)).ok();
            return Err("It couldn't be kept.");
        }
        self.mine = mine;
        Ok(name)
    }

    fn keep_list(&mut self, mine: &Mine) -> bool { serde_json::to_vec(mine).is_ok_and(|b| self.shelf.write(MINE, &b).is_ok()) }

    fn throw_away(&mut self, id: u32) {
        let mut mine = self.mine.clone();
        mine.all.retain(|o| o.id != id);
        if !self.keep_list(&mine) {
            return self.say("It couldn't be thrown away.");
        }
        self.mine = mine;
        self.shelf.remove(&Self::own_key(id)).ok();
        self.search();
    }

    /// A name for what is on the screen now.
    fn name_key(&mut self, key: Key) {
        match key {
            Key::Enter => {
                self.page = Page::Run;
                let name = std::mem::take(&mut self.name);
                let said = match self.universe.pack().map(|p| rle::drawing(&p, self.board())) {
                    Some(t) if t.len() <= files::LONGEST => self.put(&name, false, &t),
                    _ => match self.sheet(Kind::Macrocell, &name, files::LONGEST) {
                        Some(t) => self.put(&name, true, &t),
                        None => Err("Not kept: it is too big for one file."),
                    },
                };
                self.say(match said {
                    Ok(n) => format!("Kept: {n}. M finds it again."),
                    Err(e) => e.into(),
                });
            }
            Key::Backspace if !self.name.is_empty() => drop(self.name.pop()),
            k if k.is_back() => self.page = Page::Run,
            Key::Char(c) if (c.is_ascii_graphic() || c == ' ') && self.name.len() < LETTERS => self.name.push(c),
            _ => {}
        }
    }

    // ---- files ------------------------------------------------------------------------

    /// What there is now as a file, if it fits in `room` bytes.
    fn sheet(&mut self, kind: Kind, name: &str, room: usize) -> Option<String> {
        let age = self.universe.age();
        if kind == Kind::Macrocell {
            self.universe.forget();
            return self.universe.with_tree(|h| files::sheet(room, |out| files::write_tree(name, age, h, out)))?;
        }
        let p = self.universe.pack()?;
        files::sheet(room, |out| files::write_cells(kind, name, age, &p, self.rule, out))
    }

    /// Open a pattern file, whatever kind it is, and keep it on your shelf. Err: what
    /// is wrong with it, and then nothing has changed.
    pub fn give(&mut self, file: Vec<u8>) -> Result<(), String> {
        // The past would take the memory that this needs, and so would the sound.
        self.universe.forget();
        self.turn_loud(false);
        let found = files::read(&file)?;
        drop(file);
        if self.page == Page::Draw {
            self.close_editor();
        }
        let name = if found.name.is_empty() { "From a file".to_string() } else { found.name };
        self.lent = None;
        let before = std::mem::replace(&mut self.start, Start::Mine(name.as_str().into(), found.what));
        (self.world, self.say) = (0, None);
        let rule = std::mem::replace(&mut self.rule, self.start.board().rule);
        self.again();
        if self.universe.is_empty() {
            (self.start, self.rule) = (before, rule);
            self.again();
            return Err(TOO_BIG.into());
        }
        let kept = match self.start.clone() {
            Start::Mine(_, What::Tree(t)) => self.put(&name, true, &t),
            Start::Mine(_, What::Cells(p, b)) => match rle::drawing(&p, b) {
                t if t.len() <= files::LONGEST => self.put(&name, false, &t),
                _ => Err("Opened, but not kept: it is too big for that."),
            },
            _ => return Ok(()),
        };
        self.find.clear();
        (self.page, self.home, self.paused, self.speed, self.at) = (Page::Run, Page::Library, false, USUAL, 0);
        match kept {
            Ok(n) => {
                if let Start::Mine(name, _) = &mut self.start {
                    *name = n.as_str().into();
                }
                self.say(format!("{n} is on your shelf now."));
            }
            Err(e) => self.say(e),
        }
        Ok(())
    }

    fn open_door(&mut self) {
        (self.behind, self.page) = (self.page, Page::Door);
        (self.goal, self.leap, self.paused, self.door, self.visited) = (None, None, true, None, false);
    }

    /// What somebody at the door can take home. It all has to fit in memory together.
    /// Err: why not.
    pub fn goods(&mut self) -> Result<Goods, String> {
        if !self.universe.rest() {
            return Err("There is too much here. Go back to when it was smaller.".into());
        }
        let name = self.start.name().to_string();
        let mut room = files::LONGEST;
        let mut all = Vec::new();
        for kind in Kind::ALL {
            if let Some(t) = self.sheet(kind, &name, room) {
                room -= t.len();
                all.push((kind, t));
            }
        }
        Ok(Goods { name, files: all })
    }

    // ---- the opening page's keys ----------------------------------------------------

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
                    self.home = Page::Show;
                    (self.page, self.paused, self.speed) = (Page::Run, false, USUAL);
                    self.again();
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
            Key::Char('m' | 'M' | '/') => self.open_library(),
            Key::Char('u' | 'U') => self.open_rules(),
            Key::Char('k' | 'K') => self.show_machine(),
            Key::Char('q' | 'Q') => self.show_puzzle(),
            Key::Char('h' | 'H') => self.open_hunt(),
            Key::Char('c' | 'C') => self.open_programs(),
            Key::Char('i' | 'I') if !self.start_is_blank() => {
                self.home = Page::Show;
                (self.page, self.goal, self.speed) = (Page::Run, None, USUAL);
                self.open_scope();
            }
            Key::Char('p' | 'P') if !self.start_is_blank() => {
                self.home = Page::Show;
                (self.page, self.goal, self.speed, self.paused) = (Page::Run, None, USUAL, false);
                self.open_sound();
            }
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
        self.trouble = None;
        let action = self.key(key);
        if let Some(t) = self.trouble.take() {
            self.say(t);
        }
        action
    }

    fn key(&mut self, key: Key) -> Action {
        match self.page {
            Page::Show => return self.show_key(key),
            Page::Run => self.run_key(key),
            Page::Draw => self.draw_key(key),
            Page::Leap => self.leap_key(key),
            Page::Library => self.library_key(key),
            Page::Name => self.name_key(key),
            Page::Door => {
                if key.is_back() || key == Key::Enter {
                    (self.page, self.door) = (self.behind, None);
                }
            }
            Page::Scope => self.scope_key(key),
            Page::Rules => self.rules_key(key),
            Page::Make => self.make_key(key),
            Page::Sound => self.sound_key(key),
            Page::Machines => self.machines_key(key),
            Page::Bench => self.bench_key(key),
            Page::Puzzles => self.puzzles_key(key),
            Page::Place => self.place_key(key),
            Page::Hunt => self.hunt_key(key),
            Page::Programs => self.programs_key(key),
            Page::Compute => self.compute_key(key),
            Page::Type => self.type_key(key),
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
        if let (Some(m), Key::Char(c @ ('a'..='c' | 'A'..='C'))) = (self.machine(), key) {
            let i = c.to_ascii_lowercase() as u8 - b'a';
            if m.inputs() >> i & 1 == 0 {
                return self.say(format!("This machine has no switch {}.", c.to_ascii_uppercase()));
            }
            // The cells follow at the right moment.
            (self.on, self.turning) = (self.on ^ 1 << i, self.turning ^ 1 << i);
            (self.seed, self.goal, self.paused) = (self.on as u32, None, self.stuck);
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
            Key::Char('w' | 'W') if self.machine().is_some() => self.say("A machine needs a world without edges."),
            Key::Char('w' | 'W') if self.trial().is_some() => self.say("This puzzle is for a world without edges."),
            Key::Char('w' | 'W') => {
                self.world = (self.world + 1) % 5;
                self.again();
                self.say(match self.world {
                    0 if matches!(self.start, Start::Mine(_, What::Tree(_))) => "This one has no edges. Started again.",
                    0 => "No edges. Started again.",
                    1 => "The edges touch now. Started again.",
                    2 => "Walls now, dead outside. Started again.",
                    3 => "A ring: left and right touch. Started again.",
                    _ => "Twisted: over the top and back mirrored.",
                });
            }
            Key::Char('l' | 'L') => {
                (self.page, self.goal, self.paused) = (Page::Leap, None, true);
                self.typed = false;
            }
            Key::Char('t' | 'T') => self.trailing = !self.trailing,
            Key::Char('m' | 'M' | '/') => self.open_library(),
            Key::Char('s' | 'S') => {
                (self.goal, self.paused, self.page) = (None, true, Page::Name);
                self.name = self.start.name().chars().take(LETTERS).collect();
            }
            Key::Char('g' | 'G') => self.open_door(),
            Key::Char('p' | 'P') => self.open_sound(),
            Key::Char('i' | 'I') => self.open_scope(),
            Key::Char('u' | 'U') => self.open_rules(),
            Key::Char('k' | 'K') => self.show_machine(),
            Key::Char('q' | 'Q') => self.show_puzzle(),
            Key::Char('h' | 'H') => self.open_hunt(),
            Key::Char('c' | 'C') => self.open_programs(),
            Key::Char('e' | 'E' | 'd' | 'D') if self.trial().is_some() => self.try_it(),
            Key::Char('e' | 'E' | 'd' | 'D') if self.machine().is_some() => self.take_apart(),
            Key::Char('e' | 'E' | 'd' | 'D') => self.open_editor(),
            Key::Char('?') => self.open_keys(),
            k if k.is_back() && self.lent.is_some() => self.give_back(),
            k if k.is_back() => {
                if matches!(self.start, Start::Drawing(..)) {
                    self.choice = Self::entries() - 1;
                }
                if self.home == Page::Library {
                    return self.search();
                }
                if self.home == Page::Rules {
                    return self.show_rule(Page::Rules);
                }
                match self.home {
                    Page::Machines => return self.show_machine(),
                    Page::Puzzles if self.trial().is_some() => return self.try_it(),
                    Page::Puzzles => return self.show_puzzle(),
                    Page::Hunt => return self.open_hunt(),
                    _ => {}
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
            if self.turned > 0 {
                return self.say("Not back past a switch. R begins again.");
            }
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
        // It needs one large piece of memory.
        self.universe.clear();
        self.settle();
        self.universe.begin_with(Rc::new(starts::giant));
        self.eye = Eye { x: starts::COPY, y: starts::COPY, zoom: NEAR - 1 };
        self.follow = Follow::Nothing;
        self.begun();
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
            self.follow = self.usual_follow(self.world == 0);
        }
        self.page = Page::Run;
        self.undo = Vec::new();
    }

    fn keep_drawing(&mut self) {
        (self.edited, self.lent) = (false, None);
        let cells = self.universe.pack().unwrap_or_default();
        let board = self.board();
        let text = rle::drawing(&cells, board);
        self.drawing = Some((cells.clone(), board));
        self.start = Start::Drawing(cells, board);
        if !self.keep_drawing {
            self.trouble("Not saved: there is a drawing here that this version can't read.");
        } else if self.shelf.write(DRAWING, text.as_bytes()).is_err() {
            self.trouble("Your drawing couldn't be saved.");
        }
    }

    /// The board and the rule there is now.
    fn board(&self) -> Board { if self.rule.kinds > 2 { worlds::board(self.rule) } else { Board { rule: self.rule, ..self.start.board() } } }

    /// Another app comes to the front: don't lose what is being drawn.
    pub fn on_background(&mut self) {
        match self.page {
            Page::Hunt => self.keep_hunt_now(),
            Page::Type => self.keep_program(),
            _ => {}
        }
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
            // As fast as it was, with half the pictures.
            Some((1, ms)) if self.flashes() => (2, 2 * ms),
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
        (asked, self.real.filter(|r| asked >= 20 && *r < asked as f64 * 0.9 && !self.paused).map(|r| r as u64))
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
