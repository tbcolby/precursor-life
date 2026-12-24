//! Every page, drawn into a one-bit picture: dark on light, and turned round at
//! night.

use crate::best::CHALLENGE_CELLS;
use crate::census::Kind;
use crate::machines::{Does, Part, BUILT, FAR, INPUTS, PARTS, STEP};
use crate::desk::{Desk, Page, Pick, Shelf, With, FILM, LIST, ROWS, SKY};
use crate::hunt::Find;
use crate::library;
use crate::puzzles::PUZZLES;
use crate::universe::Gait;
use crate::patterns::PATTERNS;
use crate::pack::Bounds;
use crate::picture::{area, Area, Face, Ink, Picture};
use crate::pulse;
use crate::say::{commas, short, span};
use crate::sound::{Score, FASTEST, LOUDEST, STEPS, TONES};
use crate::rule::{Rule, LIFE};
use crate::starts::Start;
use crate::view::{self, Style};
use crate::worlds;

/// The computer made of cells.
mod wires;

pub const WIDE: i32 = 336; // lint-allow(hardcoded-screen): width of the layout; the shell sizes the picture from the canvas
const LEFT: i32 = 8;
const RIGHT: i32 = WIDE - 8;

/// Draw the page that is open.
pub fn draw<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    if d.page == Page::Keys {
        p.clear();
        keys(p);
        if d.night {
            turn(p, 0);
        }
        return;
    }
    if matches!(d.page, Page::Programs | Page::Compute | Page::Type) {
        return wires::page(d, p);
    }
    let style = Style { night: d.night, trail: d.trailing && d.page != Page::Draw, grid: d.page == Page::Draw };
    let seen = view::draw(p, &d.universe, &d.eye, SKY, style, &mut d.trail);
    if d.sounding() {
        let top = if d.listed() { LIST } else { 0 };
        d.score = Score::of(&seen, top / d.eye.dots(), d.universe.population());
        line(p, d, top);
    }
    drop(seen);
    let (w, h) = p.size();
    p.fill(area(0, SKY, w, h - SKY), Ink::Light);
    p.fill(area(0, SKY, w, 1), Ink::Dark);
    if matches!(d.page, Page::Draw | Page::Place) {
        cursor(p, d);
    }
    if d.page == Page::Scope {
        frames(p, d);
    }
    if d.machine().is_some() {
        labels(p, d);
    }
    puzzle_frame(p, d);
    ruler(p, d);
    match d.page {
        Page::Show => show(d, p),
        Page::Run => run(d, p),
        Page::Sound => sound(d, p),
        Page::Leap => leap(d, p),
        Page::Library => {
            list(d, p);
            machine(d, p);
        }
        Page::Name => name(d, p),
        Page::Door => door(d, p),
        Page::Scope => {
            kinds(d, p);
            kind(d, p);
        }
        Page::Rules => {
            rules(d, p);
            world(d, p);
        }
        Page::Make => {
            maker(d, p);
            made(d, p);
        }
        Page::Machines => {
            machines(d, p);
            built(d, p);
        }
        Page::Bench => bench(d, p),
        Page::Puzzles => puzzles(d, p),
        Page::Place => place(d, p),
        Page::Hunt => hunt(d, p),
        _ => editor(d, p),
    }
    if d.night {
        turn(p, SKY);
    }
}

/// Dark becomes light from row `y` on.
fn turn(p: &mut Picture, y: i32) {
    let (w, h) = p.size();
    p.fill(area(0, y, w, h - y), Ink::Flip);
}

/// A word on the sky, with some room around it.
fn on_sky(p: &mut Picture, x: i32, y: i32, face: Face, night: bool, text: &str) {
    let (sky, ink) = if night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    p.fill(area(x - 4, y - 4, Picture::width(text, face) + 8, face.height() + 5), sky);
    p.text(x, y, face, ink, text);
}

/// A ruler, as on a map: how far is it across there?
fn ruler<S: Shelf>(p: &mut Picture, d: &Desk<S>) {
    let (dots, c) = (d.eye.dots() as u64, d.eye.coarse());
    // The longest round number that fits.
    let long = |n: u64| (n >> c).saturating_mul(dots) + (((n & ((1 << c) - 1)) * dots) >> c);
    let mut best = (1u64, long(1));
    let mut ten = 1u64;
    'all: loop {
        for k in [1, 2, 5] {
            let n = ten.saturating_mul(k);
            if long(n) > 96 {
                break 'all;
            }
            best = (n, long(n));
        }
        ten = ten.saturating_mul(10);
    }
    let wide = best.1.max(1) as i32;
    let text = match best.0 {
        1 => "1 cell".into(),
        n => format!("{} cells", short(n)),
    };
    let (sky, ink) = if d.night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    let y = SKY - 9;
    let full = wide + 6 + Picture::width(&text, Face::Small);
    p.fill(area(LEFT - 4, y - 8, full + 8, 15), sky);
    p.fill(area(LEFT, y, wide, 1), ink);
    for x in [LEFT, LEFT + wide - 1] {
        p.fill(area(x, y - 3, 1, 7), ink);
    }
    p.text(LEFT + wide + 6, y - 5, Face::Small, ink, &text);
}

/// The lines of small print at the bottom.
fn hints(p: &mut Picture, a: &str, b: &str) {
    p.text(LEFT, SKY + 65, Face::Small, Ink::Dark, a);
    p.text(LEFT, SKY + 78, Face::Small, Ink::Dark, b);
}

/// A number that fits: with commas, or in words.
fn number(p: &mut Picture, x: i32, y: i32, room: i32, n: u64) {
    let s = commas(n);
    if Picture::width(&s, Face::Big) <= room {
        p.text(x, y, Face::Big, Ink::Dark, &s);
    } else {
        let s = if Picture::width(&s, Face::Bold) <= room { s } else { short(n) };
        p.text(x, y + 4, Face::Bold, Ink::Dark, &s);
    }
}

fn counters<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    let y = SKY + 8;
    p.text(LEFT, y, Face::Small, Ink::Dark, "generation");
    number(p, LEFT, y + 13, 112, d.universe.age());
    p.text(128, y, Face::Small, Ink::Dark, "alive");
    let n = d.universe.population();
    number(p, 128, y + 13, 88, n);
    let (x0, full) = (RIGHT - pulse::WIDE as i32, 34);
    for x in 0..pulse::WIDE {
        if let Some(h @ 1..) = d.pulse.column(x, full) {
            p.fill(area(x0 + x as i32, y + (full - h) as i32 - 1, 1, h as i32), Ink::Dark);
        }
    }
    p.fill(area(x0, y + 34, pulse::WIDE as i32, 1), Ink::Dark);
}

