//! Long random runs over all rules and edges, and a store that is full at the worst
//! moment. `LONG=20 cargo test --release --test long` does twenty times as much.
mod common;
use common::*;
use life_core::desk::{Desk, Page, Refused, Shelf};
use life_core::field::Walls;
use life_core::pack::Pack;
use life_core::picture::Picture;
use life_core::screens;
use life_core::grid::LAYER;
use life_core::universe::{Universe, Went};
use precursor_appkit_core::keys::Key;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Without optimization a test takes fifteen times as long, so it does less.
fn some(n: u32) -> u32 { if cfg!(debug_assertions) { n / 8 } else { n * times() } }

fn times() -> u32 { std::env::var("LONG").ok().and_then(|n| n.parse().ok()).unwrap_or(1) }

fn go(u: &mut Universe, to: u64) { while u.run(to, 3000, |_, _| ()) == Went::OnTheWay {} }

/// Worlds of any size with any edge, under any rule with any number of kinds.
fn worlds(part: u64) {
    let mut d = Dice(seed(part));
    let mut fading = 0;
    for round in 0..some(40) {
        let r = {
            let kinds = if d.roll(3) == 0 { 3 + d.roll(6) as u8 } else { 2 };
            d.rule(kinds)
        };
        // Cells that fade have one size of world only.
        let (w, h) = if r.kinds > 2 || d.roll(6) == 0 { (160, 200) } else { (3 + d.roll(150) as i32, 3 + d.roll(150) as i32) };
        fading += (r.kinds > 2) as u32;
        let walls = Walls { w, h, edge: EDGES[d.roll(4) as usize] };
        let full = 2 + d.roll(60);
        let mut c: BTreeMap<(i32, i32), u8> = (0..w * h).filter(|_| d.roll(100) < full).map(|i| ((i % w, i / w), 1)).collect();
        let mut u = Universe::new();
        u.set_rule(r);
        if !u.begin(Pack::from_cells(c.keys().copied()), Some(walls)) {
            continue;
        }
        let mut age = 0;
        for _ in 0..4 {
            let n = 1 + d.roll(60) as u64;
            (0..n).for_each(|_| c = walled(r, &c, w, h, walls.edge));
            age += n;
            go(&mut u, age);
            let want = Pack::from_cells(c.iter().flat_map(|(&(x, y), &k)| (0..4).filter(move |l| if *l == 0 { k == 1 } else { k > 1 && (k - 1) >> (l - 1) & 1 == 1 }).map(move |l| (x, y + l * LAYER))));
            assert!(u.pack().unwrap() == want, "part {part}, round {round}: {} on {w}x{h} {:?} at {age}", r.text(), walls.edge);
        }
    }
    println!("part {part}: {fading} with cells that fade");
}

#[test]
fn worlds_1() { worlds(301) }
#[test]
fn worlds_2() { worlds(302) }
#[test]
fn worlds_3() { worlds(303) }
#[test]
fn worlds_4() { worlds(304) }

/// The endless sky, with rules that grow and rules that don't, for as long as the plain
/// way can follow.
fn endless(part: u64) {
    let mut d = Dice(seed(part));
    for round in 0..some(25) {
        let r = d.rule(2);
        let mut c = d.board();
        let mut u = Universe::new();
        u.short = [0, 0, 50_000][d.roll(3) as usize];
        u.set_rule(r);
        assert!(u.begin(Pack::from_cells(c.iter().copied()), None));
        let mut age = 0;
        while age < 700 && c.len() < 6000 {
            let n = 1 + d.roll(90) as u64;
            for _ in 0..n {
                c = plain_by(r, &c);
            }
            age += n;
            go(&mut u, age);
            if u.age() < age {
                break; // it is full, and says so
            }
            assert_eq!(u.population(), c.len() as u64, "part {part}, round {round}: {} at {age}", r.text());
            assert!(u.pack().is_none_or(|p| cells(&p) == c), "part {part}, round {round}: {} at {age}", r.text());
        }
    }
}

#[test]
fn endless_1() { endless(311) }
#[test]
fn endless_2() { endless(312) }

