//! A universe as music. A line goes over the sky from left to right, sixteen steps and
//! then again. What lives under it sounds: high above, low below. Below that beats a
//! heart, and the more there are, the higher its tone.
//!
//! The line has a pace of its own. However fast the universe goes, there are never more
//! steps a second than were asked for, and never a louder sample than [`Settings::peak`].

use crate::picture::Picture;

/// Samples a second.
pub const RATE: u32 = 8000;
/// Of one round of the line.
pub const STEPS: usize = 16;
/// How many heights are told apart, and how many of them sound together at most.
pub const TONES: usize = 10;
const CHORD: usize = 3;

pub const LOUDEST: u8 = 8;
pub const FASTEST: u8 = 6;
/// Largest sample for each volume.
const PEAKS: [i32; LOUDEST as usize] = [700, 1100, 1700, 2600, 4000, 6200, 9500, 14_500];
/// Steps in ten seconds for each tempo.
const PACES: [u32; FASTEST as usize] = [15, 20, 30, 40, 50, 60];

/// What stays as you left it. It is always off at first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    pub version: u32,
    /// 1 to [`LOUDEST`].
    pub volume: u8,
    /// 1 to [`FASTEST`].
    pub tempo: u8,
}

impl Default for Settings {
    fn default() -> Self { Self { version: 1, volume: 3, tempo: 4 } }
}

impl Settings {
    /// Whatever was stored, it is never more than there is.
    pub fn within(self) -> Self { Self { volume: self.volume.clamp(1, LOUDEST), tempo: self.tempo.clamp(1, FASTEST), ..self } }

    pub fn peak(&self) -> i32 { PEAKS[self.within().volume as usize - 1] }

    /// Steps in ten seconds.
    pub fn pace(&self) -> u32 { PACES[self.within().tempo as usize - 1] }

    fn samples(&self) -> u32 { RATE * 10 / self.pace() }

    pub fn step_ms(&self) -> u32 { 10_000 / self.pace() }
}

/// What there is to play now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    /// For each step a bit for each tone, the lowest first.
    pub steps: [u16; STEPS],
    /// How high the heart beats, 1 to [`TONES`]; 0 if nobody is alive.
    pub heart: u8,
}

impl Score {
    /// Listen to what is seen: a dot for a cell, or for many. Above row `top` something
    /// else is on the screen.
    pub fn of(map: &Picture, top: i32, population: u64) -> Self {
        let (w, h) = map.size();
        let high = (h - top).max(1);
        let mut counts = [[0u32; TONES]; STEPS];
        for y in top.max(0)..h {
            let tone = TONES - 1 - ((y - top) as usize * TONES / high as usize).min(TONES - 1);
            for (i, word) in map.row(y).iter().enumerate().filter(|w| *w.1 != 0) {
                // The steps this word lies in, two or three.
                let mut left = *word;
                while left != 0 {
                    let x = i as i32 * 32 + left.trailing_zeros() as i32;
                    let step = (x * STEPS as i32 / w).min(STEPS as i32 - 1);
                    // Up to where the next one begins.
                    let end = ((step + 1) * w + STEPS as i32 - 1) / STEPS as i32 - i as i32 * 32;
                    let here = if end >= 32 { left } else { left & ((1 << end) - 1) };
                    counts[step as usize][tone] += here.count_ones();
                    left &= !here;
                }
            }
        }
        let steps = counts.map(|c| {
            let most = c.iter().copied().max().unwrap_or(0);
            let mut chord = 0u16;
            for _ in 0..CHORD {
                // The fullest that is not in it yet; in a crowd only what stands out.
                let next = (0..TONES).filter(|t| chord >> t & 1 == 0 && c[*t] > 0 && c[*t] * 2 >= most).max_by_key(|t| c[*t]);
                chord |= next.map_or(0, |t| 1 << t);
            }
            chord
        });
        let heart = if population == 0 { 0 } else { (population.ilog2() as u8 / 2 + 1).min(TONES as u8) };
        Self { steps, heart }
    }
}

/// One bell.
#[derive(Clone, Copy, Default)]
struct Voice {
    /// A turn is 2 to the 32.
    phase: u32,
    turn: u32,
    /// How loud, how loud it will be at its loudest, and how slowly it fades.
    level: i32,
    rise: i32,
    fade: u32,
}

