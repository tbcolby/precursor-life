//! What the camera shows, from both engines, against the cells one by one.
mod common;
use common::*;
use life_core::hash::Hash;
use life_core::pack::Pack;
use life_core::universe::{Engine, Universe};
use life_core::view::{map, View, FAR, NEAR};

fn check(part: u64) {
    let mut d = Dice(seed(part));
    let mut dark = 0;
    for round in 0..600 {
        let far = [0, 1000, 300_000][d.roll(3) as usize];
        let (ox, oy) = (d.roll(far * 2 + 1) as i32 - far as i32, d.roll(far * 2 + 1) as i32 - far as i32);
        let c: Cells = d.board().into_iter().map(|(x, y)| (x + ox, y + oy)).collect();
        let p = Pack::from_cells(c.iter().copied());
        let zoom = d.roll((NEAR + 13) as u32) as i8 - 12;
        let v = View { x: ox as i64 + d.roll(41) as i64 - 20, y: oy as i64 + d.roll(41) as i64 - 20, zoom };
        let (w, h) = (40 + d.roll(300) as i32, 40 + d.roll(380) as i32);
        let mut field = Universe::new();
        assert!(field.begin(p.clone(), None));
        let hash = Universe::from_hash(Hash::from_pack(&p, 9000).unwrap());
        assert_eq!((field.engine(), hash.each_tile(|_, _, _| ())), (Engine::Field, false));
        let (a, b) = (map(&field, &v, w, h), map(&hash, &v, w, h));
        // Every dot is dark just when something lives in its square.
        let s = v.cells(w, h);
        let k = v.coarse();
        let mut want = vec![false; (a.size().0 * a.size().1) as usize];
        for (x, y) in &c {
            let (i, j) = ((*x as i64 - s.x0) >> k, (*y as i64 - s.y0) >> k);
            if (0..a.size().0 as i64).contains(&i) && (0..a.size().1 as i64).contains(&j) {
                want[(j * a.size().0 as i64 + i) as usize] = true;
            }
        }
        for (i, w) in want.iter().enumerate() {
            let (x, y) = (i as i32 % a.size().0, i as i32 / a.size().0);
            assert_eq!(a.get(x, y), *w, "field, round {round}, {v:?}, {x} {y}");
            assert_eq!(b.get(x, y), *w, "quadtree, round {round}, {v:?}, {x} {y}");
            dark += *w as u32;
        }
        // A cell on the screen is found where it is shown.
        for &(x, y) in c.iter().take(20) {
            if let Some(r) = v.place(w, h, x as i64, y as i64) {
                let (cx, cy) = v.cell_at(w, h, r.x0, r.y0);
                assert_eq!((cx >> k, cy >> k), (x as i64 >> k, y as i64 >> k));
            }
        }
    }
    assert!(dark > 10_000);
}

#[test]
fn shows_what_lives_1() { check(61) }
#[test]
fn shows_what_lives_2() { check(62) }

/// A gun after 2^40 generations: its glider stream is a line across the sky, at any
/// distance, and nothing goes wrong at the far end of the zoom.
#[test]
fn very_far_away() {
    let gun = life_core::starts::pattern(&life_core::patterns::PATTERNS[0]);
    let mut u = Universe::new();
    u.begin(gun, None);
    while u.age() < 1 << 40 {
        u.run(1 << 40, 5_000_000, |_, _| ());
    }
    assert_eq!(u.engine(), Engine::Hash);
    let b = u.bounds().unwrap();
    for zoom in FAR..=NEAR {
        let v = View { x: (b.x0 + b.x1) / 2, y: (b.y0 + b.y1) / 2, zoom };
        let m = map(&u, &v, 336, 412); // lint-allow(hardcoded-screen): any size does
        let n = (0..m.size().1).flat_map(|y| (0..m.size().0).map(move |x| (x, y))).filter(|p| m.get(p.0, p.1)).count();
        assert!(n >= 1 || zoom > -4, "{zoom}: {n}");
    }
}

/// A crowd seen from far away is gray: lighter where more is alive. What stands alone
/// stays a dot, however few cells it has.
#[test]
fn crowds_are_gray_and_loners_stay() {
    let mut dice = Dice(seed(70));
    let mut before = 0;
    for part in [100, 30, 10, 4, 1] {
        let c = (0..256 * 256).filter(|i| dice.roll(part) == 0 || i % 64 == 0 && i / 256 % 16 == 0).map(|i| (i % 256, i / 256));
        // The same sixteen times: wide, and little to remember.
        let one: Vec<_> = c.collect();
        let c = (0..16).flat_map(|k| one.iter().map(move |(x, y)| (x + k % 4 * 256 - 512, y + k / 4 * 256 - 512)));
        let u = Universe::from_hash(Hash::from_pack(&Pack::from_cells(c), 9000).unwrap());
        let m = map(&u, &View { x: 0, y: 0, zoom: -4 }, 64, 64);
        let n = (0..64 * 64).filter(|i| m.get(i % 64, i / 64)).count();
        println!("GRAY one in {part}: {n} of 4096 dots");
        assert!(n >= before && n < 4096, "{part}: {n}");
        before = n;
    }
    // A line of gliders far apart.
    let c: Vec<_> = (0..40).flat_map(|i| [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)].map(|(x, y)| (x + i * 100, y + i * 100))).collect();
    let u = Universe::from_hash(Hash::from_pack(&Pack::from_cells(c), 9000).unwrap());
    for zoom in [-4, -5, -6] {
        let m = map(&u, &View { x: 2000, y: 2000, zoom }, 336, 412);
        let n = (0..336 * 412).filter(|i| m.get(i % 336, i / 336)).count() as i32;
        assert!(n >= 40.min(4000 >> -zoom), "{zoom}: {n}");
    }
}