fn run<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    counters(d, p);
    let y = SKY + 50;
    let news = match (&d.say, d.universe.outcome()) {
        (Some((s, _)), _) => s.clone(),
        _ if d.stuck && d.universe.too_wide() => "It is wider than the numbers here can say.".into(),
        _ if d.stuck => "It has grown too big for the memory here.".into(),
        _ if d.progress().is_some() => {
            let (part, left) = d.progress().unwrap_or_default();
            let left = left.map(|ms| format!(", about {} left", span(ms.max(1000)))).unwrap_or_default();
            format!("On the way to {}: {part}%{left}", short(d.goal.unwrap_or(0)))
        }
        _ if d.goal.is_some() && d.paused => {
            let (from, to) = (d.from, d.goal.unwrap_or(0));
            if to < from { format!("Going back to {} ...", commas(to)) } else { format!("Going on to {} ...", commas(to)) }
        }
        _ if d.machine().is_some() && !d.universe.is_empty() => answer(d),
        _ if d.trial().is_some() => match (&d.puzzling.verdict, d.trial()) {
            (Some(Ok(())), _) if d.puzzling.help == 2 => "So it goes. Now find another way.".into(),
            (Some(Ok(())), _) => format!("Solved, with {} cell{}.", d.puzzling.mine.len(), if d.puzzling.mine.len() == 1 { "" } else { "s" }),
            (Some(Err(why)), _) => why.clone(),
            (None, z) => z.map_or("", |z| z.goal).into(),
        },
        (_, Some(o)) if d.universe.seen_whole() => if d.rule == LIFE { o.text() } else { o.careful() },
        _ if d.flashes() && !d.paused => if d.rate().0 == 2 { "It would flash: every second generation shows.".into() } else { "It would flash: some pictures are left out.".into() },
        _ if d.in_strips() && !d.paused => "A lot at once: the picture changes in strips.".into(),
        _ if !d.paused && d.rate().0 > 32 => gait(d.universe.gait()),
        _ if d.universe.is_empty() => "Nobody here. Press E to draw.".into(),
        _ if d.rule != LIFE => {
            let s = format!("{}: {}", d.start.name(), called_rule(d.rule));
            if Picture::width(&s, Face::Bold) > RIGHT - LEFT || d.start.name() == rule_name(d.rule) { called_rule(d.rule) } else { s }
        }
        _ => {
            let about = if d.from_the_hunt() { "brought by the hunt" } else { d.start.about() };
            let s = format!("{}: {about}", d.start.name());
            // The library has said the rest already.
            if matches!(d.start, Start::Famous(_)) || Picture::width(&s, Face::Bold) > RIGHT - LEFT { d.start.name().into() } else { s }
        }
    };
    let mut x = LEFT;
    if d.say.is_none() && d.trial().is_some() && d.puzzling.verdict == Some(Ok(())) && d.puzzling.help < 2 {
        star(p, x, y - 1);
        x += 15;
    }
    if d.record && d.universe.outcome().is_some() && d.say.is_none() {
        star(p, x, y - 1);
        x = p.text(x + 15, y, Face::Bold, Ink::Dark, "Record! ");
    }
    p.text(x, y, Face::Bold, Ink::Dark, &news);
    if d.progress().is_some() {
        hints(p, &gait(d.universe.gait()), "Any key stops.");
    } else if d.trial().is_some() {
        let a = if d.puzzling.verdict.is_some() { "Backspace change it   R again   Space let it go on" } else { "Space stop   + - speed   Backspace change it" };
        hints(p, a, "Z X closer, farther   F all   ? all keys");
    } else if let Some(m) = d.machine() {
        let switches = ["", "A turns the switch   ", "", "A B turn the switches   "].get(m.inputs() as usize).copied().unwrap_or("A B C turn the switches   ");
        hints(p, &format!("{switches}Space {}   + - speed", if d.paused { "go" } else { "stop" }), "E take it apart   Z X closer, farther   F all   Backspace back");
    } else if d.paused {
        hints(p, "Space go   , . one back, one on   < > a hundred   L leap", "I what is this?   E draw   S keep   Z X closer   ? all keys");
    } else {
        let a = match d.speeds() {
            (asked, Some(real)) => format!("Space stop   + - speed, wants {}, gets {} a second", short(asked), short(real)),
            (asked, None) => format!("Space stop   1 to 9 + - speed, now {} a second", short(asked)),
        };
        hints(p, &a, "Z X closer, farther   L leap   P sound   ? all keys");
    }
}

/// How it goes on, and why not faster.
fn gait(g: Gait) -> String {
    match g {
        Gait::Leaps(1) | Gait::Steps => "Step by step.".into(),
        Gait::Leaps(n) => format!("In leaps of {} generations.", short(n)),
        Gait::Chaos => "Step by step: too much chaos for leaps.".into(),
        Gait::Crowded => "Step by step: too many different places for leaps.".into(),
        Gait::Walls => "Step by step: leaps need a world without edges.".into(),
    }
}

/// Where the sound is: a line over the sky, and a mark for each tone.
fn line<S: Shelf>(p: &mut Picture, d: &Desk<S>, top: i32) {
    let (sky, ink) = if d.night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    let x = (d.beat % STEPS) as i32 * WIDE / STEPS as i32 + WIDE / STEPS as i32 / 2;
    for y in (top + 2..SKY).step_by(6) {
        p.fill(area(x, y, 1, 2), ink);
    }
    for t in (0..TONES as i32).filter(|t| d.score.steps[d.beat % STEPS] >> t & 1 == 1) {
        let y = SKY - (2 * t + 1) * (SKY - top) / (2 * TONES as i32);
        p.fill(area(x - 5, y - 5, 11, 11), sky);
        p.frame(area(x - 4, y - 4, 9, 9), 2, ink);
    }
}

/// How loud, how fast.
fn sound<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, "The sound of it");
    p.right(RIGHT, SKY + 10, Face::Small, Ink::Dark, if d.loud { "on" } else { "off" });
    let row = |p: &mut Picture, x: i32, what: &str, n: u8, of: u8, words: &str| {
        p.text(x, SKY + 27, Face::Bold, Ink::Dark, what);
        for i in 0..of {
            let a = area(x + 50 + i as i32 * 9, SKY + 28, 7, 9);
            if i < n { p.fill(a, Ink::Dark) } else { p.frame(a, 1, Ink::Dark) }
        }
        p.text(x, SKY + 41, Face::Small, Ink::Dark, words);
    };
    let pace = d.sound.pace();
    let pace = if pace % 10 == 0 { format!("{}", pace / 10) } else { format!("{}.{}", pace / 10, pace % 10) };
    row(p, LEFT, "Volume", d.sound.volume, LOUDEST, "Never louder than this.");
    row(p, LEFT + 176, "Tempo", d.sound.tempo, FASTEST, &format!("At most {pace} step{} a second.", if pace == "1" { "" } else { "s" }));
    let words = match &d.say {
        Some((s, _)) => s.as_str(),
        None if d.mute => "Nothing plays sound here. You can still see the line.",
        None => "What lives under the line sounds, high above low.",
    };
    p.text(LEFT, SKY + 53, Face::Small, Ink::Dark, words);
    hints(p, "\u{2191} \u{2193} volume   \u{2190} \u{2192} tempo   Space off and on", "Enter back to the sky, with the sound as it is");
}

