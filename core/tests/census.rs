//! The microscope, held against what is known.
mod common;
use common::*;
use life_core::census::{table, Census, Shape};
use life_core::known::{GLIDER, KNOWN};
use life_core::library::{all, get, Fact};
use life_core::pack::Pack;
use life_core::universe::Universe;
use std::collections::BTreeMap;

const G: [[(i32, i32); 5]; 2] = [[(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)], [(0, 1), (2, 1), (1, 2), (2, 2), (1, 3)]];

fn glider() -> [u64; 2] { G.map(|g| Shape::of(g.into_iter()).unwrap().any) }

/// Writes `src/known.rs`.
#[test]
#[ignore]
fn the_table_is_written() {
    let mut out = format!("//! The library's machines, whichever way round and in whatever moment. Made by\n//! `cargo test --release --test census -- --ignored the_table`, and checked by a test.\n\n/// The two shapes of a glider.\npub const GLIDER: [u64; 2] = {:?};\n\n/// What a shape has in common with itself later and turned round, and the number of the machine.\n#[rustfmt::skip]\npub const KNOWN: [(u64, u16); {}] = [\n", glider(), table().len());
    table().iter().for_each(|(id, i)| out += &format!("    (0x{id:016x}, {i}), // {}\n", get(*i as usize).unwrap().name));
    std::fs::write("src/known.rs", out + "];\n").unwrap();
}

#[test]
fn the_table_is_right() {
    assert_eq!(GLIDER, glider());
    assert_eq!(KNOWN[..], table()[..]);
    let mut ids: Vec<u64> = KNOWN.iter().map(|k| k.0).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), KNOWN.len(), "two machines look alike");
    let there: Vec<u16> = KNOWN.iter().map(|k| k.1).collect();
    for (i, m) in all().enumerate() {
        if matches!(m.fact, Fact::Still | Fact::Again(_) | Fact::Flies(..) | Fact::Gun(..)) {
            assert!(there.contains(&(i as u16)), "{}", m.name);
        }
    }
}

fn census(p: Pack) -> Census {
    let mut c = Census::new(p);
    let mut n = 0;
    while !c.work(20_000) {
        n += 1;
        assert!(n < 20_000);
    }
    c
}

/// Names and how many of each.
fn list(c: &Census) -> BTreeMap<String, u32> {
    c.kinds.iter().map(|k| (k.name.map_or(format!("{:?} of {}", k.fact, k.cells), |n| get(n as usize).unwrap().name.to_string()), k.count)).collect()
}

fn turned(p: &Pack, how: u32, by: (i32, i32)) -> Pack {
    Pack::from_cells(p.cells().map(|(x, y)| {
        let (x, y) = if how & 4 > 0 { (y, x) } else { (x, y) };
        (if how & 1 > 0 { -x } else { x } + by.0, if how & 2 > 0 { -y } else { y } + by.1)
    }))
}

/// Every machine alone, turned any way, somewhere far out, in any moment.
#[test]
fn every_machine_is_recognized() {
    let mut parts: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for part in 80..84 {
        let mut d = Dice(seed(part));
        for m in all().enumerate().filter(|(i, _)| KNOWN.iter().any(|k| k.1 == *i as u16)).map(|(_, m)| m) {
            for how in 0..8 {
                let p = turned(&m.pack(), how, (d.roll(2_000_000) as i32 - 1_000_000, d.roll(3000) as i32));
                let mut u = Universe::new();
                u.begin(p, None);
                // A small start is one only at its beginning.
                let to = if matches!(m.fact, Fact::Lasts(..)) { 0 } else { d.roll(40) as u64 };
                u.run(to, u32::MAX, |_, _| ());
                let l = list(&census(u.pack().unwrap()));
                if l.get(m.name) != Some(&1) || (l.len() > 1 && !matches!(m.fact, Fact::Gun(..))) {
                    parts.entry(m.name).or_default().push(format!("{to}: {l:?}"));
                }
            }
        }
    }
    // Things that lie side by side and never meet are named one by one, and a few lose
    // a part that they can do without.
    #[rustfmt::skip]
    let apart = [
        "Another of period 10", "Found here, period 5", "Found here, period 10", "Found here, period 20", "Four pentadecathlons", "Honey farm",
        "Nine pulsars", "Slow blinkers", "Twin bees shuttle", "Two blinkers and a pulsar", "Two tumblers", "Worker bee",
    ];
    for (name, p) in parts {
        println!("PARTS {name}, {} of 32, such as at {}", p.len(), p[0]);
        assert!(apart.contains(&name), "{name}: {p:?}");
    }
}

