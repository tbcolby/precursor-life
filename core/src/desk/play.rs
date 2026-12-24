//! Two pages for those who want something to do: puzzles, and the hunt.

use super::*;
use crate::hunt::{Bag, Hunt};
use crate::puzzles::{Puzzle, Want, PUZZLES};

const PUZZLE: &str = "puzzles";
const HUNT: &str = "hunt";
/// Work for the hunt in one tick, in hundreds of instructions. Moving bytes about costs
/// as much again: in the emulator it is a tenth of a second.
const HUNTING: u32 = 40_000;
/// Ticks that a board of the hunt stays on the screen.
const LOOK: u32 = 50;
/// Boards after which the count is kept, if nothing new was found.
const KEEP_EVERY: u64 = 5000;

/// A puzzle that was tried.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tried {
    name: String,
    /// The fewest cells it was solved with. 0: not yet.
    pub cells: u32,
    /// What you put there last.
    mine: Vec<(i32, i32)>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Kept {
    version: u32,
    all: Vec<Tried>,
}

/// All that belongs to the puzzles.
#[derive(Default)]
pub struct Puzzling {
    kept: Kept,
    keep: bool,
    /// The one that is chosen.
    pub at: usize,
    /// Your cells in it.
    pub mine: Vec<(i32, i32)>,
    /// How it went, once that is known. Err: why it isn't solved.
    pub verdict: Option<Result<(), String>>,
    /// How much help there was: a word, or a whole solution.
    pub help: u8,
}

/// All that belongs to the hunt.
pub struct Hunting {
    pub bag: Bag,
    keep: bool,
    /// It takes memory only while its page is open.
    hunt: Option<Hunt>,
    /// 0 is the board it is busy with, then the finds.
    pub at: usize,
    ticks: u32,
    kept_at: u64,
}

impl Puzzling {
    /// Move to the smallest gap in memory.
    pub(super) fn settle(&mut self) { (self.kept, self.mine) = (self.kept.clone(), self.mine.clone()); }
}

fn read<T>(shelf: &impl Shelf, key: &str, ok: impl FnOnce(&[u8]) -> Option<T>, new: impl FnOnce() -> T) -> (T, bool) {
    match shelf.read(key) {
        Ok(None) => (new(), true),
        // What can't be read is left alone.
        Ok(Some(b)) => ok(&b).map_or_else(|| (new(), false), |t| (t, true)),
        Err(Refused) => (new(), false),
    }
}

impl Puzzling {
    pub fn load(shelf: &impl Shelf) -> Self {
        let in_order = |k: &Kept| k.version == 1 && k.all.iter().all(|t| t.mine.len() <= 20);
        let (kept, keep) = read(shelf, PUZZLE, |b| serde_json::from_slice::<Kept>(b).ok().filter(in_order), || Kept { version: 1, all: Vec::new() });
        Self { kept, keep, ..Self::default() }
    }

    pub fn puzzle(&self) -> &'static Puzzle { &PUZZLES[self.at.min(PUZZLES.len() - 1)] }

    pub fn tried(&self, i: usize) -> Option<&Tried> { self.kept.all.iter().find(|t| t.name == PUZZLES[i].name) }

    pub fn solved(&self) -> usize { (0..PUZZLES.len()).filter(|i| self.tried(*i).is_some_and(|t| t.cells > 0)).count() }

    fn entry(&mut self) -> &mut Tried {
        let name = self.puzzle().name;
        let i = self.kept.all.iter().position(|t| t.name == name).unwrap_or_else(|| {
            self.kept.all.push(Tried { name: name.into(), ..Tried::default() });
            self.kept.all.len() - 1
        });
        &mut self.kept.all[i]
    }

    fn cells(&self) -> Pack {
        let given = self.puzzle().given();
        given.with(&Pack::from_cells(self.mine.iter().copied()))
    }
}

impl Hunting {
    pub fn load(shelf: &impl Shelf) -> Self {
        let (bag, keep) = read(shelf, HUNT, Bag::read, || Bag { version: 1, ..Bag::default() });
        Self { kept_at: bag.boards, bag, keep, hunt: None, at: 0, ticks: 0 }
    }
}