/// How far to leap?
fn leap<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    let mid = WIDE / 2;
    p.middle(mid, SKY + 8, Face::Bold, Ink::Dark, "Leap ahead");
    let n = commas(d.far);
    p.middle(mid, SKY + 26, if Picture::width(&n, Face::Big) < WIDE - 50 { Face::Big } else { Face::Bold }, Ink::Dark, &n);
    for k in 0..8 {
        for x in [10 + k, WIDE - 11 - k] {
            p.fill(area(x, SKY + 34 - k, 1, 2 * k + 1), Ink::Dark);
        }
    }
    let words = if d.far < 1_000_000 { "generations".into() } else { format!("{} generations", short(d.far)) };
    p.middle(mid, SKY + 47, Face::Small, Ink::Dark, &words);
    hints(p, "\u{2190} \u{2192} ten times less or more   or type a number", "Enter leap   Backspace back   ? all keys");
}

/// What was found, above the sky.
fn list<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let top = area(0, 0, WIDE, LIST);
    p.fill(top, Ink::Light);
    p.fill(area(0, LIST - 1, WIDE, 1), Ink::Dark);
    let n = d.hits.len();
    let x = p.text(LEFT, 7, Face::Bold, Ink::Dark, if d.find.is_empty() { "Find: " } else { &d.find });
    p.fill(area(x + 1, 6, 2, 13), Ink::Dark);
    if d.find.is_empty() {
        p.text(x + 8, 8, Face::Small, Ink::Dark, "a name, or gun, ship, period 5, 1970");
    }
    p.right(RIGHT, 8, Face::Small, Ink::Dark, &commas(n as u64));
    p.fill(area(0, 23, WIDE, 1), Ink::Dark);
    if n == 0 {
        p.text(LEFT, 34, Face::Small, Ink::Dark, "Nothing is called that, or does that.");
        p.text(LEFT, 49, Face::Small, Ink::Dark, "Try fewer letters. Backspace takes one away.");
    }
    // The chosen one stays in the middle as long as it can.
    let from = d.at.saturating_sub(ROWS / 2).min(n.saturating_sub(ROWS));
    for (i, pick) in d.hits.iter().enumerate().skip(from).take(ROWS) {
        let y = 25 + (i - from) as i32 * 15;
        let (name, fact) = d.pick(*pick);
        p.text(LEFT, y + 1, if i == d.at { Face::Bold } else { Face::Small }, Ink::Dark, name);
        p.right(RIGHT, y + 1, Face::Small, Ink::Dark, &fact);
        if i == d.at {
            p.fill(area(0, y - 1, WIDE, 15), Ink::Flip);
        }
    }
    if d.night {
        p.fill(top, Ink::Flip);
    }
}

/// Who and what the chosen one is.
fn machine<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    let mine = matches!(d.hits.get(d.at), Some(Pick::Mine(_)));
    if d.hits.is_empty() {
        p.text(LEFT, SKY + 8, Face::Big, Ink::Dark, "The library");
        return hints(p, "", "Backspace back");
    }
    let (name, _) = d.pick(d.hits[d.at]);
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, name);
    let lines = match d.hits[d.at] {
        Pick::Famous(i) => library::get(i as usize).map(|m| {
            let who = if m.who.is_empty() { String::new() } else { format!("Found by {}.", m.who) };
            [m.fact.text(), m.about.to_string(), who]
        }),
        Pick::Mine(_) => Some([format!("{} cells.", commas(d.began_with)), "From your own shelf.".into(), String::new()]),
    };
    let [fact, about, who] = lines.unwrap_or_default();
    match &d.say {
        Some((s, _)) => p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, s),
        None => p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, &fact),
    };
    p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, &about);
    p.text(LEFT, SKY + 52, Face::Small, Ink::Dark, &who);
    let a = if d.sure { "F2 again: gone for good.   Any other key keeps it." } else { "\u{2191} \u{2193} choose   Enter open   type to find" };
    let b = if mine { "F1 files   F2 throw away   Backspace back" } else { "F1 files, in and out   Backspace back" };
    hints(p, a, b);
}

/// Around everything of the chosen kind.
fn frames<S: Shelf>(p: &mut Picture, d: &Desk<S>) {
    let Some(c) = d.census.as_ref().filter(|c| c.done) else { return };
    let (sky, ink) = if d.night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    for (i, t) in c.things.iter().enumerate().filter(|(_, t)| t.kind as usize == d.kind) {
        let b = Bounds { x0: t.x, y0: t.y, x1: t.x + t.w as i64 - 1, y1: t.y + t.h as i64 - 1 };
        let Some(a) = d.eye.around(WIDE, SKY, &b) else { continue };
        // Never smaller than one can see.
        let (gx, gy) = ((9 - (a.x1 - a.x0)).max(0) / 2 + 2, (9 - (a.y1 - a.y0)).max(0) / 2 + 2);
        let a = Area { x0: a.x0 - gx, y0: a.y0 - gy, x1: a.x1 + gx, y1: a.y1 + gy };
        if a.y1 > SKY {
            continue;
        }
        let one = d.one == Some(i);
        p.frame(a.inside(-1 - one as i32), 1, sky);
        p.frame(if one { a.inside(-1) } else { a }, 1 + one as i32, ink);
    }
}

/// How one is called, and what it does in a word.
fn called(k: &Kind) -> (&'static str, String) {
    let name = k.name.and_then(|n| library::get(n as usize)).map(|m| m.name);
    match (name, k.fact) {
        (Some(n), Some(f)) => (n, f.short()),
        (_, Some(f)) => ("No name here", f.short()),
        _ if k.at_the_edge() => ("At the edge", String::new()),
        _ => ("Still changing", String::new()),
    }
}

