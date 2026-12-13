// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! M423 Long Delay (DSP audit 2026-12-13, issue XTM.WBSps.ca#128; was DLY-60): stadium delay towers set in metres or
//! feet, the fractional alignment of two microphones, a programme delay up to 60 s with DUMP for a call-in show.
//!
//! The DLY-1K (Plugin-Core `inserts/src/delay.rs`) grown up: up to four taps, each 0 … 60 s and LEVEL (−60 dB = OFF …
//! +6 dB), summed; each tap read between the samples by a 3rd-order Lagrange interpolator (four samples, exact at whole
//! samples), so 0.5 sample is 0.5 sample. The ring is in memory, as long as the longest tap needs (the CLD keeps the
//! hours on disk; a minute fits in memory: 60 s × 48 kHz × 4 B = 11 MB a channel).
//!
//! Distance: the time as metres and feet at TEMP (°C): c = 343 · √((273.15 + T) / 293.15) m/s, the venues' 343 m/s
//! (`PLACE.STAGE.WBSps.ca/rust/venues/src/pan.rs` SOUND_MS) at 20 °C.
//!
//! DUMP (an action): every tap's delay drops by the shortest tap's at once, within the block (the shortest goes to 0:
//! what was held back is gone, the caller's words never aired); then the delay rebuilds, the read 2 % slower than the
//! write (DUMP_SPEED: 0.02 s more delay each second) until each tap is back at its time; the REBUILD lamp is lit till
//! then. A change of TIME outside a rebuild jumps, as the DLY-1K's.
//!
//! Settings: `insert`, `sel` (the tap the TIME / LEVEL keys work on, 1 … 4), `ms` and `level_db` (the selected tap's),
//! `ms1` … `ms4`, `level1_db` … `level4_db` (every tap's, for a save), `temp_c` (−20 … 50), `dump` (an action),
//! read only: `samples`, `metres`, `feet` (the selected tap's), `rebuild` (true while rebuilding).

use serde_json::{json, Map, Value};

/// The most taps. Why: the audit's "1 … 4 taps".
pub const TAPS: usize = 4;
/// The longest delay, ms. Why: the audit's "0 … 60 s" (a programme delay; the CLD does the hours).
pub const MAX_MS: f64 = 60_000.0;
/// A tap at or below this level is off, dB. Why: the LEVEL knob's bottom is OFF.
pub const OFF_DB: f64 = -60.0;
/// The highest tap level, dB.
pub const MAX_DB: f64 = 6.0;
/// The speed of sound at 20 °C, m/s. Why: the venues' SOUND_MS.
pub const SOUND_20C: f64 = 343.0;
/// The delay gained per second of a rebuild, s/s (the read 2 % slower than the write). Why: the audit's "rebuilds at
/// ≤ 2 % speed change".
pub const DUMP_SPEED: f64 = 0.02;
/// Feet in a metre.
const FT: f64 = 3.280_839_9;

/// Gives the speed of sound at `t` °C, m/s. Why: a delay tower's distance depends on the air's temperature.
pub fn sound_speed(t: f64) -> f64 {
    SOUND_20C * ((273.15 + t) / 293.15).sqrt()
}

/// Gives the four 3rd-order Lagrange weights for reading `mu` (0 … 3) samples after the first of four.
///
/// Why: the fractional read; at a whole `mu` one weight is 1 and the others 0 (exact).
pub fn lagrange(mu: f64) -> [f64; 4] {
    let mut h = [1.0f64; 4];
    for (k, hk) in h.iter_mut().enumerate() {
        for j in 0..4 {
            if j != k {
                *hk *= (mu - j as f64) / (k as f64 - j as f64);
            }
        }
    }
    h
}

/// One tap: its time (ms), level (dB), and its delay now in samples (below the time while it rebuilds).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tap {
    ms: f64,
    level_db: f64,
    now: f64,
}

/// The M423: the taps, the ring of every channel and the write count.
pub struct LongDelay {
    insert: bool,
    taps: [Tap; TAPS],
    sel: usize,
    temp_c: f64,
    rate: u32,
    rings: Vec<Vec<f32>>,
    mask: usize,
    /// Samples written so far (the ring's write place is w & mask).
    w: usize,
    /// DUMP pressed: done at the next block.
    dump: bool,
}

