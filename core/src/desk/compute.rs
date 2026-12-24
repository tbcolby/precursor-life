//! The pages of the computer made of cells: programs to choose from, one at work, and
//! the place to type your own.

use super::*;
use crate::computer::Computer;
use crate::program::{Program, Wrong, LETTERS as LONG, LINES, SAMPLES};
use crate::wire;

const PROGRAM: &str = "program";
/// Generations in a picture. Digits 1 to 9 choose.
const PACE: [u32; 9] = [1, 2, 6, 21, 42, 147, 588, 1176, 2352];
const FAST: usize = 7;
/// What a generation costs, in hundreds of instructions: so much, and more for each electron.
const PLAIN: u32 = 8;
/// Work in one tick, in the same measure.
const MOST: u32 = 70_000;

/// All that belongs to the computer.
pub struct Computing {
    /// The one at work. It takes memory only while a page of it is open.
    pub machine: Option<Computer>,
    /// Which program is chosen; the one after all others is yours.
    pub at: usize,
    pub yours: String,
    keep: bool,
    pub speed: usize,
    /// Pictures since it began: it starts slowly, so that one sees what happens.
    pub shown: u32,
    /// Generations a second as measured: since when, the generation then, and the last result.
    mark: (u64, u64),
    pub real: Option<u64>,
    /// Seen from close: the cell in the middle.
    pub close: Option<(i32, i32)>,
    /// While typing: the row and the place in it.
    pub cursor: (usize, usize),
}

impl Computing {
    pub fn load(shelf: &impl Shelf) -> Self {
        let fits = |t: &String| t.lines().count() <= LINES && t.lines().all(|l| l.chars().count() <= LONG) && t.chars().all(|c| c == '\n' || (' '..='~').contains(&c));
        let (yours, keep) = match shelf.read(PROGRAM) {
            Ok(None) => (String::new(), true),
            Ok(Some(b)) => match String::from_utf8(b).ok().filter(fits) {
                Some(t) => (t, true),
                // Left alone.
                None => (String::new(), false),
            },
            Err(Refused) => (String::new(), false),
        };
        Self { machine: None, at: 0, yours, keep, speed: FAST, shown: 0, mark: (0, 0), real: None, close: None, cursor: (0, 0) }
    }

    pub fn text(&self) -> &str { SAMPLES.get(self.at).map_or(&self.yours, |s| s.text) }

    pub fn name(&self) -> &'static str { SAMPLES.get(self.at).map_or("Your own program", |s| s.name) }

    /// Generations in the next picture.
    fn pace(&self) -> u32 { PACE[self.speed.min((self.shown / 9) as usize)] }

}

impl<S: Shelf> Desk<S> {
    pub(super) fn open_programs(&mut self) {
        (self.goal, self.leap, self.lent) = (None, None, None);
        // The computer needs memory, and has a sky of its own.
        if self.loud {
            self.turn_loud(false);
        }
        self.start = Start::Drawing(Pack::default(), rle::BOARD);
        self.universe.begin(Pack::default(), None);
        self.show_program();
    }

    fn show_program(&mut self) {
        (self.page, self.quiet, self.say) = (Page::Programs, 0, None);
        self.switch_on();
    }

    /// The chosen program from its beginning.
    fn switch_on(&mut self) {
        let c = &mut self.computing;
        // Never two of them.
        c.machine = None;
        c.machine = Program::read(c.text()).ok().map(Computer::new);
        (c.shown, c.close, c.mark, c.real) = (0, None, (self.now, 0), None);
        self.paused = false;
    }

    pub(super) fn compute(&mut self) {
        let c = &mut self.computing;
        let (pace, Some(m)) = (c.pace(), &mut c.machine) else { return };
        c.shown = c.shown.saturating_add(1);
        let mut work = 0;
        for _ in 0..pace {
            m.step();
            work += PLAIN + m.board.electrons() as u32;
            if work > MOST {
                break;
            }
        }
        let (ms, age) = (self.now.saturating_sub(c.mark.0), m.board.age);
        if ms >= 2000 {
            c.real = Some((age - c.mark.1) * 1000 / ms);
            c.mark = (self.now, age);
        }
        if m.over() && self.page == Page::Compute {
            self.paused = true;
        }
    }

    pub(super) fn programs_key(&mut self, key: Key) {
        let n = SAMPLES.len() + 1;
        let at = &mut self.computing.at;
        match key {
            Key::Up => *at = (*at + n - 1) % n,
            Key::Down => *at = (*at + 1) % n,
            Key::Enter if self.computing.machine.is_some() => {
                self.page = Page::Compute;
                return self.switch_on();
            }
            Key::Enter | Key::Char('e' | 'E') => return self.type_it(),
            Key::Char('n' | 'N') => return self.turn_night(),
            k if k.is_back() => {
                self.computing.machine = None;
                self.page = Page::Show;
                return self.preview(self.choice);
            }
            _ => return,
        }
        self.show_program();
    }

