//! Prints score distributions on noise and the synthetic cases, to calibrate the scores.
//!
//! Run: `cargo run --release -p nxt-patterns --example calibrate`
//!
//! - no variable: the best score per kind on 100 random walks, and the top candidate of each
//!   synthetic case for seeds 1–3; `SHOW=1` also lists the noise candidates above 0.5;
//! - `REC=1`: recovery over seeds 1–20 (lowest score, largest geometry error);
//! - `STAB=1`: the stability measure on the synthetic cases and the fixtures.

#[path = "../tests/common/mod.rs"]
mod common;

use nxt_patterns::{detect_with, Kind, Params, ALL};

fn main() {
    if std::env::var("REC").is_ok() {
        for case in common::cases(1).iter().map(|c| c.name) {
            let mut errs = Vec::new();
            let mut low = f64::MAX;
            let mut fails = Vec::new();
            for seed in 1..=20u64 {
                let case = common::cases(seed)
                    .into_iter()
                    .find(|c| c.name == case)
                    .unwrap();
                let p0 = Params {
                    min_score: 0.0,
                    ..Params::default()
                };
                let found = detect_with(&case.bars, 0..case.bars.len(), ALL, &p0);
                if let Some(c) = found.iter().find(|c| c.kind == case.kind) {
                    low = low.min(c.score);
                }
                match found.iter().find(|c| c.kind == case.kind) {
                    Some(c) if c.label == case.label => errs.push(common::error(&case, c).unwrap()),
                    Some(c) => fails.push(format!("{seed}:{}", c.label)),
                    None => fails.push(format!("{seed}:none")),
                }
            }
            errs.sort_by(f64::total_cmp);
            println!(
                "{case:<22} lowest score {low:.3} max error {:.2} median {:.2} fails {fails:?}",
                errs.last().copied().unwrap_or(0.0),
                errs.get(errs.len() / 2).copied().unwrap_or(0.0)
            );
        }
        return;
    }
    if std::env::var("STAB").is_ok() {
        stability_report();
        return;
    }
    let params = Params {
        min_score: 0.0,
        ..Params::default()
    };
    let seeds = 100;
    let mut best = vec![Vec::new(); 5];
    let mut any = 0;
    let mut at = [0usize; 5];
    for seed in 0..seeds {
        let bars = common::random_walk(1000, seed);
        let found = detect_with(&bars, 0..bars.len(), ALL, &params);
        let top = found
            .iter()
            .filter(|c| c.kind != Kind::Swing)
            .map(|c| c.score)
            .fold(0.0, f64::max);
        for (i, th) in [0.4, 0.45, 0.5, 0.55, 0.6].iter().enumerate() {
            if top >= *th {
                at[i] += 1;
            }
        }
        if found
            .iter()
            .any(|c| c.kind != Kind::Swing && c.score >= Params::default().min_score)
        {
            any += 1;
        }
        if std::env::var("SHOW").is_ok() {
            for c in found
                .iter()
                .filter(|c| c.score >= 0.5 && c.kind != Kind::Swing)
            {
                println!(
                    "  seed {seed} {} {} {:.3} pivots {:?}",
                    c.kind.name(),
                    c.label,
                    c.score,
                    c.pivots
                );
            }
        }
        for (k, kind) in Kind::ALL.iter().enumerate() {
            let top = found
                .iter()
                .filter(|c| c.kind == *kind)
                .map(|c| c.score)
                .fold(0.0, f64::max);
            best[k].push(top);
        }
    }
    println!(
        "noise, best score per kind over {seeds} seeds: p50 p75 p90 max | share above default {}",
        Params::default().min_score
    );
    for (k, kind) in Kind::ALL.iter().enumerate() {
        let v = &mut best[k];
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
        let above = v
            .iter()
            .filter(|&&s| s >= Params::default().min_score)
            .count();
        println!(
            "  {:<12} {:.3} {:.3} {:.3} {:.3} | {above}%",
            kind.name(),
            q(0.5),
            q(0.75),
            q(0.9),
            q(1.0)
        );
    }
    println!("  any kind but swing above the threshold: {any} of {seeds} seeds");
    println!("  ... above 0.4/0.45/0.5/0.55/0.6: {at:?}");
    for seed in [1u64, 2, 3] {
        println!("cases, seed {seed}:");
        for case in common::cases(seed) {
            let found = detect_with(&case.bars, 0..case.bars.len(), ALL, &params);
            let top = found.iter().find(|c| c.kind == case.kind);
            match top {
                Some(c) => println!(
                    "  {:<22} {:<22} {:.3} pivots {:?}",
                    case.name, c.label, c.score, c.pivots
                ),
                None => println!("  {:<22} none", case.name),
            }
        }
    }
}

#[allow(dead_code)]
fn stability_report() {
    for case in common::cases(1) {
        let (steps, changes, toggles) = common::stability(&case.bars, 300, case.kind, 0.3);
        println!(
            "stability {:<22} steps {steps} changes {changes} toggles {toggles}",
            case.name
        );
    }
    for name in ["btcusdt_1h.csv", "btcusdt_4h.csv", "btcusdt_1d.csv"] {
        let bars = common::load_csv(name);
        for kind in Kind::ALL {
            let (steps, changes, toggles) = common::stability(&bars, 700, kind, 0.3);
            println!(
                "stability {name} {:<12} steps {steps} changes {changes} toggles {toggles}",
                kind.name()
            );
        }
    }
}
