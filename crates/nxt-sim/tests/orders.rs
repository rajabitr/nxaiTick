//! One test per order type, policy rule, cost and margin rule, each checked against fills
//! worked out by hand.

use nxt_sim::{
    Broker, CancelReason, Costs, FillPolicy, Fixed, Instrument, Liquidity, OrderRequest,
    OrderStatus, Role, Side, SimBar, SimConfig, SimError, Slippage,
};

fn fx(s: &str) -> Fixed {
    Fixed::parse(s).unwrap()
}

fn bar(t: i64, o: &str, h: &str, l: &str, c: &str) -> SimBar {
    SimBar {
        time: t,
        open: fx(o),
        high: fx(h),
        low: fx(l),
        close: fx(c),
        volume: Fixed::ZERO,
    }
}

fn broker(policy: FillPolicy) -> Broker {
    let mut cfg = SimConfig::new(fx("10000"));
    cfg.policy = policy;
    Broker::new(cfg).unwrap()
}

fn flat_bar(t: i64) -> SimBar {
    bar(t, "100", "100.5", "99.5", "100")
}

#[test]
fn market_fills_at_next_open() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Buy, fx("1"))).unwrap();
    assert!(b.fills().is_empty());
    b.on_bar(&bar(1, "101", "102", "100", "101.5")).unwrap();
    let f = b.fills()[0];
    assert_eq!((f.price, f.bar, f.time), (fx("101"), 1, 1));
    assert_eq!(f.liquidity, Liquidity::Taker);
    assert_eq!(b.position().qty, fx("1"));
    assert_eq!(b.equity(fx("101.5")).unwrap(), fx("10000.5"));
}

#[test]
fn market_fills_at_decision_close() {
    let mut b = broker(FillPolicy::SIGNAL_CLOSE);
    b.on_bar(&bar(0, "100", "101", "99", "100.25")).unwrap();
    b.place(OrderRequest::market(Side::Sell, fx("2"))).unwrap();
    let f = b.fills()[0];
    assert_eq!((f.price, f.bar, f.side), (fx("100.25"), 0, Side::Sell));
    assert_eq!(b.position().qty, fx("-2"));
    // Before any bar, the order waits for the first open.
    let mut b = broker(FillPolicy::SIGNAL_CLOSE);
    b.place(OrderRequest::market(Side::Buy, fx("1"))).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    assert_eq!(b.fills()[0].price, fx("100"));
}

#[test]
fn limit_touch_inclusive_and_strict() {
    // Low exactly at the limit.
    let touch = bar(1, "100", "100.5", "99", "99.5");
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::limit(Side::Buy, fx("1"), fx("99")))
        .unwrap();
    b.on_bar(&touch).unwrap();
    assert_eq!(b.fills()[0].price, fx("99"));
    assert_eq!(b.fills()[0].liquidity, Liquidity::Maker);

    let mut b = broker(FillPolicy::STRICT_TRADE_THROUGH);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::limit(Side::Buy, fx("1"), fx("99")))
        .unwrap();
    b.on_bar(&touch).unwrap();
    assert!(b.fills().is_empty(), "a touch is not a trade-through");
    b.on_bar(&bar(2, "99.5", "100", "98.99", "99.2")).unwrap();
    assert_eq!(
        b.fills()[0].price,
        fx("99"),
        "fills at the limit, not the low"
    );
}

#[test]
fn limit_gap_price_by_policy() {
    // Opens below a buy limit at 99.
    let gap = bar(1, "97", "98", "96", "97.5");
    for (policy, want) in [
        (FillPolicy::CONSERVATIVE, "99"),
        (FillPolicy::PATH, "97"),
        (FillPolicy::OPTIMISTIC, "97"),
    ] {
        let mut b = broker(policy);
        b.on_bar(&flat_bar(0)).unwrap();
        b.place(OrderRequest::limit(Side::Buy, fx("1"), fx("99")))
            .unwrap();
        b.on_bar(&gap).unwrap();
        assert_eq!(b.fills()[0].price, fx(want), "{}", policy.name);
    }
}

