//! The computer made of cells does what the program says: held against a plain one.
mod common;
use common::Dice;
use life_core::computer::{wires, Computer, WORD};
use life_core::desk::{Desk, Page, Refused, Shelf};
use life_core::program::{wrap, Program, Reader, LINES, MOST, SAMPLES};
use life_core::wire::{Board, Cell, HIGH, WIDE};
use precursor_appkit_core::keys::Key;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Run it to its end.
fn cells(p: &Program) -> [i32; 4] {
    let mut c = Computer::new(p.clone());
    while !c.over() {
        c.step();
    }
    c.memory
}

/// The same program, unrolled to so many lines without a loop, and run to its end.
fn unrolled(p: &Program, lines: usize) -> Program {
    let mut out = Program::default();
    let mut at = Some(0);
    while let Some(i) = at.filter(|_| out.lines.len() < lines) {
        out.lines.push(p.lines[i].clone());
        at = if i + 1 < p.lines.len() { Some(i + 1) } else { p.again };
    }
    out
}

fn some_sum(d: &mut Dice) -> String {
    let mut s = String::new();
    for k in 0..1 + d.roll(4) {
        if k > 0 || d.roll(4) == 0 {
            s += if d.roll(2) == 0 { " + " } else { " - " };
        }
        s += &match d.roll(3) {
            0 => {
                let most = [10, 300, MOST as u32 + 1][d.roll(3) as usize];
                d.roll(most).to_string()
            }
            _ => ["a", "b", "c", "d"][d.roll(4) as usize].to_string(),
        };
    }
    s
}

fn some_program(d: &mut Dice) -> String {
    let mut out = String::new();
    let n = 1 + d.roll(9);
    let again = d.roll(n + 3);
    for i in 0..n {
        if i == again {
            out += "loop\n";
        }
        if d.roll(3) == 0 {
            out += &format!("if {} {} {} then ", some_sum(d), [">", ">=", "<", "<="][d.roll(4) as usize], some_sum(d));
        }
        out += &format!("{} = {}\n", ["a", "b", "c", "d"][d.roll(4) as usize], some_sum(d));
    }
    out
}