/// What there is, above the sky.
fn kinds<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let top = area(0, 0, WIDE, LIST);
    p.fill(top, Ink::Light);
    p.fill(area(0, LIST - 1, WIDE, 1), Ink::Dark);
    p.fill(area(0, 23, WIDE, 1), Ink::Dark);
    if let Some(c) = &d.census {
        let all: u32 = c.kinds.iter().map(|k| k.count).sum();
        let n = c.kinds.len();
        let text = match () {
            _ if !c.done => format!("Looking ... {}%", c.progress()),
            _ if all == 0 => "Nothing here".into(),
            _ if c.in_view() => format!("In view: {} thing{}", commas(all as u64), if all == 1 { "" } else { "s" }),
            _ => format!("On the board: {} thing{}", commas(all as u64), if all == 1 { "" } else { "s" }),
        };
        p.text(LEFT, 7, Face::Bold, Ink::Dark, &text);
        if c.done && n > 0 {
            p.right(RIGHT, 8, Face::Small, Ink::Dark, &format!("{} kind{}", n, if n == 1 { "" } else { "s" }));
            let from = d.kind.saturating_sub(ROWS / 2).min(n.saturating_sub(ROWS));
            for (i, k) in c.kinds.iter().enumerate().skip(from).take(ROWS) {
                let y = 25 + (i - from) as i32 * 15;
                let (name, what) = called(k);
                let face = if i == d.kind { Face::Bold } else { Face::Small };
                p.right(LEFT + 24, y + 1, face, Ink::Dark, &commas(k.count as u64));
                p.text(LEFT + 34, y + 1, face, Ink::Dark, name);
                p.right(RIGHT, y + 1, Face::Small, Ink::Dark, &what);
                if i == d.kind {
                    p.fill(area(0, y - 1, WIDE, 15), Ink::Flip);
                }
            }
        }
    }
    if d.night {
        p.fill(top, Ink::Flip);
    }
}

/// The chosen kind.
fn kind<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let Some(c) = &d.census else { return };
    let Some(k) = c.kinds.get(d.kind).filter(|_| c.done) else {
        p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, "The microscope");
        let line = if c.done { "There is nothing alive to look at." } else { "Every thing is taken out and watched alone." };
        p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, line);
        return hints(p, "", "Backspace back");
    };
    let (name, _) = called(k);
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, name);
    let of: Vec<usize> = (0..c.things.len()).filter(|&i| c.things[i].kind as usize == d.kind).collect();
    let which = match d.one.and_then(|o| of.iter().position(|i| *i == o)) {
        Some(i) => format!("{} of {}", i + 1, commas(k.count as u64)),
        None => format!("{} here", commas(k.count as u64)),
    };
    p.right(RIGHT, SKY + 10, Face::Small, Ink::Dark, &which);
    let fact = match (&d.say, k.fact) {
        (Some((s, _)), _) => s.clone(),
        (_, Some(f)) => f.text(),
        _ if k.at_the_edge() => "The edge has a hand in what this will do.".into(),
        _ => "Alone, it doesn't come back to how it is now.".into(),
    };
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, &fact);
    let about = k.name.and_then(|n| library::get(n as usize)).map_or("", |m| m.about);
    let about = if k.fact.is_some() && k.name.is_none() { "The library has nothing like it." } else { about };
    p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, about);
    let more = if c.more { "   There are too many to frame them all." } else { "" };
    let like = if k.count == 1 || k.fact == Some(library::Fact::Still) { "" } else { ", the first of them" };
    p.text(LEFT, SKY + 52, Face::Small, Ink::Dark, &format!("{} cell{}{like}.{more}", commas(k.cells as u64), if k.cells == 1 { "" } else { "s" }));
    hints(p, "\u{2191} \u{2193} kind   \u{2190} \u{2192} one after the other   Enter take it out", "Z X closer, farther   F all of them   Backspace back");
}

/// The name of a rule, or nothing.
fn rule_name(r: Rule) -> &'static str { worlds::name_of(r).unwrap_or("") }

/// Its name and what it says.
fn called_rule(r: Rule) -> String {
    match rule_name(r) {
        "" => r.text(),
        n => format!("{n}, {}", r.text()),
    }
}

/// The rules, above the sky.
fn rules<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let top = area(0, 0, WIDE, LIST);
    p.fill(top, Ink::Light);
    p.fill(area(0, LIST - 1, WIDE, 1), Ink::Dark);
    p.fill(area(0, 23, WIDE, 1), Ink::Dark);
    p.text(LEFT, 7, Face::Bold, Ink::Dark, "Other rules, other worlds");
    p.right(RIGHT, 8, Face::Small, Ink::Dark, "born / stays / kinds");
    let n = Desk::<S>::worlds();
    let from = d.world_at.saturating_sub(ROWS / 2).min(n.saturating_sub(ROWS));
    let all = worlds::all().map(|w| (w.name, w.rule)).chain([("Your own rule", d.own)]);
    for (i, (name, rule)) in all.enumerate().skip(from).take(ROWS) {
        let y = 25 + (i - from) as i32 * 15;
        p.text(LEFT, y + 1, if i == d.world_at { Face::Bold } else { Face::Small }, Ink::Dark, name);
        p.right(RIGHT, y + 1, Face::Small, Ink::Dark, &rule.text());
        if i == d.world_at {
            p.fill(area(0, y - 1, WIDE, 15), Ink::Flip);
        }
    }
    if d.night {
        p.fill(top, Ink::Flip);
    }
}

/// `with 3 or 6 neighbors`: what a row of digits says.
pub fn numbers(bits: u16) -> String {
    // Up to three are listed. Of more, those in a row become "2-5".
    let few = bits.count_ones() <= 3;
    let (mut all, mut n) = (Vec::new(), 0);
    while n < 9 {
        let run = (bits >> n).trailing_ones();
        match run {
            0 => {}
            _ if run == 1 || few => all.extend((n..n + run).map(|i| i.to_string())),
            _ => all.push(format!("{n}-{}", n + run - 1)),
        }
        n += run + 1;
    }
    match all.split_last() {
        None => "never".into(),
        Some(_) if bits == 0x1ff => "always".into(),
        Some((one, [])) => format!("with {one}"),
        Some((last, rest)) => format!("with {} or {last}", rest.join(if few { ", " } else { "," })),
    }
}

