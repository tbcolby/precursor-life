//! Other rules than Conway's: every engine against the plain stepper.
mod common;
use common::*;
use life_core::field::{Field, Walls};
use life_core::grid::{Grid, HIGH, LAYER, WIDE};
use life_core::hash::Hash;
use life_core::pack::Pack;
use life_core::slide::Slide;
use life_core::field::Edge;
use life_core::rule::Rule;
use life_core::universe::{Engine, Universe, Went};
use life_core::worlds;
use std::collections::BTreeMap;

fn p(c: &Cells) -> Pack { Pack::from_cells(c.iter().copied()) }

/// A few cells: under some rules everything explodes.
fn small(d: &mut Dice) -> Cells { (0..3 + d.roll(60)).map(|_| (d.roll(24) as i32 - 12, d.roll(24) as i32 - 12)).collect() }

fn engines_agree(part: u64) {
    let mut d = Dice(seed(part));
    for round in 0..150 {
        let r = d.rule(2);
        let first = small(&mut d);
        let mut f = Field::from_pack(&p(&first), 3000).unwrap();
        f.set_rule(r);
        let mut h = Hash::from_pack(&p(&first), 30_000).unwrap();
        h.set_rule(r);
        let mut s = Slide::by(r);
        first.iter().for_each(|(x, y)| assert!(s.set(x + 80, y + 80, true)));
        let mut c = first;
        let mut age = 0u32;
        while age < 48 {
            // Only ages a step divides, as the universe does it.
            let speed = d.roll(4).min(if age == 0 { 3 } else { age.trailing_zeros() });
            h.step(speed as u8, u32::MAX).unwrap();
            for _ in 0..1 << speed {
                c = plain_by(r, &c);
                f.step().unwrap();
                s.step();
                age += 1;
            }
            assert!(cells(&f.pack()) == c, "round {round}: {} field at {age}", r.text());
            assert!(cells(&h.pack(100_000).unwrap()) == c, "round {round}: {} quadtree at {age}", r.text());
            assert!(s.cells().map(|(x, y)| (x - 80, y - 80)).collect::<Cells>() == c, "round {round}: {} slide at {age}", r.text());
        }
    }
}

#[test]
fn engines_agree_1() { engines_agree(90) }
#[test]
fn engines_agree_2() { engines_agree(91) }

fn stacked(c: &BTreeMap<(i32, i32), u8>) -> Pack {
    Pack::from_cells(c.iter().flat_map(|(&(x, y), &k)| (0..4).filter(move |l| if *l == 0 { k == 1 } else { k > 1 && (k - 1) >> (l - 1) & 1 == 1 }).map(move |l| (x, y + l * LAYER))))
}

/// Cells that fade, with every number of kinds and every sort of edge.
#[test]
fn the_grid_agrees() {
    let mut d = Dice(seed(92));
    for round in 0..40 {
        let (kinds, edge) = (2 + d.roll(7) as u8, EDGES[round % 4]);
        let r = d.rule(kinds);
        let full = 3 + d.roll(60);
        let mut c: BTreeMap<_, _> = (0..WIDE * HIGH).map(|i| ((i % WIDE, i / WIDE), if d.roll(100) < full { 1 + d.roll(kinds as u32 - 1) as u8 } else { 0 })).filter(|c| c.1 > 0).collect();
        let mut g = Grid::from_pack(&stacked(&c), r, edge);
        for age in 0..12 {
            assert!((0..WIDE * HIGH).all(|i| g.kind((i % WIDE) as i64, (i / WIDE) as i64) == c.get(&(i % WIDE, i / WIDE)).copied().unwrap_or(0)), "round {round}: {} {edge:?} at {age}", r.text());
            assert!(g.pack() == stacked(&c));
            assert_eq!(g.population(), c.values().filter(|k| **k == 1).count() as u64);
            g.step();
            c = walled(r, &c, WIDE, HIGH, edge);
        }
    }
}

/// Both engines in turn, there and back again, under other rules.
#[test]
fn the_universe_keeps_its_rule() {
    let mut d = Dice(seed(93));
    let mut leapt = 0;
    for round in 0..120 {
        let kinds = if round % 4 == 0 { 3 + d.roll(6) as u8 } else { 2 };
        let r = d.rule(kinds);
        let c = small(&mut d);
        let mut u = Universe::new();
        u.short = [0, 0, 0, 50_000][d.roll(4) as usize];
        u.set_rule(r);
        let moved = p(&c).moved(40, 40);
        assert!(u.begin(moved.clone(), None));
        let mut run = |u: &mut Universe, to: u64| {
            while u.run(to, 3000, |_, _| ()) == Went::OnTheWay {}
            leapt += (u.engine() == Engine::Hash) as u32;
        };
        run(&mut u, 60);
        let mut plain: Cells = cells(&moved);
        if kinds == 2 {
            (0..60).for_each(|_| plain = plain_by(r, &plain));
            assert!(u.pack().is_none_or(|q| cells(&q) == plain), "round {round}: {}", r.text());
        } else {
            let mut c: BTreeMap<_, _> = plain.iter().map(|&p| (p, 1)).collect();
            (0..60).for_each(|_| c = walled(r, &c, WIDE, HIGH, Edge::Torus));
            assert!(u.pack().unwrap() == stacked(&c), "round {round}: {}", r.text());
        }
        assert_eq!(u.age(), 60);
        assert!(u.back(17));
        run(&mut u, 17);
        plain = cells(&moved);
        if kinds == 2 {
            (0..17).for_each(|_| plain = plain_by(r, &plain));
            assert!(u.pack().is_none_or(|q| cells(&q) == plain), "round {round}: back, {}", r.text());
        }
        assert_eq!(u.rule(), r);
    }
    println!("{leapt} times in leaps");
    assert!(leapt > 20);
}

