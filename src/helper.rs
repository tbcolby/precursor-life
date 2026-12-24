//! A second thread whose stack is a piece of the app's own heap.
//!
//! The heap never gives anything back: what a leap needed for a moment stays with the app.
//! A thread of the standard library would take its stack from outside, on top of that. This
//! one uses what lies idle, so the app stays within one budget with the sound on and with
//! the door open.

#[cfg(target_os = "xous")]
pub use xous_side::Helper;

#[cfg(not(target_os = "xous"))]
pub struct Helper(std::thread::JoinHandle<()>);

#[cfg(not(target_os = "xous"))]
impl Helper {
    /// None if there is no room for it.
    pub fn start(stack: usize, work: impl FnOnce() + Send + 'static) -> Option<Self> {
        std::thread::Builder::new().stack_size(stack).spawn(work).ok().map(Self)
    }

    pub fn is_finished(&self) -> bool { self.0.is_finished() }

    /// Wait until it's gone.
    pub fn join(self) { self.0.join().ok(); }
}

#[cfg(target_os = "xous")]
mod xous_side {
    use std::alloc::{alloc, dealloc, Layout};
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::sync::Arc;

    use xous::{rsyscall, MemoryRange, SysCall, ThreadInit, TID};

    const PAGE: usize = 4096;
    /// There is no forbidden page below this stack. So its lowest words are marked, and
    /// looked at when the thread is gone.
    const MARK: usize = 0x6c69_6665;
    const MARKS: usize = 64;
    /// A stack as small as this gets pages of its own. In the heap it would lie in the way
    /// of something large; these go back when the thread is gone.
    const TINY: usize = 2 * PAGE;

    pub struct Helper {
        tid: TID,
        stack: *mut u8,
        layout: Layout,
        done: Arc<AtomicBool>,
    }

    // SAFETY: the piece belongs to whoever has the helper, and nobody looks into it before
    // the thread is gone.
    unsafe impl Send for Helper {}

    type Work = Box<dyn FnOnce() + Send>;

    /// The kernel ends a thread that returns from here.
    extern "C" fn begin(work: *mut Work) {
        // SAFETY: `start` made it with `Box::into_raw`, for this one call.
        unsafe { Box::from_raw(work)() };
        // The page of the thread's own variables, if the standard library made one.
        let own: usize;
        // SAFETY: reads a register.
        unsafe { core::arch::asm!("mv {}, tp", out(reg) own) };
        if own != 0 && own % PAGE == 0 {
            // SAFETY: only this thread knew the page, and it uses none of it any more.
            unsafe {
                core::arch::asm!("mv tp, zero");
                if let Ok(page) = MemoryRange::new(own, PAGE) {
                    xous::unmap_memory(page).ok();
                }
            }
        }
    }

    /// Null if there is no room.
    fn take(layout: Layout) -> *mut u8 {
        if layout.size() > TINY {
            // SAFETY: the size isn't zero.
            return unsafe { alloc(layout) };
        }
        let flags = xous::MemoryFlags::R | xous::MemoryFlags::W;
        xous::map_memory(None, None, layout.size(), flags).map_or(std::ptr::null_mut(), |mut m| m.as_mut_ptr())
    }

    /// # Safety
    /// It came from `take` with the same layout, and nobody uses it any more.
    unsafe fn give_back(at: *mut u8, layout: Layout) {
        if layout.size() > TINY {
            // SAFETY: see above.
            unsafe { dealloc(at, layout) };
        // SAFETY: see above.
        } else if let Ok(pages) = unsafe { MemoryRange::new(at as usize, layout.size()) } {
            // SAFETY: see above.
            unsafe { xous::unmap_memory(pages) }.ok();
        }
    }

    impl Helper {
        /// None if there is no room for it.
        pub fn start(stack: usize, work: impl FnOnce() + Send + 'static) -> Option<Self> {
            let layout = Layout::from_size_align(stack.next_multiple_of(PAGE), PAGE).ok()?;
            let at = take(layout);
            if at.is_null() {
                return None;
            }
            for i in 0..MARKS {
                // SAFETY: well inside the new piece.
                unsafe { (at as *mut usize).add(i).write_volatile(MARK) };
            }
            let done = Arc::new(AtomicBool::new(false));
            let flag = done.clone();
            let work: Work = Box::new(move || {
                work();
                flag.store(true, SeqCst);
            });
            let work = Box::into_raw(Box::new(work));
            // SAFETY: the piece is aligned to a page and stays until the thread is gone.
            let made = unsafe { MemoryRange::new(at as usize, layout.size()) }
                .and_then(|range| rsyscall(SysCall::CreateThread(ThreadInit::new(begin as usize, range, work as usize, 0, 0, 0))));
            match made {
                Ok(xous::Result::ThreadID(tid)) => Some(Self { tid, stack: at, layout, done }),
                _ => {
                    // SAFETY: no thread began, so both are still ours alone.
                    unsafe {
                        drop(Box::from_raw(work));
                        give_back(at, layout);
                    }
                    None
                }
            }
        }

        pub fn is_finished(&self) -> bool { self.done.load(SeqCst) }

        /// Wait until it's gone. One that is dropped without this keeps its stack.
        pub fn join(self) {
            if rsyscall(SysCall::JoinThread(self.tid)).is_err() && !self.is_finished() {
                return;
            }
            // SAFETY: the thread is gone, so nobody else uses the piece.
            unsafe {
                if (0..MARKS).any(|i| (self.stack as *const usize).add(i).read_volatile() != MARK) {
                    log::error!("a helper needed more than its stack of {} bytes", self.layout.size());
                }
                give_back(self.stack, self.layout);
            }
        }
    }
}