/// Room for so many bytes in all, as on a device that is nearly full.
#[derive(Clone, Default)]
struct Small {
    all: Rc<RefCell<BTreeMap<String, Vec<u8>>>>,
    room: Rc<RefCell<usize>>,
    refused: Rc<RefCell<u32>>,
}

impl Shelf for Small {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok(self.all.borrow().get(key).cloned()) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        let others: usize = self.all.borrow().iter().filter(|(k, _)| *k != key).map(|(_, b)| b.len()).sum();
        if others + bytes.len() > *self.room.borrow() {
            *self.refused.borrow_mut() += 1;
            return Err(Refused);
        }
        self.all.borrow_mut().insert(key.into(), bytes.into());
        Ok(())
    }

    fn remove(&mut self, key: &str) -> Result<(), Refused> {
        self.all.borrow_mut().remove(key);
        Ok(())
    }
}

/// Begin with what an earlier version left, on a store that is full, and press anything:
/// each time it is opened again everything can be read, and every refusal is told.
fn full(part: u64) {
    let mut dice = Dice(seed(part));
    let letters: Vec<char> = "sssabc\r\r\r\u{8}\u{8}eeuukmqhc1239zx+-. nwt\u{11}\u{11}\u{12}\u{13}\u{14}\u{2190}\u{2191}\u{2192}\u{2193}=".chars().collect();
    let (mut refused, mut silent) = (0, 0);
    let mut all: Vec<_> = std::fs::read_dir("tests/saves").unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    all.sort();
    for round in 0..some(12).max(3) {
        let s = Small::default();
        let from = &all[dice.roll(all.len() as u32) as usize];
        for f in std::fs::read_dir(from).unwrap().map(|e| e.unwrap()).filter(|f| f.file_name() != "cells.txt") {
            s.all.borrow_mut().insert(f.file_name().into_string().unwrap(), std::fs::read(f.path()).unwrap());
        }
        let used: usize = s.all.borrow().values().map(Vec::len).sum();
        *s.room.borrow_mut() = used + dice.roll(600) as usize;
        let before = s.all.borrow().clone();
        let mut now = 0;
        for _ in 0..5 {
            let mut d = Desk::new(s.clone(), 1234, Some(20_000));
            assert!(d.say.as_ref().is_none_or(|w| !w.0.contains("read")), "round {round} from {from:?}: {:?}", d.say);
            for _ in 0..500 {
                d.clock(now);
                let was = *s.refused.borrow();
                if dice.roll(3) > 0 {
                    let page = d.page;
                    let k = letters[dice.roll(letters.len() as u32) as usize];
                    d.on_key(Key::from_char(k).unwrap());
                    // Night or day is only a look: not worth a word.
                    let told = d.say.is_some() && {
                        let (mut a, mut b) = (Picture::new(screens::WIDE, 503), Picture::new(screens::WIDE, 503));
                        screens::draw(&mut d, &mut a);
                        let words = d.say.take();
                        screens::draw(&mut d, &mut b);
                        d.say = words;
                        a != b
                    };
                    if *s.refused.borrow() > was && k != 'n' && !told {
                        silent += 1;
                        println!("nothing said: {page:?} {k:?} to {:?}", d.page);
                    }
                    now += 30;
                } else {
                    now += d.interval_ms() as u64;
                    d.tick();
                }
            }
            d.on_background();
        }
        refused += *s.refused.borrow();
        // What was on the shelf is still there, unless somebody took it off with a key.
        let after = s.all.borrow();
        assert!(before.keys().all(|k| after.contains_key(k) || k.starts_with("mine")), "round {round}");
    }
    println!("part {part}: {refused} times refused, {silent} times nothing said");
    assert!(refused > 5 && silent == 0);
}

#[test]
fn full_1() { full(321) }
#[test]
fn full_2() { full(322) }

/// The pages all still open when nothing can be kept at all.
#[test]
fn no_room_at_all() {
    let s = Small::default();
    let mut d = Desk::new(s.clone(), 5, None);
    for c in "\u{8}c\u{2191}\ra = 1\u{11}".chars() {
        d.on_key(Key::from_char(c).unwrap());
    }
    assert_eq!(d.page, Page::Compute);
    assert!(d.say.is_some() && s.all.borrow().is_empty());
}