#[test]
fn stop_triggers_and_gaps() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::stop(Side::Buy, fx("1"), fx("101")))
        .unwrap();
    b.on_bar(&bar(1, "100", "101.5", "99.8", "101.2")).unwrap();
    assert_eq!(b.fills()[0].price, fx("101"));

    // A gap over the trigger: the open for conservative, the level for next-open.
    for (policy, want) in [
        (FillPolicy::CONSERVATIVE, "103"),
        (FillPolicy::NEXT_OPEN, "101"),
    ] {
        let mut b = broker(policy);
        b.on_bar(&flat_bar(0)).unwrap();
        b.place(OrderRequest::stop(Side::Buy, fx("1"), fx("101")))
            .unwrap();
        b.on_bar(&bar(1, "103", "104", "102", "103.5")).unwrap();
        assert_eq!(b.fills()[0].price, fx(want), "{}", policy.name);
    }
}

#[test]
fn stop_limit_triggers_then_works_as_limit() {
    let mut b = broker(FillPolicy::PATH);
    b.on_bar(&flat_bar(0)).unwrap();
    // Sell stop-limit: trigger 99, limit 99.5. The bar falls through 99 and never comes back
    // to 99.5, so the order is triggered but not filled.
    let id = b
        .place(OrderRequest::stop_limit(
            Side::Sell,
            fx("1"),
            fx("99"),
            fx("99.5"),
        ))
        .unwrap();
    b.on_bar(&bar(1, "99.4", "99.45", "98", "98.5")).unwrap();
    // Open 99.4 is above the trigger; the low end goes to 98 and triggers at 99. The limit
    // 99.5 needs price at or above 99.5 afterwards; the high (99.45) came first (nearest).
    assert!(b.fills().is_empty());
    assert!(b.order(id).unwrap().triggered);
    b.on_bar(&bar(2, "98.6", "99.7", "98.4", "99.6")).unwrap();
    assert_eq!(b.fills()[0].price, fx("99.5"));
    assert_eq!(b.fills()[0].liquidity, Liquidity::Maker);

    // A buy stop-limit whose limit is above the trigger fills at the trigger as a taker.
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::stop_limit(
        Side::Buy,
        fx("1"),
        fx("101"),
        fx("101.5"),
    ))
    .unwrap();
    b.on_bar(&bar(1, "100", "102", "99.9", "101.8")).unwrap();
    assert_eq!(b.fills()[0].price, fx("101"));
    assert_eq!(b.fills()[0].liquidity, Liquidity::Taker);
}

/// A long from 100 with stop 98 and target 103, then a bar that touches both.
fn both_touched(policy: FillPolicy, both: SimBar) -> (Role, Fixed) {
    let mut b = broker(policy);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(
        OrderRequest::market(Side::Buy, fx("1"))
            .with_stop_loss(fx("98"))
            .with_take_profit(fx("103")),
    )
    .unwrap();
    b.on_bar(&flat_bar(1)).unwrap(); // fills at 100, nothing else touched
    b.on_bar(&both).unwrap();
    let t = b.trades().closed()[0];
    (t.exit_reason, t.exit_price)
}

#[test]
fn stop_and_target_in_one_bar() {
    // Open 101: the high (104) is nearer than the low (97).
    let both = bar(2, "101", "104", "97", "100");
    assert_eq!(
        both_touched(FillPolicy::CONSERVATIVE, both),
        (Role::StopLoss, fx("98"))
    );
    assert_eq!(
        both_touched(FillPolicy::NEXT_OPEN, both),
        (Role::StopLoss, fx("98"))
    );
    assert_eq!(
        both_touched(FillPolicy::STRICT_TRADE_THROUGH, both),
        (Role::StopLoss, fx("98"))
    );
    assert_eq!(
        both_touched(FillPolicy::SIGNAL_CLOSE, both),
        (Role::StopLoss, fx("98"))
    );
    assert_eq!(
        both_touched(FillPolicy::OPTIMISTIC, both),
        (Role::TakeProfit, fx("103"))
    );
    assert_eq!(
        both_touched(FillPolicy::PATH, both),
        (Role::TakeProfit, fx("103"))
    );
    // Open 99: the low is nearer, so the path policy also stops out.
    let low_near = bar(2, "99", "104", "97", "100");
    assert_eq!(
        both_touched(FillPolicy::PATH, low_near),
        (Role::StopLoss, fx("98"))
    );
}

