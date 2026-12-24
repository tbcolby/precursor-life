//! The language of the computer made of cells, and the reader that turns a program
//! into electrons. Four names (a b c d), numbers, plus and minus, and `if`. What comes
//! after the line `loop` is done again and again.

use std::fmt;

/// Lines in a program, and letters in a line.
pub const LINES: usize = 14;
pub const LETTERS: usize = 30;
pub const NAMES: [char; 4] = ['a', 'b', 'c', 'd'];
/// Bits in a number: the first one says whether it is below zero.
pub const BITS: u32 = 14;
const MASK: i32 = (1 << BITS) - 1;
pub const MOST: i32 = MASK >> 1;

/// A number as the machine has it: past the end it begins again at the other end.
pub fn wrap(n: i32) -> i32 { (n + MOST + 1).rem_euclid(MASK + 1) - MOST - 1 }

/// Names that are added and taken away, and one number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    /// The name, and whether it is taken away.
    pub names: Vec<(u8, bool)>,
    pub number: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Only if this isn't below zero.
    pub only: Option<Sum>,
    pub to: u8,
    pub is: Sum,
    /// Which line of the text it was.
    pub row: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    pub lines: Vec<Line>,
    /// From here on again and again. `None`: once is enough.
    pub again: Option<usize>,
}

/// What is wrong, and in which line of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong(pub usize, pub String);

impl fmt::Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "Line {}: {}", self.0 + 1, self.1) }
}

/// The parts of a line: names, numbers, signs.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Bit<'a> {
    Word(&'a str),
    Number(i32),
    Sign(&'a str),
}

fn bits(line: &str) -> Result<Vec<Bit<'_>>, String> {
    let mut out = Vec::new();
    let mut rest = line.trim_start();
    while let Some(c) = rest.chars().next() {
        let long = |ok: fn(char) -> bool| rest.find(|c| !ok(c)).unwrap_or(rest.len());
        let (n, bit) = match c {
            'a'..='z' | 'A'..='Z' => {
                let n = long(|c| c.is_ascii_alphabetic());
                (n, Bit::Word(&rest[..n]))
            }
            '0'..='9' => {
                let n = long(|c| c.is_ascii_digit());
                let v = rest[..n].parse().ok().filter(|v| *v <= MOST).ok_or(format!("the largest number here is {MOST}."))?;
                (n, Bit::Number(v))
            }
            '>' | '<' => {
                let n = if rest[1..].starts_with('=') { 2 } else { 1 };
                (n, Bit::Sign(&rest[..n]))
            }
            '=' | '+' | '-' | ':' => (1, Bit::Sign(&rest[..1])),
            c => return Err(format!("what is \"{c}\"? There are + - = < > only.")),
        };
        out.push(bit);
        rest = rest[n..].trim_start();
    }
    Ok(out)
}

fn unknown(w: &str) -> String {
    let more = if w.len() > 6 { ".." } else { "" };
    format!("\"{}{more}\" is no name. Use a, b, c or d.", &w[..w.len().min(6)])
}

fn name(w: &str) -> Option<u8> {
    let c = w.chars().next().filter(|_| w.len() == 1)?.to_ascii_lowercase();
    NAMES.iter().position(|n| *n == c).map(|i| i as u8)
}

/// Names and numbers with signs between them, as far as they go.
fn sum(b: &mut &[Bit]) -> Result<Sum, String> {
    let mut s = Sum::default();
    let mut first = true;
    loop {
        let minus = match b.first() {
            Some(Bit::Sign(c @ ("+" | "-"))) => {
                *b = &b[1..];
                *c == "-"
            }
            _ if first => false,
            _ => return Ok(s),
        };
        match b.first() {
            Some(Bit::Number(n)) => s.number += if minus { -n } else { *n },
            Some(Bit::Word(w)) => s.names.push((name(w).ok_or_else(|| unknown(w))?, minus)),
            _ => return Err("a name or a number is missing.".into()),
        }
        if s.names.len() > 6 || s.number.abs() > 4 * MOST {
            return Err("that is too much for one line.".into());
        }
        (*b, first) = (&b[1..], false);
    }
}

