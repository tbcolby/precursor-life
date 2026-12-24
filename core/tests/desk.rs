//! Every page with random keys, what is kept, and whether anything flashes.
mod common;
use common::*;
use life_core::desk::{Action, Desk, Page, Refused, Shelf, With};
use life_core::field::Edge;
use life_core::glass::Glass;
use life_core::pack::Pack;
use life_core::picture::{Ink, Picture};
use life_core::rule::LIFE;
use life_core::screens;
use life_core::sound::Band;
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

    fn remove(&mut self, key: &str) -> Result<(), Refused> {
        if self.broken {
            return Err(Refused);
        }
        self.all.borrow_mut().remove(key);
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
        assert_eq!((w.w, w.h, w.edge), (board.0, board.1, Edge::Torus));
        keys(&mut d, ">");
        while d.goal.is_some() {
            d.tick();
        }
        let old = (0..100).fold(listed(cells).into_iter().map(|p| (p, 1)).collect(), |c, _| walled(LIFE, &c, board.0, board.1, Edge::Torus));
        let old: Cells = old.into_keys().collect();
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
    // On the shelf: the glider gun as it is, and the film's giant, which is a macrocell file.
    keys(&mut d, &format!("/gosper\r s{}My gun\r", BACK.to_string().repeat(17)));
    keys(&mut d, &format!("{BACK}{}{RIGHT}\r s\r", BACK.to_string().repeat(7)));
    // A rule of your own, and a world in which cells fade.
    keys(&mut d, &format!("{}u{UP}\r6{}{DOWN}{DOWN}{DOWN}\r", BACK.to_string().repeat(9), BACK));
    d.go_to(40);
    keys(&mut d, "s\r");
    // Louder and slower than usual.
    keys(&mut d, &format!("p{UP}{LEFT}{LEFT}"));
    // An AND of your own, with a gun more.
    keys(&mut d, &format!("{}k{DOWN}{DOWN}{DOWN}{DOWN}e{}g", BACK.to_string().repeat(9), UP.to_string().repeat(6)));
    // A puzzle solved, and a minute of the hunt.
    keys(&mut d, &format!("{}h", BACK.to_string().repeat(9)));
    (0..900).for_each(|_| _ = d.tick());
    keys(&mut d, &format!("{BACK}q\r\r{RIGHT}\r{DOWN}\r{LEFT}\r\u{11}"));
    (0..60).for_each(|_| _ = d.tick());
    // A program.
    keys(&mut d, &format!("{}c{UP}\ra = 20\rloop\rb = b + a\u{14}", BACK.to_string().repeat(9)));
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
        (kept!("0.4.0", "best"), kept!("0.4.0", "drawing"), kept!("0.4.0", "looks"), kept!("0.4.0", "cells.txt")),
        (kept!("0.5.0", "best"), kept!("0.5.0", "drawing"), kept!("0.5.0", "looks"), kept!("0.5.0", "cells.txt")),
        (kept!("0.7.0", "best"), kept!("0.7.0", "drawing"), kept!("0.7.0", "looks"), kept!("0.7.0", "cells.txt")),
        (kept!("0.8.0", "best"), kept!("0.8.0", "drawing"), kept!("0.8.0", "looks"), kept!("0.8.0", "cells.txt")),
        (kept!("0.9.0", "best"), kept!("0.9.0", "drawing"), kept!("0.9.0", "looks"), kept!("0.9.0", "cells.txt")),
        (kept!("0.10.0", "best"), kept!("0.10.0", "drawing"), kept!("0.10.0", "looks"), kept!("0.10.0", "cells.txt")),
        (kept!("0.6.0", "best"), kept!("0.6.0", "drawing"), kept!("0.6.0", "looks"), kept!("0.6.0", "cells.txt")),
    ] {
        let d = desk(&with(&[("best", best), ("drawing", drawing), ("looks", looks)]));
        assert_eq!((d.best.random, d.best.drawing, d.best.cells, d.night), (4213, 1875, 7, false));
        assert_eq!(common::cells(&d.drawing.as_ref().unwrap().0), listed(std::str::from_utf8(cells).unwrap()));
    }
}

#[test]
fn the_shelves_of_earlier_ones_open() {
    macro_rules! shelf {
        ($v:literal) => {
            [
                ("mine", &include_bytes!(concat!("saves/", $v, "/mine"))[..]),
                ("mine-0", &include_bytes!(concat!("saves/", $v, "/mine-0"))[..]),
                ("mine-1", &include_bytes!(concat!("saves/", $v, "/mine-1"))[..]),
            ]
        };
    }
    for files in [shelf!("0.4.0"), shelf!("0.5.0")] {
        let mut d = desk(&with(&files));
        keys(&mut d, "/yours");
        assert_eq!((d.hits.len(), d.start.name(), d.universe.population()), (2, "Five cells", 26_214_400));
        keys(&mut d, &DOWN.to_string());
        assert_eq!((d.start.name(), d.universe.population()), ("My gun", 36));
    }
}

/// From 0.6 on things on the shelf have a rule, and there is one of your own.
#[test]
fn the_rules_of_earlier_ones_open() {
    macro_rules! files {
        ($v:literal) => {
            [
                ("mine", &include_bytes!(concat!("saves/", $v, "/mine"))[..]),
                ("mine-0", &include_bytes!(concat!("saves/", $v, "/mine-0"))[..]),
                ("mine-1", &include_bytes!(concat!("saves/", $v, "/mine-1"))[..]),
                ("mine-2", &include_bytes!(concat!("saves/", $v, "/mine-2"))[..]),
                ("rule", &include_bytes!(concat!("saves/", $v, "/rule"))[..]),
            ]
        };
    }
    rules_open(&files!("0.6.0"));
    rules_open(&files!("0.7.0"));
    rules_open(&files!("0.8.0"));
    rules_open(&files!("0.9.0"));
    rules_open(&files!("0.10.0"));
}

/// From 0.7 on there is how you like the sound.
#[test]
fn the_sound_of_earlier_ones_opens() {
    for sound in [&include_bytes!("saves/0.7.0/sound")[..], include_bytes!("saves/0.8.0/sound"), include_bytes!("saves/0.9.0/sound"), include_bytes!("saves/0.10.0/sound")] {
        let d = desk(&with(&[("sound", sound)]));
        assert_eq!((d.loud, d.sound.volume, d.sound.tempo), (false, 4, 2));
    }
}