/// The names of the inputs and what the lamps say, over the sky.
fn labels<S: Shelf>(p: &mut Picture, d: &Desk<S>) {
    let Some(m) = d.machine() else { return };
    let (sky, ink) = if d.night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    let bench = d.page == Page::Bench;
    let top = if d.listed() { LIST } else { 0 };
    let at = |x: i64, y: i64| d.eye.around(WIDE, SKY, &Bounds { x0: x, y0: y, x1: x, y1: y }).map(|a| ((a.x0 + a.x1) / 2, (a.y0 + a.y1) / 2)).filter(|a| a.1 > top + 8 && a.1 < SKY - 8);
    let place = |q: &Part| ((q.x * STEP) as i64, (q.y * STEP) as i64);
    if bench {
        // The ways of the streams, and all places near.
        for g in m.parts.iter().filter(|q| q.is_gun()) {
            let ((dx, dy), (x, y)) = (g.way.by(), place(g));
            for t in (10..m.end(g) as i64 * STEP as i64 / 2).step_by(6 << d.eye.coarse()) {
                if let Some((x, y)) = at(x + dx as i64 * t, y + dy as i64 * t) {
                    p.fill(area(x, y, 1, 1), ink);
                }
            }
        }
        for (i, j) in (-FAR..=FAR).flat_map(|j| (-FAR..=FAR).map(move |i| (i, j))) {
            if let Some((x, y)) = at((i * STEP) as i64, (j * STEP) as i64) {
                p.fill(area(x - 1, y, 3, 1), ink);
                p.fill(area(x, y - 1, 1, 3), ink);
            }
        }
    }
    for q in &m.parts {
        let b = q.bounds();
        let (text, big) = match q.does {
            Does::Input(i, not) => (format!("{}{}", if not { "not " } else { "" }, (b'A' + i) as char), false),
            Does::Lamp if bench => ("lamp".into(), false),
            Does::Lamp => ((if q.is_lit(|x, y| d.universe.get(x, y)) { "1" } else { "0" }).into(), true),
            _ => continue,
        };
        let Some((x, y)) = at((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2) else { continue };
        let face = if big { Face::Bold } else { Face::Small };
        let (w, h) = (Picture::width(&text, face), face.height());
        // Beside the part: a lamp behind the eater, a name over the gun or below it.
        let (dx, dy) = q.way.by();
        let (hx, hy) = (((b.x1 - b.x0) >> d.eye.coarse()) as i32 * d.eye.dots() / 2, ((b.y1 - b.y0) >> d.eye.coarse()) as i32 * d.eye.dots() / 2);
        let (x, y) = if q.is_gun() { (x, y - dy * (hy + 8)) } else { (x + dx * (hx + 10), y + dy * (hy + 6)) };
        let a = area((x - w / 2 - 4).clamp(0, WIDE - w - 8), (y - h / 2 - 3).clamp(top, SKY - h - 6), w + 8, h + 5);
        let lit = big && text == "1";
        p.fill(a, if lit { ink } else { sky });
        p.text(a.x0 + 4, a.y0 + 3, face, if lit { sky } else { ink }, &text);
        if big {
            p.frame(a, 1, ink);
        }
    }
    if bench {
        let (x, y) = ((d.hand.0 * STEP) as i64, (d.hand.1 * STEP) as i64);
        if let Some((x, y)) = at(x, y) {
            let way = d.part().map_or(d.way, |i| m.parts[i].way).by();
            p.frame(area(x - 9, y - 9, 19, 19), 1, sky);
            p.frame(area(x - 8, y - 8, 17, 17), 2, ink);
            // Which way it looks.
            for t in 9..18 {
                p.fill(area(x + way.0 * t - 1, y + way.1 * t - 1, 3, 3), ink);
            }
        }
    }
}

/// What the switches and the lamps say, in one line.
fn answer<S: Shelf>(d: &Desk<S>) -> String {
    let Some(m) = d.machine() else { return String::new() };
    let on = |i: usize| d.on >> i & 1;
    let used: Vec<usize> = (0..INPUTS).filter(|i| m.inputs() >> i & 1 == 1).collect();
    let mut lamps: Vec<char> = m.lamps().map(|q| if q.is_lit(|x, y| d.universe.get(x, y)) { '1' } else { '0' }).collect();
    lamps.reverse();
    let lamps: String = lamps.into_iter().collect();
    if used.is_empty() {
        return if lamps.is_empty() { format!("{}: no switch and no lamp.", d.start.name()) } else { format!("Gliders so far: {}.", commas(d.universe.age() / 30)) };
    }
    let sum = matches!(d.start, Start::Wired(i, _) if BUILT.get(i).is_some_and(|b| b.sum));
    let asked = if sum { used.iter().map(|i| on(*i).to_string()).collect::<Vec<_>>().join(" + ") } else { used.iter().map(|i| format!("{} is {}", (b'A' + *i as u8) as char, on(*i))).collect::<Vec<_>>().join(", ") };
    match d.answer_in() {
        0 if lamps.is_empty() => format!("{asked}. It has no lamp."),
        0 if sum => format!("{asked} = {lamps}{}", if lamps.starts_with('1') { format!(", binary for {}", u8::from_str_radix(&lamps, 2).unwrap_or(0)) } else { String::new() }),
        0 => format!("{asked}: {lamps}"),
        n => format!("{asked}: wait, the news flies {} more.", commas(n)),
    }
}

/// A list above the sky: what it is called, something at the right, and its rows.
fn table(p: &mut Picture, night: bool, title: &str, right: &str, rows: impl Iterator<Item = (String, String)>, at: usize, n: usize) {
    let top = area(0, 0, WIDE, LIST);
    p.fill(top, Ink::Light);
    p.fill(area(0, LIST - 1, WIDE, 1), Ink::Dark);
    p.fill(area(0, 23, WIDE, 1), Ink::Dark);
    p.text(LEFT, 7, Face::Bold, Ink::Dark, title);
    p.right(RIGHT, 8, Face::Small, Ink::Dark, right);
    let from = at.saturating_sub(ROWS / 2).min(n.saturating_sub(ROWS));
    for (i, (name, about)) in rows.enumerate().skip(from).take(ROWS) {
        let y = 25 + (i - from) as i32 * 15;
        p.text(LEFT, y + 1, if i == at { Face::Bold } else { Face::Small }, Ink::Dark, &name);
        p.right(RIGHT, y + 1, Face::Small, Ink::Dark, &about);
        if i == at {
            p.fill(area(0, y - 1, WIDE, 15), Ink::Flip);
        }
    }
    if night {
        p.fill(top, Ink::Flip);
    }
}

/// The list of machines.
fn machines<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let own = if d.wires.parts.is_empty() { "nothing yet".into() } else { format!("{} parts", d.wires.parts.len()) };
    let all = BUILT.iter().map(|b| (b.name.to_string(), b.about.to_string())).chain([("Your own machine".into(), own)]);
    table(p, d.night, "Machines made of gliders", "", all, d.wired_at, BUILT.len() + 1);
}

