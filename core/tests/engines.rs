//! Both engines against the plain way of doing it.
mod common;
use life_core::rule::LIFE;
use std::collections::BTreeMap;
use common::*;
use life_core::field::{Field, Walls};
use life_core::hash::{Hash, Stop};
use life_core::pack::Pack;

fn field_agrees(part: u64) {
    let mut d = Dice(seed(part));
    for round in 0..500 {
        let mut c = d.board();
        let mut f = Field::from_pack(&Pack::from_cells(c.iter().copied()), 800).unwrap();
        let gens = if round % 25 == 0 { 260 } else { 40 };
        for g in 0..gens {
            // Now and then somebody draws.
            if d.roll(30) == 0 {
                for _ in 0..1 + d.roll(6) {
                    let (x, y) = (d.roll(80) as i32 - 40, d.roll(80) as i32 - 40);
                    let on = d.roll(2) == 0;
                    f.set(x, y, on).unwrap();
                    if on { c.insert((x, y)); } else { c.remove(&(x, y)); }
                }
            }
            assert_eq!(f.population(), c.len() as u64, "part {part} round {round} generation {g}");
            f.step().unwrap();
            c = plain(&c);
            if g % 7 == 0 || g + 1 == gens {
                let p = f.pack();
                assert_eq!(cells(&p), c, "part {part} round {round} generation {g}");
                assert_eq!(f.bounds(), p.bounds().map(|_| tight(&c)));
            }
        }
    }
}

fn tight(c: &Cells) -> life_core::pack::Bounds {
    let x = |f: fn(i32, i32) -> i32| c.iter().map(|p| p.0).reduce(f).unwrap() as i64;
    let y = |f: fn(i32, i32) -> i32| c.iter().map(|p| p.1).reduce(f).unwrap() as i64;
    life_core::pack::Bounds { x0: x(i32::min), x1: x(i32::max), y0: y(i32::min), y1: y(i32::max) }
}

#[test]
fn field_agrees_1() { field_agrees(1) }
#[test]
fn field_agrees_2() { field_agrees(2) }

#[test]
fn worlds_with_walls_agree() {
    let mut d = Dice(seed(3));
    for round in 0..120 {
        let (w, h) = (3 + d.roll(90) as i32, 3 + d.roll(110) as i32);
        let edge = EDGES[d.roll(4) as usize];
        let rule = if d.roll(2) == 0 { LIFE } else { d.rule(2) };
        let full = 5 + d.roll(50);
        let mut c: BTreeMap<(i32, i32), u8> = (0..w * h).filter(|_| d.roll(100) < full).map(|i| ((i % w, i / w), 1)).collect();
        let mut f = Field::new(200);
        f.set_rule(rule);
        f.set_walls(Some(Walls { w, h, edge }));
        c.keys().for_each(|&(x, y)| f.set(x, y, true).unwrap());
        for g in 0..40 {
            f.step().unwrap();
            c = walled(rule, &c, w, h, edge);
            assert!(cells(&f.pack()).iter().eq(c.keys()), "round {round}: {w} by {h}, {edge:?}, {}, generation {g}", rule.text());
            assert_eq!(f.population(), c.len() as u64);
        }
    }
}

/// Little in a large world: what crosses an edge arrives where nothing was before.
#[test]
fn small_things_cross_the_walls() {
    let mut d = Dice(seed(4));
    for round in 0..100 {
        let (w, h) = if d.roll(2) == 0 { (160, 200) } else { (40 + d.roll(160) as i32, 40 + d.roll(160) as i32) };
        let edge = EDGES[d.roll(4) as usize];
        let rule = if d.roll(4) > 0 { LIFE } else { d.rule(2) };
        let (ox, oy) = (d.roll(w as u32) as i32, d.roll(h as u32) as i32);
        let mut c: BTreeMap<(i32, i32), u8> = (0..25).map(|_| (((ox + d.roll(9) as i32) % w, (oy + d.roll(9) as i32) % h), 1)).collect();
        let mut f = Field::new(300);
        f.set_rule(rule);
        f.set_walls(Some(Walls { w, h, edge }));
        c.keys().for_each(|&(x, y)| f.set(x, y, true).unwrap());
        for g in 0..120 {
            f.step().unwrap();
            c = walled(rule, &c, w, h, edge);
            assert!(cells(&f.pack()).iter().eq(c.keys()), "round {round}: {w} by {h}, {edge:?}, {}, generation {g}", rule.text());
        }
    }
}

