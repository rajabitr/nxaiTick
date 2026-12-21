//! Changing a working order between bars: a dragged order line, a moved stop.

use nxt_sim::{
    Broker, Fixed, Instrument, OrderChange, OrderRequest, OrderStatus, OrderType, Role, Side,
    SimBar, SimConfig, SimError,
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

fn broker() -> Broker {
    let mut b = Broker::new(SimConfig::new(fx("10000"))).unwrap();
    b.on_bar(&bar(0, "100", "100.5", "99.5", "100")).unwrap();
    b
}

#[test]
fn a_moved_limit_fills_at_its_new_price() {
    let mut b = broker();
    let id = b
        .place(OrderRequest::limit(Side::Buy, fx("1"), fx("95")))
        .unwrap();
    b.modify(
        id,
        OrderChange {
            price: Some(fx("98")),
            ..OrderChange::default()
        },
    )
    .unwrap();
    assert_eq!(
        b.order(id).unwrap().request.kind,
        OrderType::Limit(fx("98"))
    );
    // The bar reaches 98 but not 95.
    b.on_bar(&bar(1, "100", "100", "97.5", "99")).unwrap();
    assert_eq!(b.fills().len(), 1);
    assert_eq!(b.fills()[0].price, fx("98"));
}

#[test]
fn quantity_is_rounded_to_the_step_and_must_stay_positive() {
    let mut cfg = SimConfig::new(fx("10000"));
    cfg.instrument = Instrument {
        tick_size: Fixed::ZERO,
        qty_step: fx("0.1"),
    };
    let mut b = Broker::new(cfg).unwrap();
    let id = b
        .place(OrderRequest::stop(Side::Buy, fx("1"), fx("105")))
        .unwrap();
    let change = |qty| OrderChange {
        qty: Some(fx(qty)),
        ..OrderChange::default()
    };
    b.modify(id, change("2.37")).unwrap();
    assert_eq!(b.order(id).unwrap().request.qty, fx("2.3"));
    assert!(matches!(
        b.modify(id, change("0.05")),
        Err(SimError::BadOrder(_))
    ));
    // A refused change leaves the order as it was.
    assert_eq!(b.order(id).unwrap().request.qty, fx("2.3"));
}

#[test]
fn a_stop_limit_takes_both_prices() {
    let mut b = broker();
    let id = b
        .place(OrderRequest::stop_limit(
            Side::Buy,
            fx("1"),
            fx("105"),
            fx("106"),
        ))
        .unwrap();
    b.modify(
        id,
        OrderChange {
            price: Some(fx("104")),
            trigger: Some(fx("103")),
            ..OrderChange::default()
        },
    )
    .unwrap();
    assert_eq!(
        b.order(id).unwrap().request.kind,
        OrderType::StopLimit {
            trigger: fx("103"),
            limit: fx("104"),
        }
    );
}

#[test]
fn moving_an_attached_stop_moves_the_exit() {
    let mut b = broker();
    b.place(
        OrderRequest::market(Side::Buy, fx("1"))
            .with_stop_loss(fx("90"))
            .with_take_profit(fx("120")),
    )
    .unwrap();
    b.on_bar(&bar(1, "100", "101", "99", "100")).unwrap();
    let stop = b
        .working_orders()
        .find(|o| o.role == Role::StopLoss)
        .unwrap()
        .id;
    b.modify(
        stop,
        OrderChange {
            price: Some(fx("98")),
            ..OrderChange::default()
        },
    )
    .unwrap();
    // An exit does not carry exits of its own.
    let target = OrderChange {
        take_profit: Some(Some(fx("130"))),
        ..OrderChange::default()
    };
    assert!(matches!(b.modify(stop, target), Err(SimError::BadOrder(_))));
    b.on_bar(&bar(2, "100", "100", "97", "97.5")).unwrap();
    let trade = b.trades().closed()[0];
    assert_eq!(trade.exit_price, fx("98"));
    assert_eq!(trade.exit_reason, Role::StopLoss);
    // The take-profit went with it.
    assert_eq!(b.working_orders().count(), 0);
}

#[test]
fn an_entry_gets_new_exits_before_it_fills() {
    let mut b = broker();
    let id = b
        .place(OrderRequest::limit(Side::Buy, fx("1"), fx("99")).with_stop_loss(fx("90")))
        .unwrap();
    b.modify(
        id,
        OrderChange {
            stop_loss: Some(None),
            take_profit: Some(Some(fx("101"))),
            ..OrderChange::default()
        },
    )
    .unwrap();
    let r = b.order(id).unwrap().request;
    assert_eq!((r.stop_loss, r.take_profit), (None, Some(fx("101"))));
    b.on_bar(&bar(1, "100", "100", "98.5", "99.5")).unwrap();
    let exits: Vec<_> = b.working_orders().map(|o| o.role).collect();
    assert_eq!(exits, vec![Role::TakeProfit]);
}

#[test]
fn what_cannot_be_changed_is_refused() {
    let mut b = broker();
    let market = b.place(OrderRequest::market(Side::Buy, fx("1"))).unwrap();
    let limit = b
        .place(OrderRequest::limit(Side::Sell, fx("1"), fx("120")))
        .unwrap();
    let price = |p| OrderChange {
        price: Some(fx(p)),
        ..OrderChange::default()
    };
    // A market order has no price; a limit has no trigger; prices are positive.
    assert!(matches!(
        b.modify(market, price("1")),
        Err(SimError::BadOrder(_))
    ));
    let trigger = OrderChange {
        trigger: Some(fx("1")),
        ..OrderChange::default()
    };
    assert!(matches!(
        b.modify(limit, trigger),
        Err(SimError::BadOrder(_))
    ));
    assert!(matches!(
        b.modify(limit, price("0")),
        Err(SimError::BadOrder(_))
    ));
    // An order that is no longer working.
    b.on_bar(&bar(1, "100", "101", "99", "100")).unwrap();
    assert_eq!(b.order(market).unwrap().status, OrderStatus::Filled);
    assert!(matches!(
        b.modify(market, OrderChange::default()),
        Err(SimError::BadOrder(_))
    ));
    // An id that was never issued.
    assert!(matches!(
        b.modify(nxt_sim::OrderId(99), OrderChange::default()),
        Err(SimError::BadOrder(_))
    ));
}
