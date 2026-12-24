//! The screen: what shows on it, and what it takes to show the next picture. This
//! is the only way to it, and [`Calm`] stands at the door.

use crate::calm::Calm;
use crate::picture::{Area, Picture};

pub struct Glass {
    next: Picture,
    shown: Picture,
    calm: Calm,
    /// The next picture has to wait.
    late: bool,
    /// Everything has to be painted.
    fresh: bool,
}

impl Glass {
    pub fn new(w: i32, h: i32) -> Self {
        Self { next: Picture::new(w, h), shown: Picture::new(w, h), calm: Calm::default(), late: false, fresh: true }
    }

    pub fn size(&self) -> (i32, i32) { self.next.size() }

    /// Something else may be on the screen.
    pub fn spoil(&mut self) { self.fresh = true; }

    /// Is a picture waiting? Then show again soon.
    pub fn late(&self) -> bool { self.late }

    pub fn shown(&self) -> &Picture { &self.shown }

    /// Draw a picture and paint what changed: boxes that get dark or light.
    pub fn show(&mut self, now_ms: u64, draw: impl FnOnce(&mut Picture), paint: impl FnMut(Area, bool)) {
        draw(&mut self.next);
        let ok = self.calm.allow(&self.next, now_ms);
        self.late = !ok;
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
}
