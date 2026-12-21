// Every function under test is safe to call. `unsafe` is needed here only to read and write
// the buffers behind the pointers they return, so this file opts out of the workspace lint.
#![allow(unsafe_code)]

//! The C ABI: handles, buffers, framing, and a whole backtest driven through it, with a
//! strategy whose decisions come from the host.

use nxt_backtest::{parse_bars, run, to_json, RunConfig, SmaCross};
use nxt_indicators::indicators::Sma;
use nxt_indicators::pieces::Source;
use nxt_indicators::{Indicator, UpdateKind};
use nxt_sim::{Fixed, SimBar, SimConfig};
use nxt_sim_abi::commands::{
    encode_backtest_run, encode_order_cancel, encode_sim_bars, encode_sim_configure,
    encode_strategy_reply, Action, Configure, OrderSpec,
};
use nxt_sim_abi::events::{decode_events, result_status, CallHead, Event};
use nxt_sim_abi::{
    nxs_abi_version, nxs_engine_free, nxs_engine_new, nxs_events_len, nxs_events_ptr,
    nxs_input_reserve, nxs_input_submit, nxs_step, MAX_INPUT_LEN,
};

const OK: u32 = 0;
const TRUNCATED: u32 = 1;
const UNKNOWN_TAG: u32 = 2;
const BAD_PAYLOAD: u32 = 3;
const BAD_ENGINE: u32 = 4;

struct Owned(u32);

impl Drop for Owned {
    fn drop(&mut self) {
        nxs_engine_free(self.0);
    }
}

fn new_engine() -> Owned {
    let engine = nxs_engine_new();
    assert_ne!(engine, 0);
    Owned(engine)
}

fn submit(engine: u32, bytes: &[u8]) -> u32 {
    let ptr = nxs_input_reserve(engine, bytes.len() as u32);
    assert!(!ptr.is_null());
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    nxs_input_submit(engine, bytes.len() as u32)
}

/// Steps and returns a copy of the events buffer.
fn step(engine: u32, max_bars: u32) -> Vec<u8> {
    assert_eq!(nxs_step(engine, max_bars), OK);
    let len = nxs_events_len(engine) as usize;
    if len == 0 {
        return Vec::new();
    }
    let ptr = nxs_events_ptr(engine);
    assert!(!ptr.is_null());
    unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
}

fn fx(s: &str) -> Fixed {
    Fixed::parse(s).unwrap()
}

fn btc() -> Vec<SimBar> {
    parse_bars(include_str!(
        "../../nxt-backtest/tests/fixtures/btcusdt-1h.csv"
    ))
    .unwrap()
}

/// The settings of the reference backtest in `nxt-backtest`, on the wire.
fn reference_configure() -> Vec<u8> {
    let mut out = Vec::new();
    encode_sim_configure(
        &mut out,
        &Configure {
            balance: fx("100000").units(),
            leverage: Fixed::ONE.units(),
            maintenance_rate: 0,
            maker_fee_rate: fx("0.0002").units(),
            taker_fee_rate: fx("0.0004").units(),
            fixed_fee: 0,
            spread: fx("0.01").units(),
            tick_size: fx("0.01").units(),
            qty_step: fx("0.00001").units(),
            slippage_kind: 2,
            slippage_n: 14,
            atr_mult: fx("0.05").units(),
            position_mode: 0,
            policy: "conservative",
            currency: "USDT",
        },
    );
    out
}

/// The same settings as a `RunConfig`, built by hand.
fn reference_config() -> RunConfig {
    let mut sim = SimConfig::new(fx("100000"));
    sim.costs.maker_fee_rate = fx("0.0002");
    sim.costs.taker_fee_rate = fx("0.0004");
    sim.costs.spread = fx("0.01");
    sim.costs.slippage = nxt_sim::Slippage::Atr {
        mult: fx("0.05"),
        length: 14,
    };
    sim.instrument.tick_size = fx("0.01");
    sim.instrument.qty_step = fx("0.00001");
    let mut cfg = RunConfig::new(sim);
    cfg.close_at_end = true;
    cfg
}

