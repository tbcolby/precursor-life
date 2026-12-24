//! The universe as a whole: both engines, whichever it takes, the way back, the end of a run.
mod common;
use life_core::rule::LIFE;
use std::collections::BTreeMap;
use common::*;
use life_core::field::Walls;
use life_core::pack::Pack;
use life_core::universe::{Engine, Universe, Went};
use life_core::watch::Outcome;

fn p(cells: &[(i32, i32)]) -> Pack { Pack::from_cells(cells.iter().copied()) }
const R: [(i32, i32); 5] = [(1, 0), (2, 0), (0, 1), (1, 1), (1, 2)];
const ACORN: [(i32, i32); 7] = [(1, 0), (3, 1), (0, 2), (1, 2), (4, 2), (5, 2), (6, 2)];

fn go(u: &mut Universe, to: u64, units: u32) -> u32 {
    let mut n = 1;
    loop {
        match u.run(to, units, |_, _| ()) {
            Went::There => return n,
            Went::OnTheWay => n += 1,
            Went::Stuck => panic!("stuck at {}", u.age()),
        }
        assert!(n < 2_000_000, "at {} of {to}", u.age());
    }
}

/// Leaps of random length by slices of random size, and back, against the plain stepper.
fn agrees(part: u64) {
    let mut d = Dice(seed(100 + part));
    let mut leapt = 0;
    for round in 0..60 {
        let mut all = vec![d.board()];
        let mut u = Universe::new();
        assert!(u.begin(p(&all[0].iter().copied().collect::<Vec<_>>()), None));
        u.short = d.roll(3) as u64 * 1500;
        for _ in 0..8 {
            let to = if d.roll(3) == 0 { d.roll(u.age() as u32 + 1) as u64 } else { u.age() + d.roll(400) as u64 };
            if to < u.age() {
                assert!(u.back(to));
            }
            go(&mut u, to, 100 + d.roll(9000));
            leapt += (u.engine() == Engine::Hash) as u32;
            while all.len() <= to as usize {
                let next = plain(all.last().unwrap());
                all.push(next);
            }
            assert_eq!(cells(&u.pack().unwrap()), all[to as usize], "part {part} round {round} generation {to}");
            assert_eq!((u.age(), u.population()), (to, all[to as usize].len() as u64));
        }
    }
    println!("ROUTES part {part}: {leapt} of 480 ended in the quadtree");
    assert!(leapt > 20);
}
#[test]
fn agrees_1() { agrees(1) }
#[test]
fn agrees_2() { agrees(2) }
#[test]
fn agrees_3() { agrees(3) }

#[test]
fn famous_ends_are_found() {
    for (cells, at, left) in [(&R[..], 1103, 116), (&ACORN[..], 5206, 633)] {
        let mut u = Universe::new();
        u.begin(p(cells), None);
        while u.outcome().is_none() {
            let to = u.age() + 1;
            go(&mut u, to, u32::MAX);
        }
        println!("ENDS {:?} bytes {}", u.outcome(), u.bytes());
        assert_eq!(u.outcome().unwrap().lasted(), Some(at));
        assert_eq!(u.population(), left);
        // Going back it isn't known yet; coming again it is the same.
        let o = u.outcome();
        assert!(u.back(at - 500));
        go(&mut u, at - 500, 5000);
        assert_eq!((u.age(), u.outcome()), (at - 500, None));
        go(&mut u, at + 100, 5000);
        assert_eq!(u.outcome(), o);
    }
}

/// Chaos that settles, and guns: far ahead in one go, by either engine or both.
#[test]
fn all_roads_lead_to_the_same_universe() {
    let mut d = Dice(seed(40));
    for round in 0..12 {
        let c: Vec<_> = match round {
            0 => ACORN.to_vec(),
            1 => R.to_vec(),
            _ => d.board().into_iter().collect(),
        };
        let to = 6000 + d.roll(9000) as u64;
        let mut f = life_core::field::Field::from_pack(&p(&c), 4000).unwrap();
        (0..to).for_each(|_| f.step().unwrap());
        let mut ways = Vec::new();
        for (short, units) in [(0, 3000), (0, 50_000), (u64::MAX, 50_000), (50_000, 50_000)] {
            let mut u = Universe::new();
            u.short = short;
            u.begin(p(&c), None);
            let slices = go(&mut u, to, units);
            ways.push((slices, u.engine()));
            assert_eq!(u.population(), f.population(), "round {round}");
            assert!(u.pack().unwrap() == f.pack(), "round {round}");
        }
        println!("WAYS to {to}: {ways:?}");
    }
}

