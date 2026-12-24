//! Pattern files: out and in again, from others, damaged, for other rules, too big,
//! and through the door.
mod common;
use common::*;
use life_core::away::{self, Goods, Line, News};
use life_core::files::{self, Kind, What, LONGEST};
use life_core::hash::Hash;
use life_core::pack::Pack;
use life_core::rle::BOARD;
use life_core::rule::LIFE;
use life_core::universe::NODES;

const GLIDER: &str = "#N Glider\nx = 3, y = 3, rule = B3/S23\nbob$2bo$3o!\n";

fn soup(d: &mut Dice, side: u32) -> Pack {
    let (w, h, part) = (1 + d.roll(side), 1 + d.roll(side), 2 + d.roll(6));
    let (x0, y0) = (d.roll(400) as i32 - 200, d.roll(400) as i32 - 200);
    let c: Vec<_> = (0..w * h).filter(|_| d.roll(part) == 0).map(|i| (x0 + (i % w) as i32, y0 + (i / w) as i32)).collect();
    if c.is_empty() { Pack::from_cells([(x0, y0)]) } else { Pack::from_cells(c) }
}

fn write(kind: Kind, p: &Pack) -> String {
    let h = Hash::from_pack(p, NODES).unwrap();
    let made = files::sheet(200_000, |out| if kind == Kind::Macrocell { files::write_tree("A name", 5, &h, out) } else { files::write_cells(kind, "A name", 5, p, LIFE, out) }).unwrap();
    // Exactly as much room as it needs, and not a letter less.
    assert_eq!(files::sheet(made.len(), |out| out.write_str(&made)), Some(made.clone()));
    assert_eq!(files::sheet(made.len() - 1, |out| out.write_str(&made)), None);
    made
}

fn cells(w: &What) -> Pack {
    match w {
        What::Cells(p, _) => p.clone(),
        What::Tree(t) => files::tree(t, NODES).expect("what was looked through can be read").pack(10_000).unwrap(),
    }
}

fn err(file: impl AsRef<[u8]>) -> String {
    match files::read(file.as_ref()) {
        Ok(_) => panic!("read {:?}", String::from_utf8_lossy(file.as_ref())),
        Err(e) => e,
    }
}