impl<S: Shelf> Desk<S> {
    // ---- puzzles ------------------------------------------------------------------------

    /// The puzzle that is on the board, if nothing about its world was changed.
    pub fn trial(&self) -> Option<&'static Puzzle> { if let Start::Puzzle(i, _) = &self.start { PUZZLES.get(*i) } else { None } }

    pub(super) fn show_puzzle(&mut self) {
        let p = &mut self.puzzling;
        p.mine = p.tried(p.at).map(|t| t.mine.clone()).unwrap_or_default();
        let (frame, given, most) = (p.puzzle().frame(), p.puzzle().given(), p.puzzle().most);
        p.mine.retain(|c| (frame.x0..=frame.x1).contains(&(c.0 as i64)) && (frame.y0..=frame.y1).contains(&(c.1 as i64)) && !given.get(c.0, c.1));
        p.mine.truncate(most);
        p.help = 0;
        (self.page, self.say) = (Page::Puzzles, None);
        self.lay_out();
    }

    /// The puzzle as it is at generation 0, standing still.
    fn lay_out(&mut self) {
        (self.lent, self.leap, self.rule, self.world) = (None, None, LIFE, 0);
        self.start = Start::Puzzle(self.puzzling.at, self.puzzling.cells());
        self.again();
        self.paused = true;
        (self.follow, self.trailing) = (Follow::Nothing, false);
        let list = if self.listed() { LIST } else { 0 };
        self.eye.show(&self.puzzling.puzzle().all(), crate::screens::WIDE, SKY - list - 20, NEAR - 1);
        self.eye.y -= self.eye.down(list / 2);
    }

    pub(super) fn puzzles_key(&mut self, key: Key) {
        let n = PUZZLES.len();
        match key {
            Key::Up => self.puzzling.at = (self.puzzling.at + n - 1) % n,
            Key::Down => self.puzzling.at = (self.puzzling.at + 1) % n,
            Key::Enter => return self.try_it(),
            Key::Char('n' | 'N') => return self.turn_night(),
            Key::Char('?') => return self.open_keys(),
            k if k.is_back() => {
                self.page = Page::Show;
                return self.preview(self.choice);
            }
            _ => return,
        }
        self.show_puzzle();
    }

    /// Put cells into the frame.
    pub(super) fn try_it(&mut self) {
        let f = self.puzzling.puzzle().frame();
        if self.page == Page::Puzzles {
            self.cursor = (((f.x0 + f.x1) / 2) as i32, ((f.y0 + f.y1) / 2) as i32);
        }
        (self.page, self.say) = (Page::Place, None);
        self.lay_out();
    }

    pub(super) fn place_key(&mut self, key: Key) {
        self.say = None;
        let ((x, y), f) = (self.cursor, self.puzzling.puzzle().frame());
        let mut to = |x: i32, y: i32| self.cursor = (x.clamp(f.x0 as i32, f.x1 as i32), y.clamp(f.y0 as i32, f.y1 as i32));
        match key {
            Key::Left => to(x - 1, y),
            Key::Right => to(x + 1, y),
            Key::Up => to(x, y - 1),
            Key::Down => to(x, y + 1),
            Key::Enter | Key::Char(' ') => self.place_cell(),
            Key::Char('c' | 'C') => {
                self.puzzling.mine.clear();
                self.placed();
            }
            Key::Char('h' | 'H') => {
                self.puzzling.help = 1;
                self.say(self.puzzling.puzzle().hint);
                self.say.iter_mut().for_each(|s| s.1 = SAY * 4);
            }
            Key::Char('s' | 'S') if self.puzzling.help > 0 => {
                (self.puzzling.help, self.puzzling.mine) = (2, self.puzzling.puzzle().way());
                self.lay_out();
                self.say("One way to do it. F1 runs it.");
            }
            Key::Char('n' | 'N') => self.turn_night(),
            Key::Char('?') => self.open_keys(),
            Key::F(1) | Key::Char('r' | 'R') => self.run_puzzle(),
            k if k.is_back() => {
                self.keep_puzzles();
                self.show_puzzle();
            }
            _ => {}
        }
    }

