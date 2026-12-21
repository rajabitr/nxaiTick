//! The paper broker through commands and events: what each command does and what the host
//! is told.

use nxt_sim::{Fixed, SimBar};
use nxt_sim_abi::commands::{
    encode_order_cancel, encode_order_modify, encode_order_place, encode_position_close,
    encode_sim_bars, encode_sim_configure, encode_sim_tick, modify_flag, spec_flag, Configure,
    Modify, OrderSpec, ALL_ORDERS,
};
use nxt_sim_abi::events::{decode_events, order_status, reject, Event, OrderUpdate, NO_ORDER};
use nxt_sim_abi::{Engine, Status};

fn fx(s: &str) -> i64 {
    Fixed::parse(s).unwrap().units()
}

fn bar(t: i64, o: &str, h: &str, l: &str, c: &str) -> SimBar {
    let f = |s| Fixed::parse(s).unwrap();
    SimBar {
        time: t,
        open: f(o),
        high: f(h),
        low: f(l),
        close: f(c),
        volume: Fixed::ONE,
    }
}

fn configure(policy: &'static str) -> Configure<'static> {
    Configure {
        balance: fx("10000"),
        leverage: fx("1"),
        maintenance_rate: 0,
        maker_fee_rate: 0,
        taker_fee_rate: fx("0.001"),
        fixed_fee: 0,
        spread: 0,
        tick_size: fx("0.01"),
        qty_step: fx("0.001"),
        slippage_kind: 0,
        slippage_n: 0,
        atr_mult: 0,
        position_mode: 0,
        policy,
        currency: "USD",
    }
}

/// Applies the commands `build` writes and returns the events of the step after them.
fn send(engine: &mut Engine, build: impl FnOnce(&mut Vec<u8>)) -> Vec<String> {
    let mut bytes = Vec::new();
    build(&mut bytes);
    assert_eq!(engine.submit(&bytes), Status::Ok);
    assert_eq!(engine.step(0), Status::Ok);
    decode_events(engine.events_bytes())
        .unwrap()
        .iter()
        .map(|e| format!("{e:?}"))
        .collect()
}

fn decoded(engine: &Engine) -> Vec<Event<'_>> {
    decode_events(engine.events_bytes()).unwrap()
}

fn ready() -> Engine {
    let mut e = Engine::new();
    let events = send(&mut e, |b| {
        encode_sim_configure(b, &configure("conservative"))
    });
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(events[0].starts_with("PositionUpdate"));
    assert!(
        events[1].contains("balance: 1000000000000") && events[1].contains("currency: \"USD\"")
    );
    send(&mut e, |b| {
        encode_sim_bars(b, true, &[bar(0, "100", "101", "99", "100")])
    });
    e
}

fn limit(side: u32, qty: &str, price: &str, client_id: u32) -> OrderSpec {
    OrderSpec {
        side,
        kind: 1,
        qty: fx(qty),
        price: fx(price),
        client_id,
        ..OrderSpec::default()
    }
}

#[test]
fn a_limit_order_rests_fills_and_moves_the_account() {
    let mut e = ready();
    let mut spec = limit(0, "2", "98", 41);
    spec.flags = spec_flag::STOP_LOSS | spec_flag::TAKE_PROFIT;
    spec.stop_loss = fx("90");
    spec.take_profit = fx("110");
    send(&mut e, |b| encode_order_place(b, &spec));
    let events = decoded(&e);
    assert_eq!(
        events,
        vec![Event::OrderUpdate(OrderUpdate {
            order_id: 0,
            client_id: 41,
            status: order_status::WORKING,
            side: 0,
            kind: 1,
            qty: fx("2"),
            price: fx("98"),
            stop_loss: fx("90"),
            take_profit: fx("110"),
            ..OrderUpdate::default()
        })],
        "only the order changed"
    );
    send(&mut e, |b| {
        encode_sim_bars(b, true, &[bar(60, "99", "99.5", "97", "99")])
    });
    let events = decoded(&e);
    let Event::Fill(fill) = events[0] else {
        panic!("{events:?}")
    };
    assert_eq!(
        (fill.order_id, fill.time_ms, fill.price, fill.qty),
        (0, 60, fx("98"), fx("2"))
    );
    assert_eq!(fill.liquidity, 0, "a resting limit is a maker");
    let kinds: Vec<_> = events
        .iter()
        .map(|e| format!("{e:?}")[..12].to_string())
        .collect();
    // The entry filled; its stop-loss and take-profit appeared; then position and account.
    assert_eq!(
        kinds,
        [
            "Fill(FillEve",
            "OrderUpdate(",
            "OrderUpdate(",
            "OrderUpdate(",
            "PositionUpda",
            "AccountUpdat"
        ]
    );
    let Event::PositionUpdate(p) = events[4] else {
        panic!()
    };
    assert_eq!(
        (p.qty, p.avg_price, p.mark, p.unrealized),
        (fx("2"), fx("98"), fx("99"), fx("2"))
    );
    assert_eq!(
        (
            p.stop_loss_order,
            p.stop_loss,
            p.take_profit_order,
            p.take_profit
        ),
        (1, fx("90"), 2, fx("110"))
    );
    let Event::AccountUpdate(a) = events[5] else {
        panic!()
    };
    assert_eq!(a.balance, fx("10000"), "maker fee 0");
    assert_eq!(a.equity, fx("10002"));
}