#[test]
fn exits_on_the_fill_bar_of_a_resting_entry() {
    // Buy limit 99 fills on the way down to 97: the stop at 98 is below, on the same bar.
    // Then the bar rises to 104, past the target 103.
    let entry = OrderRequest::limit(Side::Buy, fx("1"), fx("99"))
        .with_stop_loss(fx("98"))
        .with_take_profit(fx("103"));
    let down_then_up = bar(1, "99.5", "104", "97", "103.5");
    let run = |policy: FillPolicy, b2: SimBar| {
        let mut b = broker(policy);
        b.on_bar(&flat_bar(0)).unwrap();
        b.place(entry).unwrap();
        b.on_bar(&b2).unwrap();
        let closed = b.trades().closed().to_vec();
        (closed, b.position().qty)
    };
    // Conservative: the stop may fill on the fill bar.
    let (closed, q) = run(FillPolicy::CONSERVATIVE, down_then_up);
    assert_eq!(closed[0].exit_reason, Role::StopLoss);
    assert_eq!(q, Fixed::ZERO);
    // Strict trade-through: exits wait for the next bar.
    let (closed, q) = run(FillPolicy::STRICT_TRADE_THROUGH, down_then_up);
    assert!(closed.is_empty());
    assert_eq!(q, fx("1"));
    // Target only: a bar that dips to fill and then rises past the target.
    let dip_then_up = bar(1, "99.5", "104", "98.5", "103.5");
    let (closed, _) = run(FillPolicy::CONSERVATIVE, dip_then_up);
    assert!(closed.is_empty(), "conservative: no target on the fill bar");
    let (closed, _) = run(FillPolicy::NEXT_OPEN, dip_then_up);
    assert_eq!(closed[0].exit_reason, Role::TakeProfit);
    assert_eq!(closed[0].exit_price, fx("103"));
}

#[test]
fn gapped_exits_by_policy() {
    // Long at 100, stop 98, target 103; the next bar opens at 96 (through the stop) or 105.
    let run = |policy: FillPolicy, gap: SimBar| {
        let mut b = broker(policy);
        b.on_bar(&flat_bar(0)).unwrap();
        b.place(
            OrderRequest::market(Side::Buy, fx("1"))
                .with_stop_loss(fx("98"))
                .with_take_profit(fx("103")),
        )
        .unwrap();
        b.on_bar(&flat_bar(1)).unwrap();
        b.on_bar(&gap).unwrap();
        b.trades().closed()[0].exit_price
    };
    let down = bar(2, "96", "97", "95", "96.5");
    let up = bar(2, "105", "106", "104", "105.5");
    assert_eq!(run(FillPolicy::CONSERVATIVE, down), fx("96"));
    assert_eq!(run(FillPolicy::CONSERVATIVE, up), fx("103"));
    assert_eq!(run(FillPolicy::NEXT_OPEN, down), fx("98"));
    assert_eq!(run(FillPolicy::NEXT_OPEN, up), fx("103"));
    assert_eq!(run(FillPolicy::STRICT_TRADE_THROUGH, down), fx("96"));
    assert_eq!(run(FillPolicy::STRICT_TRADE_THROUGH, up), fx("105"));
}

#[test]
fn user_oco_group() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    let up = b
        .place(OrderRequest::stop(Side::Buy, fx("1"), fx("101")).with_oco(7))
        .unwrap();
    let down = b
        .place(OrderRequest::stop(Side::Sell, fx("1"), fx("99")).with_oco(7))
        .unwrap();
    b.on_bar(&bar(1, "100", "101.2", "99.9", "101")).unwrap();
    assert_eq!(b.order(up).unwrap().status, OrderStatus::Filled);
    assert_eq!(
        b.order(down).unwrap().status,
        OrderStatus::Cancelled(CancelReason::Oco)
    );
}

#[test]
fn reduce_only_is_cut_and_cancelled() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    // Flat: a reduce-only order is cancelled when it would fill.
    let id = b
        .place(OrderRequest::market(Side::Sell, fx("1")).reduce_only())
        .unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    assert_eq!(
        b.order(id).unwrap().status,
        OrderStatus::Cancelled(CancelReason::Flat)
    );
    // Long 1: a reduce-only sell of 3 sells 1.
    b.place(OrderRequest::market(Side::Buy, fx("1"))).unwrap();
    b.on_bar(&flat_bar(2)).unwrap();
    b.place(OrderRequest::market(Side::Sell, fx("3")).reduce_only())
        .unwrap();
    b.on_bar(&flat_bar(3)).unwrap();
    assert_eq!(b.fills().last().unwrap().qty, fx("1"));
    assert!(b.position().is_flat());
}

