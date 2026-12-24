//! Pattern files, in and out: run length (RLE), plain text (.cells) and macrocell
//! (.mc), the three other Life programs read. What can't be read is refused in a
//! sentence that says what is wrong with it, and nothing changes.

use std::fmt::{self, Write};
use std::rc::Rc;

use crate::hash::Hash;
use crate::grid;
use crate::pack::Pack;
use crate::rle::{self, Board, Wrong, BOARD, FAR, MOST};
use crate::rule::{Rule, LIFE};
use crate::say::commas;

/// The longest file that is read.
pub const LONGEST: usize = 32 * 1024;

/// What was in a file.
pub struct Found {
    pub name: String,
    pub what: What,
}

#[derive(Clone, PartialEq, Eq)]
pub enum What {
    Cells(Pack, Board),
    /// A macrocell file that was looked through and is in order. It may hold more than
    /// can be listed: only the quadtree can, see [`tree`].
    Tree(Rc<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rle,
    Cells,
    Macrocell,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Rle, Kind::Cells, Kind::Macrocell];

    pub fn ending(self) -> &'static str {
        match self {
            Kind::Rle => "rle",
            Kind::Cells => "cells",
            Kind::Macrocell => "mc",
        }
    }
}

/// Read any of the three. This takes little memory: a universe can be there meanwhile.
pub fn read(bytes: &[u8]) -> Result<Found, String> {
    if bytes.len() > LONGEST {
        return Err(format!("This file has {} KB. The most that fits here is {} KB.", commas(bytes.len() as u64 / 1024 + 1), LONGEST / 1024));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "This is not a text file. A pattern file is: RLE, .cells or .mc.")?;
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).ok_or("There is nothing in this file.")?;
    if first.starts_with("[M2]") {
        return macrocell(text);
    }
    let plain = |l: &str| !l.is_empty() && l.chars().all(|c| matches!(c, '.' | 'O' | 'o' | '*'));
    let looks_plain = text.lines().map(str::trim_end).find(|l| !l.is_empty() && !l.starts_with('!')).is_some_and(plain);
    if first.starts_with('!') || looks_plain {
        return cells(text);
    }
    if first.starts_with('#') || first.starts_with('x') || first.ends_with('!') || first.contains('$') {
        return run_length(text);
    }
    Err("This doesn't look like a pattern. RLE, .cells and .mc files can be read.".into())
}

/// Somebody else's words, short and in signs the screen has.
fn tidy(s: &str, most: usize) -> String {
    let s: String = s.trim().chars().map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' }).collect();
    s.chars().take(most).collect::<String>().trim_end().into()
}

const NAME: usize = 28;
/// Blocks of a pattern that may be there twice for a moment.
const SMALL: usize = 500;

fn too_many() -> String { format!("This pattern is too big here: more than {} squares of 8 by 8 cells.", commas(MOST as u64)) }

fn run_length(text: &str) -> Result<Found, String> {
    let (mut name, mut at, mut board) = (String::new(), (0, 0), None);
    let (mut size, mut rule) = (None, LIFE);
    let mut rest = text;
    while let Some((line, after)) = rest.split_once('\n').or((!rest.is_empty()).then_some((rest, ""))) {
        let l = line.trim();
        if let Some(n) = l.strip_prefix("#N") {
            name = tidy(n, NAME);
        } else if let Some((x, y)) = l.strip_prefix("#CXRLE Pos=").and_then(|p| p.split_whitespace().next()?.split_once(',')) {
            at = (x.parse().unwrap_or(0), y.parse().unwrap_or(0));
        } else if let Some((w, h)) = l.strip_prefix("#C board ").and_then(|b| b.split_once(' ')) {
            board = w.parse().ok().zip(h.parse().ok()).map(|(w, h)| Board { w, h, rule: LIFE }).filter(Board::good);
        } else if l.starts_with('x') && l.contains('=') {
            let field = |k: &str| l.split(',').filter_map(|p| p.split_once('=')).find(|p| p.0.trim() == k).map(|p| p.1.trim());
            // The rule may have a comma of its own.
            rule = Rule::read(l.split_once("rule").and_then(|r| r.1.split_once('=')).map_or("", |r| r.1))?;
            let n = |k: &str| field(k).and_then(|v| v.parse::<i32>().ok()).filter(|n| (0..=FAR).contains(n));
            size = Some(n("x").zip(n("y")).ok_or("The line with x = and y = can't be read.")?);
            rest = after;
            break;
        } else if !l.is_empty() && !l.starts_with('#') {
            break;
        }
        rest = after;
    }
    if !(-FAR..=FAR).contains(&at.0) || !(-FAR..=FAR).contains(&at.1) {
        at = (0, 0);
    }
    // More than two kinds have a world of a certain size: there it goes to the middle, or where
    // it was if it comes from here.
    let at = if rule.kinds > 2 && board.is_none() { (0, 0) } else { at };
    let p = rle::body(rest, None, at, rule.kinds).map_err(|w| match w {
        Wrong::Cut => "The end of this file is missing: there is no ! in it.".to_string(),
        Wrong::Sign(c) if c.is_ascii_uppercase() || c == '.' => format!("This pattern has cells of more kinds than its rule, {}.", rule.text()),
        Wrong::Sign(c) => format!("There is a sign in it that doesn't belong there: {}", tidy(&c.to_string(), 1)),
        Wrong::Big => too_many(),
        Wrong::Far if rule.kinds > 2 => format!("This pattern is too large: a world with fading cells has {} by {} here.", grid::WIDE, grid::HIGH),
        Wrong::Far => "This pattern reaches farther than a million cells. A .mc file could hold it.".into(),
    })?;
    // The size in the first line is only a promise. If it is too small something is missing or wrong.
    if let (Some((w, h)), Some(b)) = (size, grid::flat(&p, rule)) {
        if b.x1 - at.0 as i64 >= w as i64 || b.y1 - at.1 as i64 >= h as i64 {
            return Err(format!("It says it is {w} by {h} cells, but there is more in it. The file is damaged."));
        }
    }
    found(name, p, board, rule)
}

