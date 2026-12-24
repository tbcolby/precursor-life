//! What the computer made of cells looks like.

use super::*;
use crate::program::{LINES, NAMES, SAMPLES};
use crate::wire::{Board, Cell};

/// Where the board begins under what is written above it.
const TOP: i32 = 130;

pub fn page<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    p.clear();
    let w = p.size().0;
    let c = &d.computing;
    if let Some(m) = &c.machine {
        match c.close {
            Some(at) => close(p, &m.board, at),
            None => far(p, &m.board),
        }
    }
    p.fill(area(0, SKY, w, 1), Ink::Dark);
    match d.page {
        Page::Programs => programs(d, p),
        Page::Compute => at_work(d, p),
        _ => typing(d, p),
    }
    if d.night {
        turn(p, 0);
    }
}

/// All of it, two dots a cell: a dot for wire, four for an electron.
fn far(p: &mut Picture, b: &Board) {
    let at = |x: i32, y: i32| (WIDE / 2 - 157 + 2 * x, TOP + 2 * y);
    for (x, y) in b.cells() {
        let (px, py) = at(x, y);
        p.fill(area(px, py, 1, 1), Ink::Dark);
    }
    for (x, y) in b.heads() {
        let (px, py) = at(x, y);
        p.fill(area(px - 1, py - 1, 3, 3), Ink::Dark);
    }
    for (x, y, text) in [(66, 98, "memory"), (113, 16, "sum"), (15, 16, "result")] {
        let (px, py) = at(x, y);
        p.text(px, py, Face::Small, Ink::Dark, text);
    }
}

/// From close, six dots a cell.
fn close(p: &mut Picture, b: &Board, (cx, cy): (i32, i32)) {
    const DOTS: i32 = 6;
    let (l, t) = (cx - WIDE / DOTS / 2, cy - SKY / DOTS / 2);
    for y in 0..=SKY / DOTS {
        for x in 0..=WIDE / DOTS {
            let (px, py) = (x * DOTS, y * DOTS);
            match b.at(l + x, t + y) {
                Cell::Empty => {}
                Cell::Wire => p.fill(area(px + 2, py + 2, 2, 2), Ink::Dark),
                Cell::Head => p.fill(area(px, py, 6, 6), Ink::Dark),
                Cell::Tail => p.frame(area(px + 1, py + 1, 4, 4), 1, Ink::Dark),
            }
        }
    }
}

fn programs<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let c = &d.computing;
    let own = match c.yours.lines().count() {
        0 => "nothing yet".into(),
        1 => "1 line".into(),
        n => format!("{n} lines"),
    };
    let rows = SAMPLES.iter().map(|s| (s.name.to_string(), s.about.to_string())).chain([("Your own program".into(), own)]);
    table(p, false, "A computer made of cells", "", rows, c.at, SAMPLES.len() + 1);
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, c.name());
    let what = match &d.say {
        Some((s, _)) => s.as_str(),
        None if c.machine.is_none() => "Type a program, and cells will work it out.",
        None => "3,953 cells of wire. Each light is a one.",
    };
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, what);
    p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, "A cell lights up if one or two neighbors did. No other rule.");
    p.text(LEFT, SKY + 52, Face::Small, Ink::Dark, "Memory, adder and decisions are made of that alone.");
    let a = if c.machine.is_some() { "Enter run it   E change it" } else { "Enter type it" };
    hints(p, &format!("\u{2191} \u{2193} choose   {a}"), "Backspace back");
}