#[test]
fn closing_by_hand_cancels_attached_exits() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(
        OrderRequest::market(Side::Buy, fx("1"))
            .with_stop_loss(fx("90"))
            .with_take_profit(fx("110")),
    )
    .unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    assert_eq!(b.working_orders().count(), 2);
    b.close_position().unwrap();
    b.on_bar(&flat_bar(2)).unwrap();
    assert!(b.position().is_flat());
    assert_eq!(b.working_orders().count(), 0);
}

#[test]
fn short_trade_and_flip() {
    let mut cfg = SimConfig::new(fx("10000"));
    cfg.costs.taker_fee_rate = fx("0.001");
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Sell, fx("1"))).unwrap();
    b.on_bar(&bar(1, "100", "100", "95", "96")).unwrap(); // short 1 at 100, fee 0.1
    b.place(OrderRequest::market(Side::Buy, fx("3"))).unwrap();
    b.on_bar(&bar(2, "96", "97", "95", "96")).unwrap(); // buy 3 at 96: close 1, open 2
                                                        // Fee 3 × 96 × 0.001 = 0.288: 0.096 to the short, 0.192 to the new long.
    let t = b.trades().closed()[0];
    assert_eq!(t.side, Side::Sell);
    assert_eq!(t.gross, fx("4"));
    assert_eq!(t.fees, fx("0.196"));
    assert_eq!(t.net, fx("3.804"));
    let open = b.trades().open().unwrap();
    assert_eq!(open.side, Side::Buy);
    assert_eq!(open.entry_qty, fx("2"));
    assert_eq!(open.fees, fx("0.192"));
    assert_eq!(b.position().qty, fx("2"));
    assert_eq!(b.position().avg_price().unwrap(), fx("96"));
    assert_eq!(b.balance(), fx("10003.612"));
}

#[test]
fn fees_spread_and_slippage() {
    let mut cfg = SimConfig::new(fx("10000"));
    cfg.costs = Costs {
        maker_fee_rate: fx("0.0002"),
        taker_fee_rate: fx("0.0005"),
        fixed_fee: fx("0.01"),
        spread: fx("0.1"),
        slippage: Slippage::Ticks(2),
    };
    cfg.instrument = Instrument {
        tick_size: fx("0.01"),
        qty_step: fx("0.001"),
    };
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    // 1.2345 rounds down to 1.234. Market buy at the open 100 + 0.05 + 0.02 = 100.07.
    b.place(OrderRequest::market(Side::Buy, fx("1.2345")))
        .unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    let f = b.fills()[0];
    assert_eq!((f.qty, f.price), (fx("1.234"), fx("100.07")));
    // Fee: 1.234 × 100.07 = 123.48638 × 0.0005 = 0.06174319 (up) + 0.01.
    assert_eq!(f.fee, fx("0.07174319"));
    // A sell limit at 100.4 is a maker fill: 100.4 − 0.05.
    b.place(OrderRequest::limit(Side::Sell, fx("1.234"), fx("100.4")))
        .unwrap();
    b.on_bar(&bar(2, "100", "100.5", "99.9", "100.2")).unwrap();
    let f = b.fills()[1];
    assert_eq!(f.price, fx("100.35"));
    assert_eq!(f.liquidity, Liquidity::Maker);
    // 1.234 × 100.35 = 123.8319 × 0.0002 = 0.02476638 + 0.01.
    assert_eq!(f.fee, fx("0.03476638"));
    assert_eq!(f.realized, fx("0.34552"));
    // 10000 + 0.34552 − 0.07174319 − 0.03476638.
    assert_eq!(b.balance(), fx("10000.23901043"));
}

