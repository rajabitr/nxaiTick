//! Property tests: replacing the last bar any number of times and then moving on gives the
//! same outputs, bit for bit, as feeding only the final bars. `reset` gives a new indicator.

mod common;

use common::{cases, fixed_series, make, random_series, run, Rng};
use nxt_indicators::{Bar, Indicator, UpdateKind};

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

/// A different version of `bar`, as a live candle might pass through: new prices and
/// volume, and now and then another time.
fn version(rng: &mut Rng, bar: &Bar) -> Bar {
    let f = |x: f64, rng: &mut Rng| x * (1.0 + (rng.unit() - 0.5) * 0.05);
    let (a, b) = (f(bar.open, rng), f(bar.close, rng));
    Bar {
        time: if rng.below(10) == 0 {
            bar.time + rng.below(5) as i64 * 86_400_000
        } else {
            bar.time
        },
        open: a,
        high: a.max(b) * (1.0 + rng.unit() * 0.01),
        low: a.min(b) * (1.0 - rng.unit() * 0.01),
        close: b,
        volume: rng.unit() * 300.0,
    }
}

/// Feeds `bars`, each preceded by up to four other versions of it, and checks that the
/// outputs after each final version equal `want`.
fn check_interleaved(
    ind: &mut dyn Indicator,
    bars: &[Bar],
    want: &[Vec<f64>],
    rng: &mut Rng,
    label: &str,
) {
    for (t, bar) in bars.iter().enumerate() {
        let versions = rng.below(5);
        // The very first call may be a ReplaceLast; it must act as New.
        let mut kind = if t == 0 && rng.below(2) == 0 {
            UpdateKind::ReplaceLast
        } else {
            UpdateKind::New
        };
        for _ in 0..versions {
            let v = version(rng, bar);
            ind.update(&v, kind);
            kind = UpdateKind::ReplaceLast;
        }
        let got = ind.update(bar, kind).to_vec();
        assert!(
            same(&got, &want[t]),
            "{label}: bar {t} after {versions} versions: got {got:?}, want {:?}",
            want[t]
        );
    }
}

#[test]
fn replace_last_then_new_equals_the_final_bars() {
    let mut rng = Rng::new(42);
    for round in 0..12 {
        let len = 150 + rng.below(250) as usize;
        let bars = random_series(&mut rng, len);
        for (kind, params) in cases() {
            let want = run(make(kind, &params).as_mut(), &bars);
            let label = format!("round {round} kind {kind} {params:?}");
            check_interleaved(make(kind, &params).as_mut(), &bars, &want, &mut rng, &label);
        }
    }
}

#[test]
fn replace_last_on_the_fixed_series() {
    let bars = fixed_series();
    let mut rng = Rng::new(7);
    for (kind, params) in cases() {
        let want = run(make(kind, &params).as_mut(), &bars);
        let label = format!("fixed kind {kind} {params:?}");
        check_interleaved(make(kind, &params).as_mut(), &bars, &want, &mut rng, &label);
    }
}

#[test]
fn reset_gives_a_new_indicator() {
    let bars = fixed_series();
    let mut rng = Rng::new(9);
    let other = random_series(&mut rng, 500);
    for (kind, params) in cases() {
        let want = run(make(kind, &params).as_mut(), &bars);
        let mut ind = make(kind, &params);
        run(ind.as_mut(), &other);
        ind.update(&other[0], UpdateKind::ReplaceLast);
        ind.reset();
        let got = run(ind.as_mut(), &bars);
        for t in 0..bars.len() {
            assert!(
                same(&got[t], &want[t]),
                "kind {kind} {params:?}: bar {t} after reset"
            );
        }
    }
}

/// A snapshot taken at any bar, fed the bars that follow, gives the same outputs as the
/// indicator it was taken from, including after the snapshot's own last bar is replaced:
/// what replay's checkpoints rely on. Every built-in indicator gives one, and a profile's
/// rows are copied too.
#[test]
fn a_snapshot_continues_exactly_as_the_original() {
    let mut rng = Rng::new(21);
    for round in 0..6 {
        let len = 120 + rng.below(200) as usize;
        let bars = random_series(&mut rng, len);
        for (kind, params) in cases() {
            let want = run(make(kind, &params).as_mut(), &bars);
            let at = rng.below(len as u64) as usize;
            let mut original = make(kind, &params);
            run(original.as_mut(), &bars[..at]);
            let mut copy = original
                .snapshot()
                .unwrap_or_else(|| panic!("kind {kind} gives a snapshot"));
            // The original moves on and is changed; the copy does not see it.
            run(original.as_mut(), &bars[at..]);
            original.reset();
            for t in at..len {
                let got = copy.update(&bars[t], UpdateKind::New).to_vec();
                assert!(
                    same(&got, &want[t]),
                    "round {round} kind {kind} {params:?}: bar {t} after a snapshot at {at}"
                );
            }
            let profile = |ind: &dyn Indicator| {
                ind.profile()
                    .map(|p| (p.start, p.low.to_bits(), p.volume.to_vec(), p.poc))
            };
            let mut fresh = make(kind, &params);
            run(fresh.as_mut(), &bars);
            assert_eq!(
                profile(copy.as_ref()),
                profile(fresh.as_ref()),
                "kind {kind}"
            );
        }
    }
}
