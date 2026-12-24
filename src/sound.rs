//! From the band to the loudspeaker: a thread that is there only while there is sound
//! to play. All it plays is worked out in the core.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};

use life_core::desk::{Desk, Shelf};
use life_core::sound::Band;

use crate::helper::Helper;

/// The band, shared with whoever has a loudspeaker. A page in a browser can take its
/// samples from here, 8,000 a second: [`Player::render`].
#[derive(Clone, Default)]
pub struct Player {
    band: Arc<Mutex<Band>>,
    /// Goes up whenever somebody takes samples.
    taken: Arc<AtomicU32>,
    /// Samples taken and not heard yet.
    late: Arc<AtomicU32>,
}

impl Player {
    /// It is only numbers: fine even if somebody panicked holding it.
    fn band(&self) -> MutexGuard<'_, Band> { self.band.lock().unwrap_or_else(|e| e.into_inner()) }

    /// The next samples, and how many of those before are still on their way.
    #[cfg(any(target_os = "xous", target_arch = "wasm32"))]
    pub fn render(&self, out: &mut [i16], late: u32) {
        self.band().render(out);
        self.late.store(late, SeqCst);
        self.taken.fetch_add(1, SeqCst);
    }
}

/// The player, and the thread while there is one.
#[derive(Default)]
pub struct Sound {
    pub player: Player,
    thread: Option<Speaker>,
    /// What [`Player::taken`] was, and since when it has been that.
    seen: (u32, u64),
    last: u64,
}

/// Without samples taken for this long nobody listens.
const DEAF_MS: u64 = 1500;

impl Sound {
    /// Tell the band what there is to play, and the desk what is heard. True if the line
    /// moved.
    pub fn see_to<S: Shelf>(&mut self, desk: &mut Desk<S>, now: u64) -> bool {
        let on = desk.sounding();
        let gone = now.saturating_sub(std::mem::replace(&mut self.last, now));
        if !(desk.loud && desk.sings()) || !on && self.player.band().quiet() {
            // Its memory is needed, or nobody needs it.
            self.thread = None;
        } else if on && self.thread.is_none() {
            self.seen.1 = now;
            self.thread = desk.aside(|| Speaker::start(&self.player));
        }
        let mut band = self.player.band();
        band.hear(on, desk.score, desk.sound);
        let taken = self.player.taken.load(SeqCst);
        if taken != self.seen.0 {
            self.seen = (taken, now);
        }
        let deaf = now >= self.seen.1 + DEAF_MS;
        if deaf {
            band.skip(gone as u32);
        }
        desk.mute = deaf;
        let beat = band.heard(if deaf { 0 } else { self.player.late.load(SeqCst) });
        drop(band);
        on && std::mem::replace(&mut desk.beat, beat) != beat
    }

    /// Something else comes to the front.
    pub fn stop(&mut self) { self.thread = None; }
}

/// The thread. It ends when this is dropped.
struct Speaker {
    stop: Arc<AtomicBool>,
    thread: Option<Helper>,
}

/// Where there is no codec nobody plays: the desk says so, and the line goes all the same.
#[cfg(not(target_os = "xous"))]
impl Speaker {
    fn start(_: &Player) -> Option<Self> { None }
}

#[cfg(target_os = "xous")]
impl Speaker {
    fn start(player: &Player) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, player) = (stop.clone(), player.clone());
        let thread = Helper::start(speaker::STACK, move || speaker::feed(&player, &flag));
        Some(Self { stop, thread: Some(thread?) })
    }
}

impl Drop for Speaker {
    /// It looks up every few hundredths of a second, so this is a short wait.
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        if let Some(t) = self.thread.take() {
            t.join();
        }
    }
}

#[cfg(target_os = "xous")]
mod speaker {
    use codec::{Codec, FrameRing, VolumeOps, FIFO_DEPTH};

    use super::*;

    /// A ring of frames is 16 KB, and the codec's library copies it by value: 69 KB were
    /// used in an emulator. How the compiler lays out the copies varies from build to build,
    /// so there is a good piece more.
    pub const STACK: usize = 88 * 1024;
    /// Blocks of 32 ms that wait at the codec, out of its 15 places.
    const AHEAD: usize = 6;
    const PLACES: usize = 15;
    const LOOK_MS: usize = 40;

    pub fn feed(player: &Player, stop: &AtomicBool) {
        let (Ok(xns), Ok(tt)) = (xous_names::XousNames::new(), ticktimer_server::Ticktimer::new()) else { return };
        let Ok(mut codec) = Codec::new(&xns) else { return };
        if codec.setup_8k_stream().is_err() {
            return;
        }
        tt.sleep_ms(50).ok();
        codec.set_speaker_volume(VolumeOps::RestoreDefault, None).ok();
        codec.set_headphone_volume(VolumeOps::RestoreDefault, None).ok();
        let mut ring = ring();
        codec.resume().ok();
        if !codec.is_running().unwrap_or(false) {
            log::info!("no sound here: the codec doesn't run");
        } else {
            while !stop.load(SeqCst) {
                fill(&mut codec, &mut ring, player);
                tt.sleep_ms(LOOK_MS).ok();
            }
        }
        codec.abort().ok();
        codec.power_off().ok();
    }

    /// Apart, because it is made on the stack first and would stay there.
    #[inline(never)]
    fn ring() -> Box<FrameRing> { Box::new(FrameRing::new()) }

    /// Hand over what is missing, all in one go: the ring is copied each time.
    #[inline(never)]
    fn fill(codec: &mut Codec, ring: &mut FrameRing, player: &Player) {
        let Ok((free, _)) = codec.free_frames() else { return };
        let waiting = PLACES.saturating_sub(free);
        if waiting >= AHEAD {
            return;
        }
        // Only the pointers: wiping it takes time.
        ring.reset_ptrs();
        for n in waiting..AHEAD {
            let mut samples = [0i16; FIFO_DEPTH];
            player.render(&mut samples, (n * FIFO_DEPTH) as u32);
            // The same on both sides.
            ring.nq_frame(samples.map(|s| s as u16 as u32 * 0x1_0001)).ok();
        }
        codec.swap_frames(ring).ok();
    }
}
