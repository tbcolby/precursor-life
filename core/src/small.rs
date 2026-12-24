//! Small pieces of memory have a place of their own.
//!
//! The app lives on a few large pieces that take turns: an engine, a thread's stack. A
//! name of twenty letters that comes to lie between two of them cuts the largest gap in
//! two, then the next large piece doesn't fit any more, and the heap grows for good. So
//! everything small goes to one end of the heap, and what is left stays in one piece.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::*};
use std::{cell::UnsafeCell, slice};

/// The place, and what counts as small. The app has about 10 KB of such pieces; when there
/// are more for a while, they go where everything else goes.
const ROOM: usize = 14 * 1024;
const MOST: usize = 512;
const UNIT: usize = 16;
const UNITS: usize = ROOM / UNIT;

pub struct Small {
    busy: AtomicBool,
    /// Null until the first small piece is asked for.
    at: AtomicPtr<u8>,
    /// A bit for each unit that is taken.
    taken: UnsafeCell<[u32; UNITS / 32]>,
}

// SAFETY: `taken` is only touched by whoever has set `busy`.
unsafe impl Sync for Small {}

/// The first gap of so many units, taken.
fn take(taken: &mut [u32], n: usize) -> Option<usize> {
    let (mut from, mut i) = (0, 0);
    while i < taken.len() * 32 {
        let (word, bit) = (taken[i / 32] >> (i % 32), i % 32);
        if word & 1 == 1 {
            i += word.trailing_ones() as usize;
            from = i;
        } else {
            i += (word.trailing_zeros() as usize).min(32 - bit);
            if i >= from + n {
                turn(taken, from, n);
                return Some(from);
            }
        }
    }
    None
}

/// Taken becomes free, and the other way round.
fn turn(taken: &mut [u32], from: usize, n: usize) { (from..from + n).for_each(|i| taken[i / 32] ^= 1 << (i % 32)); }

impl Small {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self { Self { busy: AtomicBool::new(false), at: AtomicPtr::new(null_mut()), taken: UnsafeCell::new([0; UNITS / 32]) } }

    /// Alone with the bits. Nothing in here may ask for memory.
    fn alone<T>(&self, f: impl FnOnce(&mut [u32]) -> T) -> T {
        while self.busy.compare_exchange(false, true, Acquire, Relaxed).is_err() {
            std::thread::yield_now();
        }
        // SAFETY: nobody else is here while `busy` is set.
        let out = f(unsafe { &mut *self.taken.get() });
        self.busy.store(false, Release);
        out
    }

    /// Where the place begins, or null if there is no memory for it.
    fn place(&self) -> *mut u8 {
        let at = self.at.load(Acquire);
        if !at.is_null() {
            return at;
        }
        self.alone(|_| {
            if self.at.load(Relaxed).is_null() {
                // SAFETY: neither is zero, and 16 is a power of two.
                self.at.store(unsafe { System.alloc(Layout::from_size_align_unchecked(ROOM, UNIT)) }, Release);
            }
            self.at.load(Relaxed)
        })
    }

    /// Which unit this is, if it is one of here.
    fn unit(&self, p: *mut u8) -> Option<usize> {
        let at = self.at.load(Acquire) as usize;
        (at != 0 && (at..at + ROOM).contains(&(p as usize))).then(|| (p as usize - at) / UNIT)
    }
}

// SAFETY: a piece belongs to `System`, or it is a run of units that `take` gave out once
// and that `dealloc` gives back with the same length, because it gets the same layout.
unsafe impl GlobalAlloc for Small {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.size() <= MOST && l.align() <= UNIT {
            let at = self.place();
            let found = if at.is_null() { None } else { self.alone(|t| take(t, l.size().div_ceil(UNIT))) };
            if let Some(i) = found {
                // SAFETY: inside the place.
                return unsafe { at.add(i * UNIT) };
            }
        }
        // SAFETY: the caller's promise.
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        match self.unit(p) {
            Some(i) => self.alone(|t| turn(t, i, l.size().div_ceil(UNIT))),
            // SAFETY: the caller's promise, and it isn't one of here.
            None => unsafe { System.dealloc(p, l) },
        }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        if self.unit(p).is_none() && size > MOST {
            // SAFETY: the caller's promise, and it isn't one of here.
            return unsafe { System.realloc(p, l, size) };
        }
        // SAFETY: the caller's promise; both pieces are at least `both` bytes long.
        unsafe {
            let new = self.alloc(Layout::from_size_align_unchecked(size, l.align()));
            if !new.is_null() {
                let both = size.min(l.size());
                slice::from_raw_parts_mut(new, both).copy_from_slice(slice::from_raw_parts(p, both));
                self.dealloc(p, l);
            }
            new
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pieces of every length, taken and given back in any order: none lies on another,
    /// each keeps what was written in it, and in the end everything is free.
    #[test]
    fn no_two_in_one_place() {
        let s = Small::new();
        let mut have: Vec<(*mut u8, Layout, u8)> = Vec::new();
        let (mut dice, mut inside) = (12345u32, 0);
        let mut roll = |n: u32| {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            dice % n
        };
        let whole = |p: *mut u8, l: &Layout, b: u8| unsafe { slice::from_raw_parts(p, l.size()) }.iter().all(|x| *x == b);
        for n in 0..200_000u32 {
            let b = n as u8;
            match roll(5) {
                0 | 1 if have.len() < 90 => {
                    let l = Layout::from_size_align(1 + roll(700) as usize, 1 << roll(6)).unwrap();
                    let p = unsafe { s.alloc(l) };
                    assert!(!p.is_null() && p as usize % l.align() == 0);
                    inside += s.unit(p).is_some() as u32;
                    unsafe { p.write_bytes(b, l.size()) };
                    have.push((p, l, b));
                }
                2 if !have.is_empty() => {
                    let i = roll(have.len() as u32) as usize;
                    let (p, l, c) = have[i];
                    let new = Layout::from_size_align(1 + roll(900) as usize, l.align()).unwrap();
                    let q = unsafe { s.realloc(p, l, new.size()) };
                    let both = Layout::from_size_align(new.size().min(l.size()), 1).unwrap();
                    assert!(q as usize % l.align() == 0 && whole(q, &both, c));
                    unsafe { q.write_bytes(b, new.size()) };
                    have[i] = (q, new, b);
                }
                _ if !have.is_empty() => {
                    let (p, l, c) = have.swap_remove(roll(have.len() as u32) as usize);
                    assert!(whole(p, &l, c));
                    unsafe { s.dealloc(p, l) };
                }
                _ => {}
            }
        }
        assert!(inside > 20_000, "{inside}");
        have.iter().for_each(|(p, l, _)| unsafe { s.dealloc(*p, *l) });
        assert!(s.alone(|t| t.iter().all(|w| *w == 0)));
    }

    /// Many threads at once.
    #[test]
    fn many_at_once() {
        let s = Small::new();
        std::thread::scope(|scope| {
            for t in 1..9u8 {
                let s = &s;
                scope.spawn(move || {
                    for n in 0..20_000usize {
                        let l = Layout::from_size_align(1 + n * t as usize % 400, 8).unwrap();
                        let p = unsafe { s.alloc(l) };
                        unsafe { p.write_bytes(t, l.size()) };
                        if n % 7 == 0 {
                            std::thread::yield_now();
                        }
                        assert!(unsafe { slice::from_raw_parts(p, l.size()) }.iter().all(|x| *x == t));
                        unsafe { s.dealloc(p, l) };
                    }
                });
            }
        });
        assert!(s.alone(|t| t.iter().all(|w| *w == 0)));
    }
}