impl Default for LongDelay {
    fn default() -> Self {
        LongDelay::new()
    }
}

/// Reads a number in `lo … hi`. Why: every insert refuses a value out of its range.
fn num(k: &str, v: &Value, lo: f64, hi: f64) -> Result<f64, String> {
    let x = v.as_f64().ok_or_else(|| format!("{k} must be a number"))?;
    if !(lo..=hi).contains(&x) {
        return Err(format!("{k} {x} is outside {lo} … {hi}"));
    }
    Ok(x)
}
/// Reads a flag. Why: the keys are true / false.
fn flag(k: &str, v: &Value) -> Result<bool, String> {
    v.as_bool().ok_or_else(|| format!("{k} must be true or false"))
}

impl LongDelay {
    /// Tap 1 at 100 ms and 0 dB, the others OFF; 20 °C; IN. Why: the DLY-1K's default, one tap.
    pub fn new() -> LongDelay {
        let off = Tap { ms: 0.0, level_db: OFF_DB, now: 0.0 };
        LongDelay { insert: true, taps: [Tap { ms: 100.0, level_db: 0.0, now: -1.0 }, off, off, off], sel: 1, temp_c: 20.0, rate: 0, rings: Vec::new(), mask: 0, w: 0, dump: false }
    }

    /// Gives tap `i`'s time in samples at the rate now. Why: the target of its delay.
    fn target(&self, i: usize) -> f64 {
        self.taps[i].ms * self.rate as f64 / 1000.0
    }
    /// Gives whether tap `i` sounds. Why: tap 1 always reads (OFF: silence), the others only above OFF.
    fn on(&self, i: usize) -> bool {
        self.taps[i].level_db > OFF_DB
    }
    /// Gives true while a tap is below its time (after a DUMP). Why: the REBUILD lamp.
    pub fn rebuilding(&self) -> bool {
        self.rate > 0 && (0..TAPS).any(|i| self.on(i) && self.taps[i].now >= 0.0 && self.taps[i].now < self.target(i) - 1e-9)
    }

    /// Makes the rings long enough for the longest tap. Why: a minute of 64 channels is 737 MB: only what is used.
    fn size(&mut self, chans: usize) {
        let longest = (0..TAPS).filter(|&i| self.on(i)).map(|i| self.target(i)).fold(0.0, f64::max);
        let need = (longest.ceil() as usize + 4).next_power_of_two();
        if self.rings.len() != chans || need > self.mask + 1 {
            // Longer (or new channels): a new ring, silent (the history is lost; the time jumped anyway).
            let len = need.max(self.mask + 1).max(1024);
            self.rings = vec![vec![0.0; len]; chans];
            self.mask = len - 1;
        }
    }

