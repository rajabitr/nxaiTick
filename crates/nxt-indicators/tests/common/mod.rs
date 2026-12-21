//! Test data shared by the integration tests.
#![allow(dead_code)]

use nxt_indicators::{Bar, Indicator, Registry, UpdateKind};

/// A small, fixed pseudo-random generator (SplitMix64), so every run sees the same data.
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

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `0..n`.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

pub const HOUR: i64 = 3_600_000;
pub const DAY: i64 = 24 * HOUR;

/// Monday 2026-01-05 00:00 UTC.
pub const START: i64 = 1_767_571_200_000;

/// Bars in [`fixed_series`].
pub const FIXED_LEN: usize = 2_400;

/// The fixed test series: 2,400 hourly bars from Monday 2026-01-05 with
///
/// - time gaps: 2 days at bar 500, 9 days at bar 1000, 35 days at bar 1500 (a whole
///   calendar month has no bar);
/// - a price spike: the close of bar 300 is 20 times the price, and its volume 1,000,000;
/// - a flat stretch: bars 600 to 699 have open = high = low = close, and every seventh has
///   no volume;
/// - a price gap: bar 900 opens 25% above the previous close;
/// - tiny prices: bars 1200 to 1699 are scaled by 1e-9, so prices are near 1e-7.
pub fn fixed_series() -> Vec<Bar> {
    let mut rng = Rng::new(0x5EED_2026);
    let mut bars = Vec::with_capacity(FIXED_LEN);
    let mut time = START;
    let mut price = 100.0;
    for i in 0..FIXED_LEN {
        match i {
            500 => time += 2 * DAY,
            1000 => time += 9 * DAY,
            1500 => time += 35 * DAY,
            _ => {}
        }
        let scale = if (1200..1700).contains(&i) { 1e-9 } else { 1.0 };
        let mut open = price;
        if i == 900 {
            open = price * 1.25;
        }
        let (o, h, l, c, v);
        if (600..700).contains(&i) {
            o = open;
            h = open;
            l = open;
            c = open;
            v = if i % 7 == 0 { 0.0 } else { rng.unit() * 1000.0 };
        } else {
            let r = (rng.unit() - 0.5) * 0.02;
            let mut close = open * (1.0 + r);
            if i == 300 {
                close = open * 20.0;
            }
            o = open;
            c = close;
            h = o.max(c) * (1.0 + rng.unit() * 0.005);
            l = o.min(c) * (1.0 - rng.unit() * 0.005);
            v = if i == 300 {
                1_000_000.0
            } else {
                rng.unit() * 1000.0
            };
        }
        bars.push(Bar {
            time,
            open: o * scale,
            high: h * scale,
            low: l * scale,
            close: c * scale,
            volume: v,
        });
        // The spike does not carry into the next bar.
        price = if i == 300 { o } else { c };
        time += HOUR;
    }
    bars
}

/// A random series of `len` bars for property tests: a random walk with occasional flat
/// bars, gaps of hours to days, and zero volume.
pub fn random_series(rng: &mut Rng, len: usize) -> Vec<Bar> {
    let mut time = START;
    let mut price = 1.0 + rng.unit() * 1000.0;
    (0..len)
        .map(|_| {
            time += HOUR
                * (1 + if rng.below(10) == 0 {
                    rng.below(72) as i64
                } else {
                    0
                });
            let open = price;
            let flat = rng.below(8) == 0;
            let close = if flat {
                open
            } else {
                open * (1.0 + (rng.unit() - 0.5) * 0.04)
            };
            let (high, low) = if flat {
                (open, open)
            } else {
                (
                    open.max(close) * (1.0 + rng.unit() * 0.01),
                    open.min(close) * (1.0 - rng.unit() * 0.01),
                )
            };
            price = close;
            Bar {
                time,
                open,
                high,
                low,
                close,
                volume: if rng.below(6) == 0 {
                    0.0
                } else {
                    rng.unit() * 500.0
                },
            }
        })
        .collect()
}