#[test]
fn out_and_in_again_is_the_same() {
    let mut d = Dice(seed(60));
    for i in 0..600 {
        let p = soup(&mut d, if i % 3 == 0 { 120 } else { 20 });
        for kind in Kind::ALL {
            let text = write(kind, &p);
            if text.len() > LONGEST {
                continue;
            }
            let f = files::read(text.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{text}"));
            assert_eq!(f.name, "A name");
            let q = cells(&f.what);
            // Macrocell files have places; the others go to the middle.
            if kind == Kind::Macrocell { assert_eq!(q, p) } else { assert_eq!(q.centred(), p.centred()) }
            // And as other computers end their lines.
            let q = cells(&files::read(text.replace('\n', "\r\n").as_bytes()).unwrap().what);
            assert_eq!(q.centred(), p.centred());
        }
    }
}

#[test]
fn what_others_write_opens() {
    let glider = Pack::from_cells([(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)]).centred();
    for file in [
        GLIDER,
        "x=3,y=3\nbo$2bo$3o!",
        "bo$2bo$3o!",
        "\u{feff}#C a word\n#O somebody\n#r 23/3\nx = 3, y = 3, rule = S23/B3\nb o $ 2 b o $\n3 o ! and what comes after is not read, 24 Z",
        "x = 3, y = 3, rule = b3/s23:T100,100\nbob$2bo$3o!",
        "x = 0, y = 0, rule = Life\n!\n",
        "!Name: Glider\n!\n.O\n..O\nOOO\n",
        ".O.\n..O\nOOO",
        ".*.\n..*\n***\n\n\n",
        "[M2] (golly 2.0)\n#R B3/S23\n.*$..*$***$$$$$$\n",
        "[M2]\n.*$..*$***$\n4 0 1 0 0\n5 0 0 1 0\n5 2 0 0 0\n",
    ] {
        match files::read(file.as_bytes()) {
            Ok(f) => {
                let p = cells(&f.what);
                assert_eq!(p.population() % 5, 0, "{file}");
                if p.population() == 5 {
                    assert_eq!(p.centred(), glider, "{file}");
                }
            }
            Err(e) => assert!(file.contains("y = 0") && e.contains("no live cell") || file.contains("5 0 0 1 0") && e.contains("don't fit"), "{file}: {e}"),
        }
    }
    let f = files::read(GLIDER.as_bytes()).unwrap();
    assert!(f.name == "Glider" && matches!(f.what, What::Cells(_, BOARD)));
}

#[test]
fn a_refusal_says_why() {
    for (file, why) in [
        ("", "nothing in this file"),
        (" \n\n", "nothing in this file"),
        ("Dear sir or madam", "doesn't look like a pattern"),
        ("<!doctype html><html>", "doesn't look like a pattern"),
        ("x = 3, y = 3, rule = B036/S23\nbob$2bo$3o!", "light up at once"),
        ("x = 3, y = 3, rule = B2/S/3\nA.B$C!", "more kinds than its rule, B2/S/3"),
        ("x = 300, y = 3, rule = B2/S/3\n290.A!", "160 by 200"),
        ("x = 3, y = 3, rule = B2/S/12\nA!", "12 kinds"),
        ("!Name: A\n!Rule: B2/S/3\nO.O\n", "only two kinds"),
        ("x = 3, y = 3, rule = WireWorld\nA.B!", "doesn't run here: WIREWORLD"),
        ("x = 3, y = 3\n.A$2.B$3A!", "more kinds than its rule"),
        ("x = 3, y = 3\nbob$2bo$3o", "end of this file is missing"),
        ("x = 3, y = 3\nbob$2b?$3o!", "doesn't belong there: ?"),
        ("x = 3, y = 2\nbob$2bo$3o!", "It says it is 3 by 2"),
        ("x = three, y = 3\n3o!", "can't be read"),
        ("x = 3, y = 3\n99999999999999999999o!", "farther"),
        ("#C nothing\n", "missing"),
        ("!Name: A\n.O.\n.X.\n", "This one has: X"),
        ("!Name: A\n...\n", "no live cell"),
        ("[M2]\n", "no squares"),
        ("[M2]\n#R B2/S/3\n**$\n", "more than two kinds"),
        ("[M2]\n**$\n4 1 0 0 7\n", "Square 2 is made of others"),
        ("[M2]\n**$\n9 1 0 0 0\n", "Square 2 is made of others"),
        ("[M2]\n**$\n4 1 0 0\n", "Square 2 can't be read"),
        ("[M2]\n**$\n4 1 0 0 0 0\n", "Square 2 can't be read"),
        ("[M2]\n**x$\n", "Square 1 can't be read"),
        ("[M2]\n*********$\n", "Square 1 can't be read"),
        ("[M2]\n**$\n90 1 0 0 0\n", "wider than the numbers"),
        ("[M2]\n$\n4 1 1 1 1\n", "no live cell"),
        ("[M2]\n1 1 0 0 0\n", "Square 1 can't be read"),
    ] {
        let e = err(file);
        assert!(e.contains(why), "{file:?}: {e}");
        assert!(e.ends_with(['.', '?']) || why.contains(':') || e.contains("doesn't belong"), "a whole sentence: {e}");
    }
    assert!(err(vec![b'o'; LONGEST + 1]).contains("The most that fits here is 32 KB"));
    assert!(err([0xff, 0xfe, 0, 1]).contains("not a text file"));
    // Many cells in few letters.
    assert!(err("x = 1000000, y = 9000\n1000000o$1000000o!").contains("too big here"));
}

/// Cut anywhere and with any letter changed: read or refused, never a crash, and
/// everything it says is short.
#[test]
fn damage_does_no_harm() {
    let mut d = Dice(seed(61));
    for _ in 0..60 {
        let p = soup(&mut d, 30);
        for kind in Kind::ALL {
            let good = write(kind, &p).into_bytes();
            for _ in 0..60 {
                let mut bad = good.clone();
                match d.roll(3) {
                    0 => bad.truncate(d.roll(good.len() as u32) as usize),
                    1 => (0..1 + d.roll(4)).for_each(|_| bad[d.roll(good.len() as u32) as usize] = d.roll(256) as u8),
                    _ => (0..1 + d.roll(4)).for_each(|_| bad[d.roll(good.len() as u32) as usize] = b"0123456789$!bo.*O \n#x=,"[d.roll(23) as usize]),
                }
                match files::read(&bad) {
                    Ok(f) => {
                        assert!(f.name.len() <= 28 && f.name.is_ascii());
                        if let What::Tree(t) = &f.what {
                            assert!(!files::tree(t, NODES).expect("in order").is_empty());
                        }
                    }
                    Err(e) => assert!(!e.is_empty() && e.len() < 130, "{e}"),
                }
            }
        }
    }
}

/// The largest macrocell file there can be, all squares different.
#[test]
fn every_file_in_order_fits_in_the_quadtree() {
    let mut d = Dice(seed(62));
    for _ in 0..20 {
        let mut text = String::from("[M2]\n");
        let mut n = 0u32;
        while text.len() < LONGEST - 1500 {
            text += if d.roll(2) == 0 { "*$" } else { "$*$" };
            (0..3).for_each(|_| text.push(if d.roll(2) == 0 { '*' } else { '.' }));
            text += "$\n";
            n += 1;
        }
        // One on top of the other, so that the last holds the end of the list.
        for l in 4..=56 {
            text += &format!("{l} {n} 0 0 {n}\n");
            n += 1;
        }
        assert!(text.len() <= LONGEST);
        let f = files::read(text.as_bytes()).unwrap();
        let What::Tree(t) = f.what else { panic!() };
        assert!(files::tree(&t, NODES).unwrap().population() >= 1 << 53);
    }
}

// ---- the door -------------------------------------------------------------------

/// Somebody who sends this, in pieces, and listens.
struct Wire<'a> {
    says: &'a [u8],
    piece: usize,
    hears: Vec<u8>,
}

