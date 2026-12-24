//! Pictures of the app without a device:
//! `cargo run --release --example look -- <folder> <steps...>`
//!
//! Steps: letters are keys, E Enter, B Backspace, ^ v < > arrows, @1 to @4 the F keys,
//! `:text` types exactly this, `.N` lets N pictures go by, `=name` writes a picture.
use life_core::desk::{Desk, Refused, Shelf, DICT};
use life_core::glass::Glass;
use life_core::picture::Ink;
use life_core::screens;
use precursor_appkit_core::keys::Key;
use std::io::Write;

struct Folder(std::path::PathBuf);

impl Shelf for Folder {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> { Ok(std::fs::read(self.0.join(key)).ok()) }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> { std::fs::write(self.0.join(key), bytes).map_err(|_| Refused) }

    fn remove(&mut self, key: &str) -> Result<(), Refused> { std::fs::remove_file(self.0.join(key)).map_err(|_| Refused) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let kept = std::path::Path::new(&a[0]).join(DICT);
    std::fs::create_dir_all(&kept).unwrap();
    let mut d = Desk::new(Folder(kept), 77, Some(20_810));
    let mut g = Glass::new(screens::WIDE, 503);
    // What a device would have painted.
    let mut paper = life_core::picture::Picture::new(screens::WIDE, 503);
    let (mut now, mut boxes, mut dots, mut held) = (0u64, 0, 0, 0);
    let mut show = |d: &mut Desk<Folder>, now: u64| {
        g.show(now, |p| screens::draw(d, p), |a, dark| {
            boxes += 1;
            dots += (a.x1 - a.x0) * (a.y1 - a.y0);
            paper.fill(a, if dark { Ink::Dark } else { Ink::Light });
        });
        held += g.late() as u32;
        assert!(paper == *g.shown());
        let r = (boxes, dots, held);
        (boxes, dots) = (0, 0);
        (r, g.shown().clone())
    };
    let mut last = show(&mut d, now);
    for s in &a[1..] {
        let (head, rest) = s.split_at(1);
        let keys: Vec<Key> = match head {
            "=" => {
                let ((boxes, dots, held), p) = &last;
                println!("{rest}: generation {} alive {} memory {} boxes {boxes} dots {dots} held {held}", d.universe.age(), d.universe.population(), d.universe.bytes());
                let mut out = format!("P4\n{} {}\n", p.size().0, p.size().1).into_bytes();
                for y in 0..p.size().1 {
                    out.extend(p.row(y).iter().flat_map(|w| w.reverse_bits().to_be_bytes()).take(p.size().0 as usize / 8));
                }
                std::fs::File::create(format!("{}/{rest}.pbm", a[0])).unwrap().write_all(&out).unwrap();
                continue;
            }
            "." if !rest.is_empty() => {
                for _ in 0..rest.parse().unwrap() {
                    now += d.interval_ms() as u64;
                    d.clock(now);
                    d.tick();
                    last = show(&mut d, now);
                }
                continue;
            }
            "@" => vec![Key::F(rest.parse().unwrap())],
            ":" => rest.chars().map(Key::Char).collect(),
            _ => s
                .chars()
                .map(|c| match c {
                    'E' => Key::Enter,
                    'B' => Key::Backspace,
                    '^' => Key::Up,
                    'v' => Key::Down,
                    '<' => Key::Left,
                    '>' => Key::Right,
                    c => Key::Char(c),
                })
                .collect(),
        };
        for k in keys {
            now += 150;
            d.clock(now);
            d.on_key(k);
            last = show(&mut d, now);
        }
    }
}
