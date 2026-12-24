//! Glue between keys, `life-core`, the PDDB and the screen.

use gam::menu::Point;
use gam::PixelColor;
use life_core::away::News;
use life_core::desk::{Desk, Page, Refused, Shelf, DICT};
use life_core::glass::Glass;
use life_core::screens;
use precursor_appkit::date::Date;
use precursor_appkit::keys::Key;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;

use crate::door::{self, Door, Network};
use crate::sound::Sound;

pub use life_core::desk::Action;

/// How soon to try again when a picture had to wait, see `life_core::calm`.
const LATE_MS: usize = 60;

/// Records and drawings in the PDDB.
pub struct Kept(Store);

impl Shelf for Kept {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, Refused> {
        self.0.read_bytes(key).map_err(|e| {
            log::warn!("read: {:?}", e);
            Refused
        })
    }

    fn write(&mut self, key: &str, bytes: &[u8]) -> Result<(), Refused> {
        self.0.write_bytes(key, bytes).map_err(|e| {
            log::error!("write: {:?}", e);
            Refused
        })
    }

    fn remove(&mut self, key: &str) -> Result<(), Refused> {
        self.0.delete(key).map_err(|e| {
            log::error!("delete: {:?}", e);
            Refused
        })
    }
}

/// Between two pictures at least this much is left for keys.
const LEAST_MS: usize = 10;

pub struct App {
    screen: Screen,
    pub desk: Desk<Kept>,
    glass: Glass,
    trng: Trng,
    network: Network,
    /// Open only while its page is on the screen.
    door: Option<Door>,
    /// Whoever has another loudspeaker takes the samples from its player.
    pub sound: Sound,
    clock: ticktimer_server::Ticktimer,
    /// No generation before this time.
    next: u64,
    /// Milliseconds the last picture took to make.
    spent: usize,
}

impl App {
    pub fn new(screen: Screen, trng: Trng) -> Self {
        // Cosmetic randomness: one real number, and the boards follow from it.
        let seed = trng.try_u32().unwrap_or(0x1234_5678);
        let today = llio::LocalTime::new().get_local_time_ms().map(|ms| Date::from_epoch_ms(ms).to_days() as u32);
        let size = screen.size();
        Self {
            desk: Desk::new(Kept(Store::open(DICT)), seed, today),
            glass: Glass::new(size.x as i32, size.y as i32),
            clock: ticktimer_server::Ticktimer::new().expect("no ticktimer"),
            screen,
            trng,
            network: Network::default(),
            door: None,
            sound: Sound::default(),
            next: 0,
            spent: 0,
        }
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// Whether [`on_tick`](Self::on_tick) is needed (the pump runs only then).
    pub fn animating(&self) -> bool { self.desk.playing() || self.glass.late() }

    pub fn interval_ms(&self) -> usize {
        let ms = self.desk.interval_ms();
        // What waits is shown soon. A picture that didn't fit goes on with the next one.
        let ms = if self.glass.flashes() || self.glass.late() && !self.desk.playing() { ms.min(LATE_MS) } else { ms };
        // The pump waits after a picture is done, so what that took is part of the time.
        ms.saturating_sub(self.spent).max(LEAST_MS)
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        self.desk.clock(self.clock.elapsed_ms());
        let action = self.desk.on_key(key);
        self.glass.all_at_once();
        // What takes memory goes first.
        self.see_to_the_sound();
        self.see_to_the_door();
        action
    }

    /// Open a pattern file: RLE, .cells or .mc. It runs, and is kept on your shelf.
    /// Err: what is wrong with it, for the screen, and then nothing has changed.
    pub fn give(&mut self, file: Vec<u8>) -> Result<(), String> { self.desk.give(file) }

    /// Open or shut the door as the page says, and hear what goes on there. True if
    /// there is something new to draw.
    fn see_to_the_door(&mut self) -> bool {
        door::see_off();
        if self.desk.page != Page::Door {
            self.door = None;
            return false;
        }
        if self.desk.door.is_none() {
            let two = (self.trng.try_u32(), self.trng.try_u32());
            let chance = if let (Ok(a), Ok(b)) = two { Some(((a as u64) << 32 | b as u64).to_le_bytes()) } else { None };
            let opened = self.desk.goods().and_then(|g| Door::open(&mut self.network, g, chance));
            self.desk.door = Some(match opened {
                Ok((door, address)) => {
                    self.door = Some(door);
                    Ok(address)
                }
                Err(why) => Err(why),
            });
            return true;
        }
        match self.door.as_ref().and_then(Door::news) {
            None => false,
            Some(News::Seen) => !std::mem::replace(&mut self.desk.visited, true),
            Some(News::Came(file)) => {
                self.door = None;
                if let Err(e) = self.give(file) {
                    self.desk.door = Some(Err(e));
                }
                true
            }
        }
    }

    fn see_to_the_sound(&mut self) -> bool { self.sound.see_to(&mut self.desk, self.clock.elapsed_ms()) }

    /// One picture.
    pub fn on_tick(&mut self) {
        let began = self.clock.elapsed_ms();
        self.desk.clock(began);
        let news = self.see_to_the_door();
        let moved = began >= self.next && self.desk.tick();
        if began >= self.next {
            // Not earlier only because a picture had to wait.
            self.next = began + (self.desk.interval_ms() / 2) as u64;
        }
        if self.see_to_the_sound() | moved || news || self.glass.late() {
            self.draw();
        }
        // In steps of ten, so that the pump isn't told something new all the time.
        self.spent = (self.clock.elapsed_ms() - began) as usize / 10 * 10;
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        let size = self.screen.size();
        if (size.x as i32, size.y as i32) != self.glass.size() {
            self.glass = Glass::new(size.x as i32, size.y as i32);
        }
        self.spoil();
    }

    pub fn on_background(&mut self) {
        self.desk.on_background();
        // It opens again, with another word, when this comes back.
        (self.door, self.desk.door) = (None, None);
        self.sound.stop();
    }

    /// Something else has been on the screen: paint everything next time.
    pub fn spoil(&mut self) { self.glass.spoil(); }

    pub fn draw(&mut self) {
        // First what gets lighter, then what gets darker, in messages of 32 boxes.
        let mut boxes: [Vec<(Point, Point)>; 2] = [Vec::with_capacity(32), Vec::with_capacity(32)];
        let mut any = false;
        let (screen, desk) = (&self.screen, &mut self.desk);
        let send = |b: &mut Vec<(Point, Point)>, dark: bool| {
            screen.fill_rects(b.drain(..), if dark { PixelColor::Dark } else { PixelColor::Light });
        };
        self.glass.show(self.clock.elapsed_ms(), |p| screens::draw(desk, p), |a, dark| {
            any = true;
            let b = &mut boxes[dark as usize];
            b.push((Point::new(a.x0 as isize, a.y0 as isize), Point::new(a.x1 as isize - 1, a.y1 as isize - 1)));
            if b.len() == 32 {
                send(b, dark);
            }
        });
        desk.pictured(&self.glass);
        let [light, dark] = &mut boxes;
        send(light, false);
        send(dark, true);
        if any {
            self.screen.flush();
        }
    }
}