/// Loads the fixture and the reference settings into a new simulator.
fn loaded() -> Owned {
    let engine = new_engine();
    let mut bytes = reference_configure();
    encode_sim_bars(&mut bytes, false, &btc());
    assert_eq!(submit(engine.0, &bytes), OK);
    step(engine.0, 0);
    engine
}

fn result_of(events: &[u8]) -> Option<(u32, u32, String)> {
    decode_events(events)
        .unwrap()
        .into_iter()
        .find_map(|e| match e {
            Event::BacktestResult {
                request_id,
                status,
                text,
            } => Some((request_id, status, text.to_string())),
            _ => None,
        })
}

#[test]
fn version_and_handles() {
    assert_eq!(nxs_abi_version(), 0);
    let engine = nxs_engine_new();
    assert_ne!(engine, 0);
    nxs_engine_free(engine);
    // A freed handle, 0 and a made-up handle are refused, not dereferenced.
    for bad in [engine, 0, 0xDEAD_BEEF] {
        assert_eq!(nxs_input_submit(bad, 0), BAD_ENGINE);
        assert_eq!(nxs_step(bad, 0), BAD_ENGINE);
        assert!(nxs_input_reserve(bad, 8).is_null());
        assert_eq!(nxs_events_len(bad), 0);
        assert!(nxs_events_ptr(bad).is_null());
    }
    nxs_engine_free(engine);
}