fn found(name: String, p: Pack, board: Option<Board>, rule: Rule) -> Result<Found, String> {
    if p.is_empty() {
        return Err("There is no live cell in this file.".into());
    }
    let usual = if rule.kinds > 2 { crate::worlds::board(rule) } else { Board { rule, ..BOARD } };
    // What has a place keeps it; everything else goes to the middle.
    let p = match grid::flat(&p, rule) {
        Some(b) if board.is_none() => {
            let (dx, dy) = (usual.w as i64 / 2 - (b.x0 + b.x1 + 1).div_euclid(2), usual.h as i64 / 2 - (b.y0 + b.y1 + 1).div_euclid(2));
            // A large one goes there by whole blocks: that needs no memory.
            if p.blocks().len() < SMALL || rule.kinds > 2 { p.moved(dx as i32, dy as i32) } else { p.moved_blocks((dx >> 3) as i32, (dy >> 3) as i32) }
        }
        _ => p,
    };
    Ok(Found { name, what: What::Cells(p, board.map_or(usual, |b| Board { rule, ..b })) })
}

fn cells(text: &str) -> Result<Found, String> {
    let mut name = String::new();
    let (mut wrong, mut far, mut rule) = (None, false, Ok(LIFE));
    let mut y = -1;
    let all = text.lines().filter(|l| {
        if let Some(n) = l.trim_start_matches(['!', ' ']).strip_prefix("Name:") {
            name = tidy(n, NAME);
        } else if let Some(r) = l.trim_start_matches(['!', ' ']).strip_prefix("Rule:") {
            rule = Rule::read(r);
        }
        !l.starts_with('!')
    });
    let p = Pack::from_cells_within(
        all.flat_map(|l| {
            y += 1;
            let y = y;
            l.trim_end().chars().enumerate().map(move |(x, c)| (x as i32, y, c))
        })
        .inspect(|&(_, _, c)| {
            if !matches!(c, '.' | 'O' | 'o' | '*' | ' ') {
                wrong = wrong.or(Some(c));
            }
        })
        .filter(|c| matches!(c.2, 'O' | 'o' | '*'))
        .map(|(x, y, _)| {
            far |= x > FAR || y > FAR;
            (x, y)
        }),
        MOST,
    );
    if let Some(c) = wrong {
        return Err(format!("A .cells file has only dots and the letter O. This one has: {}", tidy(&c.to_string(), 1)));
    }
    let rule = rule.and_then(|r| if r.kinds > 2 { Err("A .cells file has only two kinds of cells, and its rule needs more.".into()) } else { Ok(r) })?;
    found(name, p.ok_or_else(too_many)?, None, rule)
}

/// The squares of a macrocell file, one line each. `None` in place of a damaged one.
fn squares(text: &str) -> impl Iterator<Item = Option<Line>> + '_ {
    let lines = text.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines.map(|l| if l.starts_with(['.', '*', '$']) { leaf(l) } else { node(l) })
}

fn macrocell(text: &str) -> Result<Found, String> {
    let mut name = String::new();
    for l in text.lines().skip(1) {
        if let Some(r) = l.strip_prefix("#R") {
            if Rule::read(r)?.kinds > 2 {
                return Err("This macrocell file has more than two kinds of cells. An RLE file of it could be read.".into());
            }
        } else if let Some(n) = l.strip_prefix("#N") {
            name = tidy(n, NAME);
        }
    }
    // The size of every square so far, and whether anybody lives there.
    let mut there: Vec<(u8, bool)> = vec![(0, false)];
    for s in squares(text) {
        let line = there.len();
        let damaged = |why: &str| format!("Square {} {why}. The file is damaged.", commas(line as u64));
        let (level, bits, kids) = s.ok_or_else(|| damaged("can't be read"))?;
        if level > HIGHEST {
            return Err("This pattern is wider than the numbers here can say.".into());
        }
        let mut alive = bits != 0;
        for k in kids.into_iter().filter(|k| *k > 0) {
            let k = there.get(k as usize).filter(|k| k.0 == level - 1).ok_or_else(|| damaged("is made of others that don't fit"))?;
            alive |= k.1;
        }
        there.push((level, alive));
    }
    match there.last() {
        Some((0, _)) | None => Err("There are no squares in this file. Is it cut off?".into()),
        Some((_, false)) => Err("There is no live cell in this file.".into()),
        _ => Ok(Found { name, what: What::Tree(text.into()) }),
    }
}