/// Random steps of random lengths, with so few nodes that it has to collect.
fn hash_agrees(part: u64, room: usize) {
    let mut d = Dice(seed(part));
    let (mut collected, mut forgot, mut full, mut tired) = (0, 0, 0, 0);
    for round in 0..450 {
        let mut c = d.board();
        let Ok(mut h) = Hash::from_pack(&Pack::from_cells(c.iter().copied()), room) else {
            assert!(room < 600);
            full += 1;
            continue;
        };
        for _ in 0..4 {
            let speed = d.roll(6) as u8;
            let work = if d.roll(2) == 0 { u32::MAX } else { 200 + d.roll(3000) };
            let before = h.pack(100_000).unwrap();
            let mut tries = 0;
            let done = loop {
                match h.step(speed, work) {
                    Ok(()) => break true,
                    Err(Stop::Tired) if tries < 3000 => {
                        (tired, tries) = (tired + 1, tries + 1);
                        // Nothing may have happened.
                        assert!(tries % 50 != 1 || h.pack(100_000).unwrap() == before);
                    }
                    Err(Stop::Full) | Err(Stop::Tired) => break false,
                    Err(Stop::Edge) => panic!(),
                }
            };
            if done {
                (0..1 << speed).for_each(|_| c = plain(&c));
            } else {
                full += 1;
            }
            assert_eq!(cells(&h.pack(100_000).unwrap()), c, "part {part} round {round} speed {speed}");
            assert_eq!(h.population(), c.len() as u64);
            assert_eq!(h.bounds(), if c.is_empty() { None } else { Some(tight(&c)) });
            for _ in 0..20 {
                let p = (d.roll(200) as i32 - 100, d.roll(200) as i32 - 100);
                assert_eq!(h.get(p.0 as i64, p.1 as i64), c.contains(&p));
            }
        }
        collected += h.collected;
        forgot += h.forgot;
    }
    println!("room {room}: collected {collected}, forgot {forgot}, full {full}, tired {tired}");
    if room < 600 {
        assert!(collected > 20 && forgot > 0 && full > 0);
    }
    assert!(tired > 100);
}

#[test]
fn hash_agrees_with_room() { hash_agrees(4, 20_000) }
#[test]
fn hash_agrees_when_tight() { hash_agrees(5, 700) }
#[test]
fn hash_agrees_when_very_tight() { hash_agrees(6, 256) }

#[test]
fn from_field_to_hash_and_back() {
    let mut d = Dice(seed(7));
    for round in 0..150 {
        let mut c = d.board();
        let mut p = Pack::from_cells(c.iter().copied());
        for _ in 0..4 {
            let mut f = Field::from_pack(&p, 800).unwrap();
            for _ in 0..d.roll(20) {
                f.step().unwrap();
                c = plain(&c);
            }
            let mut h = Hash::from_pack(&f.pack(), 6000).unwrap();
            let s = d.roll(5) as u8;
            h.step(s, u32::MAX).unwrap();
            (0..1 << s).for_each(|_| c = plain(&c));
            p = h.pack(10_000).unwrap();
            assert_eq!(cells(&p), c, "round {round}");
        }
    }
}

#[test]
fn a_glider_flies_for_a_million_million_generations() {
    let glider = [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)];
    let mut h = Hash::from_pack(&Pack::from_cells(glider), 2000).unwrap();
    h.step(40, u32::MAX).unwrap();
    let far = 1i64 << 38;
    assert_eq!(h.population(), 5);
    for (x, y) in glider {
        assert!(h.get(x as i64 + far, y as i64 + far));
    }
    assert_eq!(h.bounds().unwrap().x0, far);
    assert!(h.pack(100).is_none(), "too far away for a pack");
    // And there is an end to the numbers, which it says.
    assert_eq!((0..70).map(|_| h.step(58, u32::MAX)).find(|r| r.is_err()), Some(Err(Stop::Edge)));
    assert_eq!(h.population(), 5);
}

