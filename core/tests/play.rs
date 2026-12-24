//! Puzzles that can be solved, and only by solving them; and a hunt that makes nothing up.
mod common;
use common::*;
use life_core::census;
use life_core::desk::{Desk, Page, Refused, Shelf};
use life_core::hunt::{board, Bag, Hunt};
use life_core::library::Fact;
use life_core::pack::Pack;
use life_core::puzzles::{Want, PUZZLES};
use life_core::slide::Slide;
use precursor_appkit_core::keys::Key;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Default)]
struct Drawer(Rc<RefCell<BTreeMap<String, Vec<u8>>>>, Rc<RefCell<bool>>);

impl Shelf for Drawer {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok(self.0.borrow().get(key).cloned()) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        if *self.1.borrow() {
            return Err(Refused);
        }
        self.0.borrow_mut().insert(key.into(), bytes.to_vec());
        Ok(())
    }

    fn remove(&mut self, key: &str) -> Result<(), Refused> {
        self.0.borrow_mut().remove(key);
        Ok(())
    }
}

type D = Desk<Drawer>;

fn at_puzzle(s: &Drawer, i: usize) -> D {
    let mut d = Desk::new(s.clone(), 5, None);
    d.on_key(Key::Char('q'));
    (0..i).for_each(|_| _ = d.on_key(Key::Down));
    assert_eq!((d.page, d.puzzling.at), (Page::Puzzles, i));
    d.on_key(Key::Enter);
    assert_eq!(d.page, Page::Place);
    d
}

/// Go there with the arrows, as anybody would, and press Enter.
fn put(d: &mut D, cells: &[(i32, i32)]) {
    for c in cells {
        while d.cursor != *c {
            let before = d.cursor;
            let (dx, dy) = (c.0 - before.0, c.1 - before.1);
            d.on_key(if dx > 0 { Key::Right } else if dx < 0 { Key::Left } else if dy > 0 { Key::Down } else { Key::Up });
            assert_ne!(d.cursor, before, "{c:?} is outside of the frame");
        }
        d.on_key(Key::Enter);
    }
}

fn run(d: &mut D) -> Result<(), String> {
    d.on_key(Key::F(1));
    assert_eq!(d.page, Page::Run, "{:?}", d.say);
    for _ in 0..40_000 {
        d.tick();
        if let Some(v) = d.puzzling.verdict.clone() {
            assert!(d.paused);
            return v;
        }
    }
    panic!("no verdict at {}", d.universe.age());
}

#[test]
fn each_can_be_solved_as_it_says() {
    for (i, p) in PUZZLES.iter().enumerate() {
        let s = Drawer::default();
        let mut d = at_puzzle(&s, i);
        assert!(p.way().len() <= p.most, "{}", p.name);
        put(&mut d, &p.way());
        assert_eq!(run(&mut d), Ok(()), "{}", p.name);
        println!("{}: at generation {}", p.name, d.universe.age());
        assert_eq!(d.puzzling.tried(i).unwrap().cells as usize, p.way().len());
        // It is kept, and your cells too.
        let mut d = at_puzzle(&s, i);
        assert_eq!(d.puzzling.solved(), 1);
        let mut mine = d.puzzling.mine.clone();
        mine.sort_unstable();
        let mut way = p.way();
        way.sort_unstable();
        assert_eq!(mine, way);
        // And it runs again.
        assert_eq!(run(&mut d), Ok(()));
    }
}

