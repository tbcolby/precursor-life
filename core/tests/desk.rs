//! Every page with random keys, what is kept, and whether anything flashes.
mod common;
use common::*;
use life_core::desk::{Action, Desk, Page, Refused, Shelf};
use life_core::glass::Glass;
use life_core::pack::Pack;
use life_core::picture::{Ink, Picture};
use life_core::screens;
use life_core::universe::Universe;
use precursor_appkit_core::keys::Key;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Mem {
    all: Rc<RefCell<BTreeMap<String, Vec<u8>>>>,
    broken: bool,
}

impl Shelf for Mem {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { if self.broken { Err(Refused) } else { Ok(self.all.borrow().get(key).cloned()) } }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        if self.broken {
            return Err(Refused);
        }
        self.all.borrow_mut().insert(key.into(), bytes.into());
        Ok(())
    }
}

fn with(files: &[(&str, &[u8])]) -> Mem {
    let m = Mem::default();
    files.iter().for_each(|(k, b)| drop(m.all.borrow_mut().insert(k.to_string(), b.to_vec())));
    m
}

fn desk(m: &Mem) -> Desk<Mem> { Desk::new(m.clone(), 1234, Some(20_000)) }

fn keys(d: &mut Desk<Mem>, s: &str) {
    for c in s.chars() {
        d.on_key(Key::from_char(c).unwrap());
    }
}

fn listed(t: &str) -> Cells { t.lines().map(|l| l.split_once(' ').unwrap()).map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).collect() }

const LEFT: char = '\u{2190}';
const RIGHT: char = '\u{2192}';
/// From the film to the R-pentomino, and watch it.
fn five(d: &mut Desk<Mem>) {
    keys(d, &format!("{}\r", RIGHT.to_string().repeat(6)));
    assert_eq!((d.start.name(), d.universe.population()), ("R-pentomino", 5));
}
const DOWN: char = '\u{2193}';

// ---- what 0.1.0 kept ------------------------------------------------------------

#[test]
fn everything_kept_by_0_1_opens() {
    let best = include_bytes!("saves/0.1.0/best.json");
    for (file, cells, board) in [
        (&include_bytes!("saves/0.1.0/drawing-large.rle")[..], include_str!("saves/0.1.0/cells-large.txt"), (84, 104)),
        (&include_bytes!("saves/0.1.0/drawing-small.rle")[..], include_str!("saves/0.1.0/cells-small.txt"), (42, 52)),
    ] {
        let m = with(&[("best", best), ("drawing", file)]);
        let mut d = desk(&m);
        assert_eq!((d.best.random, d.best.drawing, d.best.cells), (4213, 1875, 7));
        let (p, b) = d.drawing.clone().unwrap();
        assert_eq!(common::cells(&p), listed(cells));
        assert_eq!((b.w, b.h), board);
        // It is the last on the opening page, and runs; with W on the board it was made on.
        keys(&mut d, &format!("{LEFT}\r"));
        assert_eq!(common::cells(&d.universe.pack().unwrap()), listed(cells));
        keys(&mut d, "w ");
        let w = d.universe.walls().unwrap();
        assert_eq!((w.w, w.h, w.wrap), (board.0, board.1, true));
        keys(&mut d, ">");
        while d.goal.is_some() {
            d.tick();
        }
        let old = (0..100).fold(listed(cells), |c, _| walled(&c, board.0, board.1, true));
        assert_eq!(common::cells(&d.universe.pack().unwrap()), old, "the same run as in 0.1");
        // Nothing was written over by looking.
        assert_eq!(m.all.borrow()["drawing"], file);
        assert_eq!(m.all.borrow()["best"], best);
        // Changed and saved, it opens again with the change, on its board.
        keys(&mut d, "e\r\u{8}");
        let d2 = desk(&m);
        assert_eq!(d2.drawing.as_ref().unwrap().1, b);
        assert_eq!(d2.drawing.as_ref().unwrap().0, d.universe.pack().unwrap());
        assert_eq!(d2.best, d.best);
    }
}