/// The frame for your cells.
fn puzzle_frame<S: Shelf>(p: &mut Picture, d: &Desk<S>) {
    let Some(a) = d.trial().and_then(|t| d.eye.around(WIDE, SKY, &t.frame())) else { return };
    let ink = if d.night { Ink::Light } else { Ink::Dark };
    // Dots, so that it isn't taken for cells.
    for (x0, y0, x1, y1) in [(a.x0 - 3, a.y0 - 3, a.x1 + 3, a.y0 - 2), (a.x0 - 3, a.y1 + 2, a.x1 + 3, a.y1 + 3), (a.x0 - 3, a.y0 - 3, a.x0 - 2, a.y1 + 3), (a.x1 + 2, a.y0 - 3, a.x1 + 3, a.y1 + 3)] {
        for y in (y0..y1).step_by(4).filter(|y| *y < SKY) {
            for x in (x0..x1).step_by(4) {
                p.fill(area(x, y, 2, 1), ink);
            }
        }
    }
}

fn puzzles<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let all = PUZZLES.iter().enumerate().map(|(i, z)| {
        let up_to = if z.most == 1 { "one cell".into() } else { format!("{} cells", z.most) };
        let how = match d.puzzling.tried(i).map_or(0, |t| t.cells) {
            0 => up_to,
            n if (n as usize) < z.most => format!("solved with {n} of {up_to}"),
            _ => "solved".into(),
        };
        (format!("{}. {}", i + 1, z.name), how)
    });
    let done = d.puzzling.solved();
    table(p, d.night, "Puzzles", &format!("{done} of {} solved", PUZZLES.len()), all, d.puzzling.at, PUZZLES.len());
    let z = d.puzzling.puzzle();
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, z.name);
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, z.goal);
    let how = if z.most == 1 { "One cell is yours to put, inside the dotted frame.".into() } else { format!("Up to {} cells are yours to put, inside the dotted frame.", z.most) };
    match &d.say {
        Some((s, _)) => p.text(LEFT, SKY + 40, Face::Bold, Ink::Dark, s),
        None => p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, &how),
    };
    hints(p, "\u{2191} \u{2193} choose   Enter try it", "Backspace back");
}

/// Your cells in a puzzle.
fn place<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let z = d.puzzling.puzzle();
    p.text(LEFT, SKY + 6, Face::Bold, Ink::Dark, z.goal);
    let n = d.puzzling.mine.len();
    let x = p.text(LEFT, SKY + 22, Face::Big, Ink::Dark, &n.to_string());
    p.text(x + 7, SKY + 28, Face::Small, Ink::Dark, &format!("of {} cell{} used", z.most, if z.most == 1 { "" } else { "s" }));
    let (x, y) = d.cursor;
    p.right(RIGHT, SKY + 28, Face::Small, Ink::Dark, &format!("If you run it, this one {}.", fate(d, x, y)));
    if let Some((s, _)) = &d.say {
        p.text(LEFT, SKY + 46, Face::Bold, Ink::Dark, s);
    }
    let help = if d.puzzling.help == 0 { "H a hint" } else { "S show me one way" };
    hints(p, "arrows move   Enter put a cell, or take it away", &format!("F1 run it   {help}   C clear   Backspace back"));
}

/// The hunt, and what it has brought.
fn hunt<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let bag = &d.hunting.bag;
    let named = |f: &Find| f.name().and_then(library::get).map(|m| m.name);
    let rows = bag.finds.iter().map(|f| (named(f).unwrap_or("No name here").to_string(), format!("{}   {} seen", f.fact().short(), commas(f.count as u64))));
    let boards = format!("board {}", commas(bag.boards));
    table(p, d.night, "The hunt", &boards, [("On the table now".into(), String::new())].into_iter().chain(rows), d.hunting.at, bag.finds.len() + 1);
    let new = bag.finds.iter().filter(|f| f.name().is_none()).count();
    let (title, bold, a, b) = match d.hunting.at.checked_sub(1).and_then(|i| bag.finds.get(i)) {
        Some(f) => (
            named(f).unwrap_or("No name here"),
            f.fact().text(),
            format!("Seen {}, first on board {}.", if f.count == 1 { "once".into() } else { format!("{} times", commas(f.count as u64)) }, commas(f.first)),
            if f.name().is_none() { "Not in this library. Somebody may know it all the same." } else { "" },
        ),
        None => {
            let n = bag.finds.len();
            let kinds = if n == 0 { "Nothing yet. A minute is enough for a start.".into() } else { format!("{n} kind{} so far, {new} without a name here.", if n == 1 { "" } else { "s" }) };
            ("The hunt", kinds, "Small random boards, each of them run until it settles.".into(), "What beats or flies is kept. Leave it on the table: it goes on.")
        }
    };
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, title);
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, d.say.as_ref().map_or(&bold, |s| &s.0));
    p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, &a);
    p.text(LEFT, SKY + 52, Face::Small, Ink::Dark, b);
    hints(p, "\u{2191} \u{2193} what it found   Enter take it out alone", "Backspace stops the hunt. All it found is kept.");
}

/// The chosen machine, in words.
fn built<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let b = BUILT.get(d.wired_at);
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, b.map_or("Your own machine", |b| b.name));
    let empty = d.wires.parts.is_empty();
    let how = match &d.say {
        Some((s, _)) => s.as_str(),
        None => b.map_or(if empty { "An empty bench. Wire something nobody has." } else { "Wired by you." }, |b| b.how),
    };
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, how);
    p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, "A gun is a stream of gliders, and a stream is a 1.");
    p.text(LEFT, SKY + 52, Face::Small, Ink::Dark, "Where two streams cross, both are gone.");
    let enter = if b.is_none() && empty { "Enter begin" } else { "Enter run it   E take it apart" };
    hints(p, &format!("\u{2191} \u{2193} choose   {enter}"), "Backspace back");
}

/// The bench: what is under the hand, and what to do.
fn bench<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let y = SKY + 7;
    let here = match d.part().map(|i| d.wires.parts[i].does) {
        None if d.wires.parts.is_empty() => "An empty bench. G puts a gun.".into(),
        None => "Nothing here.".into(),
        Some(Does::Gun) => "A gun. It never stops.".into(),
        Some(Does::Input(i, not)) => {
            let c = (b'A' + i) as char;
            format!("Shoots while {c} is {}. {c} again: the other way.", if not { "off" } else { "on" })
        }
        Some(Does::Eater) => "An eater. It ends a stream.".into(),
        Some(Does::Lamp) => "A lamp. It is 1 while gliders come.".into(),
    };
    let text = d.say.as_ref().map_or(here, |s| s.0.clone());
    p.text(LEFT, y, Face::Bold, Ink::Dark, &text);
    for (i, s) in ["G gun   A B C gun with a switch   O eater   L lamp", "T turn   D take away   U undo   arrows go to a place", "Streams that cross are both gone: that is all the logic."].iter().enumerate() {
        p.text(LEFT, y + 17 + 13 * i as i32, Face::Small, Ink::Dark, s);
    }
    hints(p, &format!("Enter run it   Z X closer, farther   {} of {PARTS} parts", d.wires.parts.len()), "Kept by itself. Backspace back");
}