/// The judge against a plain stepper, for cells put at random.
#[test]
fn the_judge_is_right() {
    let mut dice = Dice(99);
    let (mut yes, mut no) = (0, 0);
    for (i, p) in PUZZLES.iter().enumerate().filter(|(_, p)| p.judged_at().is_some_and(|by| by <= 200)) {
        let f = p.frame();
        for turn in 0..60 {
            let s = Drawer::default();
            let mut d = at_puzzle(&s, i);
            let mut mine: Vec<(i32, i32)> = if turn % 3 == 0 { p.way() } else { vec![] };
            if turn % 6 == 3 {
                // Nearly right.
                let k = dice.roll(mine.len() as u32) as usize;
                mine.remove(k);
            }
            while mine.len() < p.most.min(1 + dice.roll(p.most as u32) as usize) {
                let c = (f.x0 as i32 + dice.roll(f.width() as u32) as i32, f.y0 as i32 + dice.roll(f.height() as u32) as i32);
                if !mine.contains(&c) && !p.given().get(c.0, c.1) {
                    mine.push(c);
                }
            }
            if mine.is_empty() {
                continue;
            }
            put(&mut d, &mine);
            assert_eq!(d.puzzling.mine, mine);
            let said = run(&mut d);
            let first: Cells = cells(&p.given()).into_iter().chain(mine.iter().copied()).collect();
            let by = p.judged_at().unwrap();
            let (mut c, mut died) = (first, None);
            for g in 0..by {
                if c.is_empty() {
                    died.get_or_insert(g);
                }
                c = plain(&c);
            }
            let truth = match p.want {
                Want::Nothing { from, .. } => (c.is_empty() || died.is_some()) && died.unwrap_or(by) >= from as u64,
                Want::Yours { .. } => c == mine.iter().copied().collect(),
                Want::Beat { beat, .. } => {
                    let (mut n, mut round) = (c.clone(), None);
                    for k in 1..=beat {
                        n = plain(&n);
                        if n == c && round.is_none() {
                            round = Some(k);
                        }
                    }
                    !c.is_empty() && round == Some(beat)
                }
                Want::Turned { .. } => {
                    let later = (0..4).fold(c.clone(), |c, _| plain(&c));
                    c.len() == 5 && [(1, -1), (-1, 1), (-1, -1)].iter().any(|(x, y)| later == c.iter().map(|q| (q.0 + x, q.1 + y)).collect())
                }
                _ => unreachable!(),
            };
            assert_eq!(said.is_ok(), truth, "{} with {mine:?}: {said:?}", p.name);
            if truth { yes += 1 } else { no += 1 }
        }
    }
    println!("{yes} solved, {no} not");
    assert!(yes > 5 && no > 100);
}

/// Nothing there, too many, outside, on what was given: none of it goes through.
#[test]
fn no_way_around() {
    let s = Drawer::default();
    for (i, p) in PUZZLES.iter().enumerate() {
        let mut d = at_puzzle(&s, i);
        d.on_key(Key::F(1));
        assert_eq!(d.page, Page::Place, "an empty frame doesn't run");
        // Everywhere in the frame, and it is held inside.
        for _ in 0..40 {
            d.on_key(Key::Left);
            d.on_key(Key::Up);
        }
        let f = p.frame();
        for y in 0..f.height() {
            for x in 0..f.width() {
                d.on_key(Key::Enter);
                d.on_key(if x + 1 == f.width() { Key::Down } else if y % 2 == 0 { Key::Right } else { Key::Left });
            }
        }
        assert!(d.puzzling.mine.len() <= p.most && !d.puzzling.mine.is_empty());
        assert!(d.puzzling.mine.iter().all(|c| !p.given().get(c.0, c.1) && c.0 as i64 >= f.x0 && c.0 as i64 <= f.x1 && c.1 as i64 >= f.y0 && c.1 as i64 <= f.y1));
        assert_eq!(d.universe.population(), p.given().population() + d.puzzling.mine.len() as u64);
        d.on_key(Key::Char('c'));
        assert_eq!(d.universe.population(), p.given().population());
        // A solution that was shown doesn't count.
        d.on_key(Key::Char('h'));
        d.on_key(Key::Char('s'));
        assert_eq!(run(&mut d), Ok(()), "{}", p.name);
        assert_eq!((d.puzzling.solved(), d.puzzling.tried(i).map_or(0, |t| t.cells)), (0, 0));
        d.on_key(Key::Backspace);
        assert_eq!(d.page, Page::Place);
        // Edges would be cheating.
        d.on_key(Key::F(1));
        d.on_key(Key::Char('w'));
        assert_eq!(d.world(), 0);
    }
}