fn line(text: &str, row: usize) -> Result<Line, String> {
    let all = bits(text)?;
    let mut b = &all[..];
    let mut only = None;
    if matches!(b.first(), Some(Bit::Word(w)) if w.eq_ignore_ascii_case("if")) {
        b = &b[1..];
        let left = sum(&mut b)?;
        let Some(Bit::Sign(how @ (">" | ">=" | "<" | "<="))) = b.first() else {
            return Err("after \"if\" comes a comparison: > >= < or <=".into());
        };
        b = &b[1..];
        let right = sum(&mut b)?;
        // Left minus right, or the other way round, and one less if they may not be equal.
        let (more, less) = if how.starts_with('>') { (left, right) } else { (right, left) };
        let mut s = more;
        s.names.extend(less.names.iter().map(|(n, m)| (*n, !m)));
        s.number -= less.number + (how.len() == 1) as i32;
        only = Some(s);
        if matches!(b.first(), Some(Bit::Sign(":"))) || matches!(b.first(), Some(Bit::Word(w)) if w.eq_ignore_ascii_case("then")) {
            b = &b[1..];
        }
    }
    let to = match b.first() {
        Some(Bit::Word(w)) => name(w).ok_or_else(|| unknown(w))?,
        _ => return Err("it begins with a name: a = b + 1".into()),
    };
    if b.get(1) != Some(&Bit::Sign("=")) {
        return Err(format!("\"=\" is missing after \"{}\".", NAMES[to as usize]));
    }
    b = &b[2..];
    let is = sum(&mut b)?;
    if !b.is_empty() {
        return Err("there is something left at the end.".into());
    }
    Ok(Line { only, to, is, row })
}

impl Program {
    pub fn read(text: &str) -> Result<Program, Wrong> {
        let mut p = Program::default();
        for (row, l) in text.lines().enumerate() {
            if row >= LINES {
                return Err(Wrong(row, format!("{LINES} lines are the most.")));
            }
            let l = l.split('#').next().unwrap_or("").trim();
            if l.is_empty() {
                continue;
            }
            if l.trim_end_matches(':').eq_ignore_ascii_case("loop") {
                if p.again.is_some() {
                    return Err(Wrong(row, "there is a loop already. One is all.".into()));
                }
                p.again = Some(p.lines.len());
                continue;
            }
            p.lines.push(line(l, row).map_err(|e| Wrong(row, e))?);
        }
        if p.again == Some(p.lines.len()) {
            return Err(Wrong(text.lines().count().saturating_sub(1), "nothing comes after \"loop\".".into()));
        }
        if p.lines.is_empty() {
            return Err(Wrong(0, "an empty program. Try: a = a + 1".into()));
        }
        Ok(p)
    }

    /// The line after this one.
    fn after(&self, i: usize) -> Option<usize> { if i + 1 < self.lines.len() { Some(i + 1) } else { self.again } }

    /// What the program does, worked out the plain way, for so many lines. Tests hold the
    /// machine against it.
    pub fn plain(&self, lines: usize) -> [i32; 4] {
        let (mut m, mut at) = ([0; 4], Some(0));
        let sum = |s: &Sum, m: &[i32; 4]| wrap(s.names.iter().fold(s.number, |v, (n, minus)| if *minus { v - m[*n as usize] } else { v + m[*n as usize] }));
        for _ in 0..lines {
            let Some(i) = at else { break };
            let l = &self.lines[i];
            if l.only.as_ref().is_none_or(|o| sum(o, &m) >= 0) {
                m[l.to as usize] = sum(&l.is, &m);
            }
            at = self.after(i);
        }
        m
    }
}

/// What the machine is told while one word goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Order {
    /// Take what comes out of the memory now.
    pub read: bool,
    /// This is added; with `read`, all ones turn what is read into its opposite, less one.
    pub add: u32,
    /// Forget the sum there was.
    pub clear: bool,
    /// Put the sum back into the memory, or only if the last test said so.
    pub store: bool,
    pub only: bool,
    /// Remember whether the sum is below zero.
    pub test: bool,
}

/// Reads the program, line by line and for ever, and says for each word that goes by what
/// to do with it. A name can only be read when it comes round: that is what such machines
/// spent most of their time with.
#[derive(Clone, Debug)]
pub struct Reader {
    program: Program,
    /// The line it is at, and what is left to do of its test, and of the line itself.
    at: Option<usize>,
    job: Option<Job>,
    /// Words so far.
    pub word: u64,
    /// From which word on the last value of a name can be read.
    ready: [u64; 4],
    /// Lines that are done.
    pub done: u64,
}

