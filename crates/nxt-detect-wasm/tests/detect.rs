// The ABI functions are safe to call. `unsafe` is needed here only to read and write the
// buffers behind the pointers they return, so this file opts out of the workspace lint.
#![allow(unsafe_code)]

//! The detector module: the examples of docs/reference/detect-protocol.md, the rules of
//! DetectRun, the C functions, and answers that are byte for byte the chart's.

// The crate is a `cdylib` only (for link-time optimization), so its source is included here.
#[path = "../src/lib.rs"]
#[allow(dead_code)]
mod detect;

use detect::{
    decode, nxd_abi_version, nxd_engine_free, nxd_engine_new, nxd_events_len, nxd_events_ptr,
    nxd_input_reserve, nxd_input_submit, submit, CMD_DETECT_RUN, MAX_INPUT_LEN,
};
use nxt_patterns::Bar;
use nxt_protocol::{encode_detect, encode_set_bars, tag, EventList, Status};

const SPEC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/reference/detect-protocol.md"
));
const BTC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../nxt-backtest/tests/fixtures/btcusdt-1h.csv"
));
const MINUTE: i64 = 60_000;
const START: i64 = 1_767_225_600_000;

/// The byte examples of the document, in order: two-digit hex numbers up to a comment that
/// starts after three or more spaces. The C declarations are fenced as `c` and skipped.
fn examples() -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut bytes: Option<Vec<u8>> = None;
    let mut other = false;
    for line in SPEC.lines() {
        if other {
            other = line != "```";
        } else if let Some(mut b) = bytes.take() {
            if line == "```" {
                out.push(b);
            } else {
                for token in line.split("   ").next().unwrap_or("").split_whitespace() {
                    assert_eq!(token.len(), 2, "not a byte: {token:?} in {line:?}");
                    b.push(u8::from_str_radix(token, 16).expect("a hex byte"));
                }
                bytes = Some(b);
            }
        } else if line == "```" {
            bytes = Some(Vec::new());
        } else if line.starts_with("```") {
            other = true;
        }
    }
    out
}