    pub(super) fn compute_key(&mut self, key: Key) {
        self.say = None;
        let c = &mut self.computing;
        let over = c.machine.as_ref().is_some_and(|m| m.over());
        let mut shift = |dx: i32, dy: i32| {
            if let Some((x, y)) = &mut c.close {
                (*x, *y) = ((*x + 12 * dx).clamp(30, wire::WIDE - 30), (*y + 12 * dy).clamp(30, wire::HIGH - 30));
            }
        };
        match key {
            Key::Left => shift(-1, 0),
            Key::Right => shift(1, 0),
            Key::Up => shift(0, -1),
            Key::Down => shift(0, 1),
            Key::Char(' ') | Key::Enter if over => self.say("It is done. R runs it again."),
            Key::Char(' ') | Key::Enter => {
                self.paused = !self.paused;
                (c.mark, c.real) = ((self.now, c.machine.as_ref().map_or(0, |m| m.board.age)), None);
            }
            Key::Char('.') if !over => {
                self.paused = true;
                if let Some(m) = &mut c.machine {
                    m.step();
                }
            }
            Key::Char(d @ '1'..='9') => (c.speed, c.shown, self.paused) = (d as usize - '1' as usize, 1000, over),
            Key::Char('+' | '=') => (c.speed, c.shown) = ((c.speed + 1).min(PACE.len() - 1), 1000),
            Key::Char('-') => (c.speed, c.shown) = (c.speed.saturating_sub(1), 1000),
            Key::Char('z' | 'Z') => c.close = Some(c.close.unwrap_or((60, 50))),
            Key::Char('x' | 'X' | 'f' | 'F') => c.close = None,
            Key::Char('r' | 'R') => self.switch_on(),
            Key::Char('e' | 'E') => self.type_it(),
            Key::Char('n' | 'N') => self.turn_night(),
            k if k.is_back() => self.show_program(),
            _ => {}
        }
    }

    // ---- typing ------------------------------------------------------------------------

    /// Any program to change. That makes it yours.
    fn type_it(&mut self) {
        let c = &mut self.computing;
        let text = c.text().to_string();
        if c.at < SAMPLES.len() && !c.yours.is_empty() && c.yours != text && !std::mem::replace(&mut self.sure, true) {
            return self.say("Your own program would go. E again does it.");
        }
        (c.yours, c.at, c.machine) = (text, SAMPLES.len(), None);
        let last = c.yours.lines().count().saturating_sub(1);
        c.cursor = (last, c.yours.lines().last().map_or(0, str::len));
        (self.page, self.sure, self.say) = (Page::Type, false, None);
    }

    /// Is it in order? Then nothing, otherwise what is wrong.
    pub fn typed(&self) -> Option<Wrong> { Program::read(&self.computing.yours).err() }

    pub(super) fn type_key(&mut self, key: Key) {
        self.say = None;
        let c = &mut self.computing;
        let mut rows: Vec<String> = c.yours.split('\n').map(String::from).collect();
        let (mut y, mut x) = (c.cursor.0.min(rows.len() - 1), c.cursor.1);
        x = x.min(rows[y].len());
        let mut full = false;
        match key {
            Key::Left if x > 0 => x -= 1,
            Key::Left if y > 0 => (y, x) = (y - 1, rows[y - 1].len()),
            Key::Right if x < rows[y].len() => x += 1,
            Key::Right if y + 1 < rows.len() => (y, x) = (y + 1, 0),
            Key::Up if y > 0 => (y, x) = (y - 1, x.min(rows[y - 1].len())),
            Key::Down if y + 1 < rows.len() => (y, x) = (y + 1, x.min(rows[y + 1].len())),
            Key::Enter if rows.len() < LINES => {
                let rest = rows[y].split_off(x);
                rows.insert(y + 1, rest);
                (y, x) = (y + 1, 0);
            }
            Key::Backspace if x > 0 => {
                rows[y].remove(x - 1);
                x -= 1;
            }
            Key::Backspace if y > 0 && rows[y - 1].len() + rows[y].len() <= LONG => {
                let rest = rows.remove(y);
                (y, x) = (y - 1, rows[y - 1].len());
                rows[y] += &rest;
            }
            Key::Char(l @ ' '..='~') if rows[y].len() < LONG => {
                rows[y].insert(x, l);
                x += 1;
            }
            Key::Char(' '..='~') | Key::Enter => full = true,
            Key::F(1) => {
                if let Some(w) = self.typed() {
                    self.computing.cursor = (w.0.min(rows.len() - 1), 0);
                    return self.say(w.to_string());
                }
                self.keep_program();
                self.page = Page::Compute;
                return self.switch_on();
            }
            Key::F(4) => {
                self.keep_program();
                return self.show_program();
            }
            _ => {}
        }
        c.cursor = (y, x);
        c.yours = rows.join("\n");
        if full {
            self.say(format!("There is room for {LINES} lines of {LONG} letters."));
        }
    }

    pub(super) fn keep_program(&mut self) {
        if !self.computing.keep {
            self.trouble("Not saved: the program that is kept can't be read.");
        } else if self.shelf.write(PROGRAM, self.computing.yours.as_bytes()).is_err() {
            self.trouble("Your program couldn't be saved.");
        }
    }
}
