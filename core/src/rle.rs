//! Patterns as text, in the run length format Life programs have shared since
//! the 1980s: `x = 3, y = 3` and then `bob$2bo$3o!`. Your drawing is kept this way.

use core::fmt::{self, Write};

use crate::grid::{self, LAYER, LAYERS};
use crate::pack::Pack;
use crate::rule::{Rule, LIFE};

/// Farther out than this nothing is read.
pub const FAR: i32 = 1 << 20;
/// A drawing of more blocks of eight by eight than this is not read, and not kept:
/// 32 KB.
pub const MOST: usize = 2000;

/// What a drawing was made on: 0.1 had boards, of two sizes. And the rule it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    pub w: i32,
    pub h: i32,
    pub rule: Rule,
}

impl Board {
    pub fn good(&self) -> bool { (3..=512).contains(&self.w) && (3..=512).contains(&self.h) }
}

/// The usual one.
pub const BOARD: Board = Board { w: 84, h: 104, rule: LIFE };

/// The live cells with their place, so that reading gives exactly the same.
pub fn drawing(p: &Pack, board: Board) -> String {
    let all = |out: &mut dyn Write| {
        let b = grid::flat(p, board.rule);
        if let Some(b) = b {
            writeln!(out, "#CXRLE Pos={},{}", b.x0, b.y0)?;
        }
        writeln!(out, "#C board {} {}", board.w, board.h)?;
        writeln!(out, "x = {}, y = {}, rule = {}", b.map_or(0, |b| b.width()), b.map_or(0, |b| b.height()), board.rule.text())?;
        write_body(p, board.rule, out)
    };
    crate::files::sheet(usize::MAX, all).unwrap_or_default()
}

/// `bob$2bo$3o!`, in lines of 70 letters at most.
/// Cells that fade are `B`, `C` and so on, and then live ones are `A`.
pub fn write_body(p: &Pack, rule: Rule, out: &mut dyn Write) -> fmt::Result {
    let Some(b) = grid::flat(p, rule) else { return out.write_char('!') };
    let mut line = 0;
    let mut put = |out: &mut dyn Write, n: i32, c: char| {
        if n > 0 {
            let s = if n > 1 { format!("{n}{c}") } else { c.to_string() };
            if line + s.len() > 70 {
                out.write_char('\n')?;
                line = 0;
            }
            line += s.len();
            out.write_str(&s)?;
        }
        fmt::Result::Ok(())
    };
    let (mut x, mut y) = (b.x0 as i32, b.y0 as i32);
    if rule.kinds > 2 {
        for cy in b.y0 as i32..=b.y1 as i32 {
            let mut row = [0u8; grid::WIDE as usize];
            for l in 0..LAYERS as i32 {
                // 128 for one that lives, and otherwise for how long it has been fading.
                p.row(cy + l * LAYER).for_each(|x| row[x as usize % grid::WIDE as usize] |= if l == 0 { 128 } else { 1 << (l - 1) });
            }
            let mut x = b.x0 as i32;
            put(out, cy - y, '$')?;
            y = cy;
            while let Some(from) = (x..=b.x1 as i32).find(|x| row[*x as usize] != 0) {
                let k = row[from as usize];
                let to = (from..=b.x1 as i32).find(|x| row[*x as usize] != k).unwrap_or(b.x1 as i32 + 1);
                put(out, from - x, '.')?;
                put(out, to - from, if k >= 128 { 'A' } else { (b'A' + k) as char })?;
                x = to;
            }
        }
        return out.write_char('!');
    }
    for cy in p.block_rows().flat_map(|r| r * 8..r * 8 + 8) {
        let mut row = p.row(cy).peekable();
        while let Some(cx) = row.next() {
            let mut n = 1;
            while row.next_if_eq(&(cx + n)).is_some() {
                n += 1;
            }
            if cy > y {
                put(out, cy - y, '$')?;
                (x, y) = (b.x0 as i32, cy);
            }
            put(out, cx - x, 'b')?;
            put(out, n, 'o')?;
            x = cx + n;
        }
    }
    out.write_char('!')
}