    fn place_cell(&mut self) {
        let (at, puzzle) = (self.cursor, self.puzzling.puzzle());
        if let Some(i) = self.puzzling.mine.iter().position(|c| *c == at) {
            self.puzzling.mine.remove(i);
        } else if puzzle.given().get(at.0, at.1) {
            return self.say("This one belongs to the puzzle. It stays.");
        } else if self.puzzling.mine.len() >= puzzle.most {
            return self.say(match puzzle.most {
                1 => "Only one cell. Enter on it takes it away again.".into(),
                n => format!("Only {n} cells. Enter on one takes it away."),
            });
        } else {
            self.puzzling.mine.push(at);
        }
        self.placed();
    }

    fn placed(&mut self) {
        // From here on it is your own work again.
        self.puzzling.help = self.puzzling.help.min(1);
        self.start = Start::Puzzle(self.puzzling.at, self.puzzling.cells());
        let cells = self.start.cells(0);
        if !self.universe.replace(&cells) {
            self.say(TOO_BIG);
        }
    }

    fn run_puzzle(&mut self) {
        if self.puzzling.mine.is_empty() {
            return self.say("Put a cell first: Enter.");
        }
        self.keep_puzzles();
        (self.page, self.home, self.speed) = (Page::Run, Page::Puzzles, self.puzzling.puzzle().speed - 1);
        self.again();
        self.paused = false;
        // Close enough to see it, and far enough for what comes of it.
        self.eye.show(&self.puzzling.puzzle().all(), crate::screens::WIDE, SKY - 60, 4);
        if !matches!(self.puzzling.puzzle().want, Want::Lasts(_)) {
            self.follow = Follow::Nothing;
        }
    }

    fn keep_puzzles(&mut self) {
        let mine = self.puzzling.mine.clone();
        // What was only shown isn't yours.
        if self.puzzling.help < 2 && self.puzzling.entry().mine != mine {
            self.puzzling.entry().mine = mine;
            self.write_puzzles();
        }
    }

    fn write_puzzles(&mut self) {
        if !self.puzzling.keep {
            return self.trouble("Not saved: the puzzles that are kept can't be read.");
        }
        if !serde_json::to_vec(&self.puzzling.kept).is_ok_and(|b| self.shelf.write(PUZZLE, &b).is_ok()) {
            self.trouble("That couldn't be saved.");
        }
    }

    /// Never past the moment at which a puzzle is judged.
    pub(super) fn stop_before(&self, to: u64) -> u64 {
        match self.trial().filter(|_| self.puzzling.verdict.is_none()).and_then(|p| p.judged_at()) {
            Some(at) if self.universe.age() < at => to.min(at),
            _ => to,
        }
    }

    /// Is it decided?
    pub(super) fn judge(&mut self) {
        let Some(p) = self.trial().filter(|_| self.puzzling.verdict.is_none() && self.page == Page::Run) else { return };
        let age = self.universe.age();
        let mut v = p.ended(age, self.universe.outcome());
        if v.is_none() && p.judged_at() == Some(age) {
            let now = self.universe.pack();
            v = Some(now.map_or(Err("It is too large.".into()), |now| p.judge(&self.puzzling.mine, &now).map_err(String::from)));
        }
        let Some(v) = v else { return };
        if v.is_ok() && self.puzzling.help < 2 {
            let n = self.puzzling.mine.len() as u32;
            let e = self.puzzling.entry();
            if e.cells == 0 || n < e.cells {
                e.cells = n;
                self.write_puzzles();
            }
        }
        (self.puzzling.verdict, self.paused, self.goal, self.leap) = (Some(v), true, None, None);
    }

    // ---- the hunt -------------------------------------------------------------------------

