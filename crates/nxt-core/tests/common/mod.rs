//! Helpers shared by the integration tests: a small deterministic random generator and
//! bar builders. No test depends on the generator's exact sequence, only on its being the
//! same on every run.
#![allow(dead_code)]

use nxt_core::Bar;

/// SplitMix64: a fixed, well-mixed sequence from a seed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..n`. `n` must not be zero.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    /// Uniform integer in `lo..=hi`.
    pub fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }

    /// Uniform float in `0.0..1.0`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform float in `lo..hi`.
    pub fn float(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    pub fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }
}

/// A bar with plausible prices around `base`.
pub fn bar_at(rng: &mut Rng, time: i64, base: f64) -> Bar {
    let open = base + rng.float(-5.0, 5.0);
    let close = base + rng.float(-5.0, 5.0);
    Bar {
        time,
        open,
        high: open.max(close) + rng.float(0.0, 4.0),
        low: open.min(close) - rng.float(0.0, 4.0),
        close,
        volume: rng.float(0.0, 5_000.0),
    }
}

/// `count` bars starting at `start`, exactly `interval` apart.
pub fn regular_bars(rng: &mut Rng, count: usize, start: i64, interval: i64) -> Vec<Bar> {
    let mut base = 1_000.0;
    (0..count)
        .map(|i| {
            base += rng.float(-3.0, 3.0);
            bar_at(rng, start + i as i64 * interval, base)
        })
        .collect()
}

/// `count` bars with strictly increasing times: mostly `interval` apart, sometimes with a
/// gap of several intervals or an irregular offset.
pub fn gappy_bars(rng: &mut Rng, count: usize, start: i64, interval: i64) -> Vec<Bar> {
    let mut time = start;
    let mut base = 1_000.0;
    (0..count)
        .map(|_| {
            let bar = bar_at(rng, time, base);
            base += rng.float(-3.0, 3.0);
            time += if rng.chance(0.1) {
                interval * rng.int(2, 60)
            } else if rng.chance(0.05) {
                rng.int(1, interval)
            } else {
                interval
            };
            bar
        })
        .collect()
}

/// A bar with the given time and every other field set to `value`.
pub fn flat_bar(time: i64, value: f64) -> Bar {
    Bar {
        time,
        open: value,
        high: value,
        low: value,
        close: value,
        volume: value,
    }
}