/// What the chosen rule says, in words.
fn world<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let own = worlds::get(d.world_at);
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, own.map_or("Your own rule", |w| w.name));
    let with = match d.with {
        With::Its if own.is_some() => "its own beginning",
        With::Yours => "your board",
        _ => "random cells",
    };
    p.right(RIGHT, SKY + 10, Face::Small, Ink::Dark, &format!("\u{2190} {with} \u{2192}"));
    let about = match &d.say {
        Some((s, _)) => s.as_str(),
        None => own.map_or("Nobody may have seen what it does.", |w| w.about),
    };
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, about);
    said(p, SKY + 40, d.rule);
    let enter = if own.is_some() { "Enter run it   E make your own from it" } else { "Enter change it" };
    hints(p, &format!("\u{2191} \u{2193} choose   {enter}"), "\u{2190} \u{2192} what it begins with   R others   Backspace back");
}

/// A rule in two lines of small print.
fn said(p: &mut Picture, y: i32, r: Rule) {
    p.text(LEFT, y, Face::Small, Ink::Dark, &format!("Neighbors: born {}, lives on {}.", numbers(r.born), numbers(r.stays)));
    let then = match r.kinds {
        _ if r.stays == 0x1ff => "Nobody ever dies.".into(),
        2 => "Otherwise it is gone at once.".into(),
        3 => "Otherwise it fades for one generation, and is in the way.".into(),
        k => format!("Otherwise it fades for {} generations, and is in the way.", k - 2),
    };
    p.text(LEFT, y + 12, Face::Small, Ink::Dark, &then);
}

/// Three rows of digits, above the sky.
fn maker<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    let top = area(0, 0, WIDE, LIST);
    p.fill(top, Ink::Light);
    p.fill(area(0, LIST - 1, WIDE, 1), Ink::Dark);
    p.fill(area(0, 23, WIDE, 1), Ink::Dark);
    p.text(LEFT, 7, Face::Bold, Ink::Dark, "Make a rule");
    p.right(RIGHT, 8, Face::Small, Ink::Dark, &d.own.text());
    let pitch = (LIST - 32) / 3;
    for (row, what) in ["Born with", "Lives on with", "Kinds of cells"].into_iter().enumerate() {
        let y = 30 + row as i32 * pitch;
        p.text(LEFT, y + 5, if row == d.digit.0 { Face::Bold } else { Face::Small }, Ink::Dark, what);
        let (from, to) = Desk::<S>::digits(row);
        for n in from..=to {
            let on = match row {
                0 => d.own.born >> n & 1 == 1,
                1 => d.own.stays >> n & 1 == 1,
                _ => d.own.kinds as usize == n,
            };
            let a = area(108 + n as i32 * 24, y, 20, 21);
            p.frame(a, 1, Ink::Dark);
            p.middle(a.x0 + 10, y + 5, Face::Bold, Ink::Dark, &n.to_string());
            if on {
                p.fill(a.inside(2), Ink::Flip);
            }
            if d.digit == (row, n) {
                p.frame(a.inside(-3), 2, Ink::Dark);
            }
        }
    }
    if d.night {
        p.fill(top, Ink::Flip);
    }
}

fn made<S: Shelf>(d: &Desk<S>, p: &mut Picture) {
    p.text(LEFT, SKY + 5, Face::Big, Ink::Dark, "Your own rule");
    let s = match (&d.say, worlds::name_of(d.own)) {
        (Some((s, _)), _) => s.clone(),
        (_, Some(n)) => format!("This one is known: {n}."),
        _ => "It is saved whenever you change it.".into(),
    };
    p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, &s);
    said(p, SKY + 40, d.own);
    hints(p, "arrows choose   Space on and off, or type a digit", "Enter run it   R others   Backspace back");
}

/// A name for your shelf.
fn name<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    p.text(LEFT, SKY + 8, Face::Bold, Ink::Dark, "Keep it on your shelf, as it is now. Its name:");
    let x = p.text(LEFT, SKY + 28, Face::Big, Ink::Dark, &d.name);
    p.fill(area(x + 2, SKY + 26, 2, 18), Ink::Dark);
    hints(p, "Enter keep   Backspace letter by letter, and then back", "F4 back");
}

/// Files in and out.
fn door<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    let (a, b) = match &d.door {
        None => ("One moment ...", "".to_string()),
        Some(Err(why)) => ("That isn't possible now.", why.clone()),
        Some(Ok(at)) => {
            p.text(LEFT, SKY + 27, Face::Bold, Ink::Dark, at);
            let b = if d.visited { "Somebody is looking at it now." } else { "It gives out this pattern, and takes others." };
            ("On a computer in the same network, open:", b.into())
        }
    };
    p.text(LEFT, SKY + 8, Face::Bold, Ink::Dark, a);
    p.text(LEFT, SKY + 46, Face::Small, Ink::Dark, &b);
    hints(p, "Files: RLE, .cells, .mc", "Backspace shut it and go back");
}

fn star(p: &mut Picture, x: i32, y: i32) {
    const ROWS: [u32; 11] = [0x020, 0x020, 0x070, 0x070, 0x7ff, 0x3fe, 0x1fc, 0x0f8, 0x1dc, 0x18c, 0x306];
    ROWS.into_iter().enumerate().for_each(|(i, r)| p.bits_at(x, y + i as i32 - 1, r, Ink::Dark));
}

