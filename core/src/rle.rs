//! Patterns as text, in the run length format Life programs have shared since
//! the 1980s: `x = 3, y = 3` and then `bob$2bo$3o!`. Your drawing is kept this way.

use core::fmt::{self, Write};

use crate::pack::Pack;

/// Farther out than this nothing is read.
pub const FAR: i32 = 1 << 20;
/// A drawing of more blocks of eight by eight than this is not read, and not kept:
/// 32 KB.
pub const MOST: usize = 2000;

/// What a drawing was made on: 0.1 had boards, of two sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    pub w: i32,
    pub h: i32,
}

impl Board {
    pub fn good(&self) -> bool { (3..=512).contains(&self.w) && (3..=512).contains(&self.h) }
}

/// The usual one.
pub const BOARD: Board = Board { w: 84, h: 104 };

/// The live cells with their place, so that reading gives exactly the same.
pub fn drawing(p: &Pack, board: Board) -> String {
    let all = |out: &mut dyn Write| {
        if let Some(b) = p.bounds() {
            writeln!(out, "#CXRLE Pos={},{}", b.x0, b.y0)?;
        }
        writeln!(out, "#C board {} {}", board.w, board.h)?;
        writeln!(out, "x = {}, y = {}, rule = B3/S23", p.bounds().map_or(0, |b| b.width()), p.bounds().map_or(0, |b| b.height()))?;
        write_body(p, out)
    };
    crate::files::sheet(usize::MAX, all).unwrap_or_default()
}

/// `bob$2bo$3o!`, in lines of 70 letters at most.
pub fn write_body(p: &Pack, out: &mut dyn Write) -> fmt::Result {
    let Some(b) = p.bounds() else { return out.write_char('!') };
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
            board = Some(Board { w: w.trim().parse().ok()?, h: h.trim().parse().ok()? });
        } else if !line.starts_with('#') {
            let mut size = line.split(',').take(2).map(|p| p.split_once('=')?.1.trim().parse::<i32>().ok());
            break Board { w: size.next()??, h: size.next()?? };
        }
    };
    // 0.1 saved the whole board, and its size was the board's.
    let board = board.unwrap_or(size);
    if !board.good() || !(-FAR..=FAR).contains(&at.0) || !(-FAR..=FAR).contains(&at.1) {
        return None;
    }
    // It has to end with its own end, not with a mistake or in the middle.
    body(rest, Some(size), at).ok().map(|p| (p, board))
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

/// The cells of `bob$2bo$3o!`, moved by `at`.
pub fn body(text: &str, size: Option<Board>, at: (i32, i32)) -> Result<Pack, Wrong> {
    let size = size.unwrap_or(Board { w: FAR, h: FAR });
    let mut body = Body { letters: text.chars(), size, x: 0, y: 0, left: 0, over: false, wrong: None };
    let p = Pack::from_cells_within(body.by_ref().map(|(x, y)| (x + at.0, y + at.1)), MOST);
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
                'b' => self.x = (self.x + run).min(FAR * 2),
                '$' => (self.x, self.y) = (0, (self.y + run).min(FAR * 2)),
                'o' if self.x + run <= self.size.w && self.y < self.size.h => {
                    self.left = run;
                    return Ok(());
                }
                'o' => return Err(Wrong::Far),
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
        if self.left == 0 && !self.over {
            if let Err(w) = self.go_on() {
                (self.over, self.wrong) = (true, Some(w));
            }
        }
        if self.over {
            return None;
        }
        (self.left, self.x) = (self.left - 1, self.x + 1);
        Some((self.x - 1, self.y))
    }
}