#[test]
fn atr_slippage_uses_the_previous_bar() {
    let mut cfg = SimConfig::new(fx("10000"));
    cfg.costs.slippage = Slippage::Atr {
        mult: fx("0.5"),
        length: 2,
    };
    let mut b = Broker::new(cfg).unwrap();
    // True ranges 2 and 4 (prev close 100, high 103, low 99): ATR(2) = 3.
    b.on_bar(&bar(0, "100", "101", "99", "100")).unwrap();
    b.place(OrderRequest::market(Side::Buy, fx("1"))).unwrap();
    b.on_bar(&bar(1, "100", "103", "99", "102")).unwrap();
    assert_eq!(b.fills()[0].price, fx("100"), "no ATR yet: no slippage");
    b.place(OrderRequest::market(Side::Sell, fx("1"))).unwrap();
    b.on_bar(&bar(2, "102", "102", "101", "101")).unwrap();
    assert_eq!(b.fills()[1].price, fx("100.5"));
}

#[test]
fn margin_rejects_oversized_entries() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    let id = b.place(OrderRequest::market(Side::Buy, fx("101"))).unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    assert_eq!(
        b.order(id).unwrap().status,
        OrderStatus::Cancelled(CancelReason::Margin)
    );
    assert!(b.fills().is_empty());
    b.place(OrderRequest::market(Side::Buy, fx("100"))).unwrap();
    b.on_bar(&flat_bar(2)).unwrap();
    assert_eq!(b.position().qty, fx("100"));
}

#[test]
fn liquidation_at_the_maintenance_level() {
    let mut cfg = SimConfig::new(fx("1000"));
    cfg.leverage = fx("10");
    cfg.maintenance_rate = fx("0.005");
    cfg.policy = FillPolicy::PATH;
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Buy, fx("100"))).unwrap();
    b.on_bar(&flat_bar(1)).unwrap(); // long 100 at 100: value 10000, margin 1000
    assert_eq!(b.initial_margin().unwrap(), fx("1000"));
    assert_eq!(b.available(fx("100")).unwrap(), Fixed::ZERO);
    // Liquidation price: (10000 − 1000) / (100 × 0.995) = 90.45226130653…, rounded up.
    b.on_bar(&bar(2, "95", "96", "85", "88")).unwrap();
    assert_eq!(b.liquidations(), 1);
    let f = *b.fills().last().unwrap();
    assert_eq!(f.role, Role::Liquidation);
    assert_eq!(f.price, fx("90.45226131"));
    assert!(b.position().is_flat());
    // Equity left = maintenance at that price, about 45.
    assert_eq!(b.balance(), fx("45.226131"));
    assert!(!b.balance().is_negative());
}

#[test]
fn short_liquidation_and_gap() {
    let mut cfg = SimConfig::new(fx("1000"));
    cfg.leverage = fx("5");
    cfg.maintenance_rate = fx("0.01");
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Sell, fx("50"))).unwrap();
    b.on_bar(&flat_bar(1)).unwrap(); // short 50 at 100
                                     // Liquidation price (1000 + 5000) / (50 × 1.01) = 118.81…; the bar gaps to 130.
    b.on_bar(&bar(2, "130", "131", "129", "130")).unwrap();
    assert_eq!(b.liquidations(), 1);
    assert_eq!(b.fills().last().unwrap().price, fx("130"));
    assert_eq!(b.balance(), fx("-500"));
    assert!(b.free_margin(fx("130")).unwrap().is_negative());
}

#[test]
fn rejects_bad_input() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    assert!(matches!(
        b.on_bar(&bar(0, "100", "99", "98", "99")),
        Err(SimError::BadBar(_))
    ));
    b.on_bar(&flat_bar(5)).unwrap();
    assert!(matches!(b.on_bar(&flat_bar(5)), Err(SimError::BadBar(_))));
    assert!(matches!(
        b.place(OrderRequest::market(Side::Buy, Fixed::ZERO)),
        Err(SimError::BadOrder(_))
    ));
    assert!(matches!(
        b.place(OrderRequest::limit(Side::Buy, fx("1"), fx("-1"))),
        Err(SimError::BadOrder(_))
    ));
    let mut cfg = SimConfig::new(fx("100"));
    cfg.leverage = fx("10");
    cfg.maintenance_rate = fx("0.1");
    assert!(matches!(Broker::new(cfg), Err(SimError::BadConfig(_))));
}