    /// Runs one block: each channel written into its ring, then the taps read back between the samples and summed.
    ///
    /// Why: the Tap's rack worker and the browser's wasm call it for each block.
    pub fn process(&mut self, sample_rate: u32, chans: &mut [&mut [f32]]) {
        if sample_rate == 0 || chans.is_empty() {
            return;
        }
        if sample_rate != self.rate {
            self.rate = sample_rate;
            self.rings.clear();
            for i in 0..TAPS {
                self.taps[i].now = self.target(i);
            }
        }
        // A tap with no delay yet (new) or a TIME changed outside a rebuild: it jumps there; while rebuilding it may
        // only shorten.
        for i in 0..TAPS {
            let t = self.target(i);
            if self.taps[i].now < 0.0 { self.taps[i].now = t; }
            if self.taps[i].now > t { self.taps[i].now = t; }
        }
        if !self.rebuilding() {
            for i in 0..TAPS { self.taps[i].now = self.target(i); }
        }
        if self.dump {
            self.dump = false;
            let shortest = (0..TAPS).filter(|&i| self.on(i)).map(|i| self.taps[i].now).fold(f64::INFINITY, f64::min);
            if shortest.is_finite() {
                for i in 0..TAPS { self.taps[i].now = (self.taps[i].now - shortest).max(0.0); }
            }
        }
        self.size(chans.len());
        if !self.insert {
            // OUT: straight through, the ring still filled so IN comes back with its delay.
            for (c, ch) in chans.iter().enumerate() {
                for (k, &x) in ch.iter().enumerate() { self.rings[c][(self.w + k) & self.mask] = x; }
            }
            self.w += chans[0].len();
            return;
        }
        let gains: Vec<(usize, f64)> = (0..TAPS).filter(|&i| self.on(i) || i == 0).map(|i| (i, if self.on(i) { 10f64.powf(self.taps[i].level_db / 20.0) } else { 0.0 })).collect();
        let step = DUMP_SPEED;
        let frames = chans[0].len();
        let targets: Vec<f64> = (0..TAPS).map(|i| self.target(i)).collect();
        let mask = self.mask;
        for k in 0..frames {
            let wk = self.w + k;
            // the delays of this sample (a rebuild adds 2 % of a sample each sample)
            let mut reads = [(0usize, [0.0f64; 4], 0.0f64); TAPS];
            for (n, &(i, g)) in gains.iter().enumerate() {
                let d = self.taps[i].now;
                let base = if d >= 1.0 { d.floor() as usize - 1 } else { 0 };
                reads[n] = (base, lagrange(d - base as f64), g);
                if d < targets[i] { self.taps[i].now = (d + step).min(targets[i]); }
            }
            for (c, ch) in chans.iter_mut().enumerate() {
                let ring = &mut self.rings[c];
                ring[wk & mask] = ch[k];
                let mut y = 0.0f64;
                for &(base, h, g) in reads.iter().take(gains.len()) {
                    if g == 0.0 { continue; }
                    let at = wk.wrapping_sub(base);
                    let s = h[0] * ring[at & mask] as f64 + h[1] * ring[at.wrapping_sub(1) & mask] as f64
                        + h[2] * ring[at.wrapping_sub(2) & mask] as f64 + h[3] * ring[at.wrapping_sub(3) & mask] as f64;
                    y += g * s;
                }
                ch[k] = y as f32;
            }
        }
        self.w += frames;
    }

    /// Gives the settings. Why: the Tap's API, racks.json and the face.
    pub fn settings(&self) -> Value {
        let t = self.taps[self.sel - 1];
        let m = t.ms / 1000.0 * sound_speed(self.temp_c);
        let mut v = json!({
            "insert": self.insert, "sel": self.sel, "ms": t.ms, "level_db": t.level_db, "temp_c": self.temp_c, "dump": false,
            // before the first block (no rate yet) the samples are read at 48 kHz
            "samples": (t.ms * if self.rate > 0 { self.rate } else { 48_000 } as f64 / 1000.0 * 100.0).round() / 100.0,
            "metres": (m * 100.0).round() / 100.0, "feet": (m * FT * 10.0).round() / 10.0, "rebuild": self.rebuilding(),
        });
        for i in 0..TAPS {
            v[format!("ms{}", i + 1)] = json!(self.taps[i].ms);
            v[format!("level{}_db", i + 1)] = json!(self.taps[i].level_db);
        }
        v
    }

    /// Changes settings; all checked first (a bad value changes nothing). `sel` first, then every tap's own, then the
    /// selected tap's TIME / LEVEL. Why: a load sets the whole saved map at once.
    pub fn set(&mut self, c: &Map<String, Value>) -> Result<(), String> {
        let mut taps = self.taps;
        let (mut insert, mut sel, mut temp, mut dump) = (self.insert, self.sel, self.temp_c, false);
        if let Some(v) = c.get("sel") { sel = num("sel", v, 1.0, TAPS as f64)?.round() as usize; }
        for i in 0..TAPS {
            if let Some(v) = c.get(&format!("ms{}", i + 1)) { taps[i].ms = num("ms", v, 0.0, MAX_MS)?; }
            if let Some(v) = c.get(&format!("level{}_db", i + 1)) { taps[i].level_db = num("level_db", v, OFF_DB, MAX_DB)?; }
        }
        for (k, v) in c {
            match k.as_str() {
                "insert" => insert = flag(k, v)?,
                "ms" => taps[sel - 1].ms = num(k, v, 0.0, MAX_MS)?,
                "level_db" => taps[sel - 1].level_db = num(k, v, OFF_DB, MAX_DB)?,
                "temp_c" => temp = num(k, v, -20.0, 50.0)?,
                "dump" => dump = flag(k, v)?,
                "sel" | "samples" | "metres" | "feet" | "rebuild" => {}
                _ if k.starts_with("ms") || k.starts_with("level") => {}
                _ => return Err(format!("M423 has no control '{k}'")),
            }
        }
        self.taps = taps;
        self.insert = insert;
        self.sel = sel;
        self.temp_c = temp;
        if dump { self.dump = true; }
        Ok(())
    }