/// From 0.8 on there is a machine you wired.
#[test]
fn the_machines_of_earlier_ones_open() {
    for machine in [&include_bytes!("saves/0.8.0/machine")[..], include_bytes!("saves/0.9.0/machine"), include_bytes!("saves/0.10.0/machine")] {
        let mut d = desk(&with(&[("machine", machine)]));
        assert_eq!(d.wires.parts.len(), 7);
        assert_eq!(d.wires.text().as_bytes(), machine);
        keys(&mut d, &format!("k{UP}\r"));
        assert_eq!((d.page, d.start.name(), d.machine().unwrap().parts.len()), (Page::Run, "Your own machine", 7));
    }
}

/// From 0.9 on there are puzzles you solved, and what the hunt found.
#[test]
fn the_finds_of_earlier_ones_open() {
    for (puzzles, hunt) in [(&include_bytes!("saves/0.9.0/puzzles")[..], &include_bytes!("saves/0.9.0/hunt")[..]), (include_bytes!("saves/0.10.0/puzzles"), include_bytes!("saves/0.10.0/hunt"))] {
        let mut d = desk(&with(&[("puzzles", puzzles), ("hunt", hunt)]));
        assert_eq!((d.puzzling.solved(), d.puzzling.tried(0).map(|t| t.cells)), (1, Some(4)));
        let (boards, kinds) = (d.hunting.bag.boards, d.hunting.bag.finds.len());
        assert!(boards > 500 && kinds >= 4, "{boards} {kinds}");
        keys(&mut d, "q\r");
        assert_eq!(d.puzzling.mine.len(), 4);
        keys(&mut d, &format!("{BACK}{BACK}h{DOWN}"));
        assert_eq!((d.page, d.hunting.at), (Page::Hunt, 1));
        assert!(d.universe.population() > 0);
    }
}

/// From 0.10 on there is a program.
#[test]
fn the_program_of_earlier_ones_opens() {
    let mut d = desk(&with(&[("program", include_bytes!("saves/0.10.0/program"))]));
    assert_eq!(d.computing.yours, "a = 20\nloop\nb = b + a");
    keys(&mut d, &format!("c{UP}\r"));
    assert_eq!((d.page, d.typed()), (Page::Compute, None));
}