/// Leaping over the moment, going back and starting again changes nothing about the verdict.
#[test]
fn leaps_dont_miss_the_moment() {
    for (i, p) in PUZZLES.iter().enumerate() {
        let mut d = at_puzzle(&Drawer::default(), i);
        put(&mut d, &p.way());
        d.on_key(Key::F(1));
        d.tick();
        for k in ['l', '1', '0', '0', '0', '0', '0', 'l'] {
            d.on_key(Key::Char(k));
        }
        for _ in 0..5000 {
            d.tick();
        }
        assert_eq!(d.puzzling.verdict, Some(Ok(())), "{}", p.name);
        d.on_key(Key::Char('<'));
        assert_eq!(d.puzzling.verdict, Some(Ok(())));
        d.on_key(Key::Char('r'));
        assert_eq!((d.puzzling.verdict.clone(), d.universe.age()), (None, 0));
    }
}

/// Every find beats or flies as it says: a plain stepper agrees.
#[test]
fn finds_are_true() {
    let mut bag = Bag { version: 1, ..Bag::default() };
    let mut h = Hunt::new(5);
    while bag.boards < 6000 {
        h.work(&mut bag, 50_000);
    }
    println!("{} boards, {} kinds, {} given up", bag.boards, bag.finds.len(), h.given_up);
    assert!(bag.finds.len() >= 8);
    assert!((h.given_up as u64) < bag.boards / 50);
    for f in &bag.finds {
        let first = cells(&f.pack());
        assert!(!first.is_empty());
        let mut c = first.clone();
        for k in 1..=f.round {
            c = plain(&c);
            if f.by == (0, 0) {
                assert_eq!(c == first, k == f.round, "{:?} after {k}", f.fact());
            }
        }
        if f.by != (0, 0) {
            let (x, y) = (f.by.0 as i32, f.by.1 as i32);
            assert!([(x, y), (-x, y), (x, -y), (-x, -y), (y, x), (-y, x), (y, -x), (-y, -x)].iter().any(|(x, y)| c == first.iter().map(|q| (q.0 + x, q.1 + y)).collect()));
        }
        // And one with a name is that one.
        let found = census::alone(&mut Slide::default(), &f.pack().cells().collect::<Vec<_>>(), &mut 0).unwrap();
        assert_eq!(found.fact, f.fact());
        println!("{:?} {} seen {}", f.name().and_then(life_core::library::get).map(|m| m.name), f.fact().short(), f.count);
    }
    // Two blinkers and a pulsar are there within minutes on any device.
    let named: Vec<_> = bag.finds.iter().filter_map(|f| f.name()).filter_map(life_core::library::get).map(|m| m.name).collect();
    assert!(named.contains(&"Blinker") && named.contains(&"Pulsar"), "{named:?}");
    // The list goes to the shelf and back.
    let text = serde_json::to_vec(&bag).unwrap();
    let back = Bag::read(&text).unwrap();
    assert_eq!((back.boards, &back.finds), (bag.boards, &bag.finds));
}

#[test]
fn boards_are_small_and_not_all_alike() {
    let all: std::collections::BTreeSet<Vec<(i32, i32)>> = (0..500).map(board).collect();
    assert!(all.len() > 480);
    assert!(all.iter().flatten().all(|c| (-10..=10).contains(&c.0) && (-10..=10).contains(&c.1)));
    let alike = |c: &Vec<(i32, i32)>| c.iter().all(|q| c.contains(&(-q.0, q.1)) || c.contains(&(-q.0 - 1, q.1)));
    assert!(all.iter().filter(|c| alike(c)).count() > 100);
}

