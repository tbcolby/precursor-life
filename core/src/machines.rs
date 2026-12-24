//! Logic made of gliders. A gun is a stream, and a stream is a one. Two streams that
//! cross take each other away, so whatever a gun says is heard behind the crossing only
//! while nobody crosses it: that is NOT with one, and NOR with more, and NOR is enough for
//! everything else.
//!
//! All of it sits on a lattice of 30 cells. A glider needs four generations for a cell and
//! a gun 30 for a glider, so in 30 cells a stream comes back to the same moment: every
//! crossing is like every other one. A test runs them all.

use std::fmt::Write;

use crate::pack::{Bounds, Pack};

/// Cells from one place to the next.
pub const STEP: i32 = 30;
/// Generations from one glider to the next.
pub const BEAT: u64 = 30;
/// The moment in that time when a mouth can be closed without breaking anything.
pub const TURN: u64 = 26;
/// Parts of a machine at most, and how far from the middle.
pub const PARTS: usize = 64;
pub const FAR: i32 = 24;
/// Inputs a machine can have.
pub const INPUTS: usize = 3;

const GUN: &str = "24bo$22bobo$12b2o6b2o12b2o$11bo3bo4b2o12b2o$2o8bo5bo3b2o$2o8bo3bob2o4bobo$10bo5bo7bo$11bo3bo$12b2o!";
const EATER: &str = "2o$obo$2bo$2b2o!";
/// The place of a gun that shoots down and right, in its own cells, and where an eater
/// stands: at a place on the way, and in the mouth.
const PLACE: (i32, i32) = (25, 12);
const ON_THE_WAY: (i32, i32) = (26, 12);
const MOUTH: (i32, i32) = (23, 9);

/// Where to: down and right, up and right, down and left, up and left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Se,
    Ne,
    Sw,
    Nw,
}

pub const WAYS: [Way; 4] = [Way::Se, Way::Sw, Way::Nw, Way::Ne];

impl Way {
    pub fn by(self) -> (i32, i32) {
        match self {
            Way::Se => (1, 1),
            Way::Ne => (1, -1),
            Way::Sw => (-1, 1),
            Way::Nw => (-1, -1),
        }
    }

    /// By how much its gun is moved so that all of them shoot at the same moment.
    fn shift(self) -> (i32, i32) {
        match self {
            Way::Se => (0, 0),
            Way::Ne => (2, 22),
            Way::Sw => (48, 2),
            Way::Nw => (46, 20),
        }
    }

    pub fn next(self) -> Way { WAYS[(WAYS.iter().position(|w| *w == self).unwrap_or(0) + 1) % 4] }

    fn name(self) -> &'static str {
        match self {
            Way::Se => "SE",
            Way::Ne => "NE",
            Way::Sw => "SW",
            Way::Nw => "NW",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// It never stops.
    Gun,
    /// A gun with a switch: input A, B or C, and whether it shoots while that is off.
    Input(u8, bool),
    /// Ends a stream.
    Eater,
    /// The same, and a lamp that is lit while gliders come.
    Lamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub does: Does,
    pub way: Way,
    pub x: i32,
    pub y: i32,
}

/// Every cell of a pattern in RLE that has no mistakes.
fn each(text: &'static str) -> impl Iterator<Item = (i32, i32)> {
    let (mut x, mut y, mut n) = (0, 0, 0);
    text.bytes().flat_map(move |b| {
        let run = if n == 0 { 1 } else { n };
        let mut out = (0, 0, 0);
        match b {
            b'0'..=b'9' => n = n * 10 + (b - b'0') as i32,
            b'b' => (x, n) = (x + run, 0),
            b'o' => (out, x, n) = ((x, y, run), x + run, 0),
            _ => (x, y, n) = (0, y + run, 0),
        }
        (0..out.2).map(move |k| (out.0 + k, out.1))
    })
}

impl Part {
    pub fn is_gun(&self) -> bool { matches!(self.does, Does::Gun | Does::Input(..)) }

    fn place(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let (sx, sy) = self.way.shift();
        let (x, y) = match self.way {
            Way::Se => (x, y),
            Way::Ne => (x, -y),
            Way::Sw => (-x, y),
            Way::Nw => (-x, -y),
        };
        (x + sx + STEP * self.x - PLACE.0, y + sy + STEP * self.y - PLACE.1)
    }

    /// Its cells, without a closed mouth.
    pub fn cells(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let (text, by) = if self.is_gun() { (GUN, (0, 0)) } else { (EATER, ON_THE_WAY) };
        each(text).map(move |(x, y)| self.place((x + by.0, y + by.1)))
    }

