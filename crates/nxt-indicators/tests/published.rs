//! Small examples worked by hand.
//!
//! No published worked example is checked here: none could be verified against its source
//! document in this environment, and numbers from memory are not a source. (A recalled
//! copy of a well-known 14-day RSI table came out 0.03 to 0.07 off, which points to a
//! misremembered close, so it was left out.)

use nxt_indicators::indicators::{PivotKind, Pivots};
use nxt_indicators::{Bar, Registry, UpdateKind};

fn bar(close: f64) -> Bar {
    Bar {
        time: 0,
        open: close,
        high: close,
        low: close,
        close,
        volume: 0.0,
    }
}

/// Pivot points worked by hand for a period with high 110, low 100, close 105 (no published
/// source): classic P 105, R1 110, S1 100, R2 115, S2 95, R3 120, S3 90.
#[test]
fn pivot_formulas_worked_by_hand() {
    let nan = f64::NAN;
    let close_eq = |got: [f64; 9], want: [f64; 9]| {
        for (g, w) in got.iter().zip(&want) {
            assert!(
                (g.is_nan() && w.is_nan()) || (g - w).abs() < 1e-12,
                "{got:?} != {want:?}"
            );
        }
    };
    close_eq(
        Pivots::compute(PivotKind::Classic, 110.0, 100.0, 105.0),
        [105.0, 110.0, 115.0, 120.0, nan, 100.0, 95.0, 90.0, nan],
    );
    close_eq(
        Pivots::compute(PivotKind::Fibonacci, 110.0, 100.0, 105.0),
        [105.0, 108.82, 111.18, 115.0, nan, 101.18, 98.82, 95.0, nan],
    );
    close_eq(
        Pivots::compute(PivotKind::Camarilla, 110.0, 100.0, 105.0),
        [
            105.0,
            105.0 + 11.0 / 12.0,
            105.0 + 11.0 / 6.0,
            107.75,
            110.5,
            105.0 - 11.0 / 12.0,
            105.0 - 11.0 / 6.0,
            102.25,
            99.5,
        ],
    );
    // Woodie: P = (110 + 100 + 2·105)/4 = 105, so the levels equal the classic ones here.
    close_eq(
        Pivots::compute(PivotKind::Woodie, 110.0, 100.0, 105.0),
        [105.0, 110.0, 115.0, 120.0, nan, 100.0, 95.0, 90.0, nan],
    );
}

/// A three-bar SMA, EMA and WMA worked by hand: closes 1, 2, 3, 4.
#[test]
fn moving_averages_worked_by_hand() {
    let registry = Registry::new();
    let mut sma = registry.create_named("sma", &[3.0]).unwrap();
    let mut ema = registry.create_named("ema", &[3.0]).unwrap();
    let mut wma = registry.create_named("wma", &[3.0]).unwrap();
    let mut last = [0.0; 3];
    for c in [1.0, 2.0, 3.0, 4.0] {
        last = [
            sma.update(&bar(c), UpdateKind::New)[0],
            ema.update(&bar(c), UpdateKind::New)[0],
            wma.update(&bar(c), UpdateKind::New)[0],
        ];
        if c == 3.0 {
            // SMA seed 2; WMA (1·1 + 2·2 + 3·3)/6.
            assert_eq!(last, [2.0, 2.0, 14.0 / 6.0]);
        }
    }
    // EMA: α = 0.5, 2 + 0.5·(4 − 2) = 3. WMA: (2 + 6 + 12)/6.
    assert_eq!(last, [3.0, 3.0, 20.0 / 6.0]);
}

