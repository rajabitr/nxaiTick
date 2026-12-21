//! Synthetic series with one known pattern each: the pattern is the top candidate of its kind
//! at the default sensitivity, with the right label, and its geometry is within a tolerance
//! of the truth.

mod common;

use nxt_patterns::{detect, ALL, DEFAULT_SENSITIVITY};

/// Largest distance allowed between a found line end (or level, or swing anchor) and the
/// true one, in mean bar ranges (high − low). The largest seen over seeds 1–20 is 1.13.
const TOLERANCE: f64 = 1.5;

#[test]
fn every_synthetic_pattern_is_recovered() {
    let mut report = Vec::new();
    for seed in 1..=10 {
        for case in common::cases(seed) {
            let found = detect(&case.bars, 0..case.bars.len(), ALL, DEFAULT_SENSITIVITY);
            let top = found
                .iter()
                .find(|c| c.kind == case.kind)
                .unwrap_or_else(|| panic!("seed {seed} {}: nothing of its kind", case.name));
            assert_eq!(top.label, case.label, "seed {seed} {}", case.name);
            assert_eq!(top.tool, case.kind.tool());
            let err = common::error(&case, top).unwrap();
            assert!(
                err <= TOLERANCE,
                "seed {seed} {}: off by {err:.2} bar ranges: {:?}",
                case.name,
                top.anchors
            );
            // Lines cover at least half of the pattern and reach its last third (they may
            // reach back into the lead-in when it happens to stay between them).
            if let (Some(a), Some(b)) = (top.lines.first(), top.lines.last()) {
                let first = common::index_of(&case.bars, a[0].time).max(case.start);
                let last = common::index_of(&case.bars, b[1].time).min(case.end);
                let len = case.end - case.start;
                assert!(
                    last >= first + len / 2,
                    "seed {seed} {}: covers {first}..{last}",
                    case.name
                );
                assert!(
                    last + len / 3 >= case.end,
                    "seed {seed} {}: ends at {last}",
                    case.name
                );
            }
            report.push((case.name, top.score, err));
        }
    }
    for name in common::cases(1).iter().map(|c| c.name) {
        let of: Vec<_> = report.iter().filter(|r| r.0 == name).collect();
        let low = of.iter().map(|r| r.1).fold(f64::MAX, f64::min);
        let worst = of.iter().map(|r| r.2).fold(0.0, f64::max);
        println!("{name:<22} lowest score {low:.3}  largest error {worst:.2}");
    }
}

#[test]
fn anchors_match_each_tool() {
    for case in common::cases(3) {
        let found = detect(&case.bars, 0..case.bars.len(), ALL, DEFAULT_SENSITIVITY);
        for c in &found {
            let n = match c.tool {
                "trend_line" | "fib_retracement" => 2,
                "parallel_channel" => 3,
                "triangle_pattern" => 4,
                "horizontal_line" => 1,
                other => panic!("unknown tool {other}"),
            };
            assert_eq!(c.anchors.len(), n, "{}", c.tool);
            assert_eq!(c.tool, c.kind.tool());
            assert!(c.pivots.windows(2).all(|w| w[0] < w[1]), "pivots sorted");
            assert!((0.0..=1.0).contains(&c.score));
        }
    }
}