    /// The eater that closes its mouth.
    pub fn mouth(&self) -> impl Iterator<Item = (i32, i32)> + '_ { each(EATER).map(move |(x, y)| self.place((x + MOUTH.0, y + MOUTH.1))) }

    /// Does this gun shoot with the switches like that?
    pub fn shoots(&self, on: u8) -> bool {
        match self.does {
            Does::Gun => true,
            Does::Input(i, not) => (on >> i & 1 == 1) != not,
            _ => false,
        }
    }

    pub fn bounds(&self) -> Bounds { Pack::from_cells(self.cells()).bounds().unwrap_or(Bounds { x0: 0, y0: 0, x1: 0, y1: 0 }) }

    /// Is a glider on the last cells before it? There always is one while they come.
    pub fn is_lit(&self, alive: impl Fn(i64, i64) -> bool) -> bool {
        let (dx, dy) = self.way.by();
        let (x, y) = (STEP * self.x, STEP * self.y);
        (4..14).any(|t| (-1..2).any(|a| (-1..2).any(|b| alive((x - dx * t + a) as i64, (y - dy * t + b) as i64))))
    }

    /// Where two streams cross, in half steps from each.
    fn crosses(&self, o: &Part) -> Option<(i32, i32)> {
        let ((a, b), (c, d)) = (self.way.by(), o.way.by());
        let det = b * c - a * d;
        if det == 0 {
            return None;
        }
        let (rx, ry) = (o.x - self.x, o.y - self.y);
        let (t, u) = (2 * (c * ry - d * rx) / det, 2 * (a * ry - b * rx) / det);
        (t > 0 && u > 0).then_some((t, u))
    }

    fn text(&self) -> String {
        let kind = match self.does {
            Does::Gun => "gun".into(),
            Does::Input(i, not) => format!("{}{}", if not { "not " } else { "" }, (b'A' + i) as char),
            Does::Eater => "eater".into(),
            Does::Lamp => "lamp".into(),
        };
        format!("{} {} {} {kind}", self.way.name(), self.x, self.y)
    }

    fn read(line: &str) -> Option<Part> {
        let mut w = line.split_ascii_whitespace();
        let way = w.next().and_then(|n| WAYS.into_iter().find(|w| w.name() == n))?;
        let mut number = || w.next()?.parse::<i32>().ok().filter(|v| v.abs() <= FAR);
        let (x, y) = (number()?, number()?);
        let input = |s: &str, not| match s {
            "A" => Some(Does::Input(0, not)),
            "B" => Some(Does::Input(1, not)),
            "C" => Some(Does::Input(2, not)),
            _ => None,
        };
        let kind = match w.next()? {
            "gun" => Does::Gun,
            "eater" => Does::Eater,
            "lamp" => Does::Lamp,
            "not" => input(w.next()?, true)?,
            s => input(s, false)?,
        };
        w.next().is_none().then_some(Part { does: kind, way, x, y })
    }
}

/// The first line of a machine that is kept.
const HEAD: &str = "life machine 1";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Machine {
    pub parts: Vec<Part>,
}

impl Machine {
    pub fn text(&self) -> String {
        self.parts.iter().fold(HEAD.to_string(), |mut s, p| {
            write!(s, "\n{}", p.text()).ok();
            s
        })
    }

    /// `None` if anything in it isn't understood: then it isn't ours to change.
    pub fn read(text: &str) -> Option<Machine> {
        let mut lines = text.lines();
        if lines.next()? != HEAD {
            return None;
        }
        let parts: Option<Vec<Part>> = lines.map(Part::read).collect();
        parts.filter(|p| p.len() <= PARTS).map(|parts| Machine { parts })
    }

    /// Everything at generation 0, with these switches on.
    pub fn cells(&self, on: u8) -> Pack {
        let closed = self.parts.iter().filter(|p| p.is_gun() && !p.shoots(on)).flat_map(|p| p.mouth());
        Pack::from_cells(self.parts.iter().flat_map(|p| p.cells()).chain(closed).collect::<Vec<_>>())
    }

    /// Which inputs it has, one bit for each.
    pub fn inputs(&self) -> u8 { self.parts.iter().fold(0, |m, p| if let Does::Input(i, _) = p.does { m | 1 << i } else { m }) }

    pub fn lamps(&self) -> impl Iterator<Item = &Part> { self.parts.iter().filter(|p| p.does == Does::Lamp) }