/// Stochastic RSI and the RSI moving average worked by hand, with `rsi_length` 1: Wilder's
/// smoothing over one change has `α = 1`, so the RSI is 100 after a rise, 0 after a fall and
/// 50 after no change.
#[test]
fn stochastic_rsi_and_rsi_average_worked_by_hand() {
    let registry = Registry::new();
    let run = |name: &str, params: &[f64], closes: &[f64]| -> Vec<Vec<f64>> {
        let mut ind = registry.create_named(name, params).unwrap();
        closes
            .iter()
            .map(|&c| ind.update(&bar(c), UpdateKind::New).to_vec())
            .collect()
    };
    let nan = f64::NAN;
    let same = |got: &[Vec<f64>], want: &[[f64; 2]]| {
        for (g, w) in got.iter().zip(want) {
            for (a, b) in g.iter().zip(w) {
                assert!((a.is_nan() && b.is_nan()) || a == b, "{got:?} != {want:?}");
            }
        }
    };
    // Closes 1, 2, 1, 3: RSI nan, 100, 0, 100. Over two RSI values (k_smooth 1, d_length 1):
    // [100, 0] puts the RSI at the bottom, 0; [0, 100] puts it at the top, 100.
    let got = run("stochrsi", &[1.0, 1.0, 1.0, 2.0], &[1.0, 2.0, 1.0, 3.0]);
    same(&got, &[[nan, nan], [nan, nan], [0.0, 0.0], [100.0, 100.0]]);
    // Closes rising every bar: the RSI stays 100, a zero range, which gives 50.
    let got = run("stochrsi", &[1.0, 1.0, 1.0, 2.0], &[1.0, 2.0, 3.0, 4.0]);
    same(&got, &[[nan, nan], [nan, nan], [50.0, 50.0], [50.0, 50.0]]);
    // %K averages two raw values and %D two values of %K: raw nan, nan, 0, 100, 0, 100 for
    // closes 1, 2, 1, 3, 1, 3; %K nan, nan, nan, 50, 50, 50; %D nan, nan, nan, nan, 50, 50.
    let got = run(
        "stochrsi",
        &[2.0, 2.0, 1.0, 2.0],
        &[1.0, 2.0, 1.0, 3.0, 1.0, 3.0],
    );
    same(
        &got,
        &[
            [nan, nan],
            [nan, nan],
            [nan, nan],
            [50.0, nan],
            [50.0, 50.0],
            [50.0, 50.0],
        ],
    );
    // The RSI average: RSI nan, 100, 0, 100, 0 with an SMA of 2: nan, nan, 50, 50, 50.
    // The average is off (and `NaN`) while `ma` is `none`.
    let closes = [1.0, 2.0, 1.0, 3.0, 1.0];
    let got = run("rsi", &[1.0, 0.0, 0.0, 1.0, 2.0], &closes);
    same(
        &got,
        &[
            [nan, nan],
            [100.0, nan],
            [0.0, 50.0],
            [100.0, 50.0],
            [0.0, 50.0],
        ],
    );
    let got = run("rsi", &[1.0], &closes);
    same(
        &got,
        &[
            [nan, nan],
            [100.0, nan],
            [0.0, nan],
            [100.0, nan],
            [0.0, nan],
        ],
    );
}

/// An optional output is declared after the fixed ones, names a parameter that exists, and
/// is off at that parameter's default only where the indicator says so.
#[test]
fn optional_outputs_are_declared_consistently() {
    use nxt_indicators::BUILTINS;
    let mut seen = 0;
    for entry in BUILTINS {
        let info = entry.info;
        let fixed = info.fixed_outputs();
        assert!(
            info.outputs[fixed..].iter().all(|o| o.when.is_some()),
            "{}: an optional output comes before a fixed one",
            info.name
        );
        for output in info.outputs {
            let Some(when) = output.when else { continue };
            seen += 1;
            assert!(when.param < info.params.len(), "{}", info.name);
            assert!(when.only.iter().all(|&p| p < info.params.len()));
            assert!(info.fills.iter().all(|f| f.a < fixed && f.b < fixed));
        }
    }
    // RSI is the only built-in with one, and it is off by default.
    assert_eq!(seen, 1);
    let rsi = Registry::new().find_named("rsi").unwrap().info;
    let defaults: Vec<f64> = rsi.params.iter().map(|p| p.default).collect();
    assert!(rsi.outputs[0].is_on(&defaults));
    assert!(!rsi.outputs[1].is_on(&defaults));
    let mut with_ma = defaults;
    with_ma[3] = 1.0;
    assert!(rsi.outputs[1].is_on(&with_ma));
    assert_eq!(rsi.fixed_outputs(), 1);
}