    /// Gives the meters. Why: IN and REBUILD lamps, each tap's delay now in samples.
    pub fn meters(&self) -> Value {
        json!({"lamp": self.insert, "rebuild": self.rebuilding() || self.dump,
               "now": (0..TAPS).map(|i| (self.taps[i].now.max(0.0) * 100.0).round() / 100.0).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn set(d: &mut LongDelay, v: Value) {
        d.set(v.as_object().unwrap()).unwrap();
    }
    /// Runs `x` (mono) through in blocks of `block`; gives the output.
    fn run(d: &mut LongDelay, x: &[f32], block: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(x.len());
        for b in x.chunks(block) {
            let mut v = b.to_vec();
            d.process(RATE, &mut [&mut v]);
            out.extend(v);
        }
        out
    }
    fn impulse(n: usize) -> Vec<f32> {
        let mut x = vec![0.0; n];
        x[0] = 1.0;
        x
    }

    #[test]
    fn lagrange_weights_are_the_analytic_ones() {
        // Golden (3rd-order Lagrange, Laakso et al. 1996): half a sample after the second of four (mu 1.5) the
        // symmetric −1/16, 9/16, 9/16, −1/16; at mu 0.5: 5/16, 15/16, −5/16, 1/16; whole mu: exact.
        let close = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
        assert!(close(lagrange(1.5), [-0.0625, 0.5625, 0.5625, -0.0625]));
        assert!(close(lagrange(0.5), [0.3125, 0.9375, -0.3125, 0.0625]));
        assert!(close(lagrange(2.0), [0.0, 0.0, 1.0, 0.0]));
        for mu in [0.0, 0.3, 1.25, 2.7] {
            assert!((lagrange(mu).iter().sum::<f64>() - 1.0).abs() < 1e-12, "DC gain 1 at {mu}");
        }
    }

    #[test]
    fn a_half_sample_delay_matches_the_analytic_response() {
        // 0.5 sample (0.5 / 48 ms): the impulse response is the Lagrange weights at mu 0.5; its phase delay at 1 kHz is
        // 0.5 sample within 0.1 %, its gain there within 0.001 dB of 1 (the ideal e^(−jω·0.5)).
        let mut d = LongDelay::new();
        set(&mut d, json!({"ms": 0.5 / 48.0}));
        let y = run(&mut d, &impulse(64), 64);
        let want = lagrange(0.5);
        for k in 0..4 { assert!((y[k] as f64 - want[k]).abs() < 1e-6, "h[{k}] {} vs {}", y[k], want[k]); }
        assert!(y[4..].iter().all(|&v| v == 0.0));
        let w = 2.0 * std::f64::consts::PI * 1000.0 / RATE as f64;
        let (re, im) = (0..4).fold((0.0, 0.0), |(r, i), k| (r + y[k] as f64 * (w * k as f64).cos(), i - y[k] as f64 * (w * k as f64).sin()));
        let phase_delay = -im.atan2(re) / w;
        assert!((phase_delay - 0.5).abs() < 0.0005, "phase delay {phase_delay}");
        assert!((20.0 * (re * re + im * im).sqrt().log10()).abs() < 0.001);
        // 1.5 samples, the symmetric case: the impulse is the four weights starting one sample late.
        let mut d2 = LongDelay::new();
        set(&mut d2, json!({"ms": 1.5 / 48.0}));
        let y = run(&mut d2, &impulse(16), 16);
        assert!((y[0] as f64 + 0.0625).abs() < 1e-6 && (y[1] as f64 - 0.5625).abs() < 1e-6 && (y[2] as f64 - 0.5625).abs() < 1e-6);
    }

    #[test]
    fn whole_samples_and_long_times_are_exact() {
        // 10 ms at 48 kHz: the impulse at sample 480 exactly; 60 s: at sample 2 880 000.
        let mut d = LongDelay::new();
        set(&mut d, json!({"ms": 10.0}));
        let y = run(&mut d, &impulse(1024), 128);
        assert_eq!(y.iter().position(|&v| v != 0.0), Some(480));
        assert_eq!(y[480], 1.0);
        let mut d = LongDelay::new();
        set(&mut d, json!({"ms": MAX_MS}));
        let y = run(&mut d, &impulse(2_880_100), 4096);
        assert_eq!(y.iter().position(|&v| v != 0.0), Some(2_880_000));
    }

    #[test]
    fn four_taps_sum_at_their_levels() {
        let mut d = LongDelay::new();
        set(&mut d, json!({"ms1": 1.0, "level1_db": 0.0, "ms2": 2.0, "level2_db": -6.0, "ms3": 3.0, "level3_db": OFF_DB, "ms4": 4.0, "level4_db": 6.0}));
        let y = run(&mut d, &impulse(400), 100);
        assert_eq!(y[48], 1.0);
        assert!((y[96] as f64 - 10f64.powf(-6.0 / 20.0)).abs() < 1e-6);
        assert_eq!(y[144], 0.0);
        assert!((y[192] as f64 - 10f64.powf(6.0 / 20.0)).abs() < 1e-5);
        assert_eq!(y.iter().filter(|&&v| v != 0.0).count(), 3);
    }

    #[test]
    fn dump_removes_the_delay_within_one_block_and_rebuilds_at_2_percent() {
        // Golden: 2 s of delay on a ramp signal; DUMP: the very next block is the input itself (0 delay); after 1 s of
        // rebuild the delay is 0.02 s (960 samples), the REBUILD lamp lit; 100 s later it is back at 2 s, lamp out.
        let mut d = LongDelay::new();
        set(&mut d, json!({"ms": 2000.0}));
        let x: Vec<f32> = (0..3 * RATE as usize).map(|i| (i % 1000) as f32 / 1000.0).collect();
        run(&mut d, &x, 256);
        set(&mut d, json!({"dump": true}));
        let blk: Vec<f32> = (0..256).map(|i| 0.25 + i as f32 / 1000.0).collect();
        let y = run(&mut d, &blk, 256);
        assert!((y[0] - blk[0]).abs() < 1e-6, "the first sample after DUMP is live: {} vs {}", y[0], blk[0]);
        assert!(d.rebuilding());
        assert_eq!(d.meters()["rebuild"], json!(true));
        run(&mut d, &vec![0.0; RATE as usize - 256], 256);
        let now = d.meters()["now"][0].as_f64().unwrap();
        assert!((now - 0.02 * RATE as f64).abs() < 1.0, "after 1 s: {now} samples");
        run(&mut d, &vec![0.0; 100 * RATE as usize], 4096);
        assert!(!d.rebuilding());
        assert_eq!(d.meters()["now"][0], json!(2.0 * RATE as f64));
    }

    #[test]
    fn distance_at_a_temperature() {
        let mut d = LongDelay::new();
        set(&mut d, json!({"ms": 100.0}));
        assert_eq!(d.settings()["metres"], json!(34.3));
        set(&mut d, json!({"temp_c": 0.0}));
        let m = d.settings()["metres"].as_f64().unwrap();
        assert!((m - 33.11).abs() < 0.01, "0 °C: {m}");
        assert_eq!(d.settings()["feet"], json!(((m * FT) * 10.0).round() / 10.0));
    }

    #[test]
    fn settings_round_trip_and_bad_values_change_nothing() {
        let mut a = LongDelay::new();
        set(&mut a, json!({"sel": 3, "ms": 1234.5, "level_db": -3.0}));
        set(&mut a, json!({"sel": 2, "temp_c": 30.0}));
        let s = a.settings();
        let mut b = LongDelay::new();
        b.set(s.as_object().unwrap()).unwrap();
        assert_eq!(b.settings(), s);
        assert!(b.set(json!({"ms": 60001.0}).as_object().unwrap()).is_err());
        assert!(b.set(json!({"sel": 5}).as_object().unwrap()).is_err());
        assert_eq!(b.settings(), s);
    }

    #[test]
    fn out_is_straight_through() {
        let mut d = LongDelay::new();
        set(&mut d, json!({"insert": false}));
        let x: Vec<f32> = (0..500).map(|i| (i as f32 * 0.1).sin()).collect();
        assert_eq!(run(&mut d, &x, 100), x);
    }
}
