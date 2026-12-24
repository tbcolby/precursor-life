//! Puzzles: a few cells of your own, in a frame, and something they have to bring
//! about. Whether they do is seen by letting it run, never from a list of answers.

use crate::pack::{Bounds, Pack};
use crate::rle;
use crate::slide::{Slide, SIDE};
use crate::watch::Outcome;

/// What has to come about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// All gone at generation `by` at the latest, but not before `from`.
    Nothing { from: u32, by: u32 },
    /// At this generation your cells are there as you put them, and nothing else.
    Yours { by: u32 },
    /// It hasn't settled before this one.
    Lasts(u32),
    /// At `by` it repeats every `beat` generations, not sooner.
    Beat { beat: u32, by: u32 },
    /// At this one there is a glider and nothing else, and it goes another way than southeast.
    Turned { by: u32 },
    /// At this one everything is still in the frame or beside it, and what was given is whole.
    Dammed { by: u32 },
}

pub struct Puzzle {
    pub name: &'static str,
    /// What to do, and a word of help.
    pub goal: &'static str,
    pub hint: &'static str,
    /// The cells that are there: RLE, and where its corner is.
    given: (&'static str, i32, i32),
    /// Yours go in here: left, top, right, bottom.
    frame: (i32, i32, i32, i32),
    pub most: usize,
    pub want: Want,
    /// One way to do it. A test runs it.
    way: (&'static str, i32, i32),
    /// The speed it runs at, as the digit keys count.
    pub speed: usize,
}

const GLIDER: (&str, i32, i32) = ("bo$2bo$3o!", -12, -12);

#[rustfmt::skip]
pub const PUZZLES: [Puzzle; 12] = [
    Puzzle {
        name: "Stand still", goal: "Four cells that stay exactly as they are.",
        hint: "Each one needs two or three neighbors. Stay close together.",
        given: ("!", 0, 0), frame: (-4, -4, 3, 3), most: 4, want: Want::Yours { by: 12 }, way: ("2o$2o!", 0, 0), speed: 3,
    },
    Puzzle {
        name: "Blink", goal: "Three cells that go to and fro for ever.",
        hint: "Three in a row.",
        given: ("!", 0, 0), frame: (-4, -4, 3, 3), most: 3, want: Want::Beat { beat: 2, by: 12 }, way: ("3o!", -1, 0), speed: 3,
    },
    Puzzle {
        name: "The last straw", goal: "Put one cell more, and all of them die.",
        hint: "There is one place that all four look at.",
        given: ("4bo$4bo$4bo2$3o3b3o2$4bo$4bo$4bo!", -4, -4), frame: (-6, -6, 6, 6), most: 1, want: Want::Nothing { from: 0, by: 60 }, way: ("o!", 0, 0), speed: 3,
    },
    Puzzle {
        name: "Stop the glider", goal: "At generation 200 nothing may be left.",
        hint: "Three in a row are enough, a little to the side of its way.",
        given: GLIDER, frame: (-4, -4, 5, 5), most: 3, want: Want::Nothing { from: 0, by: 200 }, way: ("3o!", -3, -3), speed: 4,
    },
    Puzzle {
        name: "One cell too many", goal: "Put one cell more, and it goes on for 1,000.",
        hint: "Outside, near a corner of the long side, with one step between.",
        given: ("b2o$o2bo$b2o!", 0, 0), frame: (-3, -3, 6, 5), most: 1, want: Want::Lasts(1000), way: ("o!", 3, 4), speed: 6,
    },
    Puzzle {
        name: "Swallow it", goal: "Glider gone by 100, your cells as they were.",
        hint: "In the library, look for: eater.",
        given: GLIDER, frame: (-4, -4, 7, 7), most: 7, want: Want::Yours { by: 100 }, way: ("2o$obo$2bo$2b2o!", 0, 0), speed: 4,
    },
    Puzzle {
        name: "Turn it", goal: "By 160 only the glider, on another way.",
        hint: "A boat can do it, if it lies well.",
        given: GLIDER, frame: (-4, -4, 5, 5), most: 5, want: Want::Turned { by: 160 }, way: ("bo$bo$2bo$2o!", -3, -2), speed: 4,
    },
    Puzzle {
        name: "Dam the stream", goal: "By 600 nothing may get past the frame.",
        hint: "What swallows one glider swallows all of them.",
        given: ("24bo$22bobo$12b2o6b2o12b2o$11bo3bo4b2o12b2o$2o8bo5bo3b2o$2o8bo3bob2o4bobo$10bo5bo7bo$11bo3bo$12b2o!", -30, -16), frame: (4, 4, 19, 19), most: 7, want: Want::Dammed { by: 600 }, way: ("2o$obo$2bo$2b2o!", 9, 9), speed: 6,
    },
    Puzzle {
        name: "Five cells", goal: "Five cells that go on for 1,000 generations.",
        hint: "The very first page begins with them.",
        given: ("!", 0, 0), frame: (-5, -5, 4, 4), most: 5, want: Want::Lasts(1000), way: ("b2o$2o$bo!", -1, -1), speed: 6,
    },
    Puzzle {
        name: "A long goodbye", goal: "Seven cells, all gone, but not before 100.",
        hint: "Two beside each other, one below, and far to the right four.",
        given: ("!", 0, 0), frame: (-6, -5, 6, 4), most: 7, want: Want::Nothing { from: 100, by: 1000 }, way: ("6bo$2o$bo3b3o!", -4, -1), speed: 4,
    },
    Puzzle {
        name: "Fifteen", goal: "Something that repeats every 15 generations.",
        hint: "Ten, in the simplest order there is.",
        given: ("!", 0, 0), frame: (-6, -5, 6, 4), most: 10, want: Want::Beat { beat: 15, by: 200 }, way: ("10o!", -5, 0), speed: 5,
    },
    Puzzle {
        name: "Seven cells", goal: "Seven cells that go on for 5,000 generations.",
        hint: "Three in a row, a gap in the middle of seven places, a nut.",
        given: ("!", 0, 0), frame: (-6, -5, 6, 4), most: 7, want: Want::Lasts(5000), way: ("bo$3bo$2o2b3o!", -3, -1), speed: 9,
    },
];

impl Puzzle {
    fn cells(&self, (text, x, y): (&str, i32, i32)) -> Pack { rle::body(text, None, (x, y), 2).unwrap_or_default() }

    pub fn given(&self) -> Pack { self.cells(self.given) }

    /// One way to do it.
    pub fn way(&self) -> Vec<(i32, i32)> { self.cells(self.way).cells().collect() }

    pub fn frame(&self) -> Bounds {
        let (x0, y0, x1, y1) = self.frame;
        Bounds { x0: x0 as i64, y0: y0 as i64, x1: x1 as i64, y1: y1 as i64 }
    }

    /// All that should be on the screen in the beginning.
    pub fn all(&self) -> Bounds { self.given().bounds().map_or(self.frame(), |b| b.with(self.frame())) }

    /// The generation at which it is judged. `None`: when it has settled.
    pub fn judged_at(&self) -> Option<u64> {
        match self.want {
            Want::Nothing { by, .. } | Want::Yours { by } | Want::Beat { by, .. } | Want::Turned { by } | Want::Dammed { by } => Some(by as u64),
            Want::Lasts(_) => None,
        }
    }

    /// Is it known already how it ends, at this generation? Err: why it isn't solved.
    pub fn ended(&self, age: u64, o: Option<Outcome>) -> Option<Result<(), String>> {
        match (self.want, o) {
            (Want::Nothing { from, .. }, Some(Outcome::Died { at })) if at < from as u64 => Some(Err(format!("Gone at {at}: that was too soon."))),
            (Want::Nothing { .. }, Some(Outcome::Died { .. })) => Some(Ok(())),
            (_, Some(Outcome::Died { at })) => Some(Err(format!("All gone at generation {at}."))),
            (Want::Lasts(n), Some(o)) => Some(match o.lasted() {
                Some(at) if at < n as u64 => Err(format!("It settled at {at}: that was too soon.")),
                _ => Ok(()),
            }),
            // It would have been noticed long ago.
            (Want::Lasts(n), None) if age > n as u64 + 600 => Some(Ok(())),
            _ => None,
        }
    }

    /// At the generation at which it is judged: is it what was wanted? Err: why not.
    pub fn judge(&self, mine: &[(i32, i32)], now: &Pack) -> Result<(), &'static str> {
        let ok = |yes: bool, why| if yes { Ok(()) } else { Err(why) };
        let shift = |c: &[(i32, i32)], by: (i32, i32)| {
            let mut c: Vec<_> = c.iter().map(|c| (c.0 + by.0, c.1 + by.1)).collect();
            c.sort_unstable();
            c
        };
        let cells: Vec<(i32, i32)> = now.cells().take(400).collect();
        match self.want {
            Want::Nothing { .. } | Want::Lasts(_) => ok(cells.is_empty(), "Something is still alive."),
            Want::Yours { .. } => ok(shift(&cells, (0, 0)) == shift(mine, (0, 0)), "That isn't what you put there, or not only that."),
            Want::Beat { beat, .. } => {
                let Some(s) = slide(&cells) else { return Err("It is too large, or flies apart.") };
                ok(round(s, beat) == Some(beat), "It has another beat, or none.")
            }
            Want::Turned { .. } => {
                let Some(mut s) = slide(&cells).filter(|_| cells.len() == 5) else { return Err("Not one glider alone.") };
                let before: Vec<_> = s.cells().collect();
                (0..4).for_each(|_| _ = s.step());
                let after = shift(&s.cells().collect::<Vec<_>>(), (0, 0));
                match [(1, 1), (1, -1), (-1, 1), (-1, -1)].into_iter().position(|by| after == shift(&before, by)) {
                    None => Err("Not one glider alone."),
                    Some(0) => Err("It flies on as if nothing had been."),
                    Some(_) => Ok(()),
                }
            }
            Want::Dammed { .. } => {
                let all = self.all();
                ok(now.bounds().is_some_and(|b| b.with(all) == all), "Something got past.")?;
                ok(self.given().cells().all(|(x, y)| now.get(x, y)), "The gun is broken.")
            }
        }
    }
}

/// These cells in the middle of a small board. `None` if they don't fit.
fn slide(cells: &[(i32, i32)]) -> Option<Slide> {
    let (x, y) = (cells.iter().map(|c| c.0).min()?, cells.iter().map(|c| c.1).min()?);
    let mut s = Slide::default();
    cells.iter().all(|c| {
        let (a, b) = (c.0 - x + SIDE / 3, c.1 - y + SIDE / 3);
        a < SIDE - 20 && b < SIDE - 20 && s.set(a, b, true)
    }).then_some(s)
}

/// After how many generations, at most so many, it is itself again.
fn round(mut s: Slide, most: u32) -> Option<u32> {
    let first: Vec<_> = s.cells().collect();
    (1..=most).find(|_| {
        s.step();
        s.cells().eq(first.iter().copied())
    })
}
