//! The shared pieces: undo, long-run drift, and the registry's checks.

mod common;

use common::Rng;
use nxt_indicators::pieces::{Extreme, Extremum, MovingSum, MovingVariance, Ring};
use nxt_indicators::{ParamErrorCode, Registry, BUILTINS};

/// `a + b` as an exact pair.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let bb = s - a;
    (s, (a - (s - bb)) + (b - bb))
}

/// The sum of `xs` in double-double arithmetic: exact to about 1e-30 relative here.
fn exact_sum(xs: &[f64]) -> f64 {
    let (mut hi, mut lo) = (0.0, 0.0);
    for &x in xs {
        let (s, e) = two_sum(hi, x);
        hi = s;
        lo += e;
    }
    hi + lo
}

/// One million values: a random walk near 100 with a spike to 1e8 every 100,000 values and a
/// stretch of 50,000 values near 1e-7 in the middle.
fn long_series() -> Vec<f64> {
    let mut rng = Rng::new(1_000_000);
    let mut p = 100.0;
    (0..1_000_000)
        .map(|i| {
            p *= 1.0 + (rng.unit() - 0.5) * 0.01;
            if i % 100_000 == 50_000 {
                1e8
            } else if (500_000..550_000).contains(&i) {
                p * 1e-9
            } else {
                p
            }
        })
        .collect()
}

#[test]
fn moving_sum_does_not_drift_over_a_million_values() {
    let xs = long_series();
    let n = 20;
    let mut sum = MovingSum::new(n);
    let mut plain = 0.0;
    let (mut worst, mut worst_plain): (f64, f64) = (0.0, 0.0);
    for (i, &x) in xs.iter().enumerate() {
        sum.push(x);
        plain += x;
        if i >= n {
            plain -= xs[i - n];
        }
        if i + 1 >= n {
            let exact = exact_sum(&xs[i + 1 - n..=i]);
            worst = worst.max((sum.sum() - exact).abs() / exact);
            worst_plain = worst_plain.max((plain - exact).abs() / exact);
        }
    }
    println!("moving sum over 1,000,000 values: worst relative error {worst:.2e}; plain running sum {worst_plain:.2e}");
    assert!(worst <= 1e-14, "{worst:e}");
    // The plain running sum is what compensation protects against.
    assert!(worst_plain > 1e-3);
}

#[test]
fn moving_variance_does_not_drift_over_a_million_values() {
    let xs = long_series();
    let n = 20;
    let mut var = MovingVariance::new(n);
    let mut worst: f64 = 0.0;
    for (i, &x) in xs.iter().enumerate() {
        var.push(x);
        if i + 1 >= n {
            let w = &xs[i + 1 - n..=i];
            let mean = exact_sum(w) / n as f64;
            let d: Vec<f64> = w.iter().map(|x| (x - mean) * (x - mean)).collect();
            let sd = libm::sqrt(exact_sum(&d) / n as f64);
            let got = libm::sqrt(var.variance(0));
            // Relative to the window's mean: the scale of the bands built on it.
            worst = worst.max((got - sd).abs() / mean.abs());
            assert!((var.mean() - mean).abs() <= 4.0 * f64::EPSILON * mean.abs());
        }
    }
    println!(
        "moving standard deviation over 1,000,000 values: worst error {worst:.2e} of the mean"
    );
    assert!(worst <= 1e-12, "{worst:e}");
}

#[test]
fn flat_values_have_zero_variance() {
    let mut var = MovingVariance::new(5);
    for x in [3.0, 1.0, 7.0, 0.1, 0.1, 0.1, 0.1, 0.1] {
        var.push(x);
    }
    assert_eq!(var.variance(0), 0.0);
    assert_eq!(var.mean(), 0.1);
}

#[test]
fn extremum_matches_a_scan_with_undo() {
    let mut rng = Rng::new(3);
    for n in [1, 2, 5, 17] {
        let mut max = Extremum::new(Extreme::Max, n);
        let mut min = Extremum::new(Extreme::Min, n);
        let mut xs = Vec::new();
        for _ in 0..2_000 {
            // Few distinct values, so ties are common.
            let x = rng.below(7) as f64;
            // Push a wrong value first and undo it.
            max.push(-x);
            min.push(100.0 + x);
            max.undo();
            min.undo();
            max.push(x);
            min.push(x);
            xs.push(x);
            let w = &xs[xs.len().saturating_sub(n)..];
            if xs.len() >= n {
                assert_eq!(max.value(), w.iter().copied().fold(f64::MIN, f64::max));
                assert_eq!(min.value(), w.iter().copied().fold(f64::MAX, f64::min));
            } else {
                assert!(max.value().is_nan());
            }
        }
    }
}

