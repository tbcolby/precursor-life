//! The library: famous machines, found by name or by what they do. Every line of
//! `library.txt` is `name|fact|who and when|a few words|cells`. The facts are not
//! believed: a test runs every machine and measures them.

use crate::pack::Pack;
use crate::rle;
use crate::say::commas;

const TEXT: &str = include_str!("library.txt");

#[derive(Clone, Copy)]
pub struct Machine {
    pub name: &'static str,
    pub fact: Fact,
    /// Who found it and when, or nothing if that isn't sure.
    pub who: &'static str,
    pub about: &'static str,
    pub cells: &'static str,
}

/// What it does, with numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Still,
    /// The same again after so many generations.
    Again(u32),
    /// The same after so many, but so far across and down.
    Flies(u32, u32, u32),
    /// So many more cells every so many generations: a glider each time, ...
    Gun(u32, u32),
    /// ... things left behind on its way, ...
    Puffer(u32, u32),
    /// ... or in another way.
    Grows(u32, u32),
    /// Settles after so many generations, with so many cells.
    Lasts(u32, u32),
    /// The same, for things that meet.
    Meets(u32, u32),
}

impl Fact {
    fn read(s: &str) -> Option<Fact> {
        let mut w = s.split(' ');
        let kind = w.next()?;
        let mut n = || w.next()?.parse().ok();
        Some(match kind {
            "still" => Fact::Still,
            "osc" => Fact::Again(n()?),
            "ship" => Fact::Flies(n()?, n()?, n()?),
            "gun" => Fact::Gun(n()?, n()?),
            "puffer" => Fact::Puffer(n()?, n()?),
            "engine" => Fact::Grows(n()?, n()?),
            "lasts" => Fact::Lasts(n()?, n()?),
            "meets" => Fact::Meets(n()?, n()?),
            _ => return None,
        })
    }

    /// One sentence for the screen.
    pub fn text(self) -> String {
        match self {
            Fact::Still => "Still life: it stays as it is.".into(),
            Fact::Again(p) => format!("Oscillator: the same again every {p} generations."),
            Fact::Flies(_, x, y) => {
                let (far, p) = self.speed();
                let cells = if far == 1 { "1 cell".into() } else { format!("{far} cells") };
                format!("Spaceship: {cells} every {p} generations, {}.", if x == y { "diagonally" } else { "straight" })
            }
            Fact::Gun(p, _) => format!("Gun: a glider every {p} generations, for ever."),
            Fact::Puffer(p, n) => format!("Puffer: leaves {n} more cells every {p} generations."),
            Fact::Grows(p, n) => format!("Grows for ever: {n} more every {p} generations."),
            Fact::Lasts(g, 0) => format!("Small start: gone after {} generations.", commas(g as u64)),
            Fact::Lasts(g, n) => format!("Small start: settles after {}, with {} cells.", commas(g as u64), commas(n as u64)),
            Fact::Meets(g, 0) => format!("Collision: nothing is left after {g} generations."),
            Fact::Meets(g, n) => format!("Collision: {n} cells are left after {g} generations."),
        }
    }

    /// Cells in generations: two in four is one in two.
    fn speed(self) -> (u32, u32) {
        match self {
            Fact::Flies(p, x, y) if p % x.max(y) == 0 => (1, p / x.max(y)),
            Fact::Flies(p, x, y) => (x.max(y), p),
            _ => (0, 0),
        }
    }

    /// The number that says most, for the list.
    pub fn short(self) -> String {
        match self {
            Fact::Still => "still".into(),
            Fact::Again(p) => format!("period {p}"),
            Fact::Flies(..) => {
                let (far, p) = self.speed();
                format!("{}c/{p}", if far > 1 { far.to_string() } else { String::new() })
            }
            Fact::Gun(p, _) => format!("gun, {p}"),
            Fact::Puffer(p, _) => format!("puffer, {p}"),
            Fact::Grows(..) => "for ever".into(),
            Fact::Lasts(g, _) => commas(g as u64),
            Fact::Meets(..) => "collision".into(),
        }
    }