/// A world with an edge has the size it was given.
#[test]
fn nothing_gets_out() {
    let mut d = Dice(seed(94));
    for _ in 0..40 {
        let w = Walls { w: 84, h: 104, edge: EDGES[d.roll(4) as usize] };
        let mut u = Universe::new();
        u.set_rule(d.rule(2));
        u.begin(p(&(0..800).map(|_| (d.roll(84) as i32, d.roll(104) as i32)).collect()), Some(w));
        u.run(50, u32::MAX, |_, _| ());
        assert!(u.bounds().is_none_or(|b| b.x0 >= 0 && b.y0 >= 0 && b.x1 < 84 && b.y1 < 104));
    }
}

/// What the list says about them.
#[test]
fn the_list_does_not_lie() {
    let run = |name: &str, to: u64| {
        let w = worlds::all().find(|w| w.name == name).unwrap();
        let mut u = Universe::new();
        u.set_rule(w.rule);
        let first = w.cells(5);
        u.begin(first.clone(), w.edge.then_some(Walls { w: WIDE, h: HIGH, edge: Edge::Torus }));
        while u.run(to, u32::MAX, |_, _| ()) == Went::OnTheWay {}
        assert_eq!(u.age(), to, "{name}");
        (first, u)
    };
    // How many times one is in the other, as it was, alone.
    let copies = |p: &Pack, u: &Universe| {
        let (small, all) = (cells(p), cells(&u.pack().unwrap()));
        let first = *small.first().unwrap();
        let found: Vec<_> = all.iter().filter(|a| small.iter().all(|c| all.contains(&(c.0 + a.0 - first.0, c.1 + a.1 - first.1)))).collect();
        (found.len(), all.len())
    };
    // A shape that copies itself: two of it, and nothing else, after twelve generations.
    let (p, u) = run("HighLife", 12);
    println!("HighLife {:?} of {}", copies(&p, &u), p.cells().count());
    assert_eq!(copies(&p, &u), (2, 2 * p.cells().count()));
    let (p, u) = run("Replicator", 32);
    assert_eq!(copies(&p, &u), (8, 8 * p.cells().count()));
    // Three cells fill it: soon there is life in every part.
    let (p, u) = run("Seeds", 400);
    assert_eq!(p.cells().count(), 3);
    let all = cells(&u.pack().unwrap());
    assert!((0..80).all(|k| all.iter().any(|c| (c.0 / 20, c.1 / 20) == (k % 8, k / 8))));
    let (p, mut u) = run("Gnarl", 383);
    println!("Gnarl {}", u.population());
    assert!(p.cells().count() == 1 && u.population() > 5000);
    // One color as the other: turned over it goes the same way.
    let (p, u) = run("Day & Night", 60);
    let over = |p: &Pack| { let c = cells(p); (0..WIDE * HIGH).map(|i| (i % WIDE, i / WIDE)).filter(|c2| !c.contains(c2)).collect::<Cells>() };
    let mut v = Universe::new();
    v.set_rule(u.rule());
    v.begin(Pack::from_cells(over(&p)), u.walls());
    assert!(v.run(60, u32::MAX, |_, _| ()) == Went::There);
    assert!(cells(&v.pack().unwrap()) == over(&u.pack().unwrap()));
    // Nobody dies, and quiet comes before the storm.
    let (p, u) = run("Life without death", 500);
    assert!(cells(&p).is_subset(&cells(&u.pack().unwrap())));
    let (_, mut u) = run("34 Life", 40);
    let (_, mut w) = run("34 Life", 1500);
    println!("34 Life {} and then {}", u.population(), w.population());
    assert!(u.population() * 5 < w.population());
    // Its names are for different rules, and none is empty.
    let all: Vec<_> = worlds::all().collect();
    assert_eq!(all.len(), 21);
    assert!(all.iter().all(|w| worlds::name_of(w.rule) == Some(w.name) && !w.cells(3).is_empty()));
    assert!(all.iter().all(|w| Rule::read(&w.rule.text()) == Ok(w.rule)));
}