fn at_work<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let c = &d.computing;
    let Some(m) = &c.machine else { return };
    if c.close.is_none() {
        // The program, with the line that is read now, and what is in the memory.
        let row = m.reader.row();
        let lines: Vec<&str> = c.text().lines().collect();
        let from = row.unwrap_or(0).saturating_sub(4).min(lines.len().saturating_sub(9));
        for (i, l) in lines.iter().enumerate().skip(from).take(9) {
            let y = 6 + (i - from) as i32 * 13;
            p.text(LEFT + 2, y, Face::Small, Ink::Dark, l);
            if row == Some(i) {
                p.fill(area(LEFT - 3, y - 2, 196, 13), Ink::Flip);
            }
        }
        for (i, n) in NAMES.iter().enumerate() {
            let y = 5 + i as i32 * 24;
            p.text(216, y + 3, Face::Bold, Ink::Dark, &n.to_string());
            p.right(RIGHT, y, Face::Big, Ink::Dark, &signed(m.memory[i]));
        }
    }
    let y = SKY + 8;
    for (x, what, n) in [(LEFT, "generation", m.board.age), (128, "electrons", m.board.electrons() as u64), (228, "lines done", m.reader.done)] {
        p.text(x, y, Face::Small, Ink::Dark, what);
        number(p, x, y + 13, 96, n);
    }
    let news = match &d.say {
        Some((s, _)) => s.clone(),
        None if m.over() => "Done.".into(),
        None if d.paused => "Stopped.".into(),
        None if c.shown < 60 => "The program goes in as electrons, like punched tape.".into(),
        None if c.shown < 120 => "Four numbers go round in the loop below: the memory.".into(),
        None if c.shown < 180 => "What comes out goes through the adder, bit by bit.".into(),
        None => match c.real {
            Some(n) => format!("{}: {} generations a second.", c.name(), commas(n)),
            None => format!("{}.", c.name()),
        },
    };
    p.text(LEFT, SKY + 50, Face::Bold, Ink::Dark, &news);
    let a = if m.over() { "R again   E change the program" } else if d.paused { "Space go   . one generation   R again   E change it" } else { "Space stop   1 to 9 + - speed   R again   E change it" };
    let b = if c.close.is_some() { "arrows look around   X all of it   Backspace back" } else { "Z closer   N night or day   Backspace back" };
    hints(p, a, b);
}

/// A number that may be below zero.
fn signed(n: i32) -> String { if n < 0 { format!("-{}", commas(n.unsigned_abs() as u64)) } else { commas(n as u64) } }

fn typing<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let c = &d.computing;
    p.text(LEFT, 7, Face::Bold, Ink::Dark, "Your own program");
    p.fill(area(0, 23, WIDE, 1), Ink::Dark);
    let wrong = d.typed();
    for (i, l) in c.yours.split('\n').enumerate() {
        let y = 31 + 18 * i as i32;
        p.right(LEFT + 18, y + 1, Face::Small, Ink::Dark, &(i + 1).to_string());
        p.text(LEFT + 28, y, Face::Bold, Ink::Dark, l);
        if i == c.cursor.0 {
            let before: String = l.chars().take(c.cursor.1).collect();
            p.fill(area(LEFT + 28 + Picture::width(&before, Face::Bold), y - 2, 2, 15), Ink::Dark);
        }
    }
    let y = 31 + 18 * LINES as i32 + 6;
    p.fill(area(0, y, WIDE, 1), Ink::Dark);
    for (i, (a, b)) in [("a = b + c - 7", "there are a, b, c and d, and numbers up to 8191"), ("if a >= b then c = 0", "also with > < and <="), ("loop", "all below it, again and again"), ("# a word", "for people only")].iter().enumerate() {
        p.text(LEFT, y + 9 + 27 * i as i32, Face::Bold, Ink::Dark, a);
        p.text(LEFT, y + 22 + 27 * i as i32, Face::Small, Ink::Dark, b);
    }
    let news = match (&d.say, &wrong) {
        (Some((s, _)), _) => s.clone(),
        (_, Some(w)) if !c.yours.trim().is_empty() => w.to_string(),
        (_, Some(_)) => "Type a line, for instance: a = a + 1".into(),
        _ => "The computer can read this. F1 runs it.".into(),
    };
    p.text(LEFT, SKY + 10, Face::Bold, Ink::Dark, &news);
    p.text(LEFT, SKY + 27, Face::Small, Ink::Dark, "All begin at 0. Past 8191 it goes on at -8192.");
    hints(p, "F1 run it   Enter new line   arrows move", "F4 back. It is kept by itself.");
}
