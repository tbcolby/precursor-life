//! Glue between keys, `life-core`, the PDDB and the screen.

use gam::menu::Point;
use gam::PixelColor;
use life_core::desk::{Desk, Refused, Shelf, DICT};
use life_core::glass::Glass;
use life_core::screens;
use precursor_appkit::date::Date;
use precursor_appkit::keys::Key;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;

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
}

/// Between two pictures at least this much is left for keys.
const LEAST_MS: usize = 10;

pub struct App {
    screen: Screen,
    pub desk: Desk<Kept>,
    glass: Glass,
    clock: ticktimer_server::Ticktimer,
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
            spent: 0,
        }
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// Whether [`on_tick`](Self::on_tick) is needed (the pump runs only then).
    pub fn animating(&self) -> bool { self.desk.playing() || self.glass.late() }

    pub fn interval_ms(&self) -> usize {
        let ms = self.desk.interval_ms();
        let ms = if self.glass.late() { ms.min(LATE_MS) } else { ms };
        // The pump waits after a picture is done, so what that took is part of the time.
        ms.saturating_sub(self.spent).max(LEAST_MS)
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        self.desk.clock(self.clock.elapsed_ms());
        self.desk.on_key(key)
    }

    /// One picture.
    pub fn on_tick(&mut self) {
        let began = self.clock.elapsed_ms();
        self.desk.clock(began);
        if self.desk.tick() || self.glass.late() {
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

    pub fn on_background(&mut self) { self.desk.on_background(); }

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
        let [light, dark] = &mut boxes;
        send(light, false);
        send(dark, true);
        if any {
            self.screen.flush();
        }
    }
}