    /// Can it stand there? Parts need two cells between them.
    pub fn fits(&self, p: &Part) -> bool {
        let near = |a: &Bounds, b: &Bounds| a.x0 <= b.x1 + 3 && b.x0 <= a.x1 + 3 && a.y0 <= b.y1 + 3 && b.y0 <= a.y1 + 3;
        let (mine, mut all) = (p.bounds(), self.parts.iter());
        self.parts.len() < PARTS && p.x.abs() <= FAR && p.y.abs() <= FAR && !all.any(|o| near(&mine, &o.bounds()))
    }

    /// Does a stream meet something other than another stream: this gun's, or one that
    /// comes to this part?
    pub fn runs_into(&self, i: usize) -> bool {
        let hits = |g: &Part, o: &Part| {
            let (dx, dy) = g.way.by();
            let end = self.end(g) * STEP / 2;
            let own = !o.is_gun() && o.way == g.way && (o.x - g.x) * dx == (o.y - g.y) * dy;
            let b = o.bounds();
            let near = |t: i32| {
                let (x, y) = ((STEP * g.x + dx * t) as i64, (STEP * g.y + dy * t) as i64);
                (b.x0 - 3..=b.x1 + 3).contains(&x) && (b.y0 - 3..=b.y1 + 3).contains(&y)
            };
            !own && (6..end).any(near)
        };
        let p = &self.parts[i];
        self.parts.iter().enumerate().any(|(k, o)| k != i && (p.is_gun() && hits(p, o) || o.is_gun() && hits(o, p)))
    }

    /// Half steps to the end of a gun's stream: the next eater on it.
    pub fn end(&self, g: &Part) -> i32 {
        let (dx, dy) = g.way.by();
        let on = |p: &&Part| !p.is_gun() && p.way == g.way && (p.x - g.x) * dx == (p.y - g.y) * dy && (p.x - g.x) * dx > 0;
        self.parts.iter().filter(on).map(|p| 2 * (p.x - g.x) * dx).min().unwrap_or(4 * FAR)
    }