/// A DetectRun.
fn run(request: u32, kinds: u32, from: i64, to: i64, sensitivity: f64, bars: &[Bar]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&CMD_DETECT_RUN.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&((40 + 48 * bars.len()) as u32).to_le_bytes());
    out.extend_from_slice(&request.to_le_bytes());
    out.extend_from_slice(&kinds.to_le_bytes());
    out.extend_from_slice(&from.to_le_bytes());
    out.extend_from_slice(&to.to_le_bytes());
    out.extend_from_slice(&sensitivity.to_le_bytes());
    out.extend_from_slice(&(bars.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for b in bars {
        out.extend_from_slice(&b.time.to_le_bytes());
        for v in [b.open, b.high, b.low, b.close, b.volume] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

fn answer(buf: &[u8]) -> (Status, Vec<u8>) {
    let mut events = EventList::new();
    let status = submit(buf, &mut events);
    (status, events.as_bytes().to_vec())
}

/// The Detected message the chart core answers with for the same bars and request.
fn chart_answer(bars: &[Bar], request: u32, kinds: u32, from: i64, to: i64, sens: f64) -> Vec<u8> {
    let mut engine = nxt_scene::Engine::new();
    let mut commands = Vec::new();
    let wire: Vec<nxt_protocol::Bar> = bars
        .iter()
        .map(|b| nxt_protocol::Bar {
            time_ms: b.time,
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            volume: b.volume,
        })
        .collect();
    encode_set_bars(&mut commands, 2, MINUTE, &wire);
    encode_detect(&mut commands, request, kinds, from, to, sens);
    assert_eq!(engine.submit(&commands), nxt_protocol::Status::Ok);
    engine.render();
    let events = engine.events_bytes();
    let mut at = 0;
    while at < events.len() {
        let tag = u16::from_le_bytes([events[at], events[at + 1]]);
        let len = u32::from_le_bytes(events[at + 4..at + 8].try_into().unwrap()) as usize;
        if tag == tag::EVENT_DETECTED {
            return events[at..at + 8 + len].to_vec();
        }
        at += 8 + len;
    }
    panic!("the chart did not answer the Detect");
}

fn zigzag(count: i64) -> Vec<Bar> {
    (0..count)
        .map(|i| {
            let wave = [0.0, 1.0, 2.0, 3.0, 2.0, 1.0][(i % 6) as usize] * 2.0;
            let c = 100.0 + i as f64 * 0.05 + wave + (i / 50) as f64 * 1.5;
            Bar {
                time: START + i * MINUTE,
                open: c - 0.2,
                high: c + 0.3,
                low: c - 0.3,
                close: c,
                volume: 10.0,
            }
        })
        .collect()
}

fn btc() -> Vec<Bar> {
    BTC.lines()
        .skip(1)
        .map(|line| {
            let f: Vec<&str> = line.split(',').collect();
            let n = |k: usize| f[k].parse::<f64>().unwrap();
            Bar {
                time: f[0].parse().unwrap(),
                open: n(1),
                high: n(2),
                low: n(3),
                close: n(4),
                volume: n(5),
            }
        })
        .collect()
}

#[test]
fn the_example_of_the_specification_answers_with_the_example_answer() {
    let examples = examples();
    assert_eq!(examples.len(), 2);
    let (command, answer_bytes) = (&examples[0], &examples[1]);
    let bars = [
        Bar {
            time: START,
            open: 100.0,
            high: 110.5,
            low: 99.5,
            close: 105.25,
            volume: 1200.0,
        },
        Bar {
            time: START + MINUTE,
            open: 105.25,
            high: 106.0,
            low: 104.0,
            close: 104.5,
            volume: 800.0,
        },
    ];
    assert_eq!(command, &run(5, 0x1F, i64::MIN, i64::MAX, 0.5, &bars));
    assert_eq!(answer(command), (Status::Ok, answer_bytes.clone()));
    assert_eq!(
        &chart_answer(&bars, 5, 0x1F, i64::MIN, i64::MAX, 0.5),
        answer_bytes
    );
}

#[test]
fn answers_are_byte_for_byte_the_charts() {
    let cases: Vec<(Vec<Bar>, u32, i64, i64, f64)> = vec![
        (zigzag(200), 0x1F, i64::MIN, i64::MAX, 0.5),
        (
            zigzag(200),
            0x1F,
            START + 20 * MINUTE,
            START + 150 * MINUTE,
            1.0,
        ),
        (zigzag(300), 0x10 | 0x08, i64::MIN, i64::MAX, 0.0),
        (zigzag(300), 0x01, START, START + 299 * MINUTE, 0.7),
        (btc(), 0x1F, i64::MIN, i64::MAX, 0.5),
        (btc(), 0x1F, i64::MIN, i64::MAX, 1.0),
        (btc(), 0x06, 1_794_164_400_000, 1_795_000_000_000, 0.8),
        (zigzag(20_100), 0x1F, i64::MIN, i64::MAX, 0.5),
    ];
    let mut candidates = 0;
    for (k, (bars, kinds, from, to, sens)) in cases.into_iter().enumerate() {
        let request = 100 + k as u32;
        let (status, ours) = answer(&run(request, kinds, from, to, sens, &bars));
        assert_eq!(status, Status::Ok);
        assert_eq!(
            ours,
            chart_answer(&bars, request, kinds, from, to, sens),
            "case {k}"
        );
        candidates += u32::from_le_bytes(ours[12..16].try_into().unwrap());
    }
    assert!(candidates > 20, "the cases find candidates ({candidates})");
}

#[test]
fn several_runs_answer_in_order_and_a_bad_one_refuses_the_buffer() {
    let bars = zigzag(200);
    let mut two = run(1, 0x1F, i64::MIN, i64::MAX, 0.5, &bars);
    two.extend(run(2, 0x10, i64::MIN, i64::MAX, 0.5, &bars));
    let (status, events) = answer(&two);
    assert_eq!(status, Status::Ok);
    let (_, first) = answer(&run(1, 0x1F, i64::MIN, i64::MAX, 0.5, &bars));
    let (_, second) = answer(&run(2, 0x10, i64::MIN, i64::MAX, 0.5, &bars));
    assert_eq!(events, [first, second].concat());
    two.extend(run(3, 0, i64::MIN, i64::MAX, 0.5, &bars));
    assert_eq!(answer(&two), (Status::BadPayload, Vec::new()));
}

#[test]
fn every_rule_of_detect_run_is_checked() {
    let bars = zigzag(3);
    let good = run(1, 0x1F, 0, 10, 0.5, &bars);
    assert_eq!(decode(&good).map(|r| r.len()), Ok(1));
    assert_eq!(answer(&[]), (Status::Ok, Vec::new()));
    let set = |at: usize, bytes: &[u8]| {
        let mut b = good.clone();
        b[at..at + bytes.len()].copy_from_slice(bytes);
        b
    };
    let cases: Vec<(&str, Vec<u8>, Status)> = vec![
        ("a header cut short", good[..6].to_vec(), Status::Truncated),
        (
            "a payload cut short",
            good[..good.len() - 8].to_vec(),
            Status::Truncated,
        ),
        (
            "payload_len not a multiple of 8",
            set(4, &172u32.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "another tag",
            set(0, &0x0035u16.to_le_bytes()),
            Status::UnknownTag,
        ),
        ("flags", set(2, &1u16.to_le_bytes()), Status::BadPayload),
        ("kinds 0", set(12, &0u32.to_le_bytes()), Status::BadPayload),
        (
            "kinds 32",
            set(12, &0x20u32.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "to before from",
            set(24, &(-1i64).to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "sensitivity above 1",
            set(32, &1.5f64.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "sensitivity below 0",
            set(32, &(-0.1f64).to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "sensitivity NaN",
            set(32, &f64::NAN.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "count too high",
            set(40, &4u32.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "count too low",
            set(40, &2u32.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "count enormous",
            set(40, &u32::MAX.to_le_bytes()),
            Status::BadPayload,
        ),
        ("reserved", set(44, &1u32.to_le_bytes()), Status::BadPayload),
        (
            "equal times",
            set(96, &START.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "an earlier time",
            set(96, &(START - 1).to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "an infinite open",
            set(56, &f64::INFINITY.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "a NaN volume",
            set(88, &f64::NAN.to_le_bytes()),
            Status::BadPayload,
        ),
        (
            "a payload shorter than the head",
            {
                let mut b = good[..40].to_vec();
                b[4..8].copy_from_slice(&32u32.to_le_bytes());
                b
            },
            Status::BadPayload,
        ),
    ];
    for (what, bytes, status) in cases {
        assert_eq!(answer(&bytes), (status, Vec::new()), "{what}");
    }
    // Equal from and to, sensitivity 0 and 1, and no bars are fine.
    for bytes in [
        set(16, &10i64.to_le_bytes()),
        set(32, &0f64.to_le_bytes()),
        set(32, &1f64.to_le_bytes()),
    ] {
        assert_eq!(answer(&bytes).0, Status::Ok);
    }
    let (status, events) = answer(&run(9, 1, 0, 0, 0.5, &[]));
    assert_eq!(status, Status::Ok);
    assert_eq!(
        events,
        [0x21, 0x02, 0, 0, 8, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0]
    );
}

struct Owned(u32);

impl Drop for Owned {
    fn drop(&mut self) {
        nxd_engine_free(self.0);
    }
}

fn abi_submit(engine: u32, bytes: &[u8]) -> u32 {
    let ptr = nxd_input_reserve(engine, bytes.len() as u32);
    assert!(!ptr.is_null());
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    nxd_input_submit(engine, bytes.len() as u32)
}

fn abi_events(engine: u32) -> Vec<u8> {
    let len = nxd_events_len(engine) as usize;
    if len == 0 {
        return Vec::new();
    }
    let ptr = nxd_events_ptr(engine);
    assert!(!ptr.is_null());
    unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
}

#[test]
fn the_c_functions_follow_the_charts_rules() {
    assert_eq!(nxd_abi_version(), 0);
    let engine = Owned(nxd_engine_new());
    assert_ne!(engine.0, 0);
    let bars = zigzag(200);
    let command = run(7, 0x1F, i64::MIN, i64::MAX, 0.5, &bars);
    assert_eq!(abi_submit(engine.0, &command), 0);
    assert_eq!(abi_events(engine.0), answer(&command).1);
    // The events stay until the next submit; a refused one leaves none.
    assert_eq!(abi_events(engine.0), answer(&command).1);
    assert_eq!(abi_submit(engine.0, &command[..12]), 1);
    assert_eq!(nxd_events_len(engine.0), 0);
    // More bytes than were reserved.
    assert!(!nxd_input_reserve(engine.0, 8).is_null());
    assert_eq!(nxd_input_submit(engine.0, 16), 1);
    // Bad handles.
    for handle in [0, engine.0 ^ 0x1_0000, 12345] {
        assert!(nxd_input_reserve(handle, 8).is_null());
        assert_eq!(nxd_input_submit(handle, 0), 4);
        assert_eq!(nxd_events_len(handle), 0);
        assert!(nxd_events_ptr(handle).is_null());
    }
    assert!(nxd_input_reserve(engine.0, MAX_INPUT_LEN + 1).is_null());
    let freed = nxd_engine_new();
    nxd_engine_free(freed);
    assert_eq!(nxd_input_submit(freed, 0), 4);
    nxd_engine_free(freed); // twice is fine
}