/// Left alone for an hour of ticks, with a look at the finds now and then.
#[test]
fn it_goes_on_by_itself() {
    let s = Drawer::default();
    let mut d = Desk::new(s.clone(), 5, None);
    d.on_key(Key::Char('h'));
    let mut now = 0;
    for n in 0..4000 {
        now += d.interval_ms() as u64;
        d.clock(now);
        assert!(d.playing());
        d.tick();
        if n % 700 == 699 {
            let had = d.hunting.at;
            d.on_key(Key::Down);
            assert_eq!(d.hunting.at, (had + 1) % (d.hunting.bag.finds.len() + 1));
        }
    }
    let (boards, kinds) = (d.hunting.bag.boards, d.hunting.bag.finds.len());
    println!("{boards} boards, {kinds} kinds, in {} minutes", now / 60_000);
    assert!(boards > 3000 && kinds > 5);
    // Take one out, and come back: the hunt goes on.
    d.on_key(Key::Down);
    d.on_key(Key::Enter);
    assert_eq!((d.page, d.paused), (Page::Run, false));
    d.on_key(Key::Backspace);
    assert_eq!(d.page, Page::Hunt);
    assert!(d.hunting.bag.boards >= boards);
    d.on_key(Key::Backspace);
    assert_eq!(d.page, Page::Show);
    let d = Desk::new(s, 6, None);
    assert_eq!((d.hunting.bag.boards >= boards, d.hunting.bag.finds.len() >= kinds), (true, true));
}

/// Damaged ones are left as they are, and a full shelf is no reason to stop.
#[test]
fn what_cant_be_read_stays() {
    for bad in [&b""[..], b"\xff", b"{}", b"{\"version\":2}", b"[1,2", b"{\"version\":1,\"boards\":5,\"finds\":[{\"id\":1,\"round\":0,\"by\":[0,0],\"count\":1,\"first\":1,\"cells\":\"o!\"}]}"] {
        let s = Drawer::default();
        for k in ["puzzles", "hunt"] {
            s.0.borrow_mut().insert(k.into(), bad.to_vec());
        }
        let mut d = at_puzzle(&s, 0);
        put(&mut d, &PUZZLES[0].way());
        assert_eq!(run(&mut d), Ok(()));
        assert!(d.say.as_ref().is_some_and(|s| s.0.contains("Not saved")));
        (0..3).for_each(|_| _ = d.on_key(Key::Backspace));
        assert_eq!(d.page, Page::Show);
        d.on_key(Key::Char('h'));
        (0..300).for_each(|_| _ = d.tick());
        d.on_key(Key::Backspace);
        assert!(["puzzles", "hunt"].iter().all(|k| s.0.borrow()[*k] == bad));
    }
    let s = Drawer::default();
    *s.1.borrow_mut() = true;
    let mut d = at_puzzle(&s, 1);
    put(&mut d, &PUZZLES[1].way());
    assert_eq!(run(&mut d), Ok(()));
    assert!(d.say.is_some());
    assert_eq!(d.puzzling.solved(), 1);
    assert_eq!(Pack::from_cells(d.puzzling.mine.iter().copied()).population(), 3);
    assert_eq!(Fact::Again(2).short(), "period 2");
}

/// Every text of a puzzle has room on the screen.
#[test]
fn no_text_is_cut_off() {
    use life_core::{picture::{Face, Picture}, rule::Rule, screens::{numbers, WIDE}};
    let fits = |t: &str, f: Face| assert!(7 + Picture::width(t, f) <= WIDE, "{t}: {}", Picture::width(t, f));
    for z in PUZZLES {
        fits(z.goal, Face::Bold);
        fits(z.hint, Face::Bold);
        fits(z.name, Face::Big);
    }
    for s in life_core::program::SAMPLES {
        fits(&format!("{}{}", s.name, s.about), Face::Bold);
        s.text.lines().for_each(|l| assert!(Picture::width(l, Face::Small) <= 190));
    }
    // Birth on no neighbors is refused everywhere.
    for i in (0..1 << 18u32).filter(|i| i & 1 == 0) {
        let r = Rule { born: (i & 511) as u16, stays: (i >> 9) as u16, kinds: 2 };
        fits(&format!("Neighbors: born {}, lives on {}.", numbers(r.born), numbers(r.stays)), Face::Small);
    }
    let e = life_core::program::Program::read(&("a = 1\n".repeat(9) + "mmmmmmmmmmmmmmmmmmmmmm = 2")).unwrap_err();
    fits(&e.to_string(), Face::Bold);
}