#[test]
fn ring_undo_restores_the_dropped_value() {
    let mut ring = Ring::new(3);
    for x in [1.0, 2.0, 3.0] {
        ring.push(x);
    }
    assert_eq!(ring.push(4.0), Some(1.0));
    ring.undo();
    assert_eq!(ring.iter().collect::<Vec<f64>>(), [1.0, 2.0, 3.0]);
    assert_eq!(ring.push(5.0), Some(1.0));
    assert_eq!(ring.iter().collect::<Vec<f64>>(), [2.0, 3.0, 5.0]);
    assert_eq!(ring.get(0), 2.0);
}

#[test]
fn registry_lists_the_23_builtins_in_kind_order() {
    assert_eq!(BUILTINS.len(), 23);
    let names: Vec<&str> = BUILTINS.iter().map(|e| e.info.name).collect();
    assert_eq!(
        names,
        [
            "sma",
            "ema",
            "wma",
            "vwap",
            "bb",
            "ichimoku",
            "supertrend",
            "psar",
            "donchian",
            "keltner",
            "pivots",
            "vp",
            "volume",
            "rsi",
            "macd",
            "stoch",
            "atr",
            "adx",
            "cci",
            "obv",
            "mfi",
            "willr",
            "stochrsi"
        ]
    );
    for (i, e) in BUILTINS.iter().enumerate() {
        assert_eq!(e.info.kind, i as u32 + 1);
        let ind = (e.make)(&e.info.params.iter().map(|p| p.default).collect::<Vec<_>>()).unwrap();
        assert_eq!(ind.outputs(), e.info.outputs);
        assert_eq!(ind.placement(), e.info.placement);
        assert_eq!(ind.levels(), e.info.levels);
        assert_eq!(ind.fills(), e.info.fills);
        for p in e.info.params {
            assert!(
                p.min <= p.default && p.default <= p.max,
                "{} {}",
                e.info.name,
                p.name
            );
        }
    }
}

#[test]
fn registry_rejects_bad_parameters_with_clear_messages() {
    let r = Registry::new();
    let err = |kind: u32, p: &[f64]| r.create(kind, p).err().expect("rejected");

    let e = err(99, &[]);
    assert_eq!(e.code, ParamErrorCode::UnknownKind);
    assert_eq!(e.message, "no indicator has kind 99");

    let e = err(14, &[0.0]);
    assert_eq!(e.code, ParamErrorCode::OutOfRange);
    assert_eq!(e.param, Some(0));
    assert_eq!(
        e.message,
        "rsi: parameter 0 (length) is 0, but it must be between 1 and 10000"
    );

    let e = err(14, &[14.5]);
    assert_eq!(e.code, ParamErrorCode::NotInteger);
    assert_eq!(
        e.message,
        "rsi: parameter 0 (length) is 14.5, but it must be a whole number"
    );

    let e = err(1, &[f64::NAN]);
    assert_eq!(e.code, ParamErrorCode::NotFinite);

    let e = err(1, &[20.0, 0.0, 1.0]);
    assert_eq!(e.code, ParamErrorCode::TooMany);
    assert_eq!(e.message, "sma: 3 parameters given, but it takes at most 2");

    let e = err(14, &[14.0, 0.0, 3.0]);
    assert_eq!(
        e.message,
        "rsi: parameter 2 (smoothing) is 3, but it must be one of 0 (wilder), 1 (sma), 2 (ema)"
    );

    let e = err(15, &[26.0, 12.0]);
    assert_eq!(e.code, ParamErrorCode::Invalid);
    assert_eq!(e.message, "macd: fast must be less than slow");

    assert_eq!(err(8, &[0.5, 0.02, 0.2]).code, ParamErrorCode::Invalid);
    assert_eq!(err(5, &[1.0, 2.0, 0.0, 1.0]).code, ParamErrorCode::Invalid);

    assert!(r.create_named("nope", &[]).is_err());
    assert!(r.create_named("macd", &[]).is_ok());
}

#[test]
fn custom_indicators_register_above_the_reserved_kinds() {
    use nxt_indicators::{Entry, Info, RegisterError};
    static CUSTOM: Info = Info {
        kind: 2000,
        name: "my-sma",
        ..nxt_indicators::indicators::Sma::INFO
    };
    fn make(p: &[f64]) -> Result<Box<dyn nxt_indicators::Indicator>, nxt_indicators::ParamError> {
        Registry::new().create(1, p)
    }
    let mut r = Registry::new();
    assert_eq!(
        r.register(Entry {
            info: &nxt_indicators::indicators::Rsi::INFO,
            make
        }),
        Err(RegisterError::ReservedKind(14))
    );
    r.register(Entry {
        info: &CUSTOM,
        make,
    })
    .unwrap();
    assert_eq!(
        r.register(Entry {
            info: &CUSTOM,
            make
        }),
        Err(RegisterError::DuplicateKind(2000))
    );
    assert!(r.create_named("my-sma", &[3.0]).is_ok());
}