fn many(part: u64, programs: u32) {
    let mut d = Dice(0x1234_5678_9abc ^ part << 40);
    // Without optimization a test takes fifteen times as long.
    for n in 0..if cfg!(debug_assertions) { programs / 10 } else { programs } {
        let text = some_program(&mut d);
        let p = Program::read(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        let lines = 1 + d.roll(24) as usize;
        let q = unrolled(&p, lines);
        let mut c = Computer::new(q.clone());
        let mut most = 0;
        while !c.over() {
            c.step();
            most = most.max(c.board.electrons());
            assert!(c.board.age < 2_000_000, "it never ends:\n{text}");
        }
        assert_eq!(c.memory, q.plain(lines), "program {n} of {part}, {lines} lines:\n{text}");
        assert_eq!(q.plain(lines), p.plain(lines));
        assert!(most < 400);
        // The orders with the loop in them are the same as without it.
        let (mut a, mut b) = (Reader::new(p), Reader::new(q));
        while b.row().is_some() {
            assert_eq!(a.order(), b.order(), "{text}");
        }
    }
}

#[test]
fn random_programs_1() { many(1, 500) }
#[test]
fn random_programs_2() { many(2, 500) }
#[test]
fn random_programs_3() { many(3, 500) }
#[test]
fn random_programs_4() { many(4, 500) }

/// Those that come with it say what they say.
#[test]
fn the_samples_are_right() {
    let run = |name: &str, lines: usize| {
        let s = SAMPLES.iter().find(|s| s.name == name).unwrap();
        let p = Program::read(s.text).unwrap();
        cells(&unrolled(&p, lines))
    };
    assert_eq!(run("Counting", 25)[0], 25);
    assert_eq!(run("Fibonacci", 1 + 5 * 17)[0], 1597);
    let again = run("Fibonacci", 1 + 5 * 20);
    assert_eq!((again[0], again[1]), (0, 1), "too far: it starts over");
    assert_eq!(run("Doubling", 13)[0], 4096);
    assert_eq!(run("Times", 2 + 2 * 14)[2], 408);
    assert_eq!(run("Squares", 1 + 2 * 30)[0], 900);
    let gcd = run("Common divisor", 2 + 2 * 20);
    assert_eq!((gcd[0], gcd[1]), (21, 21));
    let over = run("Divide", 2 + 2 * 150);
    assert_eq!((over[0], over[3]), (142, 6));
    assert_eq!(run("Square root", 2 + 3 * 80)[0], 70);
    for s in &SAMPLES {
        assert!(s.text.lines().count() <= LINES);
    }
}

#[test]
fn what_is_wrong_is_said() {
    for (text, row, what) in [
        ("", 0, "empty"), ("a = 1\ne = 2", 1, "no name"), ("a = 1\n\nloop\n", 2, "nothing comes after"), ("a = ", 0, "missing"), ("a 1", 0, "\"=\" is missing"), ("a = 1 2", 0, "left at the end"), ("if a then b = 1", 0, "comparison"),
        ("if a > then b = 1", 0, "no name"), ("a = 9999", 0, "8191"), ("a = b * c", 0, "what is \"*\""), ("loop\na = 1\nloop\nb = 1", 2, "already"), ("= 3", 0, "begins with a name"), ("a = 99999999999999999999", 0, "largest"), ("a = é", 0, "what is"),
        ("a = b+b+b+b+b+b+b", 0, "too much"),
    ] {
        let e = Program::read(text).expect_err(text);
        assert_eq!(e.0, row, "{text}: {e}");
        assert!(e.1.contains(what), "{text}: {e}");
        assert!(e.to_string().len() < 60, "{e}");
    }
    assert!(Program::read(&"a = 1\n".repeat(LINES + 1)).is_err());
    let same = |a: &str, b: &str| assert_eq!(Program::read(a).unwrap().lines, Program::read(b).unwrap().lines);
    same("IF A>=B: C=C+1", "if a >= b then c = c + 1 # and so on");
    same("if a < b c = - 5", "if a < b then c = -5");
    // Anything at all is read or refused, never more.
    let mut d = Dice(77);
    for _ in 0..60_000 {
        let n = d.roll(24);
        let text: String = (0..n).map(|_| ["a", "b", "=", "=", "+", "-", " ", "\n", "if ", "loop\n", "7", "12", ">", "<", ">=", "then ", ":", "#", "é", "\t"][d.roll(20) as usize]).collect();
        if let Ok(p) = Program::read(&text) {
            p.plain(30);
        }
    }
}

#[test]
fn numbers_begin_again_at_the_other_end() {
    assert_eq!((wrap(MOST), wrap(MOST + 1), wrap(-MOST - 1), wrap(-MOST - 2), wrap(3 * (MOST + 1))), (MOST, -MOST - 1, -MOST - 1, MOST, -MOST - 1));
}

/// The rule against a plain stepper, on boards of random wire.
#[test]
fn the_rule_is_the_rule() {
    let mut d = Dice(5);
    for _ in 0..60 {
        let full = 3 + d.roll(28);
        let some: Vec<(i32, i32)> = (0..WIDE * HIGH).filter(|_| d.roll(100) < full).map(|i| (i % WIDE, i / WIDE)).collect();
        let mut b = Board::new(&life_core::pack::Pack::from_cells(some.iter().copied()));
        let inside = |c: &(i32, i32)| c.0 >= 0 && c.1 >= 0 && c.0 < WIDE && c.1 < HIGH;
        // 0 wire, 1 head, 2 tail
        let mut plain: BTreeMap<(i32, i32), u8> = some.iter().filter(|c| inside(c)).map(|c| (*c, 0)).collect();
        for t in 0..40 {
            for _ in 0..d.roll(6) {
                let c = some[d.roll(some.len() as u32) as usize];
                let free = plain.get(&c) == Some(&0);
                assert_eq!(b.fire(c.0, c.1), free);
                if free {
                    plain.insert(c, 1);
                }
            }
            b.step();
            plain = plain.iter().map(|(c, k)| {
                let heads = (0..9).filter(|i| *i != 4 && plain.get(&(c.0 + i % 3 - 1, c.1 + i / 3 - 1)) == Some(&1)).count();
                (*c, match k { 0 => (heads == 1 || heads == 2) as u8, 1 => 2, _ => 0 })
            }).collect();
            for (c, k) in &plain {
                assert_eq!(b.at(c.0, c.1), [Cell::Wire, Cell::Head, Cell::Tail][*k as usize], "{c:?} at {t}");
            }
            assert_eq!((b.electrons(), b.heads().count()), (plain.values().filter(|k| **k == 1).count(), b.electrons()));
        }
    }
}

/// How much work it is.
#[test]
fn how_fast() {
    let mut c = Computer::new(Program::read(SAMPLES[1].text).unwrap());
    let t = std::time::Instant::now();
    let n = if cfg!(debug_assertions) { 100_000 } else { 2_000_000u32 };
    let mut heads = 0;
    for _ in 0..n {
        c.step();
        heads += c.board.electrons() as u64;
    }
    println!("{} cells, {} bytes, {} generations in {:?}, {} electrons, {} lines, {} words", wires().population(), c.bytes(), n, t.elapsed(), heads / n as u64, c.reader.done, n / WORD);
    assert!(heads / (n as u64) < 100);
}

#[derive(Clone, Default)]
struct Drawer(Rc<RefCell<BTreeMap<String, Vec<u8>>>>);

impl Shelf for Drawer {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok(self.0.borrow().get(key).cloned()) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        self.0.borrow_mut().insert(key.into(), bytes.to_vec());
        Ok(())
    }

    fn remove(&mut self, _: &str) -> Result<(), Refused> { Ok(()) }
}