    /// Other words somebody may look for.
    fn words(self) -> &'static str {
        match self {
            Fact::Still => "stays still life lives stable",
            Fact::Again(_) => "oscillator oscillates period beats blinks",
            Fact::Flies(_, x, y) if x == y => "spaceship ships flies moves diagonal speed",
            Fact::Flies(..) => "spaceship ships flies moves orthogonal straight speed",
            Fact::Gun(..) => "gun fires shoots gliders grows forever growth infinite period",
            Fact::Puffer(..) => "puffer rake flies leaves grows forever growth infinite period",
            Fact::Grows(..) => "grows forever growth infinite engine",
            Fact::Lasts(..) => "methuselah long small start lasts settles",
            Fact::Meets(..) => "collision collides meets meeting synthesis",
        }
    }

    fn numbers(self) -> [u32; 2] {
        match self {
            Fact::Still => [0; 2],
            Fact::Again(p) => [p, 0],
            Fact::Flies(p, ..) => [p, self.speed().1],
            Fact::Gun(p, _) | Fact::Puffer(p, _) | Fact::Grows(p, _) => [p, 0],
            Fact::Lasts(a, b) | Fact::Meets(a, b) => [a, b],
        }
    }
}

/// All of them, in the order of the list.
pub fn all() -> impl Iterator<Item = Machine> {
    TEXT.lines().filter_map(|l| {
        let mut p = l.split('|');
        Some(Machine { name: p.next()?, fact: Fact::read(p.next()?)?, who: p.next()?, about: p.next()?, cells: p.next()? })
    })
}

pub fn get(i: usize) -> Option<Machine> { all().nth(i) }

impl Machine {
    /// Its cells, with their middle at 0, 0.
    pub fn pack(&self) -> Pack { rle::body(self.cells, None, (0, 0), 2).unwrap_or_default().centred() }

    fn fits(&self, word: &str) -> bool {
        let f = self.fact;
        if let Ok(n) = word.replace(',', "").parse::<u32>() {
            // A number has to be the right one: 5 is not 50.
            return f.numbers().contains(&n) && n > 0 || [self.name, self.who].iter().any(|s| has(s, word));
        }
        // Speeds are written as c/4 or 2c/7: cells in generations.
        if let (Some((far, p)), Fact::Flies(..)) = (word.split_once("c/").or(word.split_once("C/")), f) {
            return f.speed() == (far.parse().unwrap_or(1), p.parse().unwrap_or(0));
        }
        [self.name, f.words(), self.about, self.who].iter().any(|s| has(s, word))
    }
}

/// Does a word in `text` begin like that? Capitals don't matter.
fn has(text: &str, word: &str) -> bool {
    let begins = |w: &str| w.len() >= word.len() && w.as_bytes()[..word.len()].eq_ignore_ascii_case(word.as_bytes());
    let number = word.bytes().all(|b| b.is_ascii_digit());
    text.split([' ', '-', ',', '.', ':']).any(|w| if number { w == word || begins(w) && w.bytes().any(|b| b.is_ascii_alphabetic()) } else { begins(w) })
}

/// What somebody typed, word by word.
fn words(what: &str) -> impl Iterator<Item = &str> { what.split([' ', '-', ':', '.']).map(|w| w.trim_matches(',')).filter(|w| !w.is_empty()) }

/// Those that all the words fit, the ones with that very name first.
pub fn find(what: &str) -> Vec<u16> {
    let words = || words(what);
    let named = |m: &Machine| words().all(|w| has(m.name, w));
    let hits = |first: bool| all().enumerate().filter(move |(_, m)| words().all(|w| m.fits(w)) && named(m) == first).map(|(i, _)| i as u16);
    hits(true).chain(hits(false)).collect()
}

/// For names on your own shelf.
pub fn name_fits(name: &str, what: &str) -> bool { words(what).all(|w| has(name, w) || has("yours your own mine saved", w)) }