#[test]
fn dragging_the_stop_line_moves_the_stop_order() {
    let mut e = ready();
    let mut spec = limit(0, "1", "100", 1);
    spec.kind = 0;
    spec.price = 0;
    spec.flags = spec_flag::STOP_LOSS;
    spec.stop_loss = fx("95");
    send(&mut e, |b| encode_order_place(b, &spec));
    send(&mut e, |b| {
        encode_sim_bars(b, true, &[bar(60, "100", "100", "100", "100")])
    });
    let stop = e.paper().working_orders().next().unwrap().id.0;
    let events = send(&mut e, |b| {
        encode_order_modify(
            b,
            &Modify {
                order_id: stop,
                flags: modify_flag::PRICE,
                price: fx("97.5"),
                ..Modify::default()
            },
        )
    });
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(events[0].contains("price: 9750000000") && events[0].contains("role: 1"));
    assert!(events[1].starts_with("PositionUpdate") && events[1].contains("stop_loss: 9750000000"));
    // A bar that changes nothing sends nothing: the moved order is not sent again.
    let events = send(&mut e, |b| {
        encode_sim_bars(b, true, &[bar(90, "100", "100", "100", "100")])
    });
    assert!(events.is_empty(), "{events:?}");
    send(&mut e, |b| {
        encode_sim_bars(b, true, &[bar(120, "99", "99", "96", "96")])
    });
    let fill = decoded(&e).into_iter().find_map(|ev| match ev {
        Event::Fill(f) => Some(f),
        _ => None,
    });
    assert_eq!(fill.unwrap().price, fx("97.5"));
}

#[test]
fn cancel_close_and_tick() {
    let mut e = ready();
    send(&mut e, |b| {
        encode_order_place(b, &limit(0, "1", "90", 1));
        encode_order_place(b, &limit(0, "1", "91", 2));
    });
    let events = send(&mut e, |b| encode_order_cancel(b, ALL_ORDERS));
    assert_eq!(events.len(), 2);
    assert!(events
        .iter()
        .all(|ev| ev.contains("status: 2") && ev.contains("cancel_reason: 1")));
    // A market buy fills at the next price; then half of it is closed by hand.
    let mut market = limit(0, "2", "0", 3);
    market.kind = 0;
    send(&mut e, |b| encode_order_place(b, &market));
    send(&mut e, |b| encode_sim_tick(b, 30, fx("100"), fx("0.1")));
    assert_eq!(e.paper().position().qty, Fixed::from_int(2).unwrap());
    send(&mut e, |b| encode_position_close(b, fx("0.5"), 77));
    let events = decoded(&e);
    assert!(matches!(
        events[0],
        Event::OrderUpdate(OrderUpdate {
            client_id: 77,
            flags: 1,
            side: 1,
            ..
        })
    ));
    send(&mut e, |b| encode_sim_tick(b, 40, fx("101"), 0));
    assert_eq!(e.paper().position().qty, Fixed::parse("1.5").unwrap());
    send(&mut e, |b| encode_position_close(b, 0, 78));
    send(&mut e, |b| encode_sim_tick(b, 50, fx("102"), 0));
    assert!(e.paper().position().is_flat());
    // Nothing left to close.
    let events = send(&mut e, |b| encode_position_close(b, 0, 79));
    assert!(
        events[0].contains("code: 2") && events[0].contains("reference: 79"),
        "{events:?}"
    );
}