#[test]
fn cancel_and_end_of_data_close() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    let id = b
        .place(OrderRequest::limit(Side::Buy, fx("1"), fx("50")))
        .unwrap();
    assert!(b.cancel(id));
    assert!(!b.cancel(id));
    b.place(OrderRequest::market(Side::Buy, fx("1"))).unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    b.on_bar(&bar(2, "100", "103", "99", "102")).unwrap();
    b.close_at_last_close().unwrap();
    let t = b.trades().closed()[0];
    assert_eq!(t.exit_reason, Role::EndOfData);
    assert_eq!((t.exit_price, t.exit_bar, t.net), (fx("102"), 2, fx("2")));
}

#[test]
fn fees_round_up() {
    let mut cfg = SimConfig::new(fx("10000"));
    cfg.costs.taker_fee_rate = fx("0.0001");
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Buy, fx("0.01234567")))
        .unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    // 0.01234567 × 100 = 1.234567 × 0.0001 = 0.0001234567 → 0.00012346.
    assert_eq!(b.fills()[0].fee, fx("0.00012346"));
}

#[test]
fn strict_sell_limit_needs_a_trade_above() {
    let mut b = broker(FillPolicy::STRICT_TRADE_THROUGH);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::limit(Side::Sell, fx("1"), fx("101")))
        .unwrap();
    b.on_bar(&bar(1, "100", "101", "99.5", "100.5")).unwrap();
    assert!(b.fills().is_empty(), "a touch of the high is not enough");
    b.on_bar(&bar(2, "100.5", "101.01", "100", "100.2"))
        .unwrap();
    assert_eq!(b.fills()[0].price, fx("101"));
}

#[test]
fn liquidation_level_reserves_the_closing_fee() {
    let mut cfg = SimConfig::new(fx("1000"));
    cfg.leverage = fx("10");
    cfg.maintenance_rate = fx("0.005");
    cfg.costs.taker_fee_rate = fx("0.0004");
    cfg.costs.fixed_fee = fx("1");
    cfg.policy = FillPolicy::PATH;
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Buy, fx("99"))).unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    // Long 99 at 100 paid 3.96 + 1 in fees: balance 995.04.
    assert_eq!(b.balance(), fx("995.04"));
    b.on_bar(&bar(2, "95", "96", "85", "88")).unwrap();
    // (9900 − 995.04 + 1) ÷ (99 × (1 − 0.005 − 0.0004)) = 90.447609…, rounded up.
    let f = *b.fills().last().unwrap();
    assert_eq!(f.role, Role::Liquidation);
    assert_eq!(f.price, fx("90.44760901"));
    // What is left is the maintenance margin, about 44.8, never below zero.
    assert_eq!(b.balance(), fx("44.77156667"));
}

#[test]
fn a_gap_through_the_liquidation_level_beats_resting_stops() {
    // Booked-at-level stops would otherwise get a price the market never offered.
    let mut cfg = SimConfig::new(fx("1000"));
    cfg.leverage = fx("10");
    cfg.maintenance_rate = fx("0.005");
    cfg.policy = FillPolicy::NEXT_OPEN;
    let mut b = Broker::new(cfg).unwrap();
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(OrderRequest::market(Side::Buy, fx("100")).with_stop_loss(fx("85")))
        .unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    b.on_bar(&bar(2, "80", "81", "79", "80")).unwrap();
    let f = *b.fills().last().unwrap();
    assert_eq!((f.role, f.price), (Role::Liquidation, fx("80")));
    assert_eq!(b.liquidations(), 1);
}

#[test]
fn a_flip_cancels_the_old_exits() {
    let mut b = broker(FillPolicy::CONSERVATIVE);
    b.on_bar(&flat_bar(0)).unwrap();
    b.place(
        OrderRequest::market(Side::Buy, fx("1"))
            .with_stop_loss(fx("90"))
            .with_take_profit(fx("110")),
    )
    .unwrap();
    b.on_bar(&flat_bar(1)).unwrap();
    b.place(OrderRequest::market(Side::Sell, fx("2"))).unwrap();
    b.on_bar(&flat_bar(2)).unwrap();
    assert_eq!(b.position().qty, fx("-1"));
    assert_eq!(b.working_orders().count(), 0);
    let flat = OrderStatus::Cancelled(CancelReason::Flat);
    assert!(b
        .orders()
        .iter()
        .filter(|o| o.role != Role::Entry)
        .all(|o| o.status == flat));
}
