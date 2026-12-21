//! The Detect command through the whole engine: the detector's candidates come back as
//! drawing records a host adds with one AddDrawing each.

mod common;

use common::{bar, walk, Host, MINUTE, START};
use nxt_protocol::{encode_detect, tag, DetectedCandidate, Event, DETECT_ALL};

fn detected(host: &Host) -> Vec<(u32, Vec<DetectedCandidate>)> {
    host.events
        .iter()
        .filter_map(|e| match e {
            Event::Detected {
                request_id,
                candidates,
            } => Some((*request_id, candidates.clone())),
            _ => None,
        })
        .collect()
}

fn detect(request: u32, kinds: u32, from: i64, to: i64) -> Vec<u8> {
    let mut out = Vec::new();
    encode_detect(&mut out, request, kinds, from, to, 0.5);
    out
}

/// A zigzag that rises: higher highs and higher lows, good for every kind.
fn zigzag() -> Vec<nxt_protocol::Bar> {
    (0..200)
        .map(|i| {
            let wave = [0.0, 1.0, 2.0, 3.0, 2.0, 1.0][(i % 6) as usize] * 2.0;
            let c = 100.0 + i as f64 * 0.05 + wave;
            bar(i, MINUTE, [c - 0.2, c + 0.3, c - 0.3, c], 10.0)
        })
        .collect()
}

#[test]
fn candidates_come_back_as_records_that_add_as_drawings() {
    let bars = zigzag();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    let (from, to) = (START, START + 199 * MINUTE);
    host.run(&detect(42, DETECT_ALL, from, to));
    let answers = detected(&host);
    assert_eq!(answers.len(), 1);
    let (request, candidates) = &answers[0];
    assert_eq!(*request, 42);
    assert!(!candidates.is_empty());
    assert!(candidates.windows(2).all(|w| w[0].score >= w[1].score));
    // One AddDrawing per candidate, with the record and an id of the host's.
    let mut commands = Vec::new();
    for (k, c) in candidates.iter().enumerate() {
        assert!(DETECT_ALL & c.kind == c.kind && c.kind.count_ones() == 1);
        assert!(c.pivots.iter().all(|t| (from..=to).contains(t)));
        assert!(!c.label.is_empty());
        let mut record = c.record.clone();
        record[0..4].copy_from_slice(&(100 + k as u32).to_le_bytes());
        commands.extend_from_slice(&tag::CMD_ADD_DRAWING.to_le_bytes());
        commands.extend_from_slice(&0u16.to_le_bytes());
        commands.extend_from_slice(&(record.len() as u32).to_le_bytes());
        commands.extend(record);
    }
    host.run(&commands);
    let created = host
        .events
        .iter()
        .filter(|e| matches!(e, Event::DrawingCreated(_)))
        .count();
    assert_eq!(created, candidates.len());
    assert!(!host
        .events
        .iter()
        .any(|e| matches!(e, Event::DrawingRejected { .. })));
}

#[test]
fn the_mask_and_the_range_limit_what_is_found() {
    let bars = zigzag();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    host.run(&detect(1, 16, START, START + 199 * MINUTE));
    let (_, levels) = &detected(&host)[0];
    assert!(levels.iter().all(|c| c.kind == 16));
    // A range with no bars finds nothing, and still answers.
    host.run(&detect(2, DETECT_ALL, START - 10 * MINUTE, START - MINUTE));
    assert_eq!(detected(&host), [(2, vec![])]);
}

#[test]
fn the_same_data_gives_the_same_answer() {
    let bars = walk(1000, 11, 10_000, 100, MINUTE);
    let run = || {
        let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
        host.run(&detect(9, DETECT_ALL, START, START + 999 * MINUTE));
        detected(&host)
    };
    let first = run();
    assert!(!first[0].1.is_empty());
    assert_eq!(first, run());
}

#[test]
fn the_candidates_are_the_detector_s_with_bar_times_for_its_bar_positions() {
    let bars = walk(600, 5, 10_000, 100, MINUTE);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    // Bars 100 to 499 only.
    let (from, to) = (bars[100].time_ms, bars[499].time_ms);
    host.run(&detect(3, DETECT_ALL, from, to));
    let (_, got) = &detected(&host)[0];
    let inside: Vec<nxt_core::Bar> = bars[100..=499]
        .iter()
        .map(|b| nxt_core::Bar {
            time: b.time_ms,
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            volume: b.volume,
        })
        .collect();
    let want = nxt_patterns::detect(&inside, 0..inside.len(), DETECT_ALL, 0.5);
    assert!(!want.is_empty());
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(&want) {
        assert_eq!(
            (g.score, g.kind, g.label.as_str()),
            (w.score, w.kind.bit(), w.label)
        );
        let pivots: Vec<i64> = w.pivots.iter().map(|&k| inside[k].time).collect();
        assert_eq!(g.pivots, pivots);
        let anchors: Vec<(i64, f64)> = w.anchors.iter().map(|p| (p.time, p.price)).collect();
        let n = anchors.len();
        let record: Vec<(i64, f64)> = (0..n)
            .map(|k| {
                let at = 24 + 16 * k;
                (
                    i64::from_le_bytes(g.record[at..at + 8].try_into().unwrap()),
                    f64::from_le_bytes(g.record[at + 8..at + 16].try_into().unwrap()),
                )
            })
            .collect();
        assert_eq!(record, anchors);
    }
}