const VOICES: usize = 10;
/// Samples that are worked out together: 4 ms.
const PART: usize = 32;
/// Samples until an echo.
const ECHO: usize = 1800;
/// Millihertz of the tones, C to A over two octaves, and an octave lower for the heart.
const TUNE: [u32; TONES] = [261_626, 293_665, 329_628, 391_995, 440_000, 523_251, 587_330, 659_255, 783_991, 880_000];

/// Turns a [`Score`] into samples. Everything is in whole numbers: the device has no
/// others.
pub struct Band {
    settings: Settings,
    score: Score,
    /// Go on, or let it ring out.
    on: bool,
    /// The step that sounds, and samples of it so far.
    step: usize,
    since: u32,
    voices: [Voice; VOICES],
    wave: [i16; 256],
    echo: Vec<i16>,
    at: usize,
    /// What everything is multiplied by, in 32,768th: the volume moves softly.
    gain: i32,
    /// The largest sample, see [`Settings::peak`].
    peak: i32,
    /// Samples since something was heard.
    still: u32,
}

impl Default for Band {
    fn default() -> Self {
        // A tone with a little of its octave and its fifth, like a small bell.
        let wave = core::array::from_fn(|i| {
            let x = i as f32 * core::f32::consts::TAU / 256.0;
            ((x.sin() + 0.35 * (2.0 * x).sin() + 0.12 * (3.0 * x).sin()) * 24_000.0) as i16
        });
        Self {
            settings: Settings::default(),
            score: Score::default(),
            on: false,
            step: STEPS - 1,
            since: u32::MAX,
            voices: Default::default(),
            wave,
            echo: Vec::new(),
            at: 0,
            gain: 0,
            peak: 0,
            still: 0,
        }
    }
}

impl Band {
    /// What to play from the next step on.
    pub fn hear(&mut self, on: bool, score: Score, settings: Settings) { (self.on, self.score, self.settings) = (on, score, settings.within()); }

    /// Nothing sounds, and nothing will.
    pub fn quiet(&self) -> bool { !self.on && self.still > ECHO as u32 * 2 }

    /// The step that is heard, if `late` samples are still on their way.
    pub fn heard(&self, late: u32) -> usize {
        let one = self.settings.samples();
        let all = one * STEPS as u32;
        let now = self.step as u32 * one + self.since.min(one - 1);
        ((now + all - late % all) % all / one) as usize
    }

    /// Time goes by where nobody listens.
    pub fn skip(&mut self, ms: u32) {
        let mut left = ms.min(10_000) * (RATE / 1000);
        let one = self.settings.samples();
        while self.on && left > 0 {
            let part = left.min(one.saturating_sub(self.since));
            (self.since, left) = (self.since.saturating_add(part), left - part);
            if self.since >= one {
                (self.step, self.since) = ((self.step + 1) % STEPS, 0);
            }
        }
    }

    fn strike(&mut self, millihertz: u32, loud: i32, fade: u32) {
        // In place of the softest.
        if let Some(v) = self.voices.iter_mut().min_by_key(|v| v.level + v.rise) {
            let turn = ((millihertz as u64) << 32) / (RATE as u64 * 1000);
            *v = Voice { phase: 0, turn: turn as u32, level: 0, rise: loud, fade };
        }
    }

    fn next_step(&mut self) {
        (self.step, self.since) = ((self.step + 1) % STEPS, 0);
        let chord = self.score.steps[self.step];
        let n = chord.count_ones().max(1) as i32;
        for (t, tone) in TUNE.iter().enumerate().filter(|(t, _)| chord >> t & 1 == 1) {
            // High ones carry further, and three together are not three times as loud.
            self.strike(*tone, (9000 - 300 * t as i32) * 3 / (n + 2), 6);
        }
        // Two beats, the second softer, twice in a round.
        if let (Some(tone), 0 | 2) = (TUNE.get((self.score.heart as usize).wrapping_sub(1)), self.step % 8) {
            self.strike(tone / 2, if self.step % 8 == 0 { 11_000 } else { 6500 }, 5);
        }
    }