/// The opening page.
fn show<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    let blank = d.start_is_blank();
    let (name, about) = match &d.start {
        Start::Drawing(..) if blank => ("Draw your own", "A few cells are enough to start something.".to_string()),
        Start::Drawing(..) if d.best.drawing > 0 => {
            ("Your drawing", format!("Best with {CHALLENGE_CELLS} cells or fewer: {} generations.", commas(d.best.drawing as u64)))
        }
        Start::Snowflake if d.today.is_some() => ("Snowflake", "Today's, the same for everybody.".into()),
        Start::Soup if d.best.random > 0 => ("Random soup", format!("The longest went on for {} generations.", commas(d.best.random as u64))),
        s => (s.name(), format!("{}.", s.about())),
    };
    let mid = WIDE / 2;
    p.middle(mid, SKY + 9, Face::Big, Ink::Dark, name);
    match &d.say {
        Some((s, _)) => p.middle(mid, SKY + 31, Face::Bold, Ink::Dark, s),
        None => p.middle(mid, SKY + 31, Face::Small, Ink::Dark, &about),
    };
    // An arrow at each side, and where in the round this one is.
    for k in 0..8 {
        for x in [10 + k, WIDE - 11 - k] {
            p.fill(area(x, SKY + 17 - k, 1, 2 * k + 1), Ink::Dark);
        }
    }
    let n = Desk::<S>::entries() as i32;
    for i in 0..n {
        let (x, y) = (mid - n * 5 + i * 10 + 5, SKY + 50);
        if i == d.choice as i32 { p.disc(x, y, 3, Ink::Dark) } else { p.fill(area(x, y, 2, 2), Ink::Dark) }
    }
    let a = if blank { "Enter draw" } else { "Enter watch closely" };
    hints(p, &format!("{a}   \u{2190} \u{2192} next   E draw{}   ? all keys", if d.start_is_blank() { "" } else { "   P sound" }), "Q puzzles   H hunt   M library   K machines   C computer");
    // The film has captions.
    if d.start == Start::Film {
        let text = match FILM.scene(d.shown).2 {
            "" => format!("{} living cells.", commas(d.universe.population())),
            words => words.into(),
        };
        on_sky(p, LEFT + 4, 12, Face::Bold, d.night, &text);
    } else if !blank {
        let text = format!("generation {}", commas(d.universe.age()));
        on_sky(p, LEFT + 4, 12, Face::Small, d.night, &text);
    }
}

/// What will happen to a cell.
fn fate<S: Shelf>(d: &Desk<S>, x: i32, y: i32) -> &'static str {
    let (alive, n) = (d.universe.get(x as i64, y as i64), d.neighbors(x, y));
    match (alive, d.rule.next(alive, n)) {
        _ if d.universe.fades(x as i64, y as i64) => "is fading",
        (true, true) => "lives on",
        (true, false) if d.rule.kinds > 2 => "will fade",
        (true, false) => "will die",
        (false, true) => "will be born",
        (false, false) => "stays empty",
    }
}

/// The page for drawing: what will happen to the cell under the cursor.
fn editor<S: Shelf>(d: &mut Desk<S>, p: &mut Picture) {
    let (x, y) = d.cursor;
    let (n, fate) = (d.neighbors(x, y), fate(d, x, y));
    let count = d.universe.population();
    p.text(LEFT, SKY + 8, Face::Big, Ink::Dark, &commas(count));
    let x = LEFT + Picture::width(&commas(count), Face::Big) + 8;
    p.text(x, SKY + 14, Face::Bold, Ink::Dark, if count == 1 { "cell" } else { "cells" });
    p.right(RIGHT, SKY + 8, Face::Small, Ink::Dark, &format!("{n} neighbor{}", if n == 1 { "" } else { "s" }));
    p.right(RIGHT, SKY + 20, Face::Bold, Ink::Dark, &format!("This one {fate}."));
    let line = match (&d.say, d.dropped) {
        (Some((s, _)), _) => s.clone(),
        (None, Some(i)) => format!("{}: {}", PATTERNS[i].name, PATTERNS[i].about),
        (None, None) if d.rule != LIFE => format!("You draw for {}.", called_rule(d.rule)),
        (None, None) if d.best.drawing > 0 => {
            format!("Best with {CHALLENGE_CELLS} cells or fewer: {} generations, {} cells", commas(d.best.drawing as u64), d.best.cells)
        }
        _ => format!("Try this: {CHALLENGE_CELLS} cells or fewer that go on longest"),
    };
    p.text(LEFT, SKY + 40, Face::Small, Ink::Dark, &line);
    hints(p, "Enter cell   arrows move   1 to 9, 0 drop a pattern", "F1 run   U undo   C clear   Z X closer, farther   ? keys");
}

/// A frame around the cell, light and dark, so that it shows on anything.
fn cursor<S: Shelf>(p: &mut Picture, d: &Desk<S>) {
    let Some(a) = d.eye.place(WIDE, SKY, d.cursor.0 as i64, d.cursor.1 as i64) else { return };
    let (sky, ink) = if d.night { (Ink::Dark, Ink::Light) } else { (Ink::Light, Ink::Dark) };
    let ring = |p: &mut Picture, by: i32, thick: i32, ink: Ink| {
        let b = Area { x0: a.x0 - by, y0: a.y0 - by, x1: a.x1 + by, y1: (a.y1 + by).min(SKY) };
        p.frame(b, thick, ink);
    };
    ring(p, 4, 1, sky);
    ring(p, 3, 2, ink);
    ring(p, 1, 1, sky);
}

const KEYS: [(&str, &[(&str, &str)]); 4] = [
    ("Time", &[
        ("Space", "stop and go"),
        ("1 to 9", "how fast"),
        ("+ -", "twice as fast, half as fast"),
        ("L", "leap ahead, as far as you like"),
        (", .", "one generation back, one on"),
        ("< >", "a hundred back, a hundred on"),
        ("R", "again from the beginning"),
        ("P", "play it: sound, how loud and how fast"),
    ]),
    ("Camera", &[
        ("Z X arrows", "closer, farther, look around"),
        ("F", "see everything, and stay with it"),
        ("T", "dots where something once lived"),
        ("N", "night or day"),
    ]),
    ("World", &[
        ("U", "other rules, and make your own"),
        ("K", "machines made of gliders: logic, and an adder"),
        ("C", "a computer made of cells, and your programs"),
        ("Q H", "puzzles; the hunt for things that beat"),
        ("W", "edges: none, touching, walls, ring, twisted"),
        ("E", "draw"),
        ("I", "the microscope: what is on the board?"),
        ("M", "the library: look for a machine"),
        ("S", "keep this on your own shelf there"),
        ("G", "files, to and from a computer"),
        ("Backspace", "back"),
    ]),
    ("While drawing", &[
        ("Enter", "put a cell, or take it away"),
        ("1 to 9, 0", "drop a pattern"),
        ("U C", "undo, clear"),
        ("F1", "run it"),
    ]),
];

fn keys(p: &mut Picture) {
    p.text(LEFT, 12, Face::Big, Ink::Dark, "Keys");
    p.fill(area(0, 36, WIDE, 1), Ink::Dark);
    let mut y = 42;
    for (title, keys) in KEYS {
        p.text(LEFT, y, Face::Bold, Ink::Dark, title);
        y += 16;
        for (k, what) in keys {
            p.text(LEFT + 8, y, Face::Bold, Ink::Dark, k);
            p.text(LEFT + 88, y, Face::Small, Ink::Dark, what);
            y += 13;
        }
        y += 6;
    }
    p.text(LEFT, p.size().1 - 16, Face::Small, Ink::Dark, "Any key goes back.");
}
