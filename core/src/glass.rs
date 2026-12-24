//! The screen: what shows on it, and what it takes to show the next picture. This
//! is the only way to it, and [`Calm`] stands at the door.

use crate::calm::Calm;
use crate::picture::{Area, Picture};
use crate::desk::SKY;

/// A picture takes no longer to paint than about this, in microseconds. More of it comes
/// with the next one, further down: strip by strip, like the pictures of a television.
const MOST: u32 = 88_000;
const STRIP: i32 = 16;

pub struct Glass {
    next: Picture,
    shown: Picture,
    calm: Calm,
    /// The next picture has to wait.
    late: bool,
    /// Everything has to be painted.
    fresh: bool,
    /// The next one comes in one go, however long it takes: somebody pressed a key.
    whole: bool,
    /// Not all of the last picture is on the screen, and the strip that comes next.
    part: bool,
    from: i32,
}

impl Glass {
    pub fn new(w: i32, h: i32) -> Self {
        Self { next: Picture::new(w, h), shown: Picture::new(w, h), calm: Calm::default(), late: false, fresh: true, whole: false, part: false, from: 0 }
    }

    pub fn size(&self) -> (i32, i32) { self.next.size() }

    /// Something else may be on the screen.
    pub fn spoil(&mut self) { self.fresh = true; }

    /// The next picture isn't cut into strips.
    pub fn all_at_once(&mut self) { self.whole = true; }

    /// Is a picture waiting? Then show again soon.
    pub fn late(&self) -> bool { self.late || self.part }

    /// Did the last one have to wait because it would flash?
    pub fn flashes(&self) -> bool { self.late }

    /// Was there too much to paint at once?
    pub fn in_strips(&self) -> bool { self.part }

    pub fn shown(&self) -> &Picture { &self.shown }

    /// Draw a picture and paint what changed: boxes that get dark or light.
    pub fn show(&mut self, now_ms: u64, draw: impl FnOnce(&mut Picture), paint: impl FnMut(Area, bool)) {
        draw(&mut self.next);
        self.part = !self.fresh && !self.whole && self.cut();
        let ok = self.calm.allow(&self.next, now_ms);
        self.late = !ok;
        self.whole &= !ok;
        if self.fresh {
            // Whatever is there now, one of the two has to be painted in full.
            self.fresh = false;
            if ok {
                self.shown.spoil(&self.next);
            } else {
                let old = self.shown.clone();
                self.shown.spoil(&old);
                return old.changes(&mut self.shown, paint);
            }
        }
        if ok {
            self.next.changes(&mut self.shown, paint);
        }
    }

    /// Leave out strips until the rest can be painted in time. True if some are left out.
    /// Below the sky are words and numbers: those always come at once.
    fn cut(&mut self) -> bool {
        let (h, sky) = (self.next.size().1, SKY.min(self.next.size().1));
        let strips = (sky + STRIP - 1) / STRIP;
        let place = |i: i32| (i * STRIP, ((i + 1) * STRIP).min(sky));
        let mut left = MOST.saturating_sub(self.next.cost(sky, h, &self.shown));
        for n in 0..strips {
            let (y0, y1) = place((self.from + n) % strips);
            let cost = self.next.cost(y0, y1, &self.shown);
            if cost > left && n > 0 {
                // From here on it stays as it is.
                for n in n..strips {
                    let (y0, y1) = place((self.from + n) % strips);
                    self.next.take(&self.shown, y0, y1);
                }
                self.from = (self.from + n) % strips;
                return true;
            }
            left = left.saturating_sub(cost);
        }
        false
    }
}