#[derive(Clone, Debug)]
struct Job {
    left: Vec<(u8, bool)>,
    number: i32,
    fresh: bool,
    /// Is this the test before the line?
    test: bool,
}

/// A word that is stored lands in the memory this many places after the one that is read,
/// and has to go round once.
pub const LATER: u64 = 1;
const ROUND: u64 = 4;

impl Job {
    /// Taking away is adding the opposite and one.
    fn new(s: &Sum, test: bool) -> Job { Job { left: s.names.clone(), number: s.number + s.names.iter().filter(|n| n.1).count() as i32, fresh: true, test } }
}

impl Reader {
    pub fn new(program: Program) -> Reader {
        let mut r = Reader { at: (!program.lines.is_empty()).then_some(0), program, job: None, word: 0, ready: [0; 4], done: 0 };
        r.begin();
        r
    }

    fn begin(&mut self) {
        self.job = self.at.map(|i| {
            let l = &self.program.lines[i];
            l.only.as_ref().map_or_else(|| Job::new(&l.is, false), |o| Job::new(o, true))
        });
    }

    /// The line of the text that is read now.
    pub fn row(&self) -> Option<usize> { self.at.map(|i| self.program.lines[i].row) }

    /// Is everything done, and has it arrived in the memory?
    pub fn over(&self) -> bool { self.at.is_none() && self.word > self.ready.iter().max().copied().unwrap_or(0) + ROUND }

    /// Orders for the next word.
    pub fn order(&mut self) -> Order {
        let word = self.word;
        self.word += 1;
        let (Some(at), Some(job)) = (self.at, &mut self.job) else { return Order::default() };
        let mut o = Order::default();
        let here = (word % ROUND) as u8;
        if let Some(i) = job.left.iter().position(|n| n.0 == here).filter(|_| self.ready[here as usize] <= word) {
            let (_, minus) = job.left.remove(i);
            (o.read, o.add) = (true, if minus { MASK as u32 } else { 0 });
        } else if job.number & MASK != 0 || (job.left.is_empty() && job.fresh) {
            o.add = (job.number & MASK) as u32;
            job.number = 0;
        } else if !job.left.is_empty() {
            return o;
        }
        o.clear = std::mem::take(&mut job.fresh);
        if !job.left.is_empty() || job.number & MASK != 0 {
            return o;
        }
        let line = &self.program.lines[at];
        if job.test {
            o.test = true;
            self.job = Some(Job::new(&line.is, false));
        } else if (word + LATER) % ROUND == line.to as u64 {
            (o.store, o.only) = (true, line.only.is_some());
            self.ready[line.to as usize] = word + LATER + ROUND;
            self.done += 1;
            self.at = self.program.after(at);
            self.begin();
        }
        o
    }
}

/// A program that comes with it.
pub struct Sample {
    pub name: &'static str,
    pub about: &'static str,
    pub text: &'static str,
}

pub const SAMPLES: [Sample; 8] = [
    Sample { name: "Counting", about: "one more, for ever", text: "loop\na = a + 1" },
    Sample { name: "Fibonacci", about: "each is the sum of two", text: "b = 1\nloop\nc = a + b\na = b\nb = c\nif c < 0 then a = 0\nif c < 0 then b = 1" },
    Sample { name: "Doubling", about: "1, 2, 4, 8, and too far", text: "a = 1\nloop\na = a + a" },
    Sample { name: "Times", about: "12 times 34 into c", text: "a = 12\nb = 34\nloop\nif a > 0 then c = c + b\nif a > 0 then a = a - 1" },
    Sample { name: "Squares", about: "0, 1, 4, 9, by adding only", text: "b = 1\nloop\na = a + b\nb = b + 2" },
    Sample { name: "Common divisor", about: "Euclid's, of 1071 and 462", text: "a = 1071\nb = 462\nloop\nif a > b then a = a - b\nif b > a then b = b - a" },
    Sample { name: "Divide", about: "1000 by 7: a times, d over", text: "d = 1000\nb = 7\nloop\nif d >= b then a = a + 1\nif d >= b then d = d - b" },
    Sample { name: "Square root", about: "of 5000, into a", text: "d = 5000\nb = 1\nloop\nif d >= b then a = a + 1\nif d >= b then d = d - b\nb = a + a + 1" },
];
