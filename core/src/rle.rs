//! Boards as text, in the run length format Life programs have shared since
//! the 1980s: `x = 3, y = 3` and then `bo$2bo$3o!`. Your drawing is kept this way.

use crate::Life;

/// The largest board that is read back.
const MOST: usize = 128;

pub fn to_rle(l: &Life) -> String {
    let mut out = format!("x = {}, y = {}, rule = B3/S23\n", l.width(), l.height());
    let put = |out: &mut String, n: usize, c: char| {
        if n > 1 {
            out.push_str(&n.to_string());
        }
        if n > 0 {
            out.push(c);
        }
    };
    let mut ends = 0;
    for y in 0..l.height() {
        let mut x = 0;
        for (start, len) in l.row_runs(y) {
            put(&mut out, std::mem::take(&mut ends), '$');
            put(&mut out, start - x, 'b');
            put(&mut out, len, 'o');
            x = start + len;
        }
        ends += 1;
    }
    out.push('!');
    out
}

/// Width, height and live cells. `None` for anything that isn't such a board.
#[allow(clippy::type_complexity)]
pub fn from_rle(text: &str) -> Option<(usize, usize, Vec<(usize, usize)>)> {
    let (head, body) = text.split_once('\n')?;
    let mut size = head.split(',').take(2).map(|p| p.split_once('=')?.1.trim().parse::<usize>().ok());
    let (w, h) = (size.next()??, size.next()??);
    if !(3..=MOST).contains(&w) || !(3..=MOST).contains(&h) {
        return None;
    }
    let (mut x, mut y, mut n, mut cells) = (0, 0, 0usize, Vec::new());
    for c in body.chars().filter(|c| !c.is_whitespace()) {
        if let Some(d) = c.to_digit(10) {
            n = n * 10 + d as usize;
            if n > MOST {
                return None;
            }
            continue;
        }
        let run = std::mem::take(&mut n).max(1);
        match c {
            'b' => x += run,
            'o' if x + run <= w && y < h => {
                cells.extend((x..x + run).map(|x| (x, y)));
                x += run;
            }
            '$' => (x, y) = (0, y + run),
            '!' => return Some((w, h, cells)),
            _ => return None,
        }
    }
    None // cut short
}