#[test]
fn walls_and_going_back() {
    let mut d = Dice(seed(9));
    for round in 0..30 {
        let w = Walls { w: 84, h: 104, edge: EDGES[d.roll(4) as usize] };
        let mut c: BTreeMap<(i32, i32), u8> = (0..84 * 104).filter(|_| d.roll(4) == 0).map(|i| ((i % 84, i / 84), 1)).collect();
        let mut u = Universe::new();
        u.begin(Pack::from_cells(c.keys().copied()), Some(w));
        let mut at_100 = BTreeMap::new();
        for g in 0..160 {
            if g == 100 {
                at_100 = c.clone();
            }
            c = walled(LIFE, &c, 84, 104, w.edge);
        }
        go(&mut u, 160, 3000);
        assert!(cells(&u.pack().unwrap()).iter().eq(c.keys()), "round {round}");
        assert!(u.back(100));
        go(&mut u, 100, 3000);
        assert!(cells(&u.pack().unwrap()).iter().eq(at_100.keys()));
    }
}

#[test]
fn ends_are_told_apart() {
    let end = |c: &[(i32, i32)], walls| {
        let mut u = Universe::new();
        u.begin(p(c), walls);
        for g in 1..3000 {
            go(&mut u, g, u32::MAX);
        }
        u.outcome()
    };
    assert_eq!(end(&[(0, 0), (1, 0)], None), Some(Outcome::Died { at: 1 }));
    assert_eq!(end(&[(0, 0), (1, 0), (0, 1), (1, 1)], None), Some(Outcome::Settled { at: 0, period: 1 }));
    // A pre-block needs one generation.
    assert_eq!(end(&[(0, 0), (1, 0), (0, 1)], None), Some(Outcome::Settled { at: 1, period: 1 }));
    // A blinker always has three cells: the count knows no more.
    assert_eq!(end(&[(0, 0), (1, 0), (2, 0)], None), Some(Outcome::Settled { at: 0, period: 1 }));
    let toadlike = [(0, 0), (1, 0), (0, 1), (3, 2), (2, 3), (3, 3)];
    assert_eq!(end(&toadlike, None), Some(Outcome::Settled { at: 0, period: 2 }));
}

/// While it rests it is small, looks the same, and then goes on as if nothing had been.
#[test]
fn a_rest_changes_nothing() {
    let mut d = Dice(seed(60));
    for round in 0..60 {
        let c: Vec<_> = d.board().into_iter().collect();
        let (mut a, mut b) = (Universe::new(), Universe::new());
        for u in [&mut a, &mut b] {
            u.short = [0, u64::MAX][round % 2];
            u.begin(p(&c), None);
        }
        let to = 200 + d.roll(900) as u64;
        go(&mut a, to, 5000);
        go(&mut b, to, 5000);
        for _ in 0..1 + d.roll(3) {
            assert!(a.rest());
        }
        assert!(a.bytes() < 60_000, "{}", a.bytes());
        assert_eq!((a.age(), a.population(), a.bounds()), (to, b.population(), b.bounds()));
        assert_eq!(a.pack(), b.pack());
        go(&mut a, to + 700, 5000);
        go(&mut b, to + 700, 5000);
        assert_eq!(a.pack(), b.pack(), "round {round}");
        assert!(a.back(to / 2));
        go(&mut a, to / 2, 5000);
        assert_eq!(a.age(), to / 2);
    }
}

/// Stepping aside for a moment changes nothing: not the cells, not what becomes of them.
#[test]
fn it_comes_back_as_it_was() {
    let mut d = Dice(seed(171));
    let mut seen = BTreeMap::new();
    for round in 0..120 {
        let rule = life_core::rule::Rule::read(["B3/S23", "B2/S/3", "B2/S345/4", "B36/S23"][round % 4]).unwrap();
        let walls = (rule.kinds > 2 || d.roll(2) == 0).then(|| life_core::grid::Grid::new(rule, life_core::field::Edge::Torus).walls());
        let start = p(&d.board().iter().copied().map(|(x, y)| (x.rem_euclid(160), y.rem_euclid(200))).collect::<Vec<_>>());
        let (mut a, mut b) = (Universe::new(), Universe::new());
        for u in [&mut a, &mut b] {
            u.set_rule(rule);
            assert!(u.begin(start.clone(), walls));
            u.short = round as u64 % 3 * 1500;
        }
        for _ in 0..5 {
            let to = a.age() + d.roll(300) as u64;
            go(&mut a, to, 50_000);
            go(&mut b, to, 50_000);
            let (before, engine) = (b.pack().map(|p| p.blocks().to_vec()), format!("{:?}", b.engine()));
            assert!(before == a.pack().map(|p| p.blocks().to_vec()), "different already: {} {engine} at {to} walls {}", rule.text(), walls.is_some());
            assert_eq!(b.aside(|| 7), 7);
            assert!(before == b.pack().map(|p| p.blocks().to_vec()), "stepping aside: {} {engine} at {to}", rule.text());
            *seen.entry(format!("{:?}", b.engine())).or_insert(0) += 1;
            assert_eq!((a.age(), a.population()), (b.age(), b.population()), "{} at {to}", rule.text());
            assert!(a.pack().map(|p| p.blocks().to_vec()) == b.pack().map(|p| p.blocks().to_vec()), "{} at {to}", rule.text());
        }
    }
    println!("{seen:?}");
    assert!(seen.len() >= 2);
}