#[test]
fn a_full_field_stops_where_it_was() {
    let acorn = [(1, 0), (3, 1), (0, 2), (1, 2), (4, 2), (5, 2), (6, 2)];
    let mut f = Field::from_pack(&Pack::from_cells(acorn), 20).unwrap();
    let mut c: Cells = acorn.into_iter().collect();
    let mut n = 0;
    while f.step().is_ok() {
        c = plain(&c);
        n += 1;
    }
    assert!((50..2000).contains(&n), "{n}");
    assert_eq!(cells(&f.pack()), c);
    assert_eq!(f.population(), c.len() as u64);
}

/// The film's giant, small enough to do by hand: twenty and eighty copies.
#[test]
fn the_giant_is_made_of_copies() {
    for (apart, square) in [(5, 1), (4, 2), (6, 1)] {
        let h = life_core::starts::giant_of(apart, square, 9000).unwrap().unwrap();
        let (step, big) = (1i32 << apart, 1i32 << (apart + square));
        let mut want = Cells::new();
        for (bx, by) in [(1, 0), (2, 0), (0, 1), (1, 1), (1, 2)] {
            for i in 0..1 << (2 * square) {
                let (x, y) = (i % (1 << square) * step + bx * big - 2 * big, i / (1 << square) * step + by * big - 2 * big);
                want.extend([(1, 0), (2, 0), (0, 1), (1, 1), (1, 2)].map(|c| (x + step / 2 + c.0 - 1, y + step / 2 + c.1 - 1)));
            }
        }
        let mut u = life_core::universe::Universe::from_hash(h);
        u.short = 0;
        let mut plain_one = want;
        for g in 0..60 {
            assert_eq!(cells(&u.pack().unwrap()), plain_one, "{apart} {square}, generation {g}");
            plain_one = plain(&plain_one);
            while u.age() < g + 1 {
                u.run(g + 1, 50_000, |_, _| ());
            }
        }
    }
    let mut u = life_core::universe::Universe::new();
    assert!(u.begin_with(std::rc::Rc::new(life_core::starts::giant)));
    assert_eq!(u.population(), life_core::starts::COPIES * 5);
    // Seen from the middle of a copy it is the five cells.
    let at = life_core::starts::COPY;
    let near: Vec<_> = (0..81).map(|i| (i % 9 - 4, i / 9 - 4)).filter(|c| u.get(at + c.0, at + c.1)).collect();
    assert_eq!(near, [(0, -1), (1, -1), (-1, 0), (0, 0), (0, 1)]);
    while u.age() < 300 {
        u.run(300, 50_000, |_, _| ());
    }
    let n = u.population();
    assert!(n > 500_000_000, "{n}");
    // And back again.
    assert!(u.back(0));
    assert_eq!((u.age(), u.population()), (0, life_core::starts::COPIES * 5));
}

/// The camera's idea of where most of it is.
#[test]
fn both_engines_look_at_the_same_place() {
    let mut d = Dice(seed(90));
    for round in 0..300 {
        let p = Pack::from_cells(d.board().into_iter().chain((0..d.roll(6)).map(|i| (500 + i as i32 * 90, -700))).collect::<Vec<_>>());
        let (Some(all), n) = (p.bounds(), p.population()) else { continue };
        let b = Hash::from_pack(&p, 9000).unwrap().body().unwrap();
        assert!(b.x0 >= all.x0 && b.y0 >= all.y0 && b.x1 <= all.x1 && b.y1 <= all.y1, "round {round}");
        let inside = p.cells().filter(|&(x, y)| (b.x0..=b.x1).contains(&(x as i64)) && (b.y0..=b.y1).contains(&(y as i64))).count() as u64;
        // A twelfth may be out on each of four sides.
        assert!(inside * 12 >= n * 7, "round {round}: {inside} of {n}, {b:?} of {all:?}");
    }
}
