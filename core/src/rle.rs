//! Patterns as text, in the run length format Life programs have shared since
//! the 1980s: `x = 3, y = 3` and then `bob$2bo$3o!`. Your drawing is kept this way.

use crate::pack::Pack;

/// Farther out than this nothing is read.
const FAR: i32 = 1 << 20;
/// More cells than this are not read.
const MOST: usize = 60_000;

/// What a drawing was made on: 0.1 had boards, of two sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    pub w: i32,
    pub h: i32,
}

/// The usual one.
pub const BOARD: Board = Board { w: 84, h: 104 };

/// The live cells with their place, so that reading gives exactly the same.
pub fn drawing(p: &Pack, board: Board) -> String {
    let Some(b) = p.bounds() else { return format!("#C board {} {}\nx = 0, y = 0, rule = B3/S23\n!", board.w, board.h) };
    let mut out = format!(
        "#CXRLE Pos={},{}\n#C board {} {}\nx = {}, y = {}, rule = B3/S23\n",
        b.x0, b.y0, board.w, board.h, b.width(), b.height()
    );
    body(p, &mut out);
    out
}

/// `bob$2bo$3o!`, in lines of 70 letters at most.
fn body(p: &Pack, out: &mut String) {
    let Some(b) = p.bounds() else { return out.push('!') };
    let mut cells: Vec<(i32, i32)> = p.cells().map(|(x, y)| (y, x)).collect();
    cells.sort_unstable();
    let mut line = 0;
    let mut put = |out: &mut String, n: i32, c: char| {
        if n > 0 {
            let s = if n > 1 { format!("{n}{c}") } else { c.to_string() };
            if line + s.len() > 70 {
                out.push('\n');
                line = 0;
            }
            line += s.len();
            out.push_str(&s);
        }
    };
    let (mut x, mut y) = (b.x0 as i32, b.y0 as i32);
    let mut i = 0;
    while i < cells.len() {
        let (cy, cx) = cells[i];
        let mut n = 1;
        while cells.get(i + n) == Some(&(cy, cx + n as i32)) {
            n += 1;
        }
        if cy > y {
            put(out, cy - y, '$');
            (x, y) = (b.x0 as i32, cy);
        }
        put(out, cx - x, 'b');
        put(out, n as i32, 'o');
        x = cx + n as i32;
        i += n;
    }
    out.push('!');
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
    let ok = |b: &Board| (3..=512).contains(&b.w) && (3..=512).contains(&b.h);
    if !ok(&board) || !(-FAR..=FAR).contains(&at.0) || !(-FAR..=FAR).contains(&at.1) {
        return None;
    }
    let cells = read_body(rest, size)?;
    Some((Pack::from_cells(cells.into_iter().map(|(x, y)| (x + at.0, y + at.1))), board))
}

fn read_body(body: &str, size: Board) -> Option<Vec<(i32, i32)>> {
    let (mut x, mut y, mut n, mut cells) = (0i32, 0i32, 0i32, Vec::new());
    for c in body.chars().filter(|c| !c.is_whitespace()) {
        if let Some(d) = c.to_digit(10) {
            n = n.checked_mul(10)?.checked_add(d as i32).filter(|n| *n <= FAR)?;
            continue;
        }
        let run = std::mem::take(&mut n).max(1);
        match c {
            'b' => x = (x + run).min(FAR * 2),
            'o' if x + run <= size.w && y < size.h && cells.len() + run as usize <= MOST => {
                cells.extend((x..x + run).map(|x| (x, y)));
                x += run;
            }
            '$' => (x, y) = (0, (y + run).min(FAR * 2)),
            '!' => return Some(cells),
            _ => return None,
        }
    }
    None // cut short
}