/// Not a test: writes real saves of this version, to be kept for ever.
/// `cargo test --release --test desk -- --ignored`
#[test]
#[ignore]
fn keep_the_saves_of_this_version() {
    let m = with(&[("best", include_bytes!("saves/0.1.0/best.json"))]);
    let mut d = desk(&m);
    // Day instead of night, and a glider, an acorn and one cell far to the left.
    keys(&mut d, &format!("n{LEFT}\r6{}3{}\r\u{8}", RIGHT.to_string().repeat(20), LEFT.to_string().repeat(70)));
    let to = format!("tests/saves/{}", env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(&to).unwrap();
    m.all.borrow().iter().for_each(|(k, b)| std::fs::write(format!("{to}/{k}"), b).unwrap());
    let cells: String = d.drawing.as_ref().unwrap().0.cells().map(|(x, y)| format!("{x} {y}\n")).collect();
    std::fs::write(format!("{to}/cells.txt"), cells).unwrap();
}

#[test]
fn everything_kept_by_later_ones_opens() {
    macro_rules! kept {
        ($v:literal, $f:literal) => {
            &include_bytes!(concat!("saves/", $v, "/", $f))[..]
        };
    }
    for (best, drawing, looks, cells) in [
        (kept!("0.2.0", "best"), kept!("0.2.0", "drawing"), kept!("0.2.0", "looks"), kept!("0.2.0", "cells.txt")),
        (kept!("0.3.0", "best"), kept!("0.3.0", "drawing"), kept!("0.3.0", "looks"), kept!("0.3.0", "cells.txt")),
    ] {
        let d = desk(&with(&[("best", best), ("drawing", drawing), ("looks", looks)]));
        assert_eq!((d.best.random, d.best.drawing, d.best.cells, d.night), (4213, 1875, 7, false));
        assert_eq!(common::cells(&d.drawing.as_ref().unwrap().0), listed(std::str::from_utf8(cells).unwrap()));
    }
}

#[test]
fn damaged_files_are_left_alone() {
    for bad in [&b""[..], b"\xff\xfe", b"x = 84", b"x = 84, y = 104\n3o", b"x = 9999999, y = 3\n!", b"#CXRLE Pos=99999999999,0\nx = 3, y = 3\no!", b"{\"version\":9}"] {
        let m = with(&[("best", bad), ("drawing", bad)]);
        let mut d = desk(&m);
        keys(&mut d, "e\r\u{8}");
        assert_eq!((&m.all.borrow()["best"][..], &m.all.borrow()["drawing"][..]), (bad, bad));
        assert!(d.say.is_some(), "it says so");
    }
    let mut d = desk(&Mem { broken: true, ..Mem::default() });
    keys(&mut d, "e\r\u{8}n");
}

#[test]
fn drawings_survive_wherever_they_are() {
    let mut d = Dice(seed(20));
    for _ in 0..300 {
        let (x, y) = (d.roll(100_000) as i32 - 50_000, d.roll(100_000) as i32 - 50_000);
        let p = Pack::from_cells(d.board().iter().map(|c| (c.0 + x, c.1 + y)));
        let t = life_core::rle::drawing(&p, life_core::rle::BOARD);
        assert!(t.lines().skip(3).all(|l| l.len() <= 71));
        assert_eq!(life_core::rle::read_drawing(&t), Some((p, life_core::rle::BOARD)));
        // Cut short anywhere it is refused or, inside the first lines, still nothing wrong.
        let n = d.roll(t.len() as u32 - 1) as usize;
        assert_eq!(life_core::rle::read_drawing(&t[..n]), None);
    }
}

// ---- going back, records ------------------------------------------------------------

#[test]
fn back_and_forward_with_keys() {
    let mut d = desk(&Mem::default());
    five(&mut d);
    keys(&mut d, "9");
    while d.universe.age() < 1500 {
        d.tick();
    }
    keys(&mut d, ",");
    let at = d.universe.age();
    let now = d.universe.pack().unwrap();
    keys(&mut d, "<<<,,,...>>>");
    while d.goal.is_some() {
        d.tick();
    }
    assert_eq!((d.universe.age(), d.universe.pack().unwrap()), (at, now));
    keys(&mut d, &"<".repeat(40));
    while d.goal.is_some() {
        d.tick();
    }
    assert_eq!((d.universe.age(), d.universe.population()), (0, 5));
}

#[test]
fn a_record_is_kept_once_and_for_the_right_run() {
    let m = Mem::default();
    let mut d = desk(&m);
    // An R-pentomino by hand: five cells, 1103 generations.
    keys(&mut d, &format!("{LEFT}\r{RIGHT}\r{RIGHT}\r{DOWN}{LEFT}\r{LEFT}\r{DOWN}{RIGHT}\r\u{11}9"));
    assert_eq!((d.page, d.universe.population()), (Page::Run, 5));
    while d.universe.outcome().is_none() {
        d.tick();
    }
    assert_eq!((d.best.drawing, d.best.cells, d.record), (1103, 5, true));
    assert_eq!(desk(&m).best, d.best);
    // The same as one of the patterns is no record of yours.
    let m = Mem::default();
    let mut d = desk(&m);
    five(&mut d);
    keys(&mut d, "9");
    while d.universe.outcome().is_none() {
        d.tick();
    }
    assert_eq!((d.best.drawing, d.best.random, d.record), (0, 0, false));
}

// ---- leaps ------------------------------------------------------------

/// Ticks until it stops, as the shell would. Every one is short.
fn arrive(d: &mut Desk<Mem>, now: &mut u64, most: u32) -> u32 {
    for n in 0..most {
        if d.goal.is_none() {
            return n;
        }
        *now += 50;
        d.clock(*now);
        d.tick();
    }
    panic!("not there after {most} ticks: {}", d.universe.age());
}

#[test]
fn a_gun_leaps_a_million_generations() {
    let (mut d, mut now) = (desk(&Mem::default()), 0);
    keys(&mut d, &format!("{}\r ", RIGHT.to_string().repeat(3)));
    assert_eq!(d.start.name(), "Gosper Gun");
    let from = d.universe.age();
    keys(&mut d, "l\r");
    let ticks = arrive(&mut d, &mut now, 2000);
    assert_eq!(d.universe.age(), from + 1_000_000);
    // Every 30 generations a glider of five more: held against the count after 30 steps.
    let n = d.universe.population();
    let say = d.say.clone().unwrap().0;
    println!("LEAP gun: {ticks} ticks, {n} alive, {say:?}");
    assert!(say.starts_with("1 million generations in leaps: "), "{say}");
    keys(&mut d, ".");
    arrive(&mut d, &mut now, 100);
    (0..29).for_each(|_| {
        keys(&mut d, ".");
        arrive(&mut d, &mut now, 100);
    });
    assert_eq!(d.universe.population(), n + 5);
    // Typed: twelve more. And back to the beginning.
    keys(&mut d, "l12\r");
    arrive(&mut d, &mut now, 100);
    assert_eq!(d.universe.age(), from + 1_000_042);
    d.go_to(0);
    arrive(&mut d, &mut now, 1000);
    assert_eq!((d.universe.age(), d.universe.population()), (0, 36));
}

/// Chaos: it says so, any key stops it, and it goes on from there.
#[test]
fn what_cannot_leap_says_so() {
    let (mut d, mut now) = (desk(&Mem::default()), 0);
    keys(&mut d, &format!("{}\r l\r", RIGHT.to_string().repeat(2)));
    assert_eq!(d.start.name(), "Random soup");
    let mut seen = std::collections::BTreeSet::new();
    let mut p = Picture::new(screens::WIDE, 503);
    for _ in 0..40 {
        now += 50;
        d.clock(now);
        d.tick();
        screens::draw(&mut d, &mut p);
        seen.insert(format!("{:?}", d.universe.gait()).split('(').next().unwrap().to_string());
        assert!(d.progress().is_some());
    }
    println!("GAITS {seen:?} {:?}", d.progress());
    assert!(seen.contains("Chaos"));
    let at = d.universe.age();
    keys(&mut d, "z");
    assert_eq!((d.goal, d.progress(), d.universe.age(), d.paused), (None, None, at, true));
    assert!(d.say.clone().unwrap().0.starts_with("Stopped on the way"));
}

#[test]
fn drawing_from_the_film_takes_one_copy() {
    let mut d = desk(&Mem::default());
    keys(&mut d, "e");
    assert_eq!((d.page, d.universe.population()), (Page::Draw, 5));
    // From inside the giant it is refused, with a word.
    let mut d = desk(&Mem::default());
    keys(&mut d, "\re");
    assert_eq!((d.page, d.universe.population()), (Page::Run, 26_214_400));
    assert!(d.say.is_some());
}

#[test]
fn faster_and_faster() {
    let (mut d, mut now) = (desk(&Mem::default()), 0);
    // The gun, then + as often as there are speeds, a few pictures at each.
    keys(&mut d, &format!("{}\r9", RIGHT.to_string().repeat(3)));
    let mut worst = 0;
    for _ in 0..60 {
        keys(&mut d, "+");
        for _ in 0..12 {
            now += 60;
            d.clock(now);
            d.tick();
            worst = worst.max(d.universe.bytes());
        }
    }
    println!("FASTER: generation {}, {} alive, {:?}, {worst} bytes, says {:?}", d.universe.age(), d.universe.population(), d.universe.gait(), d.say);
    assert!(d.universe.age() > 100_000_000_000_000);
    let mut p = Picture::new(screens::WIDE, 503);
    keys(&mut d, "f");
    screens::draw(&mut d, &mut p);
}

// ---- random keys, and flashing ------------------------------------------------------------

/// Watches the screen as an eye would, with its own idea of a flash: brightness of
/// squares that goes up and down again by a tenth.
#[derive(Default)]
struct Judge {
    /// For each square its last extreme, the way it goes, and when it turned.
    squares: Vec<(i32, bool, Vec<u64>)>,
    worst: usize,
}

impl Judge {
    fn see(&mut self, p: &Picture, now: u64) {
        const SIDE: i32 = 28;
        let mut k = 0;
        for y in 0..503 / SIDE {
            for x in 0..336 / SIDE {
                let n = (0..SIDE * SIDE).filter(|i| p.get(x * SIDE + i % SIDE, y * SIDE + i / SIDE)).count() as i32;
                if self.squares.len() == k {
                    self.squares.push((n, true, Vec::new()));
                }
                let s = &mut self.squares[k];
                k += 1;
                let tenth = SIDE * SIDE / 10;
                if s.1 && n > s.0 || !s.1 && n < s.0 {
                    s.0 = n;
                } else if (n - s.0).abs() >= tenth {
                    (s.0, s.1) = (n, !s.1);
                    s.2.push(now);
                }
                s.2.retain(|t| t + 1000 > now);
            }
        }
        let flashing = self.squares.iter().filter(|s| s.2.len() > 6).count();
        self.worst = self.worst.max(flashing * 100 / self.squares.len());
    }
}

fn mash(part: u64, letters: &str, gap: u32) {
    let mut dice = Dice(seed(part));
    let letters: Vec<char> = letters.chars().collect();
    let m = Mem::default();
    let mut d = desk(&m);
    let mut g = Glass::new(screens::WIDE, 503);
    let mut paper = Picture::new(screens::WIDE, 503);
    let mut judge = Judge::default();
    let (mut now, mut held, mut shown, mut most, mut left) = (0u64, 0, 0, 0, 0);
    let mut pages = [0; 5];
    for n in 0..12_000 {
        d.clock(now);
        if dice.roll(gap) == 0 {
            let k = Key::from_char(letters[dice.roll(letters.len() as u32) as usize]).unwrap();
            for _ in 0..1 + dice.roll(8) * dice.roll(2) {
                left += (d.on_key(k) == Action::Leave) as u32;
                now += 30;
            }
        } else {
            now += d.interval_ms() as u64;
            d.tick();
        }
        if n % 997 == 0 {
            d.on_background();
            g.spoil();
        }
        pages[d.page as usize] += 1;
        let mut painted = false;
        g.show(now, |p| screens::draw(&mut d, p), |a, dark| {
            painted = true;
            paper.fill(a, if dark { Ink::Dark } else { Ink::Light });
        });
        assert!(paper == *g.shown(), "part {part}, picture {n}");
        held += g.late() as u32;
        shown += painted as u32;
        judge.see(&paper, now);
        most = most.max(d.universe.bytes());
    }
    println!("MASH part {part}: shown {shown}, held back {held}, flashing at worst {}% of the screen, universe {most} bytes, pages {pages:?}, left {left}", judge.worst);
    assert!(judge.worst < 25, "{}", judge.worst);
    assert!(pages.iter().all(|&n| n > 20));
}

const ALL: &str = "\r\r  zxf,.<>123456789+-rrwteenud?c0ll++\u{8}\u{11}\u{14}\u{2190}\u{2191}\u{2192}\u{2193}\u{2192}";
#[test]
fn random_keys_1() { mash(31, ALL, 12) }
#[test]
fn random_keys_2() { mash(32, ALL, 40) }
#[test]
fn random_keys_3() { mash(33, "\r\r  zxfnn,.<>89rrwe?0l+\u{8}\u{2192}", 3) }

/// Blinkers side by side, all in step, as fast as it goes.
#[test]
fn a_field_of_blinkers_does_not_flash() {
    for (zoom, speed) in [("", '4'), ("zzz", '4'), ("zzzz", '5'), ("zzzzz", '6'), ("zzzzzz", '4'), ("zzzzzzz", '4'), ("zzzzzzz", '9')] {
        let field = Pack::from_cells((0..900).flat_map(|i| (0..3).map(move |k| (i % 30 * 4 + k, i / 30 * 4))));
        let m = with(&[("drawing", life_core::rle::drawing(&field, life_core::rle::BOARD).as_bytes())]);
        let mut d = desk(&m);
        keys(&mut d, &format!("{LEFT}\r{zoom}{speed}"));
        let mut g = Glass::new(screens::WIDE, 503);
        // A turned blinker is light where a lying one is dark: count cells, not squares.
        let mut last = Picture::new(screens::WIDE, 503);
        let (mut flips, mut now, mut turned) = (0, 0, Vec::new());
        for _ in 0..100 {
            now += d.interval_ms() as u64;
            d.tick();
            g.show(now, |p| screens::draw(&mut d, p), |_, _| ());
            let changed: u32 = (0..412).map(|y| g.shown().row(y).iter().zip(last.row(y)).map(|(a, b)| (a ^ b).count_ones()).sum::<u32>()).sum();
            if changed > 336 * 412 / 5 && d.eye.dots() >= 8 {
                turned.push(now);
                flips += 1;
            }
            last = g.shown().clone();
        }
        let most = turned.iter().map(|t| turned.iter().filter(|u| **u >= *t && **u < t + 1000).count()).max().unwrap_or(0);
        println!("BLINK zoom {} dots a cell: {flips} turns of a large part in {} s, {most} in the worst second", d.eye.dots(), now / 1000);
        assert!(most <= 6);
    }
}

#[test]
fn an_empty_universe_is_no_trouble() {
    let mut u = Universe::default();
    u.run(1 << 40, 10, |_, _| ());
    assert_eq!((u.population(), u.bounds()), (0, None));
}