    /// Generations from a switch until every lamp has heard of it, at most.
    pub fn settles(&self) -> u64 {
        let guns: Vec<&Part> = self.parts.iter().filter(|p| p.is_gun()).collect();
        let ends: Vec<i32> = guns.iter().map(|g| self.end(g)).collect();
        // When the news passes a crossing, it goes on along the other stream.
        let mut late = vec![0i32; guns.len()];
        for _ in 0..guns.len().min(12) {
            for i in 0..guns.len() {
                for j in 0..guns.len() {
                    if let Some((t, u)) = guns[i].crosses(guns[j]).filter(|(t, u)| *t <= ends[i] && *u <= ends[j]) {
                        late[j] = late[j].max((late[i] + t - u).min(8 * FAR * 4));
                    }
                }
            }
        }
        let lamp = |g: &Part, end: i32| {
            let (dx, dy) = g.way.by();
            self.lamps().any(|l| l.way == g.way && (2 * (l.x - g.x), 2 * (l.y - g.y)) == (end * dx, end * dy))
        };
        let most = (0..guns.len()).filter(|i| lamp(guns[*i], ends[*i])).map(|i| late[i] + ends[i]).max().unwrap_or(0);
        (most as u64 * STEP as u64 / 2 + STEP as u64) * 4 + 2 * BEAT
    }
}

/// One of those that come with the app.
pub struct Built {
    pub name: &'static str,
    /// What it does, in a few words.
    pub about: &'static str,
    /// And how, for the second line.
    pub how: &'static str,
    /// What its lamps say: numbers for sums, or ones and zeros.
    pub sum: bool,
    text: &'static str,
}

impl Built {
    pub fn machine(&self) -> Machine { Machine { parts: self.text.lines().filter_map(Part::read).collect() } }
}

pub const BUILT: [Built; 8] = [
    Built {
        name: "Clock",
        about: "one glider every 30 generations",
        how: "An eater eats what the gun shoots, for ever.",
        sum: false,
        text: "SE -2 -2 gun\n\
         SE 2 2 lamp",
    },
    Built {
        name: "NOT",
        about: "on while A is off",
        how: "A stream crosses another: both are gone.",
        sum: false,
        text: "SW 1 -1 gun\n\
         SW -1 1 lamp\n\
         NW 1 1 A\n\
         NW -1 -1 eater",
    },
    Built {
        name: "NOR",
        about: "on while A and B are off",
        how: "Either one takes the stream away.",
        sum: false,
        text: "NW 2 2 gun\n\
         NW -1 -1 lamp\n\
         NE 0 2 A\n\
         NE 2 0 eater\n\
         SW 1 -1 B\n\
         SW -1 1 eater",
    },
    Built {
        name: "OR",
        about: "on while A or B is on",
        how: "A NOR, and a NOT behind it.",
        sum: false,
        text: "NW 1 2 gun\n\
         NW -1 0 lamp\n\
         SW 2 -2 gun\n\
         SW -1 1 eater\n\
         NW 2 0 A\n\
         NW 0 -2 eater\n\
         NW 1 1 B\n\
         NW -1 -1 eater",
    },
    Built {
        name: "AND",
        about: "on while A and B are on",
        how: "A NOR of \"not A\" and \"not B\".",
        sum: false,
        text: "NW 2 2 gun\n\
         NW -1 -1 lamp\n\
         NE 0 2 not A\n\
         NE 2 0 eater\n\
         SW 1 -1 not B\n\
         SW -1 1 eater",
    },
    Built {
        name: "XOR",
        about: "on while A and B differ",
        how: "Three streams that others may stop.",
        sum: false,
        text: "NE 0 3 gun\n\
         NE 3 0 lamp\n\
         SE -1 -3 gun\n\
         SE 3 1 eater\n\
         SW 1 -3 A\n\
         SW -1 -1 eater\n\
         SW 2 -2 B\n\
         SW 0 0 eater\n\
         SE -2 -1 gun\n\
         SE 2 3 eater\n\
         NE -2 1 not A\n\
         NE 0 -1 eater\n\
         NE -1 2 not B\n\
         NE 1 0 eater",
    },
    Built {
        name: "Half adder",
        about: "adds A and B",
        how: "Two of the gates above, side by side.",
        sum: true,
        text: "NE -2 -1 gun\n\
         NE 1 -4 lamp\n\
         NW 4 0 gun\n\
         NW 0 -4 eater\n\
         SW 3 -3 A\n\
         SW 1 -1 eater\n\
         SW 2 -4 B\n\
         SW 0 -2 eater\n\
         NW 4 3 gun\n\
         NW -2 -3 eater\n\
         NE -1 0 not A\n\
         NE 1 -2 eater\n\
         NE 2 3 not B\n\
         NE 4 1 eater\n\
         SW 0 1 gun\n\
         SW -3 4 lamp\n\
         NW -1 4 not A\n\
         NW -3 2 eater\n\
         NW 0 3 not B\n\
         NW -2 1 eater",
    },
    Built {
        name: "Adder",
        about: "adds A, B and C",
        how: "27 guns, and nothing else than NOR.",
        sum: true,
        text: "NE -7 8 gun\n\
         NE 7 -6 lamp\n\
         SE -6 -8 gun\n\
         SE 2 0 eater\n\
         NE -2 -1 A\n\
         NE 0 -3 eater\n\
         NE -3 -2 B\n\
         NE -1 -4 eater\n\
         NE -5 -5 C\n\
         NE -3 -7 eater\n\
         SE -6 -2 gun\n\
         SE -1 3 eater\n\
         SW -2 0 A\n\
         SW -4 2 eater\n\
         NE -5 1 not B\n\
         NE -3 -1 eater\n\
         NE -6 0 not C\n\
         NE -4 -2 eater\n\
         SE 3 -9 gun\n\
         SE 7 -5 eater\n\
         SW 6 -8 not A\n\
         SW 4 -6 eater\n\
         SW 7 -7 B\n\
         SW 5 -5 eater\n\
         SW 5 -9 not C\n\
         SW 3 -7 eater\n\
         SE -3 -9 gun\n\
         SE 4 -2 eater\n\
         SW 0 -9 not A\n\
         SW -2 -7 eater\n\
         SW 2 -7 not B\n\
         SW 0 -5 eater\n\
         NE 1 -3 C\n\
         NE 3 -5 eater\n\
         SE 2 1 gun\n\
         SE 8 7 lamp\n\
         NE 4 9 gun\n\
         NE 8 5 eater\n\
         NW 6 9 A\n\
         NW 4 7 eater\n\
         NW 7 8 B\n\
         NW 5 6 eater\n\
         NE -2 8 gun\n\
         NE 4 2 eater\n\
         SE 1 3 B\n\
         SE 3 5 eater\n\
         NW 1 7 C\n\
         NW -1 5 eater\n\
         NE 2 8 gun\n\
         NE 6 4 eater\n\
         SE 4 4 A\n\
         SE 6 6 eater\n\
         SE 2 6 C\n\
         SE 4 8 eater",
    },
];
