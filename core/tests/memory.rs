//! All the memory the app takes, screens included, over long and unkind use. On the
//! device the pointers are half as long, so it takes a little less there.
mod common;
use common::*;
use life_core::desk::{Desk, Refused, Shelf};
use life_core::glass::Glass;
use life_core::pack::Pack;
use life_core::screens;
use life_core::sound::Band;
use precursor_appkit_core::keys::Key;
use life_core::small::Small;
use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The door's thread has this much, see `src/door.rs`.
const STACK: usize = 48 * 1024;
/// And the speaker's this, with a ring of samples, see `src/sound.rs`.
const SPEAKER: usize = (88 + 17) * 1024;

struct Count;
/// As in the app.
static HEAP: Small = Small::new();
static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        MOST.fetch_max(NOW.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        unsafe { HEAP.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        unsafe { HEAP.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Count = Count;

/// A shelf with one drawing.
struct Nothing(Vec<u8>);

impl Shelf for Nothing {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok((key == "drawing" && !self.0.is_empty()).then(|| self.0.clone())) }

    fn write(&mut self, _: &str, _: &[u8]) -> Result<(), Refused> { Ok(()) }

    fn remove(&mut self, _: &str) -> Result<(), Refused> { Ok(()) }
}

/// Somebody at the door who sends this.
struct Wire<I>(I);

impl<I: Iterator<Item = u8>> life_core::away::Line for Wire<I> {
    fn read(&mut self, into: &mut [u8]) -> Option<usize> { Some(into.iter_mut().zip(&mut self.0).map(|(a, b)| *a = b).count()) }

    fn write(&mut self, _: &[u8]) -> bool { true }
}

/// The most since the last time, and that it is little enough.
fn within(name: &str, before: usize) {
    let most = (MOST.swap(NOW.load(Relaxed), Relaxed) - before) / 1024;
    println!("MEMORY {name}: most {most} KB");
    assert!(most < 290 || std::env::var("LOOK").is_ok(), "{name}: {most} KB");
}

fn hard(name: &str, side: i32) {
    let mut dice = Dice(seed(51));
    let soup = Pack::from_cells((0..side * side).flat_map(|i| (0..24 * 24).map(move |k| (i % side * 40 + k % 24, i / side * 40 + k / 24))).filter(|_| dice.roll(3) == 0).collect::<Vec<_>>());
    let file = life_core::rle::drawing(&soup, life_core::rle::BOARD).into_bytes();
    drop(soup);
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    let large = file.len() > 40_000;
    let mut d = Desk::new(Nothing(file), 5, Some(20_000));
    if large {
        // No door lets in so long a file, and nobody can draw one: reading it doesn't count.
        MOST.store(NOW.load(Relaxed), Relaxed);
    }
    let mut g = Glass::new(screens::WIDE, 503);
    for c in "\u{2190}\r9".chars() {
        d.on_key(Key::from_char(c).unwrap());
    }
    let mut most = 0;
    for i in 0..500 {
        d.tick();
        g.show(i * 100, |p| screens::draw(&mut d, p), |_, _| ());
        most = most.max(d.universe.bytes());
    }
    println!("HARD {name}: page {:?}, generation {}, {} alive, universe {most} bytes at most, says {:?}", d.page, d.universe.age(), d.universe.population(), d.say);
    within(name, before);
}

/// The same with sound, which has a thread of its own.
fn with_sound() {
    let mut dice = Dice(seed(53));
    let soup = Pack::from_cells((0..196).flat_map(|i| (0..24 * 24).map(move |k| (i % 14 * 40 + k % 24, i / 14 * 40 + k / 24))).filter(|_| dice.roll(3) == 0).collect::<Vec<_>>());
    let file = life_core::rle::drawing(&soup, life_core::rle::BOARD).into_bytes();
    drop(soup);
    let same = file.clone();
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    let mut d = Desk::new(Nothing(file), 5, Some(20_000));
    let mut g = Glass::new(screens::WIDE, 503);
    let mut now = 0;
    // As the shell does it: the speaker has its memory while there may be sound.
    let mut heard = |d: &mut Desk<Nothing>, keys: &str, ticks: u32| {
        let mut speaker: Option<(Vec<u8>, Band)> = None;
        for i in 0..keys.chars().count() as u32 + ticks {
            if let Some(c) = keys.chars().nth(i as usize) {
                d.on_key(Key::from_char(c).unwrap());
            } else {
                now += d.interval_ms() as u64;
                d.clock(now);
                d.tick();
            }
            if !(d.loud && d.sings()) {
                speaker = None;
            }
            if d.sounding() {
                let band = &mut speaker.get_or_insert_with(|| (vec![0; SPEAKER], Band::default())).1;
                band.hear(true, d.score, d.sound);
                band.render(&mut [0; 256]);
            }
            g.show(now, |p| screens::draw(d, p), |_, _| ());
        }
    };
    let part = |name: &str| within(name, before);
    heard(&mut d, "", 20);
    heard(&mut d, "p", 1000);
    assert!(d.loud);
    part("giant, with sound");
    heard(&mut d, "9", 1000);
    println!("  at {}, loud {}, {:?}", d.universe.age(), d.loud, d.say);
    part("giant, fast, with sound");
    heard(&mut d, "\r\u{8}", 1500);
    part("opening, with sound");
    for (what, keys) in [("gun", "m\u{8}\u{8}\u{2190}\u{2192}\u{2192}\u{2192}\u{2192}\rp9+++++"), ("rules", "\u{8}\u{8}u\u{2193}\r9"), ("fading", "\u{8}\u{2193}\u{2193}\u{2193}\r9"), ("machines", "\u{8}\u{8}m\u{2193}\u{2193}\u{2193}\r9"), ("adder", "\u{8}\u{8}\u{8}k\u{2191}\u{2191}\r9abc"), ("microscope", "\u{8}\u{8}\u{8}\u{8}\u{8}\u{2192}\u{2192}\ri"), ("drawing", "\u{8}e12345\u{11}9"), ("hunt", "\u{8}\u{8}\u{8}\u{8}2h"), ("puzzle", "\u{8}q\u{2191}\r\rhs\u{11}"), ("computer", "\u{8}\u{8}\u{8}\u{8}1c\u{2193}\r"), ("a crowd", "\u{8}\u{8}\u{8}\u{8}")] {
        heard(&mut d, keys, 600);
        println!("  {what}: {:?} {} at {}, loud {}, {:?}", d.page, d.start.name(), d.universe.age(), d.loud, d.say);
        part(&format!("{what}, with sound"));
    }
    // What needs all the memory goes on without it.
    drop(d);
    let mut d = Desk::new(Nothing(same), 5, Some(20_000));
    while !d.start.name().contains("drawing") {
        d.on_key(Key::Left);
    }
    heard(&mut d, "p", 60);
    println!("  too much: {} alive at {}, loud {}, {:?}", d.universe.population(), d.universe.age(), d.loud, d.say);
    assert!(!d.loud);
    part("too much, with sound");
}

/// One test alone in this file: others would be counted too.
#[test]
fn it_never_needs_more_than_290_kb() {
    // Soups far apart: one that just fits the field, one that outgrows it, and one that
    // is too much for everything.
    with_sound();
    for (name, side) in [("fits", 9), ("outgrows it", 14), ("too much", 24)] {
        hard(name, side);
    }
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    let mut d = Desk::new(Nothing(Vec::new()), 5, Some(20_000));
    let mut g = Glass::new(screens::WIDE, 503);
    let mut now = 0;
    let mut boxes = Vec::new();
    let mut play = |d: &mut Desk<Nothing>, keys: &str, ticks: u32| {
        for i in 0..keys.chars().count() as u32 + ticks {
            match keys.chars().nth(i as usize) {
                Some(c) => drop(d.on_key(Key::from_char(c).unwrap()) == life_core::desk::Action::Leave),
                None => drop(d.tick()),
            }
            now += 100;
            boxes.clear();
            g.show(now, |p| screens::draw(d, p), |a, _| if boxes.len() < 64 { boxes.push(a) });
        }
    };
    let part = |name: &str| within(name, before);
    play(&mut d, "", 400);
    part("opening");
    let open = |d: &mut Desk<Nothing>, name: &str| {
        while d.page != life_core::desk::Page::Show {
            d.on_key(Key::Backspace);
        }
        while d.start.name() != name {
            d.on_key(Key::Right);
        }
        d.on_key(Key::Enter);
    };
    // The film's giant for longer, by chaos and by leaps, near and far.
    open(&mut d, "Five cells");
    play(&mut d, "9", 300);
    play(&mut d, "xxxxxx+++++", 200);
    play(&mut d, "f", 50);
    play(&mut d, "<<<", 100);
    part("giant");
    println!("  at {}, {} alive", d.universe.age(), d.universe.population());
    open(&mut d, "Gosper Gun");
    play(&mut d, "9+++++++++++++++++++++++++", 300);
    part("gun, far ahead");
    println!("  at {}, {} alive", d.universe.age(), d.universe.population());
    // Its line of gliders as files, and to the door.
    let goods = d.goods().unwrap();
    println!("  goods {:?}", goods.files.iter().map(|f| (f.0, f.1.len())).collect::<Vec<_>>());
    play(&mut d, "g", 5);
    drop(goods);
    part("files out");
    // The largest files there can be, one after the other, while the last one runs.
    let mut dice = Dice(seed(52));
    for n in 0..6 {
        let mut text = String::with_capacity(33_000);
        text += if n % 2 == 0 { "[M2]\n" } else { "x = 4000, y = 9999\n" };
        let mut squares = 0;
        while text.len() < 28_000 {
            if n % 2 == 1 {
                text += if dice.roll(40) == 0 { "$" } else { ["o", "bo", "2bo", "b2o"][dice.roll(4) as usize] };
                continue;
            }
            for _ in 0..4 {
                text += ["*$", "**$", ".*$", "$"][dice.roll(4) as usize];
            }
            text += "*$\n";
            squares += 1;
            // Now and then four of the last in a larger one, and that alone in the next.
            if squares % 5 == 4 {
                text += &format!("4 {} {} {} {}\n", squares, squares - 1, squares - 2, squares - 3);
                squares += 1;
            }
        }
        text += if n % 2 == 0 { "" } else { "!" };
        if n % 2 == 0 {
            // A tower over all the fours.
            let mut tops: Vec<u32> = (1..=squares).filter(|s| s % 5 == 0).collect();
            let mut level = 5;
            while tops.len() > 1 && text.len() < 31_800 {
                tops = tops.chunks(4).map(|c| {
                    let k = |i: usize| c.get(i).copied().unwrap_or(0);
                    text += &format!("{level} {} {} {} {}\n", k(0), k(1), k(2), k(3));
                    squares += 1;
                    squares
                }).collect();
                level += 1;
            }
        }
        let size = text.len();
        text.shrink_to_fit();
        // Through the door, while the last one is there and is offered.
        play(&mut d, "g", 1);
        let goods = d.goods().unwrap();
        let stack = vec![0u8; STACK];
        play(&mut d, "", 2);
        let head = format!("POST /w HTTP/1.1\r\nContent-Length: {}\r\n\r\n--b\r\nContent: a\r\n\r\n", text.len() + 28);
        let mut wire = Wire(head.into_bytes().into_iter().chain(text.into_bytes()).chain(*b"\r\n--b--\r\n"));
        let came = goods.serve("w", &mut wire);
        drop((wire, goods, stack));
        let r = match came {
            Some(life_core::away::News::Came(f)) => d.give(f),
            _ => Err("not at the door".into()),
        };
        play(&mut d, "9++++", 150);
        println!("  file {n} of {size}: {r:?}, {:?}, at {}, {} alive, {:?}", d.page, d.universe.age(), d.universe.population(), d.say);
        drop(d.goods());
        assert!(r.is_ok(), "{r:?}");
        part("a large file");
        play(&mut d, "<<<<s\r", 30);
        part("and back, and kept");
    }
    for c in ["/", "gun", "\r9", "\u{8}", "\u{2193}\u{2193}", "\u{8}\u{8}\u{8}", "acorn\r9++"] {
        play(&mut d, c, 200);
    }
    part("the library");
    // Soup, drawn over, run long and back.
    open(&mut d, "Random soup");
    play(&mut d, "9xxf", 900);
    play(&mut d, "<<<<<<<,,,>>>", 100);
    play(&mut d, "l\r", 600);
    part("soup");
    // The microscope over soups of every age, and over the giant.
    for n in 0..6 {
        play(&mut d, "r9", 5 + n * n * 12);
        play(&mut d, "i", 200);
        println!("  {} alive, things {:?}, {:?}", d.universe.population(), d.census.as_ref().map(|c| c.things.len()), d.say);
        play(&mut d, "\u{2193}\u{2192}\r", 30);
        play(&mut d, "i", 50);
        play(&mut d, "\u{8}\u{8}", 100);
        part("the microscope");
    }
    // Other rules, over a board to come back to, near and long; what fades, out as files.
    open(&mut d, "Random soup");
    play(&mut d, "9", 300);
    for n in 0..22 {
        play(&mut d, &format!("u{}", "\u{2193}".repeat(n.min(1))), 60);
        play(&mut d, if n % 2 == 0 { "\u{2192}" } else { "\u{2190}" }, 30);
        play(&mut d, "\r9", 250);
        play(&mut d, "<<<e\r\u{2190}\r\u{8}", 30);
        play(&mut d, "g", 2);
        drop(d.goods());
        let rule = d.rule.text();
        play(&mut d, "\u{8}\u{8}\u{8}", 20);
        part(&format!("rule {rule}"));
    }
    open(&mut d, "Random soup");
    let mut dice = Dice(seed(50));
    play(&mut d, "e", 0);
    for _ in 0..400 {
        let c = ['1', '3', '4', '5', '\u{2190}', '\u{2191}', '\u{2192}', '\u{2193}', 'u'][dice.roll(9) as usize];
        play(&mut d, &c.to_string().repeat(1 + dice.roll(9) as usize), 0);
    }
    part("drawing");
    play(&mut d, "\u{11}9", 2000);
    part("running that");
}
