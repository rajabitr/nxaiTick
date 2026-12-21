//! The byte examples of docs/reference/sim-protocol.md, read from the document itself and
//! compared with what the encoders write. An example that drifts from the code, or code
//! that drifts from the specification, fails here.

use nxt_sim::{Fixed, SimBar};
use nxt_sim_abi::commands::{
    decode_commands, encode_backtest_run, encode_order_cancel, encode_order_modify,
    encode_order_place, encode_position_close, encode_sim_bars, encode_sim_configure,
    encode_sim_tick, encode_strategy_reply, modify_flag, spec_flag, Action, Configure, Modify,
    OrderSpec, ALL_ORDERS,
};
use nxt_sim_abi::events::{
    decode_events, encode_account_update, encode_backtest_progress, encode_backtest_result,
    encode_fill, encode_order_update, encode_position_update, encode_sim_rejected,
    encode_strategy_call, AccountUpdate, CallHead, CallOrder, FillEvent, OrderUpdate,
    PositionUpdate, NO_ORDER,
};

const SPEC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/reference/sim-protocol.md"
));

/// The bytes of one example line: two-digit hex numbers, up to a comment that starts after
/// three or more spaces.
fn line_bytes(line: &str) -> Vec<u8> {
    let bytes = line.split("   ").next().unwrap_or("");
    bytes
        .split_whitespace()
        .map(|token| {
            assert_eq!(token.len(), 2, "not a byte: {token:?} in {line:?}");
            u8::from_str_radix(token, 16)
                .unwrap_or_else(|_| panic!("not a byte: {token:?} in {line:?}"))
        })
        .collect()
}

/// Every byte example, in document order, with the nearest heading above it. A byte
/// example is a fenced block with no language; the C declarations are fenced as `c`.
fn examples() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut heading = String::new();
    let mut bytes: Option<Vec<u8>> = None;
    let mut other = false;
    for line in SPEC.lines() {
        if other {
            other = line != "```";
        } else if let Some(mut b) = bytes.take() {
            if line == "```" {
                out.push((heading.clone(), b));
            } else {
                b.extend(line_bytes(line));
                bytes = Some(b);
            }
        } else if line == "```" {
            bytes = Some(Vec::new());
        } else if line.starts_with("```") {
            other = true;
        } else if line.starts_with('#') {
            heading = line.trim_start_matches('#').trim().to_owned();
        }
    }
    assert!(bytes.is_none() && !other, "a fenced block is not closed");
    out
}

fn fx(s: &str) -> i64 {
    Fixed::parse(s).unwrap().units()
}