    pub(super) fn open_hunt(&mut self) {
        (self.page, self.goal, self.leap, self.say, self.lent) = (Page::Hunt, None, None, None, None);
        if self.loud {
            self.turn_loud(false);
        }
        if self.hunting.hunt.is_none() {
            // The last board isn't needed, but its memory is.
            self.universe.begin(Pack::default(), None);
            self.hunting.hunt = Some(Hunt::new(self.new_seed()));
        }
        self.show_find();
    }

    /// The board it is busy with, or the chosen find.
    fn show_find(&mut self) {
        let h = &mut self.hunting;
        (h.at, h.ticks) = (h.at.min(h.bag.finds.len()), 0);
        let (name, cells) = match h.at.checked_sub(1).and_then(|i| h.bag.finds.get(i)) {
            Some(f) => (f.name().and_then(library::get).map_or("No name here", |m| m.name), f.pack()),
            None => ("On the table", Pack::from_cells(crate::hunt::board(h.hunt.as_ref().map_or(0, |h| h.seed())))),
        };
        (self.rule, self.world) = (LIFE, 0);
        self.start = Start::Mine(name.into(), What::Cells(cells, rle::BOARD));
        self.again();
        self.trailing = false;
        self.follow = Follow::Nothing;
    }

    /// Is something on the board that the hunt has found?
    pub fn from_the_hunt(&self) -> bool { self.home == Page::Hunt && self.lent.is_none() && matches!(self.start, Start::Mine(..)) }

    /// One tick of it.
    pub(super) fn hunt(&mut self) {
        let h = &mut self.hunting;
        let Some(hunt) = &mut h.hunt else { return };
        h.ticks += 1;
        let chosen = h.at.checked_sub(1).and_then(|i| h.bag.finds.get(i)).cloned();
        let new = hunt.work(&mut h.bag, HUNTING);
        if let Some(c) = chosen {
            // The list may have moved.
            h.at = h.bag.finds.iter().position(|f| f.first == c.first && f.fact() == c.fact()).map_or(0, |i| i + 1);
        }
        let again = h.at == 0 && h.ticks >= LOOK;
        if new || h.bag.boards >= h.kept_at + KEEP_EVERY {
            self.keep_hunt();
        }
        if again {
            self.show_find();
        } else if self.goal.is_none() {
            self.goal = Some(self.universe.age() + 1);
        }
        self.work();
        self.stuck = false;
    }

    fn keep_hunt(&mut self) {
        let h = &mut self.hunting;
        h.bag.sort();
        h.kept_at = h.bag.boards;
        if !h.keep {
            return self.trouble("Not saved: the finds that are kept can't be read.");
        }
        if !serde_json::to_vec(&h.bag).is_ok_and(|b| self.shelf.write(HUNT, &b).is_ok()) {
            self.trouble("The finds couldn't be saved.");
        }
    }

    /// Before another app comes to the front.
    pub(super) fn keep_hunt_now(&mut self) {
        if self.hunting.bag.boards > self.hunting.kept_at {
            self.keep_hunt();
        }
    }

    /// It stops when nobody has its page open.
    pub(super) fn stop_hunt(&mut self) {
        if self.hunting.hunt.take().is_some() && self.hunting.bag.boards > self.hunting.kept_at {
            self.keep_hunt();
        }
    }

    pub(super) fn hunt_key(&mut self, key: Key) {
        let n = self.hunting.bag.finds.len() + 1;
        self.say = None;
        match key {
            Key::Up => self.hunting.at = (self.hunting.at + n - 1) % n,
            Key::Down => self.hunting.at = (self.hunting.at + 1) % n,
            Key::Enter => {
                self.stop_hunt();
                (self.page, self.home, self.paused, self.speed) = (Page::Run, Page::Hunt, false, USUAL);
                return self.again();
            }
            Key::Char('n' | 'N') => return self.turn_night(),
            Key::Char('?') => return self.open_keys(),
            k if k.is_back() => {
                self.stop_hunt();
                self.page = Page::Show;
                return self.preview(self.choice);
            }
            _ => return,
        }
        self.show_find();
    }
}