    /// The next samples.
    pub fn render(&mut self, out: &mut [i16]) {
        if self.echo.is_empty() {
            self.echo.resize(ECHO, 0);
        }
        for part in out.chunks_mut(PART) {
            if self.on && self.since >= self.settings.samples() {
                self.next_step();
            }
            // Never past the beginning of the next step.
            self.since = self.since.saturating_add(PART as u32);
            let mut mix = [0i32; PART];
            for v in self.voices.iter_mut().filter(|v| v.level + v.rise > 0) {
                // It swells for 4 ms, so that nothing clicks.
                let (from, to) = (v.level, if v.rise > 0 { v.rise } else { v.level - (v.level >> v.fade) - 1 });
                (v.level, v.rise) = (to.max(0), 0);
                for (k, m) in mix.iter_mut().enumerate().take(part.len()) {
                    let level = from + (v.level - from) * k as i32 / PART as i32;
                    *m += (self.wave[(v.phase >> 24) as usize] as i32 * level) >> 15;
                    v.phase = v.phase.wrapping_add(v.turn);
                }
            }
            let mut top = 1;
            for m in mix.iter_mut().take(part.len()) {
                let e = &mut self.echo[self.at];
                *m += *e as i32 * 3 / 8;
                *e = (*m).clamp(-32_767, 32_767) as i16;
                self.at = (self.at + 1) % ECHO;
                top = top.max(m.abs());
            }
            // A new volume is there after 4 ms.
            let peak = self.settings.peak();
            let most = peak.max(std::mem::replace(&mut self.peak, peak));
            // Loud enough for the volume, and softer where that would be too much.
            let want = (peak * 32_768 / 20_000).min((peak as i64 * 32_768 / top as i64) as i32);
            let from = self.gain;
            self.gain += (want - from) / if want < from { 1 } else { 16 };
            let n = part.len() as i32;
            for (k, (o, m)) in part.iter_mut().zip(mix).enumerate() {
                let g = from + (self.gain - from) * k as i32 / n;
                *o = (((m as i64 * g as i64) >> 15) as i32).clamp(-most, most) as i16;
            }
            self.still = if top < 24 { self.still.saturating_add(PART as u32) } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::{area, Ink};

    fn play(b: &mut Band, seconds: u32) -> Vec<i16> {
        let mut out = vec![0; (RATE * seconds) as usize];
        out.chunks_mut(256).for_each(|c| b.render(c));
        out
    }

    /// The loudest crowd there can be, at every volume, and turned up and down under way.
    #[test]
    fn it_is_never_louder_than_asked() {
        let all = Score { steps: [0x3ff; STEPS], heart: 10 };
        let mut last = 0;
        for volume in 1..=LOUDEST {
            for tempo in 1..=FASTEST {
                let s = Settings { volume, tempo, ..Settings::default() };
                let mut b = Band::default();
                b.hear(true, all, s);
                let out = play(&mut b, 5);
                let top = out.iter().map(|v| v.unsigned_abs() as i32).max().unwrap();
                assert!(top <= s.peak(), "{top} at {volume}");
                assert!(top > s.peak() / 2, "{top} at {volume} is too soft");
                // Down to the softest: 4 ms, and it is.
                b.hear(true, all, Settings { volume: 1, ..s });
                b.render(&mut [0; PART]);
                assert!(play(&mut b, 1).iter().all(|v| v.abs() as i32 <= PEAKS[0]));
            }
            let peak = Settings { volume, ..Settings::default() }.peak();
            assert!(peak > last && peak < 16_384);
            last = peak;
        }
        // What was stored may be anything.
        assert_eq!(Settings { version: 1, volume: 200, tempo: 0 }.peak(), PEAKS[7]);
        assert_eq!(Settings { version: 1, volume: 0, tempo: 255 }.pace(), 60);
    }

    /// The score changes as often as it likes: the steps come at their own pace.
    #[test]
    fn it_is_never_faster_than_asked() {
        for tempo in 1..=FASTEST {
            let s = Settings { tempo, ..Settings::default() };
            let mut b = Band::default();
            let (mut steps, mut last) = (0, b.step);
            for i in 0..RATE * 20 / 64 {
                b.hear(true, Score { steps: [1 << (i % 10); STEPS], heart: (i % 11) as u8 }, s);
                b.render(&mut [0; 64]);
                steps += (b.step != last) as u32;
                last = b.step;
            }
            // Steps in twenty seconds, and the first.
            assert!((s.pace() * 2 - 1..=s.pace() * 2 + 1).contains(&steps), "tempo {tempo}: {steps}");
        }
    }

    /// No sample is far from the one before: nothing clicks, whatever changes.
    #[test]
    fn nothing_clicks() {
        let mut b = Band::default();
        let (mut last, mut worst) = (0i32, 0);
        for i in 0..4000u32 {
            let s = Settings { volume: 1 + (i / 90 % 8) as u8, tempo: 1 + (i / 200 % 6) as u8, ..Settings::default() };
            b.hear(i % 400 < 330, Score { steps: core::array::from_fn(|k| (i * 7 + k as u32 * 13) as u16 & 0x3ff), heart: (i / 100 % 11) as u8 }, s);
            let mut out = [0; 256];
            b.render(&mut out);
            for v in out {
                worst = worst.max((v as i32 - last).abs() * 100 / PEAKS[7]);
                last = v as i32;
            }
        }
        println!("CLICK {worst}% of the loudest from one sample to the next");
        assert!(worst < 80);
    }

    #[test]
    fn silence_is_silent() {
        let mut b = Band::default();
        // Nobody alive.
        b.hear(true, Score::default(), Settings::default());
        assert!(play(&mut b, 3).iter().all(|v| *v == 0));
        // It rings out within a few seconds, and then there is nothing at all.
        b.hear(true, Score { steps: [7; STEPS], heart: 5 }, Settings { volume: 8, ..Settings::default() });
        play(&mut b, 3);
        assert!(!b.quiet());
        b.hear(false, Score::default(), Settings::default());
        play(&mut b, 6);
        assert!(b.quiet());
        assert!(play(&mut b, 1).iter().all(|v| v.abs() <= 1));
    }

    #[test]
    fn high_is_high_and_left_is_early() {
        let mut p = Picture::new(336, 412);
        // Top left, bottom right, and three heights in the middle, one of them faint.
        p.fill(area(3, 3, 9, 9), Ink::Dark);
        p.fill(area(330, 400, 6, 6), Ink::Dark);
        p.fill(area(170, 10, 10, 10), Ink::Dark);
        p.fill(area(170, 210, 10, 10), Ink::Dark);
        p.fill(area(170, 330, 3, 3), Ink::Dark);
        let s = Score::of(&p, 0, 1000);
        assert_eq!((s.steps[0], s.steps[15], s.steps[8]), (1 << 9, 1, 1 << 9 | 1 << 4));
        assert_eq!(s.steps.iter().filter(|s| **s != 0).count(), 3);
        // Below a list the same place is higher.
        assert!(Score::of(&p, 146, 1000).steps[8] > 1 << 4);
        // More cells, a higher heart.
        let hearts: Vec<u8> = [0, 1, 5, 100, 10_000, 1_000_000, u64::MAX].map(|n| Score::of(&p, 0, n).heart).to_vec();
        assert!(hearts.windows(2).all(|w| w[0] <= w[1]) && hearts[0] == 0 && hearts[6] == 10, "{hearts:?}");
        // Each dot belongs to one step, and to the right one.
        for x in 0..336 {
            let mut p = Picture::new(336, 412);
            p.fill(area(x, 50, 1, 1), Ink::Dark);
            let s = Score::of(&p, 0, 1);
            assert_eq!(s.steps.iter().position(|s| *s != 0), Some(x as usize * 16 / 336));
        }
    }

    /// The line on the screen is where the sound is, with and without a loudspeaker.
    #[test]
    fn the_line_keeps_time() {
        let s = Settings::default();
        let (mut a, mut b) = (Band::default(), Band::default());
        for band in [&mut a, &mut b] {
            band.hear(true, Score { steps: [1; STEPS], heart: 1 }, s);
            band.render(&mut [0; 32]);
        }
        for _ in 0..200 {
            play_ms(&mut a, 100);
            b.skip(100);
            assert!((a.heard(0) + STEPS - b.heard(0)) % STEPS <= 1 || (b.heard(0) + STEPS - a.heard(0)) % STEPS <= 1);
        }
        let now = a.heard(0);
        assert_eq!(a.heard(s.samples() * 3), (now + STEPS - 3) % STEPS);
    }

    fn play_ms(b: &mut Band, ms: u32) { b.render(&mut vec![0; (ms * RATE / 1000) as usize]) }
}