fn rules_open(files: &[(&str, &[u8])]) {
    let mut d = desk(&with(files));
    assert_eq!(d.own.text(), "B236/S/4");
    keys(&mut d, "/yours");
    let of: Vec<_> = (0..3).map(|_| {
        let it = (d.start.name().to_string(), d.rule.text(), d.universe.population());
        keys(&mut d, &DOWN.to_string());
        it
    }).collect();
    println!("{of:?}");
    assert_eq!(of.iter().map(|i| (&i.0[..], &i.1[..])).collect::<Vec<_>>(), [("Brian's Brain", "B2/S/3"), ("Five cells", "B3/S23"), ("My gun", "B3/S23")]);
    assert!(of[0].2 > 300);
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

// ---- the library, your shelf, files ------------------------------------------------

const F1: char = '\u{11}';
const F2: char = '\u{12}';
const BACK: char = '\u{8}';

#[test]
fn the_library_opens_what_it_finds_and_comes_back() {
    let mut d = desk(&Mem::default());
    keys(&mut d, "/");
    assert_eq!((d.page, d.hits.len(), d.start.name()), (Page::Library, 140, "Glider"));
    keys(&mut d, "acorn");
    assert_eq!((d.start.name(), d.universe.population()), ("Acorn", 7));
    // It is alive in the list, and begins again when it is opened.
    (0..30).for_each(|_| assert!(d.tick()));
    assert!(d.universe.age() > 0);
    keys(&mut d, "\r");
    assert_eq!((d.page, d.universe.age(), d.paused), (Page::Run, 0, false));
    // Back in the list with what was typed.
    keys(&mut d, &BACK.to_string());
    assert_eq!((d.page, d.find.as_str(), d.start.name()), (Page::Library, "acorn", "Acorn"));
    // M does the same as the slash, which is harder to type.
    let mut m = desk(&Mem::default());
    keys(&mut m, "m");
    assert_eq!(m.page, Page::Library);
    // Letter by letter, then out.
    keys(&mut d, &BACK.to_string().repeat(5));
    assert_eq!((d.page, d.hits.len()), (Page::Library, 140));
    keys(&mut d, &BACK.to_string());
    assert_eq!((d.page, d.start.name()), (Page::Show, "Five cells"));
    // Nothing found: nothing there, no key does harm, and the keys still type.
    keys(&mut d, &format!("/zebra{DOWN}{LEFT}\r{F1}{F2}"));
    assert_eq!((d.page, d.hits.len(), d.universe.population()), (Page::Library, 0, 0));
    keys(&mut d, &BACK.to_string().repeat(5));
    assert_eq!(d.hits.len(), 140);
    // Round and round: up from the first is the last.
    keys(&mut d, "\u{2191}");
    assert_eq!(d.at, 139);
    keys(&mut d, &format!("{DOWN}{RIGHT}"));
    assert_eq!(d.at, 8);
}

/// What it says about speed is what a watch says.
#[test]
fn it_says_how_fast_it_really_is() {
    let mut d = desk(&Mem::default());
    keys(&mut d, "m\r9");
    let mut now = 0;
    for (ms, gets) in [(100, None), (103, None), (163, Some(196)), (400, Some(80)), (100, None)] {
        for _ in 0..40 {
            now += ms;
            d.clock(now);
            d.tick();
        }
        let (asked, real) = d.speeds();
        assert_eq!(asked, 320);
        match (real, gets) {
            (Some(r), Some(g)) => assert!(r.abs_diff(g) <= g / 20, "{r} instead of {g}"),
            (r, g) => assert_eq!(r, g, "{ms}"),
        }
    }
}

/// Every machine is in the middle of what the list leaves of the sky.
#[test]
fn every_machine_shows_itself_below_the_list() {
    let mut d = desk(&Mem::default());
    let mut p = Picture::new(screens::WIDE, 503);
    keys(&mut d, "n/");
    for i in 0..140 {
        assert_eq!(d.at, i);
        screens::draw(&mut d, &mut p);
        // Dark dots between the list and the ruler.
        let dark = (life_core::desk::LIST..390).flat_map(|y| (0..screens::WIDE).map(move |x| (x, y))).filter(|&(x, y)| p.get(x, y)).count() as u64;
        let dots = d.eye.dots() as u64;
        assert!(dark >= d.universe.population() * (dots - dots / 4).pow(2) / 2, "{}: {dark}", d.start.name());
        keys(&mut d, &DOWN.to_string());
    }
}

#[test]
fn your_shelf_keeps_and_throws_away() {
    let m = Mem::default();
    let mut d = desk(&m);
    // The acorn at generation 100, under its own name, twice.
    keys(&mut d, "/acorn\r >");
    while d.goal.is_some() {
        d.tick();
    }
    let now = d.universe.pack().unwrap();
    keys(&mut d, "s\rs\r");
    assert_eq!(d.page, Page::Run);
    // Under another name.
    keys(&mut d, &format!("s{}My Garden\r", BACK.to_string().repeat(5)));
    // After starting again everything is there, the last first.
    let mut d = desk(&m);
    keys(&mut d, "/yours");
    assert_eq!(d.hits.iter().map(|h| d.pick(*h).0.to_string()).collect::<Vec<_>>(), ["My Garden", "Acorn 2", "Acorn"]);
    assert_eq!((d.start.name(), d.universe.pack().unwrap()), ("My Garden", now.clone()));
    assert_eq!(m.all.borrow().len(), 4);
    // F2 asks; another key means no. Twice means yes.
    keys(&mut d, &format!("{F2}{DOWN}{F2}"));
    assert_eq!(d.hits.len(), 3);
    keys(&mut d, &F2.to_string());
    assert_eq!(d.hits.iter().map(|h| d.pick(*h).0.to_string()).collect::<Vec<_>>(), ["My Garden", "Acorn"]);
    assert_eq!(m.all.borrow().len(), 3);
    // One that came with the app stays.
    keys(&mut d, &format!("{}acorn{DOWN}{F2}{F2}", BACK.to_string().repeat(5)));
    assert!(d.start.name() == "Acorn" && d.hits.len() == 2);
    // Your drawing is something else, and was never touched.
    assert!(!m.all.borrow().contains_key("drawing"));
}

#[test]
fn a_shelf_that_cannot_be_read_is_left_alone() {
    for bad in [&b"{}"[..], b"", b"\xff", br#"{"version":2,"next":1,"all":[]}"#] {
        let m = with(&[("mine", bad)]);
        let mut d = desk(&m);
        keys(&mut d, "/acorn\rs\r");
        assert!(d.say.as_ref().unwrap().0.starts_with("Not kept"));
        assert_eq!((&m.all.borrow()["mine"][..], m.all.borrow().len()), (bad, 1));
    }
    // One thing on it is damaged, or gone: the others open, and it stays where it is.
    let m = with(&[("mine", br#"{"version":1,"next":3,"all":[{"id":0,"name":"A","tree":false},{"id":1,"name":"B","tree":true},{"id":2,"name":"C","tree":false}]}"#), ("mine-0", b"x = 3, y = 3\n3o!"), ("mine-1", b"[M2]\n4 7")]);
    let before = m.all.borrow().clone();
    let mut d = desk(&m);
    keys(&mut d, "/yours");
    for (name, n) in [("C", 0), ("B", 0), ("A", 3)] {
        let alive = d.universe.population();
        assert_eq!((d.pick(d.hits[d.at]).0, alive, d.say.is_some()), (name, n, n == 0));
        keys(&mut d, &DOWN.to_string());
    }
    assert_eq!(*m.all.borrow(), before);
    // Nothing can be written: it says so, and doesn't pretend.
    let mut d = desk(&Mem { broken: true, ..Mem::default() });
    keys(&mut d, "/acorn\rs\r");
    assert!(d.say.is_some());
    keys(&mut d, "/yours");
    assert_eq!(d.hits.len(), 0);
}

#[test]
fn a_file_opens_runs_and_is_kept() {
    let m = Mem::default();
    let mut d = desk(&m);
    keys(&mut d, "/acorn\r ");
    // Damaged: it says why, and nothing has changed.
    let (age, p) = (d.universe.age(), d.universe.pack());
    let e = d.give(b"x = 3, y = 3\nbob$2bo$3o".to_vec()).unwrap_err();
    assert!(e.contains("missing"));
    assert_eq!((d.page, d.start.name(), d.universe.age(), d.universe.pack()), (Page::Run, "Acorn", age, p));
    assert!(m.all.borrow().is_empty());
    // A glider.
    d.give(b"#N Traveler\nx = 3, y = 3\nbob$2bo$3o!".to_vec()).unwrap();
    assert_eq!((d.page, d.start.name(), d.universe.population(), d.paused), (Page::Run, "Traveler", 5, false));
    // The film's giant as a file, far more than blocks could hold.
    let mut film = desk(&Mem::default());
    keys(&mut film, "\r ");
    let goods = film.goods().unwrap();
    let kinds: Vec<_> = goods.files.iter().map(|f| f.0).collect();
    assert_eq!(kinds, [life_core::files::Kind::Macrocell]);
    d.give(goods.files[0].1.clone().into_bytes()).unwrap();
    assert_eq!((d.start.name(), d.universe.population()), ("Five cells", 26_214_400));
    // It runs, and the way back is known.
    keys(&mut d, " >");
    let mut now = 0;
    arrive(&mut d, &mut now, 1000);
    film.go_to(100);
    arrive(&mut film, &mut now, 1000);
    assert_eq!((d.universe.age(), d.universe.population()), (100, film.universe.population()));
    keys(&mut d, "<");
    arrive(&mut d, &mut now, 1000);
    assert_eq!((d.universe.age(), d.universe.population()), (0, 26_214_400));
    // Walls make no sense there: it says so and goes on.
    keys(&mut d, "w");
    assert!(d.universe.walls().is_none() && d.say.is_some() && d.universe.population() == 26_214_400);
    // Both are on the shelf after starting again.
    let mut d = desk(&m);
    keys(&mut d, "/yours");
    assert_eq!((d.hits.len(), d.start.name(), d.universe.population()), (2, "Five cells", 26_214_400));
    keys(&mut d, &DOWN.to_string());
    assert_eq!((d.start.name(), d.universe.population()), ("Traveler", 5));
}

/// What goes out can be read by a second one, as it is at that moment.
#[test]
fn what_goes_out_comes_in() {
    let (a, b) = (Mem::default(), Mem::default());
    let mut d = desk(&a);
    keys(&mut d, "/r-pent\r >");
    while d.goal.is_some() {
        d.tick();
    }
    let p = d.universe.pack().unwrap();
    keys(&mut d, "g");
    assert_eq!(d.page, Page::Door);
    let goods = d.goods().unwrap();
    assert_eq!((goods.name.as_str(), goods.files.len()), ("R-pentomino", 3));
    // The universe is still what it was.
    assert_eq!((d.universe.age(), d.universe.pack().unwrap()), (100, p.clone()));
    keys(&mut d, &BACK.to_string());
    assert_eq!((d.page, d.universe.age()), (Page::Run, 100));
    // With walls, too: then on as before, still with walls.
    let mut w = desk(&Mem::default());
    keys(&mut w, "/r-pent\rww >");
    let mut now = 0;
    arrive(&mut w, &mut now, 1000);
    w.goods().unwrap();
    keys(&mut w, ">>");
    arrive(&mut w, &mut now, 1000);
    let mut v = desk(&Mem::default());
    keys(&mut v, "/r-pent\rww >>>");
    arrive(&mut v, &mut now, 1000);
    assert_eq!((w.universe.age(), w.universe.pack()), (300, v.universe.pack()));
    for (_, text) in goods.files {
        let mut e = desk(&b);
        e.give(text.into_bytes()).unwrap();
        assert!(e.start.name().starts_with("R-pentomino"));
        assert_eq!(e.universe.pack().unwrap().centred(), p.centred());
    }
}

// ---- random keys, and flashing ------------------------------------------------------------

// ---- sound ---------------------------------------------------------------------------

/// Time goes by as on a device, with the line of the band. Returns the largest sample,
/// and when each step began.
fn listen(d: &mut Desk<Mem>, band: &mut Band, now: &mut u64, ms: u64) -> (i32, Vec<u64>) {
    let (mut loudest, mut steps, end) = (0, Vec::new(), *now + ms);
    let mut g = Glass::new(screens::WIDE, 503);
    while *now < end {
        let gone = d.interval_ms() as u64;
        *now += gone;
        d.clock(*now);
        d.tick();
        band.hear(d.sounding(), d.score, d.sound);
        let mut out = vec![0i16; gone as usize * 8];
        band.render(&mut out);
        loudest = out.iter().fold(loudest, |m, s| m.max((*s as i32).abs()));
        let beat = band.heard(0);
        if d.beat != beat {
            d.beat = beat;
            steps.push(*now);
        }
        g.show(*now, |p| screens::draw(d, p), |_, _| ());
    }
    (loudest, steps)
}

#[test]
fn sound_is_off_until_you_want_it_and_never_more_than_you_like() {
    let m = Mem::default();
    let mut d = desk(&m);
    let (mut band, mut now) = (Band::default(), 0);
    five(&mut d);
    assert_eq!(listen(&mut d, &mut band, &mut now, 3000).0, 0);
    keys(&mut d, "p");
    assert!(d.loud && d.page == Page::Sound);
    // As loud and as fast as it goes, and more than that isn't there.
    keys(&mut d, &format!("{UP}{RIGHT}").repeat(12));
    assert_eq!((d.sound.volume, d.sound.tempo), (8, 6));
    // Also with the universe at full speed.
    keys(&mut d, "\r9");
    for speed in ["1", "9"] {
        keys(&mut d, speed);
        let (most, steps) = listen(&mut d, &mut band, &mut now, 6000);
        assert!(most > 1000 && most <= d.sound.peak(), "{most}");
        for t in &steps {
            assert!(steps.iter().filter(|s| *s >= t && **s < t + 1000).count() <= 7, "{steps:?}");
        }
        assert!(steps.len() >= 30, "{}", steps.len());
    }
    keys(&mut d, &format!("p{}\r", format!("{DOWN}{LEFT}").repeat(12)));
    assert_eq!((d.sound.volume, d.sound.tempo), (1, 1));
    listen(&mut d, &mut band, &mut now, 100);
    let (most, steps) = listen(&mut d, &mut band, &mut now, 6000);
    assert!(most > 100 && most <= d.sound.peak(), "{most}");
    assert!((7..=10).contains(&steps.len()), "{}", steps.len());
    // Stopped is silent, and so is off.
    keys(&mut d, " ");
    listen(&mut d, &mut band, &mut now, 4000);
    assert_eq!(listen(&mut d, &mut band, &mut now, 1000).0, 0);
    keys(&mut d, " p p\r");
    keys(&mut d, "p \r");
    assert!(!d.loud);
    listen(&mut d, &mut band, &mut now, 4000);
    assert_eq!(listen(&mut d, &mut band, &mut now, 1000).0, 0);
    // The next time it is off again, and as soft and slow as it was left.
    let mut d = desk(&m);
    assert!(!d.loud && (d.sound.volume, d.sound.tempo) == (1, 1));
    keys(&mut d, "p");
    assert!(d.loud);
}

/// Ticks come faster for the line, but the universe keeps its pace, and is the same.
#[test]
fn a_universe_with_sound_is_the_same() {
    for (speed, takes) in [("1", 20), ("4", 200), ("6", 400)] {
        let mut ends = Vec::new();
        for sound in [false, true] {
            let mut d = desk(&Mem::default());
            let (mut band, mut now) = (Band::default(), 0);
            five(&mut d);
            if sound {
                keys(&mut d, "p\r");
            }
            keys(&mut d, speed);
            listen(&mut d, &mut band, &mut now, 10_000);
            ends.push(d.universe.age());
            while d.universe.age() < takes * 4 {
                listen(&mut d, &mut band, &mut now, 50);
            }
            keys(&mut d, " ");
            d.go_to(1103);
            while d.goal.is_some() {
                d.tick();
            }
            assert_eq!((d.universe.age(), d.universe.population()), (1103, 116));
        }
        println!("PACE at {speed}: {ends:?} generations in 10 s, without sound and with");
        assert!(ends[1].abs_diff(ends[0]) * 8 <= ends[0] + 8, "{speed}: {ends:?}");
    }
}

/// Sound needs memory. What needs all of it is more important.
#[test]
fn a_crowd_goes_before_sound() {
    let mut dice = Dice(seed(77));
    let soup = Pack::from_cells((0..208 * 208).filter(|_| dice.roll(3) == 0).map(|i| (i % 208, i / 208)));
    let spread = Pack::from_cells((0..196).flat_map(|i| [(0, 0), (1, 0), (2, 0), (1, 1)].map(|(x, y)| (i % 14 * 60 + x, i / 14 * 60 + y))));
    for (what, cells) in [("one soup", soup), ("everywhere", spread)] {
        let file = life_core::rle::drawing(&cells, life_core::rle::BOARD);
        let mut ends = Vec::new();
        for sound in [false, true] {
            let mut d = desk(&with(&[("drawing", file.as_bytes())]));
            let (mut band, mut now) = (Band::default(), 0);
            keys(&mut d, &format!("{LEFT}\r5"));
            assert_eq!(d.universe.population(), cells.population());
            let mut off = 0;
            if sound {
                keys(&mut d, "p");
                off = (!d.loud) as u64;
                assert!(d.loud || d.say.as_ref().is_some_and(|s| s.0.contains("too much")));
                keys(&mut d, "\r");
            }
            while d.universe.age() < 400 && now < 900_000 {
                let was = d.loud;
                listen(&mut d, &mut band, &mut now, 1);
                if was && !d.loud {
                    off = d.universe.age();
                    assert!(d.say.as_ref().is_some_and(|s| s.0.contains("Sound off")), "{:?}", d.say);
                }
            }
            d.go_to(1000);
            while d.goal.is_some() && !d.stuck {
                d.tick();
            }
            println!("CROWD {what}, sound {sound}: {} alive at {}, off at {off}", d.universe.population(), d.universe.age());
            ends.push((d.universe.age(), d.universe.population()));
        }
        assert_eq!(ends[0], ends[1]);
        // The sound is on already when the crowd is opened: all of it is there a moment later.
        let mut d = desk(&with(&[("drawing", file.as_bytes())]));
        let (mut band, mut now) = (Band::default(), 0);
        keys(&mut d, &format!("{LEFT}{LEFT}p\r{BACK}{RIGHT}"));
        for _ in 0..2 {
            listen(&mut d, &mut band, &mut now, 1);
        }
        println!("  opened with sound on: {} alive, loud {}, {:?}", d.universe.population(), d.loud, d.say);
        assert!(d.start.name().contains("drawing") && d.universe.population() > cells.population() * 3 / 4);
    }
}

#[test]
fn settings_that_cannot_be_read_are_left_alone() {
    for bad in [&b"{\"version\":2,\"volume\":3,\"tempo\":1}"[..], b"no"] {
        let m = with(&[("sound", bad)]);
        let mut d = desk(&m);
        assert_eq!((d.sound.volume, d.sound.tempo), (3, 4));
        keys(&mut d, &format!("p{UP}"));
        assert_eq!((d.sound.volume, &m.all.borrow()["sound"][..]), (4, bad));
    }
    // Nobody can store more than there is.
    let d = desk(&with(&[("sound", b"{\"version\":1,\"volume\":200,\"tempo\":0}")]));
    assert_eq!((d.sound.volume, d.sound.tempo), (8, 1));
}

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
    let mut pages = [0; 24];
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
        if d.sounding() {
            d.beat = (now / d.sound.step_ms() as u64) as usize % 16;
        }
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
    // Those with fewer letters don't see every page.
    assert!(pages.iter().filter(|&&n| n > 20).count() >= 5);
}

const ALL: &str = "\r\r  zxf,.<>123456789+-rrwteenud?c0ll++\u{8}\u{11}\u{14}\u{2190}\u{2191}\u{2192}\u{2193}\u{2192}";
#[test]
fn random_keys_1() { mash(31, ALL, 12) }
#[test]
fn random_keys_2() { mash(32, ALL, 40) }
#[test]
fn random_keys_4() { mash(34, "/mMsgE\r\r\r unat5 \u{11}\u{12}\u{8}\u{8}\u{8}\u{14}\u{14}\u{14}\u{2190}\u{2191}\u{2192}\u{2193}+9?l", 10) }
#[test]
fn random_keys_5() { mash(35, "iIiiii\r\r9 Ezxfnww\u{8}\u{8}\u{2190}\u{2191}\u{2192}\u{2193}\u{2193}\u{2193}+?rt,>", 6) }
#[test]
fn random_keys_6() { mash(36, "uuu\r\r\r\r 012345678eEw 9frn\u{8}\u{8}\u{2190}\u{2190}\u{2191}\u{2191}\u{2191}\u{2192}\u{2193}\u{2193}\u{2193}+>,i\u{11}", 8) }
#[test]
fn random_keys_7() { mash(37, "pppp\r\r\r  ud9wi\u{8}\u{8}\u{2190}\u{2191}\u{2192}\u{2192}\u{2193}\u{2193}+-?rl", 9) }
#[test]
fn random_keys_8() { mash(38, "qqqhhh\r\r\r  9lrcsS\u{11}\u{11}wi\u{8}\u{8}\u{8}\u{2190}\u{2191}\u{2192}\u{2192}\u{2193}\u{2193}+-?p,", 9) }

#[test]
fn random_keys_9() { mash(39, "cccc\r\r\re  9rzx1a=b+3.\u{11}\u{11}\u{14}\u{14}\u{8}\u{8}\u{2190}\u{2191}\u{2192}\u{2193}\u{2193}+-?qh", 9) }

#[test]
fn random_keys_3() { mash(33, "\r\r  zxfnn,.<>89rrwe?0l+\u{8}\u{2192}", 3) }

/// Sixty presses, sixteen a second, of whatever repaints a lot: a large part of the
/// screen changes from light to dark, or back, once a second at most, and in the end
/// it shows what was wanted last.
#[test]
fn quick_presses_do_not_swap_the_screen() {
    let field = Pack::from_cells((0..90_000).filter(|i| i % 7 < 5).map(|i| (i % 300, i / 300)));
    let file = life_core::rle::drawing(&field, life_core::rle::BOARD);
    for (first, presses) in [("", "n"), ("\r", "n"), ("\r", "r"), ("", "\r\u{8}"), ("", "m\u{8}"), ("n", "m\u{8}"), ("n", "?\u{8}"), ("n", "\u{2190}\r\u{8}\u{2192}"), ("\u{2190}", "\r\u{8}"), ("\u{2190}\r", "zxf"), ("\u{2190}\r", "e\u{14}n"), ("\u{2190}\r", "rwn"), ("m", "\u{2193}"), ("\u{2190}\r", "i"), ("n", "u\u{8}"), ("u", "\u{2193}"), ("u\u{2191}\r", "4"), ("u\u{2193}\u{2193}\r", "wn"), ("\u{2190}\ri", "n\u{2193}\r\u{8}i"), ("\u{2190}\r", "p\u{8}"), ("p", "n")] {
        for odd in [0, 1] {
            let m = with(&[("drawing", file.as_bytes())]);
            let mut d = desk(&m);
            let mut g = Glass::new(screens::WIDE, 503);
            keys(&mut d, first);
            // Of squares of 28 dots, how dark each was when it last swapped, and when.
            let (mut dark, mut swaps): (Vec<i32>, Vec<(u64, usize)>) = (Vec::new(), Vec::new());
            let mut now = 0;
            for n in 0..200 {
                now += 62;
                d.clock(now);
                if n < 60 + odd {
                    d.on_key(Key::from_char(presses.chars().nth(n % presses.chars().count()).unwrap()).unwrap());
                } else {
                    d.tick();
                }
                g.show(now, |p| screens::draw(&mut d, p), |_, _| ());
                let is: Vec<i32> = (0..17 * 12).map(|k| (0..784).filter(|i| g.shown().get(k % 12 * 28 + i % 28, k / 12 * 28 + i / 28)).count() as i32).collect();
                if dark.is_empty() {
                    dark = is.clone();
                }
                let swapped = is.iter().zip(&mut dark).filter(|(a, b)| (**a - **b).abs() > 392).map(|(a, b)| *b = *a).count();
                swaps.push((now, swapped));
            }
            let worst = swaps.iter().map(|(t, _)| swaps.iter().filter(|(u, _)| u >= t && *u < t + 1000).map(|s| s.1).sum::<usize>()).max().unwrap();
            println!("SWAP {first:?} {presses:?}: {}% of the screen in the worst second", worst * 100 / (17 * 12));
            assert!(worst <= 17 * 12 * 5 / 4, "{first:?} {presses:?}: {worst}");
            // What was wanted last shows, at the latest when a second is over.
            let mut p = Picture::new(screens::WIDE, 503);
            let there = (0..20).any(|i| {
                g.show(now + 62 * i, |p| screens::draw(&mut d, p), |_, _| ());
                !g.late()
            });
            screens::draw(&mut d, &mut p);
            assert!(there && *g.shown() == p, "{first:?} {presses:?}");
        }
    }
}

/// The microscope over the ash of the R-pentomino: what it lists, where it looks, and
/// that a thing taken out and left again leaves everything as it was.
#[test]
fn the_microscope_finds_its_way_back() {
    let m = Mem::default();
    let mut d = desk(&m);
    five(&mut d);
    let mut now = 0;
    keys(&mut d, "l1103\r");
    arrive(&mut d, &mut now, 2000);
    let look = |d: &mut Desk<Mem>| {
        let mut n = 0;
        while d.playing() && n < 400 {
            d.tick();
            n += 1;
        }
        n
    };
    let (before, eye) = (d.universe.pack().unwrap(), d.eye);
    keys(&mut d, "i");
    assert_eq!(d.page, Page::Scope);
    let n = look(&mut d);
    let c = d.census.as_ref().unwrap();
    println!("the ash of the R-pentomino: {n} ticks of 50 ms");
    assert!(c.done && n < 60);
    assert_eq!(c.kinds.iter().map(|k| k.count).collect::<Vec<_>>(), [6, 4, 8, 4, 1, 1, 1]);
    // Down to the blinkers, one after the other: each is in the middle of the free sky.
    keys(&mut d, "\u{2193}");
    for i in 0..5 {
        keys(&mut d, "\u{2192}");
        let t = d.census.as_ref().unwrap().things[d.one.unwrap()];
        assert!(t.kind == 1 && (0..t.w as i64).any(|x| (0..t.h as i64).any(|y| d.universe.get(t.x + x, t.y + y))));
        let a = d.eye.place(screens::WIDE, 412, t.x, t.y).unwrap();
        assert!((60..276).contains(&a.x0) && (200..340).contains(&a.y0), "{i}: {a:?}");
    }
    keys(&mut d, "\r");
    assert_eq!((d.page, d.start.name(), d.universe.population(), d.universe.age()), (Page::Run, "Blinker", 3, 0));
    (0..30).for_each(|_| _ = d.tick());
    // Out of that one more, and all the way back with one key.
    keys(&mut d, "i");
    look(&mut d);
    keys(&mut d, "\r\u{8}");
    arrive(&mut d, &mut now, 2000);
    assert_eq!((d.start.name(), d.universe.age(), d.page), ("R-pentomino", 1103, Page::Run));
    assert!(d.universe.pack().unwrap() == before);
    keys(&mut d, "i");
    look(&mut d);
    d.eye = eye;
    keys(&mut d, "\u{2193}zz\u{8}");
    assert!(d.page == Page::Run && d.universe.pack().unwrap() == before);
    // The next Backspace leaves as always.
    keys(&mut d, "\u{8}");
    assert_eq!(d.page, Page::Show);
}

/// Whatever is on the board, the answer is there after a few seconds.
#[test]
fn the_microscope_is_never_long() {
    for (first, gens) in [("\u{2192}\r", 40), ("\u{2192}\u{2192}\r", 1), ("\u{2192}\u{2192}\r", 60), ("\u{2192}\u{2192}\r", 700), ("\r", 60), ("\r", 3000), ("\u{2192}\u{2192}\rw", 300), ("mcopper\r", 50), ("mgosper\r", 900)] {
        let mut d = desk(&Mem::default());
        let mut now = 0;
        keys(&mut d, &format!("{first}l{gens}\r"));
        arrive(&mut d, &mut now, 4000);
        keys(&mut d, "i");
        let mut n = 0;
        while d.page == Page::Scope && !d.census.as_ref().unwrap().done {
            d.tick();
            n += 1;
            assert!(n < 200, "{first:?} {gens}");
        }
        let kinds = d.census.as_ref().map(|c| (c.in_view(), c.things.len(), c.kinds.len()));
        println!("LOOK {:?} at {gens}: {n} ticks of 50 ms, {} alive, {kinds:?}, {:?}", d.start.name(), d.universe.population(), d.say);
    }
}

/// Every rule of the list at every speed, and one that turns everything over every time.
#[test]
fn no_rule_flashes() {
    let strobe = with(&[("rule", b"B12345678/S")]);
    let empty = Mem::default();
    for i in 0..=Desk::<Mem>::worlds() {
        let (m, at) = if i == Desk::<Mem>::worlds() { (&strobe, i - 1) } else { (&empty, i) };
        let mut d = desk(m);
        let mut g = Glass::new(screens::WIDE, 503);
        let mut judge = Judge::default();
        let mut now = 0;
        keys(&mut d, &format!("u{}", DOWN.to_string().repeat(at)));
        for next in ["", if d.start.name() == "Your own rule" { "\r\r" } else { "\r" }, "4", "7", "9", "z6", "z"] {
            keys(&mut d, next);
            for _ in 0..60 {
                now += d.interval_ms() as u64;
                d.clock(now);
                d.tick();
                seen(&mut d, &mut g, now);
                judge.see(g.shown(), now);
            }
        }
        assert_eq!(d.page, Page::Run);
        println!("RULE {}: flashing at worst {}% of the screen", d.rule.text(), judge.worst);
        assert!(judge.worst < 25);
    }
}

/// A picture of this board on the screen, as the shell does it.
fn seen(d: &mut Desk<Mem>, g: &mut Glass, now: u64) {
    g.show(now, |p| screens::draw(d, p), |_, _| ());
    d.pictured(g);
}

/// Rules somebody could make, of all kinds, on a full board and on one half full, at
/// every speed. Nothing flashes.
fn no_rule_of_yours_flashes(part: u64) {
    let mut dice = Dice(seed(part));
    let full = Pack::from_cells((0..160 * 200).map(|i| (i % 160, i / 160)));
    let half = Pack::from_cells((0..160 * 200).filter(|_| dice.roll(2) == 0).map(|i| (i % 160, i / 160)));
    // Those that turn everything over, then by chance: any number of births but none.
    let all = ["B12345678/S", "B8/S", "B78/S", "B5678/S", "B123478/S0123478", "B1/S", "B12345678/S/3", "B1234/S5678"];
    let mut rules: Vec<String> = all.iter().skip(part as usize % 4).step_by(4).map(|s| s.to_string()).collect();
    for i in 0..18 {
        let mut some = |from: u32, much: u32| (from..9).filter(|_| dice.roll(4) < much).map(|d| d.to_string()).collect::<String>();
        let (b, s) = (some(1, 1 + i % 3), some(0, 1 + i % 2));
        let k = dice.roll(12);
        rules.push(format!("B{b}/S{s}{}", if k > 8 { format!("/{}", k - 6) } else { String::new() }));
    }
    let (mut worst, mut said) = (0, 0);
    for rule in &rules {
        for board in [&full, &half] {
            let file = life_core::rle::drawing(board, life_core::rle::BOARD);
            let m = with(&[("rule", rule.as_bytes()), ("drawing", file.as_bytes())]);
            let mut d = desk(&m);
            let mut g = Glass::new(screens::WIDE, 503);
            let mut judge = Judge::default();
            let mut now = 0;
            // Your drawing, then your rule with it, first in the list and then closely.
            for next in [&format!("{LEFT}\ru{UP}{RIGHT}{RIGHT}")[..], "\r\r", "1", "2", "3", "5", "6", "7", "8", "9", "x4", "z4"] {
                keys(&mut d, next);
                for _ in 0..25 {
                    now += d.interval_ms() as u64;
                    d.clock(now);
                    d.tick();
                    seen(&mut d, &mut g, now);
                    judge.see(g.shown(), now);
                }
            }
            assert_eq!((d.page, d.rule.text()), (Page::Run, life_core::rule::Rule::read(rule).unwrap().text()));
            assert!(judge.worst < 25, "{rule}: {}%", judge.worst);
            worst = worst.max(judge.worst);
            said += d.flashes() as u32;
        }
    }
    println!("YOURS part {part}: {} rules, flashing at worst {worst}% of the screen, {said} say that they would", rules.len());
}
#[test]
fn no_rule_of_yours_flashes_1() { no_rule_of_yours_flashes(41) }
#[test]
fn no_rule_of_yours_flashes_2() { no_rule_of_yours_flashes(42) }
#[test]
fn no_rule_of_yours_flashes_3() { no_rule_of_yours_flashes(43) }
#[test]
fn no_rule_of_yours_flashes_4() { no_rule_of_yours_flashes(44) }

/// The board that turns over every time stands still once every second one shows, and
/// goes as fast as before.
#[test]
fn a_world_that_would_flash_shows_every_second_generation() {
    let file = life_core::rle::drawing(&Pack::from_cells([(80, 100)]), life_core::rle::BOARD);
    let m = with(&[("rule", b"B12345678/S"), ("drawing", file.as_bytes())]);
    let mut d = desk(&m);
    let mut g = Glass::new(screens::WIDE, 503);
    let mut now = 0;
    keys(&mut d, &format!("{LEFT}\ru{UP}\r\r"));
    let mut late = 0;
    for i in 0..400 {
        now += d.interval_ms() as u64;
        d.clock(now);
        d.tick();
        seen(&mut d, &mut g, now);
        late += (i > 200 && g.flashes()) as u32;
    }
    println!("STROBE: generation {} after {now} ms, {late} of 200 pictures late", d.universe.age());
    assert!(d.flashes() && d.universe.age() % 2 == 0);
    assert!(d.universe.age().abs_diff(now / 100) <= now / 1000, "{} after {now}", d.universe.age());
    assert_eq!(late, 0);
}

/// Births without neighbors would light up the whole empty sky, again and again. There is
/// no way in for them.
#[test]
fn no_way_in_for_a_sky_that_lights_up() {
    let mut dice = Dice(seed(45));
    let some = |dice: &mut Dice| (1..9).filter(|_| dice.roll(2) == 0).map(|d| d.to_string()).collect::<String>();
    let mut rules = vec!["B0/S".to_string(), "B0123478/S01234678".into(), "B012345678/S".into(), "B0/S012345678/5".into()];
    rules.extend((0..40).map(|_| format!("B0{}/S{}", some(&mut dice), some(&mut dice))));
    for rule in rules {
        assert!(life_core::rule::Rule::read(&rule).unwrap_err().contains("light up"));
        // Kept by somebody else, and in files from outside.
        let m = with(&[("rule", rule.as_bytes())]);
        let mut d = desk(&m);
        assert_eq!(d.own.born & 1, 0);
        let rle = format!("x = 3, y = 1, rule = {rule}\n3o!");
        for file in [rle.clone(), format!("[M2] (golly 4.0)\n#R {rule}\n$$.***$\n")] {
            assert!(d.give(file.into_bytes()).unwrap_err().contains("light up"), "{rule}");
        }
        let m = with(&[("drawing", rle.as_bytes())]);
        assert_eq!(desk(&m).rule.born & 1, 0);
        // And typed.
        keys(&mut d, &format!("u{UP}\r0"));
        assert!(d.page == Page::Make && d.own.born & 1 == 0);
    }
}

// ---- other rules -----------------------------------------------------------------------------

const UP: char = '\u{2191}';

fn wait(d: &mut Desk<Mem>, n: usize) { (0..n).for_each(|_| { d.tick(); }) }

#[test]
fn the_page_of_rules_leaves_your_board_alone() {
    let m = Mem::default();
    let mut d = desk(&m);
    five(&mut d);
    keys(&mut d, "w");
    d.go_to(100);
    let (was, world) = (d.universe.pack().unwrap(), d.world());
    // Your board is the third beginning, and the same cells under each rule.
    keys(&mut d, &format!("u{LEFT}"));
    assert_eq!((d.page, d.with), (Page::Rules, With::Yours));
    assert_eq!(d.universe.population(), 5);
    for _ in 0..Desk::<Mem>::worlds() {
        keys(&mut d, &DOWN.to_string());
        assert_eq!(d.universe.population(), 5, "{}", d.rule.text());
        wait(&mut d, 30);
    }
    keys(&mut d, &format!("{BACK}"));
    assert_eq!((d.page, d.rule, d.world(), d.universe.age()), (Page::Run, LIFE, world, 100));
    assert!(d.universe.pack().unwrap() == was);
    // Run one, look at the list again, and still find the way.
    keys(&mut d, &format!("u{DOWN}\r5"));
    wait(&mut d, 20);
    assert_eq!(d.rule.text(), "B36/S23");
    keys(&mut d, &format!("{BACK}"));
    assert_eq!(d.page, Page::Rules);
    keys(&mut d, &format!("{BACK}"));
    assert_eq!((d.page, d.rule, d.universe.age()), (Page::Run, LIFE, 100));
    // Nothing of all this is Life's record.
    assert!(!m.all.borrow().contains_key("best"));
    keys(&mut d, &format!("{BACK}m"));
    assert_eq!((d.page, d.rule), (Page::Library, LIFE));
}

#[test]
fn your_own_rule_is_kept() {
    let m = Mem::default();
    let mut d = desk(&m);
    keys(&mut d, &format!("u{UP}"));
    assert_eq!((d.start.name(), d.rule.text()), ("Your own rule", "B23/S/4".to_string()));
    keys(&mut d, "\r");
    assert_eq!(d.page, Page::Make);
    // Born with 1 to 8, never with 0; then a survivor by the cursor, then the kinds.
    keys(&mut d, "06");
    assert_eq!(d.own.text(), "B236/S/4");
    keys(&mut d, &format!("{DOWN} {DOWN}{RIGHT}"));
    assert_eq!(d.own.text(), "B236/S6/5");
    assert_eq!(d.rule, d.own);
    keys(&mut d, "2");
    assert_eq!((d.own.kinds, d.universe.walls().is_some()), (2, true));
    keys(&mut d, "9\r");
    assert_eq!((d.page, d.rule.text()), (Page::Run, "B236/S6".to_string()));
    let e = desk(&m);
    assert_eq!(e.own.text(), "B236/S6");
    // From another one.
    keys(&mut d, &format!("{BACK}{DOWN}{DOWN}e"));
    assert_eq!((d.page, d.own.text(), desk(&m).own.text()), (Page::Make, "B36/S23".to_string(), "B36/S23".to_string()));
    // What a later version wrote is not touched.
    for bad in [&b"B3/S23/hexagonal"[..], b"", b"\xff"] {
        let m = with(&[("rule", bad)]);
        let mut d = desk(&m);
        keys(&mut d, &format!("u{UP}\r5"));
        assert_eq!(m.all.borrow()["rule"], bad);
        assert!(d.say.is_some());
    }
}

/// Drawn, kept, given out and taken in, with its rule and with all that fades.
#[test]
fn everything_keeps_its_rule() {
    for (down, text) in [(1, "B36/S23"), (2, "B2/S/3"), (3, "B234/S2/5"), (12, "B23/S23/8"), (10, "B1357/S1357")] {
        let m = Mem::default();
        let mut d = desk(&m);
        keys(&mut d, &format!("u{}\r", DOWN.to_string().repeat(down)));
        assert_eq!(d.rule.text(), text);
        d.go_to(33);
        let was = d.universe.pack().unwrap();
        keys(&mut d, "s\r");
        // Everything that can hold it.
        let goods = d.goods().unwrap();
        assert!(!goods.files.is_empty(), "{text}: {:?}", d.say);
        for (kind, file) in goods.files {
            let mut e = desk(&Mem::default());
            e.give(file.into_bytes()).unwrap_or_else(|e| panic!("{text} {kind:?}: {e}"));
            assert_eq!(e.rule.text(), text, "{kind:?}");
            let p = e.universe.pack().unwrap();
            assert!(if d.rule.kinds > 2 { p.cells().count() == was.cells().count() } else { p.centred() == was.centred() }, "{text} {kind:?}");
            assert_eq!(e.universe.population(), d.universe.population());
        }
        // One more cell in a corner, and it is your drawing.
        d.go_to(33);
        keys(&mut d, &format!("e{LEFT}\r{BACK}"));
        let drawn = d.universe.pack().unwrap();
        assert!(d.rule.text() == text && drawn != was, "{text}");
        d.go_to(20);
        let later = d.universe.pack().unwrap();
        let mut e = desk(&m);
        keys(&mut e, &format!("{LEFT}\r"));
        assert_eq!((e.start.name(), e.rule.text()), ("Your drawing", text.to_string()));
        assert!(e.universe.pack().unwrap() == drawn, "{text}");
        e.go_to(20);
        assert!(e.universe.pack().unwrap() == later, "{text}");
        // And from the shelf.
        keys(&mut e, &format!("{BACK}/yours\r"));
        assert_eq!(e.rule.text(), text);
        e.go_to(0);
        assert!(e.universe.pack().unwrap() == was, "{text}");
    }
}

#[test]
fn records_are_for_life() {
    let m = Mem::default();
    let mut d = desk(&m);
    // Random cells, and in the maze they settle soon.
    keys(&mut d, &format!("u{RIGHT}{}\r9", DOWN.to_string().repeat(8)));
    assert_eq!(d.rule.text(), "B3/S12345");
    wait(&mut d, 400);
    assert!(d.universe.outcome().is_some());
    assert!(!d.record && !m.all.borrow().contains_key("best"));
}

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