#[test]
fn framing_errors_change_nothing() {
    let engine = new_engine();
    let e = engine.0;
    assert_eq!(submit(e, &[]), OK);
    // Header cut short; a payload length that is not a multiple of 8; a payload cut short;
    // an unknown tag; flags that are not 0.
    assert_eq!(submit(e, &[0x65, 0, 0, 0]), TRUNCATED);
    assert_eq!(
        submit(e, &[0x65, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0]),
        BAD_PAYLOAD
    );
    assert_eq!(submit(e, &[0x65, 0, 0, 0, 8, 0, 0, 0]), TRUNCATED);
    assert_eq!(submit(e, &[0x69, 0, 0, 0, 0, 0, 0, 0]), UNKNOWN_TAG);
    assert_eq!(
        submit(e, &[0x65, 0, 1, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        BAD_PAYLOAD
    );
    // A good command followed by a bad one: neither is applied.
    let mut bytes = Vec::new();
    encode_order_cancel(&mut bytes, 7);
    bytes.extend_from_slice(&[0x69, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(submit(e, &bytes), UNKNOWN_TAG);
    assert!(step(e, 0).is_empty());
    // Submitting more than was reserved.
    assert!(!nxs_input_reserve(e, 8).is_null());
    assert_eq!(nxs_input_submit(e, 16), TRUNCATED);
    assert!(nxs_input_reserve(e, MAX_INPUT_LEN + 1).is_null());
}

#[test]
fn events_wait_for_the_step_and_last_until_the_next() {
    let engine = new_engine();
    let e = engine.0;
    let mut bytes = Vec::new();
    encode_order_cancel(&mut bytes, 7);
    assert_eq!(submit(e, &bytes), OK);
    assert_eq!(submit(e, &bytes), OK);
    let events = step(e, 0);
    let rejected = decode_events(&events)
        .unwrap()
        .iter()
        .filter(|e| matches!(e, Event::SimRejected { code: 4, .. }))
        .count();
    assert_eq!(rejected, 2, "both submits are in the step's buffer");
    assert!(step(e, 0).is_empty(), "the next step starts a new buffer");
}

#[test]
fn a_builtin_backtest_matches_the_library() {
    let engine = loaded();
    let mut bytes = Vec::new();
    let params = r#"{"fast": 10, "slow": 30, "qty": 0.5}"#;
    encode_backtest_run(
        &mut bytes,
        7,
        true,
        i64::MIN,
        i64::MAX,
        0,
        "sma-cross",
        params,
    );
    assert_eq!(submit(engine.0, &bytes), OK);
    // In slices of 100 bars: progress each step, the result at the end.
    let mut progress = Vec::new();
    let result = loop {
        let events = step(engine.0, 100);
        for event in decode_events(&events).unwrap() {
            if let Event::BacktestProgress {
                bars_done,
                bars_total,
                ..
            } = event
            {
                assert_eq!(bars_total, 999);
                progress.push(bars_done);
            }
        }
        if let Some(result) = result_of(&events) {
            break result;
        }
    };
    assert_eq!(
        progress,
        vec![100, 200, 300, 400, 500, 600, 700, 800, 900, 999]
    );
    let direct = to_json(
        &run(
            &btc(),
            &mut SmaCross::new(10, 30, fx("0.5")),
            &reference_config(),
        )
        .unwrap(),
    );
    assert_eq!(result, (7, result_status::OK, direct));
}

/// The SMA cross of `nxt_backtest::SmaCross`, written as a host would write it: it keeps
/// its own indicators and answers each StrategyCall with the orders to place.
struct HostSma {
    fast: Sma,
    slow: Sma,
    prev: Option<(f64, f64)>,
    qty: i64,
}

impl HostSma {
    fn new(fast: usize, slow: usize, qty: Fixed) -> HostSma {
        HostSma {
            fast: Sma::new(fast, Source::Close),
            slow: Sma::new(slow, Source::Close),
            prev: None,
            qty: qty.units(),
        }
    }

    fn decide(&mut self, head: &CallHead) -> Vec<Action> {
        let bar = SimBar {
            time: head.time_ms,
            open: Fixed::from_units(head.open),
            high: Fixed::from_units(head.high),
            low: Fixed::from_units(head.low),
            close: Fixed::from_units(head.close),
            volume: Fixed::from_units(head.volume),
        }
        .to_bar();
        let cf = self.fast.update(&bar, UpdateKind::New)[0];
        let cs = self.slow.update(&bar, UpdateKind::New)[0];
        let prev = self.prev.replace((cf, cs));
        let Some((pf, ps)) = prev else {
            return Vec::new();
        };
        if [cf, cs, pf, ps].iter().any(|x| x.is_nan()) {
            return Vec::new();
        }
        let q = head.position_qty;
        let order = |side: u32| {
            Action::Place(OrderSpec {
                side,
                qty: self.qty + q.abs(),
                client_id: head.bar_index,
                ..OrderSpec::default()
            })
        };
        if pf <= ps && cf > cs && q <= 0 {
            vec![order(0)]
        } else if pf >= ps && cf < cs && q >= 0 {
            vec![order(1)]
        } else {
            Vec::new()
        }
    }
}

/// Runs a host strategy to the end through the ABI and returns the result.
fn host_run(engine: u32, request_id: u32, strategy: &mut HostSma) -> (u32, u32, String) {
    let mut calls = 0;
    loop {
        let events = step(engine, 0);
        if let Some(result) = result_of(&events) {
            assert_eq!(calls, 999, "one StrategyCall per bar");
            return result;
        }
        let call = decode_events(&events)
            .unwrap()
            .into_iter()
            .find_map(|e| match e {
                Event::StrategyCall { head, .. } => Some(head),
                _ => None,
            });
        let head = call.expect("a StrategyCall or the result");
        assert_eq!(head.request_id, request_id);
        calls += 1;
        let actions = strategy.decide(&head);
        let mut bytes = Vec::new();
        encode_strategy_reply(&mut bytes, request_id, head.bar_index, &actions);
        assert_eq!(submit(engine, &bytes), OK);
    }
}

#[test]
fn a_host_strategy_gives_the_same_report_as_the_rust_one() {
    let engine = loaded();
    let params = r#"{"name":"sma_cross","params":{"fast":"10","slow":"30","qty":"0.5"}}"#;
    let mut bytes = Vec::new();
    encode_backtest_run(&mut bytes, 3, true, i64::MIN, i64::MAX, 0, "host", params);
    assert_eq!(submit(engine.0, &bytes), OK);
    let host = host_run(engine.0, 3, &mut HostSma::new(10, 30, fx("0.5")));
    let direct = to_json(
        &run(
            &btc(),
            &mut SmaCross::new(10, 30, fx("0.5")),
            &reference_config(),
        )
        .unwrap(),
    );
    assert_eq!(host.1, result_status::OK, "{}", host.2);
    assert_eq!(host.2, direct);
    assert!(direct.contains("\"trades\""));
}

#[test]
fn a_reply_that_does_not_match_is_refused_and_a_new_run_cancels_the_old() {
    let engine = loaded();
    let e = engine.0;
    let mut bytes = Vec::new();
    encode_backtest_run(
        &mut bytes,
        1,
        false,
        i64::MIN,
        i64::MAX,
        0,
        "host",
        r#"{"name":"x"}"#,
    );
    assert_eq!(submit(e, &bytes), OK);
    let events = step(e, 0);
    assert!(decode_events(&events)
        .unwrap()
        .iter()
        .any(|e| matches!(e, Event::StrategyCall { head, .. } if head.bar_index == 0)));
    // Wrong bar, wrong request.
    for (request, bar) in [(1, 1), (2, 0)] {
        let mut bytes = Vec::new();
        encode_strategy_reply(&mut bytes, request, bar, &[]);
        assert_eq!(submit(e, &bytes), OK);
    }
    // A step while the call waits sends no second call.
    let events = decode_events(&step(e, 0))
        .unwrap()
        .into_iter()
        .map(|e| format!("{e:?}"))
        .collect::<Vec<_>>();
    assert_eq!(
        events.iter().filter(|e| e.contains("code: 6")).count(),
        2,
        "{events:?}"
    );
    assert!(!events.iter().any(|e| e.starts_with("StrategyCall")));
    // A second run cancels the first.
    let mut bytes = Vec::new();
    encode_backtest_run(
        &mut bytes,
        2,
        false,
        i64::MIN,
        i64::MAX,
        0,
        "donchian",
        "{}",
    );
    assert_eq!(submit(e, &bytes), OK);
    let events = step(e, 0);
    let results: Vec<_> = decode_events(&events)
        .unwrap()
        .into_iter()
        .filter_map(|e| match e {
            Event::BacktestResult {
                request_id, status, ..
            } => Some((request_id, status)),
            _ => None,
        })
        .collect();
    assert_eq!(
        results,
        vec![(1, result_status::CANCELLED), (2, result_status::OK)]
    );
}

#[test]
fn bad_strategies_and_parameters_end_the_run_at_once() {
    let engine = loaded();
    let e = engine.0;
    let cases = [
        ("signals", "{}", 7, "unknown strategy"),
        (
            "sma-cross",
            r#"{"fast": 30, "slow": 10}"#,
            8,
            "parameter fast (30) must be below slow (10)",
        ),
        (
            "sma-cross",
            r#"{"length": 3}"#,
            8,
            "unknown parameter \"length\"",
        ),
        (
            "rsi-reversion",
            r#"{"lower": "x"}"#,
            8,
            "parameter lower must be a number",
        ),
        ("donchian", "[1]", 8, "must be a JSON object"),
        ("host", r#"{"params":{}}"#, 8, "needs a name"),
        (
            "host",
            r#"{"name":"a","params":{"k":1}}"#,
            8,
            "parameter k must be a string",
        ),
    ];
    for (k, (name, params, code, message)) in cases.into_iter().enumerate() {
        let mut bytes = Vec::new();
        encode_backtest_run(&mut bytes, k as u32, false, 0, i64::MAX, 0, name, params);
        assert_eq!(submit(e, &bytes), OK);
        let events = step(e, 0);
        let decoded = decode_events(&events).unwrap();
        assert!(
            decoded.iter().any(
                |ev| matches!(ev, Event::SimRejected { code: c, reference, message: m, .. }
                if *c == code && *reference == k as u32 && m.contains(message))
            ),
            "{name} {params}: {decoded:?}"
        );
        let (id, status, text) = result_of(&events).unwrap();
        assert_eq!((id, status), (k as u32, result_status::ERROR));
        assert!(text.contains(message));
    }
}

#[test]
fn a_range_selects_bars_by_time() {
    let engine = loaded();
    let bars = btc();
    let (from, to) = (bars[100].time, bars[599].time);
    let mut bytes = Vec::new();
    encode_backtest_run(&mut bytes, 9, true, from, to, 0, "sma-cross", "");
    assert_eq!(submit(engine.0, &bytes), OK);
    let (_, status, text) = result_of(&step(engine.0, 0)).unwrap();
    assert_eq!(status, result_status::OK);
    let direct = to_json(
        &run(
            &bars[100..600],
            &mut SmaCross::new(10, 30, Fixed::ONE),
            &reference_config(),
        )
        .unwrap(),
    );
    assert_eq!(text, direct);
}