/// The universe in a macrocell file that [`read`] found in order.
pub fn tree(text: &str) -> Option<Hash> { Hash::from_tree(crate::universe::NODES, squares(text).flatten()).ok()? }

/// Its rule.
pub fn rule_of(text: &str) -> Rule { text.lines().find_map(|l| Rule::read(l.strip_prefix("#R")?).ok()).unwrap_or(LIFE) }

type Line = (u8, u64, [u32; 4]);
/// The largest square that is read: 2 to this many cells wide.
const HIGHEST: u8 = 56;

/// `.*$*$` and so on: eight rows of eight.
fn leaf(l: &str) -> Option<Line> {
    let (mut x, mut y, mut bits) = (0, 0, 0u64);
    for c in l.chars() {
        match c {
            '$' => (x, y) = (0, y + 1),
            '.' | '*' if x < 8 && y < 8 => {
                bits |= ((c == '*') as u64) << (y * 8 + x);
                x += 1;
            }
            _ => return None,
        }
    }
    (y <= 8).then_some((3, bits, [0; 4]))
}

/// `5 1 0 2 3`: its size and the numbers of its quarters, among those before it.
fn node(l: &str) -> Option<Line> {
    let mut v = l.split_whitespace().map(|v| v.parse::<u32>().ok());
    let level = v.next()??;
    let mut kids = [0; 4];
    for k in &mut kids {
        *k = v.next()??;
    }
    // Squares of two and four cells are only in files with more than two kinds of cells.
    (v.next().is_none() && (4..=100).contains(&level)).then_some((level as u8, 0, kids))
}

/// Write cells as a file. An error only comes from `out`, which may be full, or from cells
/// of more kinds than this sort of file knows.
pub fn write_cells(kind: Kind, name: &str, generation: u64, p: &Pack, rule: Rule, out: &mut dyn Write) -> fmt::Result {
    let b = grid::flat(p, rule);
    if kind == Kind::Rle {
        writeln!(out, "#N {name}\n#C {}", note(generation))?;
        if let Some(b) = b {
            writeln!(out, "#CXRLE Pos={},{} Gen={generation}", b.x0, b.y0)?;
        }
        writeln!(out, "x = {}, y = {}, rule = {}", b.map_or(0, |b| b.width()), b.map_or(0, |b| b.height()), rule.text())?;
        rle::write_body(p, rule, out)?;
        return out.write_char('\n');
    }
    if rule.kinds > 2 {
        return Err(fmt::Error);
    }
    writeln!(out, "!Name: {name}\n!{}", note(generation))?;
    if rule != LIFE {
        writeln!(out, "!Rule: {}", rule.text())?;
    }
    let Some(b) = b else { return Ok(()) };
    for y in b.y0..=b.y1 {
        let mut at = b.x0 as i32;
        for x in p.row(y as i32) {
            for _ in at..x {
                out.write_char('.')?;
            }
            out.write_char('O')?;
            at = x + 1;
        }
        out.write_char('\n')?;
    }
    Ok(())
}

fn note(generation: u64) -> String { format!("Generation {}. Written by Life on a Precursor.", commas(generation)) }

/// Write a quadtree as a macrocell file.
pub fn write_tree(name: &str, generation: u64, h: &Hash, out: &mut dyn Write) -> fmt::Result {
    writeln!(out, "[M2] (Life on a Precursor)\n#R {}\n#N {name}\n#C {}", h.rule().text(), note(generation))?;
    let mut went = Ok(());
    h.tree(|level, bits, kids| {
        if went.is_ok() {
            went = square(out, level, bits, kids);
        }
    });
    went
}

fn square(out: &mut dyn Write, level: u8, bits: u64, kids: [u32; 4]) -> fmt::Result {
    if level > 3 {
        return writeln!(out, "{level} {} {} {} {}", kids[0], kids[1], kids[2], kids[3]);
    }
    let rows = bits.to_le_bytes();
    for r in &rows[..rows.iter().rposition(|r| *r != 0).map_or(1, |r| r + 1)] {
        for x in 0..8 - r.leading_zeros() {
            out.write_char(if r >> x & 1 == 1 { '*' } else { '.' })?;
        }
        out.write_char('$')?;
    }
    out.write_char('\n')
}

/// Text made by `f`, if it takes no more than `room` bytes. It is made twice: the first
/// time only its length is measured, and so it never needs more memory than that.
pub fn sheet(room: usize, mut f: impl FnMut(&mut dyn Write) -> fmt::Result) -> Option<String> {
    let mut long = Measure { long: 0, room };
    f(&mut long).ok()?;
    let mut text = String::with_capacity(long.long);
    f(&mut text).ok()?;
    Some(text)
}

struct Measure {
    long: usize,
    room: usize,
}

impl Write for Measure {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.long += s.len();
        if self.long > self.room { Err(fmt::Error) } else { Ok(()) }
    }
}