/// What is left of famous beginnings, thing by thing.
#[test]
fn famous_ashes_are_counted() {
    for (name, to) in [("R-pentomino", 1103), ("Pi-heptomino", 173), ("Acorn", 5206), ("Lidka", 29055), ("B-heptomino", 148)] {
        let mut u = Universe::new();
        u.begin(all().find(|m| m.name == name).unwrap().pack(), None);
        u.run(to, u32::MAX, |_, _| ());
        let c = census(u.pack().unwrap());
        let l = list(&c);
        assert!(c.kinds.iter().all(|k| k.name.is_some()), "{name}: {l:?}");
        // Every cell belongs to exactly one thing.
        let mut c = c;
        let mut all: Vec<(i32, i32)> = Vec::new();
        for i in 0..c.things.len() {
            let t = c.things[i];
            all.extend(c.cells_of(i).into_iter().map(|(x, y)| (x + t.x as i32, y + t.y as i32)));
        }
        all.sort();
        assert!(all.into_iter().eq(cells(&u.pack().unwrap())), "{name}");
        if name == "R-pentomino" {
            let known = [("Beehive", 4), ("Blinker", 4), ("Block", 8), ("Boat", 1), ("Glider", 6), ("Loaf", 1), ("Ship", 1)];
            assert_eq!(l, known.into_iter().map(|(n, k)| (n.to_string(), k)).collect());
        }
    }
}

/// Whatever it says about a thing is what that thing does, alone, in the other engine.
#[test]
fn it_never_lies() {
    use life_core::field::Field;
    let mut d = Dice(seed(81));
    let (mut said, mut kinds) = (0, BTreeMap::new());
    for round in 0..60 {
        let side = 20 + d.roll(60) as i32;
        let p = Pack::from_cells((0..side * side).filter(|_| d.roll(3) == 0).map(|i| (i % side, i / side)).collect::<Vec<_>>());
        let mut u = Universe::new();
        u.begin(p, None);
        u.run(d.roll(4000) as u64, u32::MAX, |_, _| ());
        let Some(p) = u.pack() else { continue };
        let mut c = census(p.clone());
        let mut all: Vec<(i32, i32)> = Vec::new();
        for i in 0..c.things.len() {
            let (t, own) = (c.things[i], c.cells_of(i));
            all.extend(own.iter().map(|(x, y)| (x + t.x as i32, y + t.y as i32)));
            let k = c.kinds[t.kind as usize];
            let Some(fact) = k.fact else { continue };
            if let Some(n) = k.name {
                assert_eq!(get(n as usize).unwrap().fact, fact);
            }
            let first = Pack::from_cells(own);
            let mut f = Field::from_pack(&first, 400).unwrap();
            let after = |f: &mut Field, n: u32| (0..n).for_each(|_| f.step().unwrap());
            match fact {
                Fact::Still => after(&mut f, 1),
                Fact::Again(p) => after(&mut f, p),
                Fact::Flies(p, ..) => after(&mut f, p),
                Fact::Lasts(g, n) => {
                    after(&mut f, g);
                    assert_eq!(f.population(), n as u64);
                    continue;
                }
                _ => continue,
            }
            let (a, b) = (cells(&first), cells(&f.pack()));
            let (Some(p), Some(q)) = (a.first(), b.first()) else { panic!("{fact:?} died") };
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let far = match fact {
                Fact::Flies(_, x, y) => (x, y),
                _ => (0, 0),
            };
            assert_eq!((dx.unsigned_abs(), dy.unsigned_abs()), far, "round {round}");
            assert_eq!(a.iter().map(|c| (c.0 + dx, c.1 + dy)).collect::<Cells>(), b, "round {round}: {fact:?}");
            said += 1;
            *kinds.entry(k.name).or_insert(0) += 1;
        }
        all.sort();
        assert!(c.more || all.into_iter().eq(cells(&p)), "round {round}: cells are missing or twice");
    }
    println!("{said} things checked, of {} kinds", kinds.len());
    assert!(said > 1000);
}
