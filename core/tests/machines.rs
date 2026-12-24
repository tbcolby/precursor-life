//! Machines made of gliders: what they say is what they work out.
mod common;
use common::*;
use life_core::desk::{Desk, Page, Refused, Shelf};
use life_core::machines::{Does, Machine, Part, BEAT, BUILT, TURN, WAYS};
use life_core::pack::Pack;
use life_core::universe::{Universe, Went};
use precursor_appkit_core::keys::Key;
use std::collections::BTreeMap;

#[derive(Default)]
struct Box1(BTreeMap<String, Vec<u8>>);

impl Shelf for Box1 {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok(self.0.get(key).cloned()) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        self.0.insert(key.into(), bytes.to_vec());
        Ok(())
    }

    fn remove(&mut self, key: &str) -> Result<(), Refused> {
        self.0.remove(key);
        Ok(())
    }
}

fn go(u: &mut Universe, to: u64) {
    while u.run(to, 200_000, |_, _| ()) == Went::OnTheWay {}
    assert_eq!(u.age(), to);
}

fn begun(m: &Machine, on: u8) -> Universe {
    let mut u = Universe::new();
    assert!(u.begin(m.cells(on), None));
    u
}

fn lamps(m: &Machine, u: &Universe) -> Vec<bool> { m.lamps().map(|l| l.is_lit(|x, y| u.get(x, y))).collect() }

fn blocks(u: &Universe) -> Vec<(i32, i32)> {
    let mut v: Vec<_> = u.pack().unwrap().cells().collect();
    v.sort_unstable();
    v
}

/// What each of them should say.
fn truth(name: &str, on: u8) -> Vec<bool> {
    let (a, b, c) = (on & 1, on >> 1 & 1, on >> 2 & 1);
    match name {
        "Clock" => vec![true],
        "NOT" => vec![a == 0],
        "NOR" => vec![a + b == 0],
        "OR" => vec![a + b > 0],
        "AND" => vec![a + b == 2],
        "XOR" => vec![a != b],
        "Half adder" => vec![(a + b) & 1 == 1, a + b > 1],
        "Adder" => vec![(a + b + c) & 1 == 1, a + b + c > 1],
        _ => panic!("{name}"),
    }
}

/// Every one, with every setting of its switches, for long after it has settled. All of its
/// parts are still whole then.
#[test]
fn they_say_what_is_true() {
    for b in &BUILT {
        let m = b.machine();
        assert!(m.lamps().count() > 0, "{}", b.name);
        for on in 0..=7u8 {
            if on & !m.inputs() != 0 {
                continue;
            }
            let mut u = begun(&m, on);
            let settles = m.settles().next_multiple_of(BEAT);
            for beat in 0..40 {
                go(&mut u, settles + beat * BEAT);
                assert_eq!(lamps(&m, &u), truth(b.name, on), "{} with {on:03b} at {}", b.name, u.age());
            }
            let there = blocks(&u);
            assert!(m.cells(on).cells().all(|c| there.binary_search(&c).is_ok()), "{} with {on:03b} is broken", b.name);
            // It goes round every 30 generations.
            go(&mut u, settles + 40 * BEAT);
            assert_eq!(blocks(&u), there);
        }
        println!("{}: {} parts, {} cells, settles in {}", b.name, m.parts.len(), m.cells(0).population(), m.settles());
    }
}

/// Two guns that cross, from any two sides and at any distance: nothing is left of the
/// streams, and nothing of it hits anybody. And one alone passes.
#[test]
fn every_crossing_is_clean() {
    let mut n = 0;
    for (i, a) in WAYS.into_iter().enumerate() {
        for b in WAYS.into_iter().skip(i + 1) {
            let ((ax, ay), (bx, by)) = (a.by(), b.by());
            if (ax, ay) == (-bx, -by) {
                continue;
            }
            for (la, lb) in (1..=4).flat_map(|a| (1..=4).map(move |b| (a, b))) {
                let part = |does, way, x, y| Part { does, way, x, y };
                let all = [
                    part(Does::Input(0, false), a, -ax * la, -ay * la),
                    part(Does::Input(1, false), b, -bx * lb, -by * lb),
                    part(Does::Lamp, a, ax * 2, ay * 2),
                    part(Does::Lamp, b, bx * 2, by * 2),
                ];
                let mut m = Machine::default();
                if !all.iter().all(|p| m.fits(p).then(|| m.parts.push(*p)).is_some()) || (0..4).any(|i| m.runs_into(i)) {
                    continue;
                }
                n += 1;
                for (on, want) in [(3, [false, false]), (1, [true, false]), (2, [false, true]), (0, [false, false])] {
                    let mut u = begun(&m, on);
                    go(&mut u, m.settles().next_multiple_of(BEAT) + 3000);
                    assert_eq!(lamps(&m, &u), want, "{a:?} {la} and {b:?} {lb}, {on:02b}");
                    let there = blocks(&u);
                    assert!(m.cells(on).cells().all(|c| there.binary_search(&c).is_ok()));
                }
            }
        }
    }
    println!("{n} crossings");
    assert!(n >= 40);
}