/// A saved drawing, from this version or from 0.1: its cells and its board.
/// `None` for anything that isn't one.
pub fn read_drawing(text: &str) -> Option<(Pack, Board)> {
    let (mut at, mut board) = ((0, 0), None);
    let mut rest = text;
    let size = loop {
        let (line, after) = rest.split_once('\n')?;
        rest = after;
        if let Some(p) = line.strip_prefix("#CXRLE Pos=") {
            let (x, y) = p.split_once(',')?;
            at = (x.trim().parse().ok()?, y.trim().parse().ok()?);
        } else if let Some(b) = line.strip_prefix("#C board ") {
            let (w, h) = b.split_once(' ')?;
            board = Some((w.trim().parse().ok()?, h.trim().parse().ok()?));
        } else if !line.starts_with('#') {
            let mut size = line.split(',').take(2).map(|p| p.split_once('=')?.1.trim().parse::<i32>().ok());
            let rule = line.split_once("rule = ").map_or("", |r| r.1);
            break Board { w: size.next()??, h: size.next()??, rule: Rule::read(rule).ok()? };
        }
    };
    // 0.1 saved the whole board, and its size was the board's.
    let board = board.map_or(size, |(w, h)| Board { w, h, rule: size.rule });
    if !board.good() || !(-FAR..=FAR).contains(&at.0) || !(-FAR..=FAR).contains(&at.1) {
        return None;
    }
    // It has to end with its own end, not with a mistake or in the middle.
    body(rest, Some(size), at, size.rule.kinds).ok().map(|p| (p, board))
}

/// Why it can't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// No end.
    Cut,
    /// It doesn't belong there.
    Sign(char),
    /// More than [`MOST`].
    Big,
    /// Out of its own size, or too far away for anything.
    Far,
}

/// The cells of `bob$2bo$3o!`, moved by `at`. More than two kinds come in the layers of a
/// [`grid::Grid`], and must fit in it.
pub fn body(text: &str, size: Option<Board>, at: (i32, i32), kinds: u8) -> Result<Pack, Wrong> {
    let size = size.unwrap_or(if kinds > 2 { Board { w: grid::WIDE, h: grid::HIGH, rule: LIFE } } else { Board { w: FAR, h: FAR, rule: LIFE } });
    let mut body = Body { letters: text.chars(), size, x: 0, y: 0, left: 0, kinds, layers: 0, more: 0, over: false, wrong: None };
    let cells = body.by_ref().map(|(x, y)| (x + at.0, y + at.1));
    if kinds > 2 {
        let p = grid::gather(cells);
        return body.wrong.map_or(p.ok_or(Wrong::Far), Err);
    }
    let p = Pack::from_cells_within(cells, MOST);
    match (body.wrong, p) {
        (Some(w), _) => Err(w),
        (None, p) => p.ok_or(Wrong::Big),
    }
}

/// Reads one live cell after the other, so that they are never all in memory.
struct Body<'a> {
    letters: std::str::Chars<'a>,
    size: Board,
    x: i32,
    y: i32,
    /// Cells of a run that are still to come.
    left: i32,
    kinds: u8,
    /// The layers its cells are in, and those the present one is still to be put in.
    layers: u8,
    more: u8,
    over: bool,
    wrong: Option<Wrong>,
}

impl Body<'_> {
    /// Up to the next run of live cells, or the end.
    fn go_on(&mut self) -> Result<(), Wrong> {
        let mut n = 0i32;
        loop {
            let c = self.letters.next().ok_or(Wrong::Cut)?;
            if c.is_whitespace() {
                continue;
            }
            if let Some(d) = c.to_digit(10) {
                n = n.checked_mul(10).and_then(|n| n.checked_add(d as i32)).filter(|n| *n <= FAR).ok_or(Wrong::Far)?;
                continue;
            }
            let run = std::mem::take(&mut n).max(1);
            match c {
                'b' | '.' if c == 'b' || self.kinds > 2 => self.x = (self.x + run).min(FAR * 2),
                '$' => (self.x, self.y) = (0, (self.y + run).min(FAR * 2)),
                'o' | 'A'..='Z' if c == 'o' || self.kinds > 2 && (c as u8) < b'A' + self.kinds - 1 => {
                    if self.x + run > self.size.w || self.y >= self.size.h {
                        return Err(Wrong::Far);
                    }
                    self.left = run;
                    self.layers = if matches!(c, 'o' | 'A') { 1 } else { (c as u8 - b'A') << 1 };
                    return Ok(());
                }
                '!' => {
                    self.over = true;
                    return Ok(());
                }
                c => return Err(Wrong::Sign(c)),
            }
        }
    }
}

impl Iterator for Body<'_> {
    type Item = (i32, i32);

    fn next(&mut self) -> Option<(i32, i32)> {
        if self.more != 0 {
            let l = self.more.trailing_zeros() as i32;
            self.more &= self.more - 1;
            return Some((self.x - 1, self.y + l * LAYER));
        }
        if self.left == 0 && !self.over {
            if let Err(w) = self.go_on() {
                (self.over, self.wrong) = (true, Some(w));
            }
        }
        if self.over {
            return None;
        }
        (self.left, self.x, self.more) = (self.left - 1, self.x + 1, self.layers);
        self.next()
    }
}