/// Every built-in kind with the parameter sets the tests run: defaults, plus each variant
/// parameter and some short lengths.
pub fn cases() -> Vec<(u32, Vec<f64>)> {
    let mut cases = vec![
        (1, vec![]),
        (1, vec![5.0, 5.0]),
        (2, vec![]),
        (2, vec![10.0, 0.0, 1.0]),
        (3, vec![]),
        (3, vec![7.0, 4.0]),
        (4, vec![0.0]),
        (4, vec![1.0]),
        (4, vec![2.0]),
        (4, vec![3.0, 6.0]),
        (5, vec![]),
        (5, vec![10.0, 2.5, 0.0, 1.0]),
        (6, vec![]),
        (6, vec![5.0, 12.0, 30.0, 10.0]),
        (7, vec![]),
        (7, vec![7.0, 2.0, 1.0]),
        (7, vec![7.0, 2.0, 2.0]),
        (8, vec![]),
        (8, vec![0.01, 0.01, 0.1]),
        (9, vec![]),
        (10, vec![]),
        (10, vec![10.0, 1.5, 14.0, 1.0]),
        (12, vec![]),
        (12, vec![10.0, 60.0, 0.0]),
        (12, vec![50.0, 70.0, 2.0]),
        (13, vec![]),
        (14, vec![]),
        (14, vec![9.0, 0.0, 1.0]),
        (14, vec![9.0, 5.0, 2.0]),
        (14, vec![9.0, 0.0, 0.0, 1.0, 5.0]),
        (14, vec![14.0, 0.0, 0.0, 2.0]),
        (14, vec![9.0, 5.0, 2.0, 3.0, 7.0]),
        (14, vec![1.0, 0.0, 1.0, 1.0, 1.0]),
        (15, vec![]),
        (15, vec![5.0, 13.0, 4.0, 0.0, 1.0]),
        (16, vec![]),
        (16, vec![9.0, 3.0, 3.0]),
        (17, vec![]),
        (17, vec![10.0, 1.0]),
        (17, vec![10.0, 2.0]),
        (18, vec![]),
        (18, vec![7.0, 10.0]),
        (19, vec![]),
        (20, vec![]),
        (21, vec![]),
        (22, vec![]),
        (23, vec![]),
        (23, vec![1.0, 1.0, 1.0, 1.0]),
        (23, vec![5.0, 2.0, 10.0, 7.0, 5.0]),
        (23, vec![3.0, 3.0, 2.0, 3.0, 1.0]),
    ];
    for kind in 0..4 {
        for period in 0..3 {
            cases.push((11, vec![kind as f64, period as f64]));
        }
    }
    cases
}

/// Feeds `bars` as new bars and returns every output row.
pub fn run(ind: &mut dyn Indicator, bars: &[Bar]) -> Vec<Vec<f64>> {
    bars.iter()
        .map(|b| ind.update(b, UpdateKind::New).to_vec())
        .collect()
}

/// Makes an indicator through the registry.
pub fn make(kind: u32, params: &[f64]) -> Box<dyn Indicator> {
    Registry::new()
        .create(kind, params)
        .unwrap_or_else(|e| panic!("kind {kind} {params:?}: {e}"))
}

/// FNV-1a over the bits of every output of every case in [`cases`] on [`fixed_series`],
/// plus the final volume-profile rows. The determinism test and the WebAssembly harness
/// both compute it.
pub fn hash_all() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut eat = |x: f64| {
        for byte in x.to_bits().to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    let bars = fixed_series();
    for (kind, params) in cases() {
        let mut ind = make(kind, &params);
        for bar in &bars {
            for &x in ind.update(bar, UpdateKind::New) {
                eat(x);
            }
        }
        if let Some(p) = ind.profile() {
            p.volume.iter().chain(p.up_volume).for_each(|&x| eat(x));
        }
    }
    h
}