/// Switches turned while it runs, at random moments, faster than it settles: when it has had
/// its time it says the same as one that began like that, and is the same, cell by cell.
#[test]
fn switches_turn_while_it_runs() {
    let mut dice = Dice(seed(61));
    for (at, b) in BUILT.iter().enumerate() {
        let m = b.machine();
        let inputs = m.inputs().count_ones();
        if inputs == 0 {
            continue;
        }
        let mut d = Desk::new(Box1::default(), 5, None);
        d.on_key(Key::Char('k'));
        for _ in 0..at {
            d.on_key(Key::Down);
        }
        d.on_key(Key::Enter);
        assert_eq!((d.page, d.start.name()), (Page::Run, b.name));
        d.on_key(Key::from_char((b'1' + dice.roll(9) as u8) as char).unwrap());
        let mut now = 0;
        let mut tick = |d: &mut Desk<Box1>| {
            now += d.interval_ms() as u64;
            d.clock(now);
            d.tick();
        };
        for _ in 0..if b.name == "Adder" { 12 } else { 25 } {
            for _ in 0..1 + dice.roll(4) {
                d.on_key(Key::Char((b'a' + dice.roll(inputs) as u8) as char));
                (0..dice.roll(12)).for_each(|_| tick(&mut d));
            }
            let mut n = 0;
            while d.answer_in() > 0 {
                tick(&mut d);
                n += 1;
                assert!(n < 100_000);
            }
            let t = truth(b.name, d.on);
            assert_eq!(lamps(&m, &d.universe), t, "{} with {:03b} at {}", b.name, d.on, d.universe.age());
            // And until the last of the old gliders is gone, wherever it flies.
            let end = d.universe.age() + 80 * BEAT;
            while d.universe.age() < end {
                tick(&mut d);
            }
            assert_eq!(lamps(&m, &d.universe), t, "{} with {:03b} at {}", b.name, d.on, d.universe.age());
            // The same as if it had begun so.
            let mut u = begun(&m, d.on);
            go(&mut u, m.settles().next_multiple_of(BEAT) + 80 * BEAT + d.universe.age() % BEAT);
            assert_eq!(blocks(&u), blocks(&d.universe), "{} with {:03b}", b.name, d.on);
        }
    }
}

/// A mouth is closed and opened at its moment without leaving anything.
#[test]
fn a_mouth_closes_cleanly() {
    for way in WAYS {
        let m = Machine { parts: vec![Part { does: Does::Input(0, false), way, x: 0, y: 0 }] };
        let mut u = begun(&m, 1);
        go(&mut u, 10 * BEAT + TURN);
        assert!(u.change(&m.parts[0].mouth().collect::<Vec<_>>(), &[]));
        go(&mut u, 40 * BEAT);
        // Eleven gliders on their way, the gun, and the eater.
        let mut closed = begun(&m, 0);
        go(&mut closed, 40 * BEAT);
        let (a, b) = (blocks(&u), blocks(&closed));
        assert_eq!((a.len() - b.len()) % 5, 0);
        assert!(b.iter().all(|c| a.binary_search(c).is_ok()));
        go(&mut u, 41 * BEAT + TURN);
        assert!(u.change(&[], &m.parts[0].mouth().collect::<Vec<_>>()));
        let n = u.population();
        go(&mut u, 51 * BEAT + TURN);
        assert_eq!(u.population() - n, 50 - 7 + 7, "{way:?}");
    }
}

/// Texts of machines: there and back, and damaged ones are refused.
#[test]
fn texts_of_machines() {
    let mut dice = Dice(seed(62));
    for b in &BUILT {
        let m = b.machine();
        assert_eq!(Machine::read(&m.text()).as_ref(), Some(&m));
        // Nothing stands too close, and no stream hits a part.
        for i in 0..m.parts.len() {
            assert!(!m.runs_into(i), "{} {:?}", b.name, m.parts[i]);
            let mut others = m.clone();
            let p = others.parts.remove(i);
            assert!(others.fits(&p), "{} {p:?}", b.name);
        }
        let t = m.text().into_bytes();
        for _ in 0..400 {
            let mut t = t.clone();
            let i = dice.roll(t.len() as u32) as usize;
            match dice.roll(3) {
                0 => t.truncate(i),
                1 => t[i] = dice.roll(256) as u8,
                _ => drop(t.remove(i)),
            }
            // Never a panic, and what is read can be written again.
            if let Some(m) = std::str::from_utf8(&t).ok().and_then(Machine::read) {
                assert_eq!(Machine::read(&m.text()), Some(m));
            }
        }
    }
    let of = |t: &str| Machine::read(t);
    assert_eq!(of("life machine 1"), Some(Machine::default()));
    for bad in ["", "life machine 2", "life machine 1\nSE 0 0", "life machine 1\nSE 0 0 D", "life machine 1\nSE 0 0 not", "life machine 1\nSE 0 0 gun gun", "life machine 1\nSE 99999 0 gun", "life machine 1\nXX 0 0 gun"] {
        assert_eq!(of(bad), None, "{bad:?}");
    }
    let many = (0..70).fold("life machine 1".to_string(), |s, i| s + &format!("\nSE {} {} gun", i % 20, i / 20));
    assert_eq!(of(&many), None);
}