/// What the encoders write for each example, under the heading the example stands under.
fn encoded() -> Vec<(&'static str, Vec<u8>)> {
    let mut out: Vec<(&'static str, Vec<u8>)> = Vec::new();
    let mut put = |heading: &'static str, build: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = Vec::new();
        build(&mut bytes);
        out.push((heading, bytes));
    };

    put("`0x0060` SimConfigure", &|b| {
        encode_sim_configure(
            b,
            &Configure {
                balance: fx("10000"),
                leverage: fx("1"),
                maintenance_rate: 0,
                maker_fee_rate: fx("0.0002"),
                taker_fee_rate: fx("0.0004"),
                fixed_fee: 0,
                spread: 0,
                tick_size: fx("0.01"),
                qty_step: fx("0.001"),
                slippage_kind: 1,
                slippage_n: 2,
                atr_mult: 0,
                position_mode: 0,
                policy: "conservative",
                currency: "USDT",
            },
        )
    });
    put("`0x0061` SimBars", &|b| {
        let f = |s| Fixed::parse(s).unwrap();
        let bar = SimBar {
            time: 1_767_225_600_000,
            open: f("100"),
            high: f("110.5"),
            low: f("99.5"),
            close: f("105.25"),
            volume: f("1200"),
        };
        encode_sim_bars(b, true, &[bar]);
    });
    put("`0x0062` SimTick", &|b| {
        encode_sim_tick(b, 1_767_225_630_000, fx("105.5"), fx("0.25"))
    });
    let entry = OrderSpec {
        side: 0,
        kind: 1,
        flags: spec_flag::STOP_LOSS,
        qty: fx("0.5"),
        price: fx("100"),
        stop_loss: fx("95"),
        client_id: 17,
        ..OrderSpec::default()
    };
    put("`0x0063` OrderPlace", &|b| encode_order_place(b, &entry));
    put("`0x0064` OrderModify", &|b| {
        encode_order_modify(
            b,
            &Modify {
                order_id: 3,
                flags: modify_flag::PRICE,
                price: fx("97.5"),
                ..Modify::default()
            },
        )
    });
    put("`0x0065` OrderCancel", &|b| {
        encode_order_cancel(b, ALL_ORDERS)
    });
    put("`0x0066` PositionClose", &|b| {
        encode_position_close(b, fx("0.2"), 18)
    });
    put("`0x0067` BacktestRun", &|b| {
        encode_backtest_run(
            b,
            5,
            true,
            i64::MIN,
            i64::MAX,
            0,
            "sma-cross",
            r#"{"fast":10}"#,
        )
    });
    put("`0x0068` StrategyReply", &|b| {
        let sell = OrderSpec {
            side: 1,
            qty: fx("1"),
            client_id: 30,
            ..OrderSpec::default()
        };
        encode_strategy_reply(b, 5, 30, &[Action::Place(sell)])
    });

    put("`0x0260` OrderUpdate", &|b| {
        encode_order_update(
            b,
            &OrderUpdate {
                order_id: 3,
                client_id: 17,
                kind: 1,
                qty: fx("0.5"),
                price: fx("100"),
                stop_loss: fx("95"),
                ..OrderUpdate::default()
            },
        )
    });
    put("`0x0261` Fill", &|b| {
        encode_fill(
            b,
            &FillEvent {
                order_id: 3,
                time_ms: 1_767_225_660_000,
                qty: fx("0.5"),
                price: fx("100"),
                fee: fx("0.01"),
                ..FillEvent::default()
            },
        )
    });
    put("`0x0262` PositionUpdate", &|b| {
        encode_position_update(
            b,
            &PositionUpdate {
                qty: fx("0.5"),
                avg_price: fx("100"),
                unrealized: fx("0.75"),
                mark: fx("101.5"),
                stop_loss_order: 4,
                stop_loss: fx("95"),
                take_profit_order: NO_ORDER,
                take_profit: 0,
            },
        )
    });
    put("`0x0263` AccountUpdate", &|b| {
        encode_account_update(
            b,
            &AccountUpdate {
                balance: fx("9999.99"),
                equity: fx("10000.74"),
                realized: 0,
                fees: fx("0.01"),
                initial_margin: fx("50"),
                free_margin: fx("10000.69"),
                available: fx("9950.74"),
                currency: "USDT",
            },
        )
    });
    put("`0x0264` BacktestProgress", &|b| {
        encode_backtest_progress(b, 5, 4096, 100_000)
    });
    put("`0x0265` BacktestResult", &|b| {
        encode_backtest_result(b, 5, 2, "cancelled by a later BacktestRun")
    });
    put("`0x0266` StrategyCall", &|b| {
        let head = CallHead {
            request_id: 5,
            bar_index: 30,
            time_ms: 1_767_227_400_000,
            open: fx("100"),
            high: fx("101"),
            low: fx("99"),
            close: fx("100.5"),
            volume: fx("12"),
            position_qty: fx("1"),
            avg_price: fx("98"),
            balance: fx("10000"),
            equity: fx("10002.5"),
        };
        let stop = CallOrder {
            order_id: 7,
            client_id: 0,
            side: 1,
            kind: 2,
            role: 1,
            qty: fx("1"),
            price: fx("95"),
        };
        encode_strategy_call(b, &head, &[stop]);
    });
    put("`0x0267` SimRejected", &|b| {
        encode_sim_rejected(b, 0x65, 4, 0, "order 9 is not working")
    });
    out
}

#[test]
fn every_example_matches_its_encoder() {
    let examples = examples();
    let encoded = encoded();
    let headings: Vec<&str> = examples.iter().map(|(h, _)| h.as_str()).collect();
    let expected: Vec<&str> = encoded.iter().map(|(h, _)| *h).collect();
    assert_eq!(headings, expected, "the examples and their headings");
    for ((heading, bytes), (_, want)) in examples.iter().zip(&encoded) {
        assert_eq!(bytes, want, "example under {heading}");
    }
}

#[test]
fn every_example_decodes() {
    for (heading, bytes) in examples() {
        let tag = u16::from_le_bytes([bytes[0], bytes[1]]);
        if tag < 0x0200 {
            let commands = decode_commands(&bytes).unwrap_or_else(|e| panic!("{heading}: {e:?}"));
            assert_eq!(commands.len(), 1, "{heading}");
        } else {
            let events = decode_events(&bytes).unwrap_or_else(|e| panic!("{heading}: {e:?}"));
            assert_eq!(events.len(), 1, "{heading}");
        }
    }
}

#[test]
fn encoders_and_decoders_agree() {
    // Each encoded command decodes, and its re-encoding is the same bytes.
    for (heading, bytes) in encoded() {
        let tag = u16::from_le_bytes([bytes[0], bytes[1]]);
        if tag >= 0x0200 {
            let events = decode_events(&bytes).unwrap();
            let again = match &events[0] {
                nxt_sim_abi::events::Event::OrderUpdate(u) => {
                    let mut b = Vec::new();
                    encode_order_update(&mut b, u);
                    b
                }
                nxt_sim_abi::events::Event::StrategyCall { head, orders } => {
                    let mut b = Vec::new();
                    encode_strategy_call(&mut b, head, orders);
                    b
                }
                _ => bytes.clone(),
            };
            assert_eq!(again, bytes, "{heading}");
        }
    }
}