fn press(d: &mut Desk<Drawer>, keys: &str) { keys.chars().for_each(|c| _ = d.on_key(match c { '\n' => Key::Enter, '~' => Key::Backspace, '^' => Key::Up, '|' => Key::F(1), '!' => Key::F(4), c => Key::Char(c) })); }

/// Type a program, run it, read the result, come back another day.
#[test]
fn typed_by_hand() {
    assert_eq!(wires().population(), 3953);
    let s = Drawer::default();
    let mut d = Desk::new(s.clone(), 5, None);
    press(&mut d, "c^\n");
    assert_eq!((d.page, d.computing.yours.as_str()), (Page::Type, ""));
    press(&mut d, "|");
    assert_eq!(d.page, Page::Type, "nothing to run");
    press(&mut d, "a = 20\nb = a + a + 3\nif b > 4O");
    assert!(d.typed().is_some());
    press(&mut d, "|");
    assert!(d.page == Page::Type && d.say.as_ref().unwrap().0.starts_with("Line 3:"));
    // The cursor went to the line that is wrong: put it right from its end.
    (0..12).for_each(|_| _ = d.on_key(Key::Right));
    press(&mut d, "~0 then c = b - 50");
    assert_eq!(d.typed(), None, "{}", d.computing.yours);
    press(&mut d, "|");
    assert_eq!(d.page, Page::Compute);
    let mut now = 0;
    for _ in 0..3000 {
        now += d.interval_ms() as u64;
        d.clock(now);
        d.tick();
    }
    assert!(d.paused && !d.playing());
    assert_eq!(d.computing.machine.as_ref().unwrap().memory, [20, 43, -7, 0]);
    press(&mut d, "~~");
    assert_eq!(d.page, Page::Show);
    assert!(d.computing.machine.is_none());
    // Kept, and never overwritten without asking.
    let mut d = Desk::new(s.clone(), 5, None);
    let mine = d.computing.yours.clone();
    assert_eq!(mine.lines().count(), 3);
    press(&mut d, "ce");
    assert_eq!((d.page, d.computing.yours == mine), (Page::Programs, true));
    press(&mut d, "e");
    assert_eq!((d.page, d.computing.yours.as_str()), (Page::Type, SAMPLES[0].text));
    press(&mut d, "!");
    assert_eq!(s.0.borrow()["program"], SAMPLES[0].text.as_bytes());
}

/// What this version can't read stays, and the page works all the same.
#[test]
fn a_damaged_program_stays() {
    let long = "a = 1\n".repeat(200);
    for bad in [&b"\xff\xfe"[..], long.as_bytes(), "a = 1\u{e9}".as_bytes(), b"a = 1\r\nb"] {
        let s = Drawer::default();
        s.0.borrow_mut().insert("program".into(), bad.to_vec());
        let mut d = Desk::new(s.clone(), 5, None);
        press(&mut d, "c^\na = 5|");
        assert_eq!(d.page, Page::Compute);
        assert!(d.say.as_ref().unwrap().0.contains("Not saved"));
        press(&mut d, "e~!");
        assert_eq!(s.0.borrow()["program"], bad);
    }
}

/// Any keys at all while typing: never more than there is room for, never a crash.
#[test]
fn random_typing() {
    let mut dice = Dice(8);
    let mut d = Desk::new(Drawer::default(), 5, None);
    press(&mut d, "c^\n");
    let all: Vec<Key> = "ab=+-1 loopif>\u{e9}".chars().map(Key::Char).chain([Key::Enter, Key::Enter, Key::Backspace, Key::Backspace, Key::Backspace, Key::Up, Key::Down, Key::Left, Key::Right, Key::F(1), Key::F(2)]).collect();
    for _ in 0..40_000 {
        d.on_key(all[dice.roll(all.len() as u32) as usize]);
        if d.page == Page::Compute {
            press(&mut d, "e");
        }
        assert_eq!(d.page, Page::Type);
        let t = &d.computing.yours;
        assert!(t.split('\n').count() <= LINES && t.lines().all(|l| l.len() <= 30) && t.is_ascii());
    }
}