fn press(d: &mut Desk<Box1>, keys: &str) {
    for c in keys.chars() {
        let k = match c {
            '^' => Key::Up,
            'v' => Key::Down,
            '<' => Key::Left,
            '>' => Key::Right,
            '~' => Key::Backspace,
            '!' => Key::Enter,
            c => Key::from_char(c).unwrap(),
        };
        d.on_key(k);
        d.tick();
    }
}

/// Wire a NOT by hand, run it, turn its switch; it is there again the next time.
#[test]
fn wired_by_hand() {
    let mut d = Desk::new(Box1::default(), 5, None);
    press(&mut d, "k^!");
    assert_eq!(d.page, Page::Bench);
    // A gun that shoots down and right, a lamp for it, and a stream that crosses.
    press(&mut d, "<<^^gvvvv>>>>l<<<<ttt");
    let left = d.hand;
    press(&mut d, "a");
    assert_eq!(d.wires.parts.len(), 3, "{:?} {:?} {left:?}", d.wires, d.say);
    let m = d.wires.clone();
    assert!(!(0..3).any(|i| m.runs_into(i)), "{m:?}");
    press(&mut d, "!");
    assert_eq!((d.page, d.on), (Page::Run, 0));
    let settle = |d: &mut Desk<Box1>| {
        while d.answer_in() > 0 {
            d.tick();
        }
        lamps(&m, &d.universe)
    };
    assert_eq!(settle(&mut d), [true]);
    press(&mut d, "a");
    assert_eq!(settle(&mut d), [false]);
    assert!(d.machine().is_some());
    press(&mut d, "<");
    // Kept, and a letter again turns its meaning round.
    let kept = d.shelf().0.clone();
    let mut d = Desk::new(Box1(kept), 6, None);
    assert_eq!(d.wires, m);
    press(&mut d, "k^e");
    assert_eq!(d.page, Page::Bench);
    // One of the others would replace it: it asks, and undo brings it back.
    press(&mut d, "~^e");
    assert_eq!((d.page, &d.wires), (Page::Machines, &m));
    press(&mut d, "e");
    assert_eq!((d.page, d.wires.parts.len()), (Page::Bench, BUILT[7].machine().parts.len()));
    press(&mut d, "u");
    assert_eq!(d.wires, m);
}

/// The adder needs the memory of the sound: it goes, and says so. A small one keeps it.
#[test]
fn a_large_machine_goes_before_sound() {
    let mut d = Desk::new(Box1::default(), 5, None);
    press(&mut d, "kv!p!");
    assert!(d.loud);
    press(&mut d, "~^^^!9");
    let mut now = 0;
    while d.loud && d.universe.age() < 3000 {
        now += d.interval_ms() as u64;
        d.clock(now);
        d.tick();
    }
    assert_eq!((d.start.name(), d.loud), ("Adder", false));
    assert!(d.say.as_ref().is_some_and(|s| s.0.contains("Sound off")), "{:?}", d.say);
    let at = d.universe.age();
    for _ in 0..40 {
        d.tick();
    }
    assert!(!d.universe.in_tree() && d.universe.age() > at);
    press(&mut d, "p");
    assert!(!d.loud, "at {}", d.universe.age());
}

/// A machine that a later version wrote isn't lost.
#[test]
fn an_unreadable_machine_stays() {
    let mut s = Box1::default();
    s.0.insert("machine".into(), b"life machine 9\nsomething".to_vec());
    let mut d = Desk::new(s, 5, None);
    press(&mut d, "k^!g");
    assert!(d.say.as_ref().is_some_and(|s| s.0.contains("Not saved")), "{:?}", d.say);
    assert_eq!(d.shelf().0["machine"], b"life machine 9\nsomething");
}

/// Any keys on the bench: never a panic, never parts on top of each other, always readable.
#[test]
fn any_keys_on_the_bench() {
    let mut dice = Dice(seed(63));
    let mut d = Desk::new(Box1::default(), 5, None);
    press(&mut d, "k^!");
    for i in 0..4000 {
        let c = b"<>^v<>^v<>^vgabcolltd0uzx!~eabc 9"[dice.roll(33) as usize] as char;
        if !matches!(d.page, Page::Bench | Page::Run | Page::Machines) {
            press(&mut d, "~");
            continue;
        }
        if d.page == Page::Machines {
            press(&mut d, "e");
        }
        press(&mut d, &c.to_string());
        if i % 20 == 0 {
            let m = &d.wires;
            let cells: usize = m.parts.iter().map(|p| p.cells().count()).sum();
            assert_eq!(Pack::from_cells(m.parts.iter().flat_map(|p| p.cells()).collect::<Vec<_>>()).population() as usize, cells);
            assert_eq!(Machine::read(&m.text()).as_ref(), Some(m));
        }
    }
}
