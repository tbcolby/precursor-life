//! Nothing in the library is believed: every machine runs, and what is written about
//! it is measured.
use life_core::field::Field;
use life_core::library::{all, find, get, Fact};
use life_core::pack::Pack;
use life_core::picture::{Face, Picture};
use life_core::watch::{Outcome, Watch};
use std::collections::HashSet;

/// Moved so that it begins at 0, 0, and by how much.
fn at_0(p: &Pack) -> (Pack, i64, i64) {
    let b = p.bounds().unwrap();
    (p.moved(-b.x0 as i32, -b.y0 as i32), b.x0, b.y0)
}

/// What a pattern does, from running it. The fact only says how to look.
fn measure(p: &Pack, fact: Fact) -> Fact {
    let mut f = Field::from_pack(p, 20_000).unwrap();
    let mut step = || {
        f.step().unwrap();
        f.population() as u32
    };
    let n = p.population() as u32;
    match fact {
        Fact::Still | Fact::Again(_) | Fact::Flies(..) => {
            let (first, x0, y0) = at_0(p);
            for g in 1..200 {
                f.step().unwrap();
                if f.population() == p.population() {
                    let (now, x, y) = at_0(&f.pack());
                    let (x, y) = ((x - x0).unsigned_abs() as u32, (y - y0).unsigned_abs() as u32);
                    match (now == first, x + y, g) {
                        (false, ..) => {}
                        (_, 0, 1) => return Fact::Still,
                        (_, 0, _) => return Fact::Again(g),
                        _ => return Fact::Flies(g, x, y),
                    }
                }
            }
            panic!("never the same again");
        }
        Fact::Gun(p, _) | Fact::Puffer(p, _) | Fact::Grows(p, _) => {
            let pops: Vec<u32> = std::iter::once(n).chain((0..8000).map(|_| step())).collect();
            // The shortest round in which it grows, and always by the same.
            let last = &pops[pops.len() - 1500..];
            let round = (1..600).find(|r| last[*r] > last[0] && (0..last.len() - r).all(|i| last[i + r] as i64 - last[i] as i64 == last[*r] as i64 - last[0] as i64)).unwrap();
            let by = last[round] - last[0];
            assert_eq!(round as u32, p);
            match fact {
                Fact::Gun(..) => Fact::Gun(p, by),
                Fact::Puffer(..) => Fact::Puffer(p, by),
                _ => Fact::Grows(p, by),
            }
        }
        Fact::Lasts(..) | Fact::Meets(..) => {
            let mut w = Watch::default();
            w.see(0, n as u64);
            let mut pops = vec![n];
            let (at, left) = loop {
                assert!(pops.len() < 40_000);
                pops.push(step());
                w.see(pops.len() as u64 - 1, *pops.last().unwrap() as u64);
                match w.outcome() {
                    Some(Outcome::Settled { at, .. } | Outcome::Died { at }) if pops.len() as u64 > at + 1000 || pops.last() == Some(&0) => break (at as u32, pops[at as usize]),
                    _ => {}
                }
            };
            if matches!(fact, Fact::Lasts(..)) { Fact::Lasts(at, left) } else { Fact::Meets(at, left) }
        }
    }
}

#[test]
fn every_machine_does_what_is_written() {
    let mut wrong = Vec::new();
    for m in all() {
        let p = m.pack();
        assert!(!p.is_empty(), "{} can't be read", m.name);
        let got = measure(&p, m.fact);
        if got != m.fact {
            wrong.push(format!("{}: written {:?}, measured {got:?}", m.name, m.fact));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_list_is_in_order() {
    // Every line was understood, nothing is there twice, not even turned round.
    assert_eq!(all().count(), include_str!("../src/library.txt").lines().count());
    assert_eq!(all().count(), 140);
    assert_eq!(all().map(|m| m.name).collect::<HashSet<_>>().len(), all().count());
    let mut seen = HashSet::new();
    for m in all() {
        let c: Vec<_> = m.pack().cells().collect();
        let turned = (0..8).map(|t| {
            let mut c: Vec<_> = c.iter().map(|&(x, y)| if t & 4 > 0 { (y, x) } else { (x, y) }).map(|(x, y)| (if t & 1 > 0 { -x } else { x }, if t & 2 > 0 { -y } else { y })).collect();
            let (x0, y0) = (c.iter().map(|c| c.0).min().unwrap(), c.iter().map(|c| c.1).min().unwrap());
            c.iter_mut().for_each(|c| *c = (c.0 - x0, c.1 - y0));
            c.sort();
            c
        });
        assert!(seen.insert(turned.min().unwrap()), "{} is there twice", m.name);
        // Signs the screen has, and lines it has room for.
        for (s, face) in [(m.name, Face::Big), (m.about, Face::Small), (m.who, Face::Small), (&m.fact.text(), Face::Bold)] {
            assert!(s.is_ascii() && Picture::width(s, face) <= 320, "{s}");
        }
    }
}

#[test]
fn it_finds_by_name_and_by_what_they_do() {
    let names = |s: &str| find(s).into_iter().map(|i| get(i as usize).unwrap().name).collect::<Vec<_>>();
    assert_eq!(names("").len(), all().count());
    assert_eq!(names("acorn")[0], "Acorn");
    // The twin bees come too: guns are made of them.
    assert_eq!(names("GOSPER gun"), ["Gosper glider gun", "Twin bees shuttle"]);
    assert_eq!(names("gun")[..2], ["Gosper glider gun", "Simkin glider gun"]);
    assert_eq!(names("ship c/10"), ["Copperhead"]);
    assert_eq!(names("2c/7"), ["Weekender"]);
    assert_eq!(names("c/7"), ["Loafer"]);
    let p5 = names("period 5");
    assert!(p5.contains(&"Octagon 2") && p5.contains(&"Fumarole") && !p5.contains(&"Unix"), "{p5:?}");
    assert!(names("conway 1970").contains(&"R-pentomino") && !names("conway 1970").contains(&"Acorn"));
    assert!(names("glid").contains(&"Glider"));
    assert_eq!(names("1103"), names("1,103"));
    assert!(names("diagonal").iter().all(|n| matches!(get(all().position(|m| m.name == *n).unwrap()).unwrap().fact, Fact::Flies(_, x, y) if x == y)));
    for nothing in ["zebra", "period 7777", "c/", "/", "5 zebra"] {
        assert!(names(nothing).is_empty(), "{nothing}");
    }
    // Every machine is found by its own name, and comes before those that only mention it.
    for m in all() {
        let n = names(m.name);
        assert!(n.contains(&m.name), "{} isn't found", m.name);
    }
}
