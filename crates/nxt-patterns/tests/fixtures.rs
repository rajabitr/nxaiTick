//! Snapshot of the detector on BTCUSDT klines from Binance's public data API (1,000 bars of
//! 1h, 4h and 1d, fetched 2026-12-20): the top candidate of each kind with no score floor,
//! rounded, plus which kinds pass the default threshold. A change in the detector shows up
//! here as a diff to review against the rendered charts.

mod common;

use std::fmt::Write as _;

use nxt_patterns::{detect, detect_with, Kind, Params, ALL, DEFAULT_SENSITIVITY};

fn snapshot(name: &str) -> String {
    let bars = common::load_csv(name);
    let params = Params {
        min_score: 0.0,
        ..Params::default()
    };
    let all = detect_with(&bars, 0..bars.len(), ALL, &params);
    let mut out = String::new();
    for kind in Kind::ALL {
        let Some(c) = all.iter().find(|c| c.kind == kind) else {
            let _ = writeln!(out, "{} none", kind.name());
            continue;
        };
        let anchors: Vec<String> = c
            .anchors
            .iter()
            .map(|a| format!("{}@{:.0}", common::index_of(&bars, a.time), a.price))
            .collect();
        let _ = writeln!(
            out,
            "{} {} {:.2} [{}] {:?}",
            kind.name(),
            c.label,
            c.score,
            anchors.join(" "),
            c.pivots
        );
    }
    let shown: Vec<&str> = detect(&bars, 0..bars.len(), ALL, DEFAULT_SENSITIVITY)
        .iter()
        .map(|c| c.kind.name())
        .collect();
    let _ = writeln!(out, "default: {shown:?}");
    out
}

fn check(name: &str, expected: &str) {
    let got = snapshot(name);
    if got != expected {
        panic!("{name} changed; new snapshot:\n{got}");
    }
}

#[test]
fn btcusdt_1h() {
    check(
        "btcusdt_1h.csv",
        concat!(
            "trend_line support 0.55 [728@46937 911@42674] [728, 788, 875, 911]\n",
            "channel ascending channel 0.70 [897@45275 973@47532 897@42108] [897, 911, 935, 954, 973]\n",
            "compression symmetrical triangle 0.74 [618@52840 642@40833 973@47520 911@42507] [618, 642, 742, 911, 973]\n",
            "swing downswing 0.68 [1@75943 642@40833] [1, 642]\n",
            "level support 0.24 [691@46297] [691, 704, 717, 881, 935]\n",
            "default: [\"compression\", \"channel\", \"swing\", \"trend_line\", \"channel\"]\n",
        ),
    );
}

#[test]
fn btcusdt_4h() {
    check(
        "btcusdt_4h.csv",
        concat!(
            "trend_line support 0.17 [787@62229 910@40896] [787, 824, 910]\n",
            "channel descending channel 0.60 [935@51092 983@46313 935@46578] [935, 946, 956, 968, 977, 983]\n",
            "compression symmetrical triangle 0.36 [910@40833 935@50989 988@43818 983@46414] [910, 935, 956, 983, 988]\n",
            "swing downswing 0.94 [462@87396 910@40833] [462, 910]\n",
            "level resistance 0.34 [41@62308] [41, 64, 130, 155, 165, 232, 787, 861]\n",
            "default: [\"swing\", \"channel\"]\n",
        ),
    );
}

#[test]
fn btcusdt_1d() {
    check(
        "btcusdt_1d.csv",
        concat!(
            "trend_line resistance 0.25 [266@108198 559@127667] [266, 300, 475, 506, 559]\n",
            "channel descending channel 0.50 [339@156316 984@81649 339@77825] [339, 350, 377, 559, 909, 984]\n",
            "compression falling wedge 0.34 [559@126187 682@60456 939@84801 970@55415] [559, 682, 801, 827, 909, 939, 970]\n",
            "swing downswing 0.83 [559@126200 984@40833] [559, 984]\n",
            "level resistance 0.24 [266@109737] [266, 300, 422, 440, 495, 524, 549]\n",
            "default: [\"swing\", \"channel\"]\n",
        ),
    );
}