impl Line for Wire<'_> {
    fn read(&mut self, into: &mut [u8]) -> Option<usize> {
        let n = self.says.len().min(self.piece).min(into.len());
        into[..n].copy_from_slice(&self.says[..n]);
        self.says = &self.says[n..];
        Some(n)
    }

    fn write(&mut self, bytes: &[u8]) -> bool {
        self.hears.extend(bytes);
        true
    }
}

fn ask(g: &Goods, says: &[u8], piece: usize) -> (String, Option<News>) {
    let mut w = Wire { says, piece, hears: Vec::new() };
    let n = g.serve("abc", &mut w);
    (String::from_utf8(w.hears).unwrap(), n)
}

/// What a browser sends for a form with a file and a text.
fn form(file: &str, text: &str) -> Vec<u8> {
    let b = "----WebKitFormBoundary7MA4";
    let body = format!("--{b}\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.rle\"\r\nContent-Type: application/octet-stream\r\n\r\n{file}\r\n--{b}\r\nContent-Disposition: form-data; name=\"t\"\r\n\r\n{text}\r\n--{b}--\r\n");
    format!("POST /abc HTTP/1.1\r\nHost: x\r\nContent-Type: multipart/form-data; boundary={b}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

#[test]
fn the_door_gives_and_takes() {
    let g = Goods { name: "<b>My & gun</b>".into(), files: vec![(Kind::Rle, GLIDER.into())] };
    let (page, n) = ask(&g, b"GET /abc HTTP/1.1\r\nHost: x\r\n\r\n", 7);
    assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains("&lt;b&gt;My &amp; gun") && !page.contains("<b>My") && page.contains("/abc/pattern.rle"));
    assert!(page.contains("too big to send as .mc") && n == Some(News::Seen));
    let (file, n) = ask(&g, b"GET /ABC/pattern.rle?x HTTP/1.1\r\n\r\n", 999);
    assert!(file.ends_with(GLIDER) && file.contains("filename=\"b-my---gun--b.rle\"") && n.is_none(), "{file}");
    let (head, _) = ask(&g, b"HEAD /abc/pattern.rle HTTP/1.1\r\n\r\n", 999);
    assert!(head.ends_with("\r\n\r\n") && head.contains(&format!("Content-Length: {}", GLIDER.len())));
    for (r, code) in [
        (&b"GET / HTTP/1.1\r\n\r\n"[..], "404"),
        (b"GET /abd HTTP/1.1\r\n\r\n", "404"),
        (b"GET /abc/pattern.mc HTTP/1.1\r\n\r\n", "404"),
        (b"GET /abc/../../etc/passwd HTTP/1.1\r\n\r\n", "404"),
        (b"PUT /abc HTTP/1.1\r\n\r\n", "405"),
        (b"POST /abc HTTP/1.1\r\n\r\n", "411"),
        (b"POST /abc HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n", "413"),
        (b"POST /abc HTTP/1.1\r\nContent-Length: 4\r\n\r\nabcd", "400"),
    ] {
        let (a, n) = ask(&g, r, 100);
        assert!(a.starts_with(&format!("HTTP/1.1 {code}")) && n.is_none(), "{a}");
    }
    // Hung up in the middle, or too much before anything is said.
    assert_eq!(ask(&g, b"GET /abc HT", 3), (String::new(), None));
    assert_eq!(ask(&g, &form(GLIDER, "")[..300], 50).1, None);
    assert!(ask(&g, &[b'a'; 20_000], 1000).0.starts_with("HTTP/1.1 431"));
    // A file, a text, whatever the pieces.
    for piece in [1, 13, 1000] {
        for f in [form(GLIDER, ""), form("", GLIDER)] {
            let (a, n) = ask(&g, &f, piece);
            assert!(a.contains("Glider went to the Precursor"), "{a}");
            assert_eq!(n, Some(News::Came(GLIDER.into())));
        }
    }
    let (a, n) = ask(&g, &form("x = 3, y = 3\n3o", ""), 1000);
    assert!(a.starts_with("HTTP/1.1 400") && a.contains("end of this file is missing") && n.is_none());
    assert!(ask(&g, &form("", ""), 1000).0.contains("no pattern in that"));
    // Too long is said, not cut.
    let (a, n) = ask(&g, &form(&"o$".repeat(30_000), ""), 1000);
    assert!(a.starts_with("HTTP/1.1 400") && n.is_none(), "{a}");
    assert!(a.contains("32 KB"), "{a}");
}

#[test]
fn the_word_in_the_address_is_easy_to_type() {
    let w = away::word([0, 30, 31, 255, 7, 99, 128, 200]);
    assert!(w.len() == 8 && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && !w.contains(['i', 'l', 'o', '0', '1']));
    assert_eq!(away::address([10, 0, 0, 7], "abc"), "http://10.0.0.7:7892/abc");
}