/// Writes one command.
type Build = Box<dyn Fn(&mut Vec<u8>)>;

#[test]
fn refusals_name_their_command_and_change_nothing() {
    let mut e = ready();
    let mut bad = configure("conservative");
    bad.leverage = fx("0.5");
    let mut hedged = configure("conservative");
    hedged.position_mode = 1;
    let mut cases: Vec<(Build, u32, u32)> = vec![
        (
            Box::new(move |b| encode_sim_configure(b, &bad)),
            0x60,
            reject::BAD_CONFIG,
        ),
        (
            Box::new(move |b| encode_sim_configure(b, &hedged)),
            0x60,
            reject::NOT_SUPPORTED,
        ),
        (
            Box::new(|b| encode_sim_configure(b, &configure("no-such-policy"))),
            0x60,
            reject::BAD_CONFIG,
        ),
        (
            Box::new(|b| encode_sim_bars(b, true, &[bar(0, "1", "1", "1", "1")])),
            0x61,
            reject::BAD_BAR,
        ),
        (
            Box::new(|b| encode_sim_tick(b, 0, fx("1"), 0)),
            0x62,
            reject::BAD_BAR,
        ),
        (
            Box::new(|b| encode_order_cancel(b, 5)),
            0x65,
            reject::UNKNOWN_ORDER,
        ),
        (
            Box::new(|b| {
                encode_order_modify(
                    b,
                    &Modify {
                        order_id: 5,
                        ..Modify::default()
                    },
                )
            }),
            0x64,
            reject::UNKNOWN_ORDER,
        ),
    ];
    for (k, (build, tag, code)) in cases.drain(..).enumerate() {
        let events = send(&mut e, |b| build(b));
        assert_eq!(events.len(), 1, "case {k}: {events:?}");
        assert!(
            events[0].contains(&format!("tag: {tag}, code: {code},")),
            "case {k}: {events:?}"
        );
    }
    // A refused order is reported as rejected under the host's number, then explained.
    let events = send(&mut e, |b| {
        encode_order_place(b, &limit(0, "0.0001", "99", 12))
    });
    let decoded = decoded(&e);
    assert!(matches!(
        decoded[0],
        Event::OrderUpdate(OrderUpdate {
            order_id: NO_ORDER,
            client_id: 12,
            status: order_status::REJECTED,
            ..
        })
    ));
    assert!(events[1].contains("code: 2, reference: 12"), "{events:?}");
    // The settings are still the first ones.
    assert_eq!(e.paper().config().leverage, Fixed::ONE);
}

#[test]
fn malformed_commands_are_bad_payload() {
    let mut e = Engine::new();
    let mut place = |spec: OrderSpec| {
        let mut b = Vec::new();
        encode_order_place(&mut b, &spec);
        e.submit(&b)
    };
    // A market order with a price; a stop-loss value without its flag; an unknown side.
    let mut s = limit(0, "1", "1", 0);
    s.kind = 0;
    assert_eq!(place(s), Status::BadPayload);
    let mut s = limit(0, "1", "1", 0);
    s.stop_loss = 5;
    assert_eq!(place(s), Status::BadPayload);
    let mut s = limit(0, "1", "1", 0);
    s.side = 2;
    assert_eq!(place(s), Status::BadPayload);
    // Bars out of order, and a bar whose high is below its low.
    let mut b = Vec::new();
    encode_sim_bars(
        &mut b,
        false,
        &[bar(2, "1", "1", "1", "1"), bar(1, "1", "1", "1", "1")],
    );
    assert_eq!(e.submit(&b), Status::BadPayload);
    let mut b = Vec::new();
    encode_sim_bars(&mut b, false, &[bar(1, "1", "1", "2", "1")]);
    assert_eq!(e.submit(&b), Status::BadPayload);
    // Set and remove the same stop-loss at once.
    let mut b = Vec::new();
    let flags = modify_flag::SET_STOP_LOSS | modify_flag::REMOVE_STOP_LOSS;
    encode_order_modify(
        &mut b,
        &Modify {
            order_id: 0,
            flags,
            stop_loss: 1,
            ..Modify::default()
        },
    );
    assert_eq!(e.submit(&b), Status::BadPayload);
}
