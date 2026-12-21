//! The trading overlay through the whole engine: lines and trades in, drags and clicks out.
//! Everything is read back from the frames and the events, as a host sees them.

mod common;

use common::scenes::sixty_bars;
use common::scenes::trading::overlay;
use common::{draw, mouse, mouse_move, pointer_of, Host, HOUR};
use nxt_protocol::{
    encode_clear_trading, encode_remove_order_line, encode_replay_start, encode_set_position_line,
    encode_set_trades, trading_scope, Cursor, Dash, DragPhase, DrawOp, Event, Key, PointerKind,
    PointerType, PositionLine, TradeMark, TradeSide,
};

const X: f32 = 200.0;

fn chart() -> Host {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&overlay(&bars));
    host
}

/// The height of the first line across the plot in `rgba` and `dash` in `layer`.
fn level(host: &Host, layer: usize, rgba: u32, dash: Dash) -> Option<f32> {
    host.layers[layer].iter().find_map(|op| match op {
        DrawOp::Lines {
            rgba: r,
            dash: d,
            lines,
            ..
        } if *r == rgba && *d == dash && lines[0][0] == 0.0 && lines[0][1] == lines[0][3] => {
            Some(lines[0][1])
        }
        _ => None,
    })
}

/// The center of the close or cancel button drawn in `rgba`.
fn button(host: &Host, rgba: u32) -> (f32, f32) {
    host.layers[1]
        .iter()
        .find_map(|op| match op {
            DrawOp::Text { style, x, y, text } if text == "\u{d7}" && style.rgba == rgba => {
                Some((*x, *y))
            }
            _ => None,
        })
        .expect("a button")
}

fn buy_limit(host: &Host) -> f32 {
    level(host, 1, host.palette.buy, Dash::Dashed).expect("the buy limit's line")
}

/// A move with the primary button held.
fn held(x: f32, y: f32) -> Vec<u8> {
    pointer_of(PointerKind::Move, PointerType::Mouse, 1, x, y, 1)
}

fn trading_events(host: &Host) -> Vec<Event> {
    host.events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::OrderLineDragged { .. }
                    | Event::OrderCancelClicked { .. }
                    | Event::PositionCloseClicked { .. }
                    | Event::PositionLevelDragged { .. }
                    | Event::TradeClicked { .. }
            )
        })
        .cloned()
        .collect()
}

fn dragged(id: u32, price: f64, phase: DragPhase) -> Event {
    Event::OrderLineDragged {
        id,
        which: 0,
        price,
        phase,
    }
}

#[test]
fn a_drag_moves_an_order_line_and_reports_each_price() {
    let mut host = chart();
    let y = buy_limit(&host);
    let view = host.engine.view_state();

    host.run(&mouse(PointerKind::Down, X, y + 2.0));
    assert!(trading_events(&host).is_empty(), "a press sends nothing");
    assert_eq!(
        host.repainted,
        [false, true, true],
        "the line moves to the overlay"
    );
    assert_eq!(host.cursor, Cursor::ResizeVertical);
    assert_eq!(level(&host, 1, host.palette.buy, Dash::Dashed), None);
    assert_eq!(level(&host, 2, host.palette.buy, Dash::Dashed), Some(y));

    host.run(&held(X, y - 28.0));
    let events = trading_events(&host);
    let [Event::OrderLineDragged {
        id: 1,
        which: 0,
        price,
        phase: DragPhase::Moving,
    }] = events[..]
    else {
        panic!("one move: {events:?}");
    };
    assert_eq!(
        price,
        (price * 100.0).round() / 100.0,
        "two decimals: {price}"
    );
    assert_eq!(
        host.repainted,
        [false, false, true],
        "a move repaints the overlay only"
    );
    // The grab point stays under the pointer: the line is 30 pixels up, not 28.
    assert_eq!(
        level(&host, 2, host.palette.buy, Dash::Dashed),
        Some(y - 30.0)
    );

    host.run(&held(X, y - 28.0));
    assert!(
        trading_events(&host).is_empty(),
        "the same price is not sent again"
    );

    host.run(&mouse(PointerKind::Up, X, y - 28.0));
    assert_eq!(trading_events(&host), [dragged(1, price, DragPhase::Done)]);
    assert_eq!(host.repainted, [false, true, true]);
    assert_eq!(
        level(&host, 1, host.palette.buy, Dash::Dashed),
        Some(y - 30.0)
    );
    assert_eq!(host.engine.view_state(), view, "the chart did not pan");
}

#[test]
fn escape_or_a_cancelled_pointer_puts_the_line_back() {
    for cancel in [
        draw::key(Key::Escape),
        pointer_of(PointerKind::Cancel, PointerType::Mouse, 1, X, 0.0, 0),
    ] {
        let mut host = chart();
        let y = buy_limit(&host);
        host.run(&mouse(PointerKind::Down, X, y));
        host.run(&held(X, y + 40.0));
        let events = trading_events(&host);
        assert!(matches!(events[..], [Event::OrderLineDragged { .. }]));
        host.run(&cancel);
        let Event::OrderLineDragged { price: before, .. } = events[0] else {
            unreachable!()
        };
        let events = trading_events(&host);
        let [Event::OrderLineDragged {
            id: 1,
            phase: DragPhase::Cancelled,
            price,
            ..
        }] = events[..]
        else {
            panic!("a cancel: {events:?}");
        };
        assert_ne!(price, before, "the price before the drag");
        assert_eq!(buy_limit(&host), y);
        host.run(&mouse(PointerKind::Up, X, y + 40.0));
        assert!(trading_events(&host).is_empty());
    }
}

#[test]
fn buttons_send_their_clicks_and_take_the_press() {
    let mut host = chart();
    let view = host.engine.view_state();
    let (x, y) = button(&host, host.palette.buy);
    // The first button in the buy color is the limit order's; the position's comes later.
    host.run(&mouse(PointerKind::Down, x, y));
    host.run(&held(x - 100.0, y + 10.0));
    host.run(&mouse(PointerKind::Up, x - 100.0, y + 10.0));
    assert_eq!(
        host.engine.view_state(),
        view,
        "the press did not start a pan"
    );

    let mut host = chart();
    host.run(&mouse(PointerKind::Down, x, y));
    assert_eq!(trading_events(&host), [Event::OrderCancelClicked { id: 1 }]);

    let mut host = chart();
    let (x, y) = host.layers[1]
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { x, y, text, .. } if text == "\u{d7}" => Some((*x, *y)),
            _ => None,
        })
        .next_back()
        .expect("the position's button");
    host.run(&mouse_move(x, y));
    assert_eq!(host.cursor, Cursor::Pointer);
    host.run(&mouse(PointerKind::Down, x, y));
    assert_eq!(
        trading_events(&host),
        [Event::PositionCloseClicked { id: 1 }]
    );
}

#[test]
fn a_position_s_stop_and_target_are_dragged_apart() {
    let mut host = chart();
    for (which, rgba) in [(0, host.palette.loss), (1, host.palette.profit)] {
        let y = level(&host, 1, rgba, Dash::Dashed).expect("the level");
        host.run(&mouse(PointerKind::Down, X, y));
        host.run(&held(X, y + 10.0));
        host.run(&mouse(PointerKind::Up, X, y + 10.0));
        let events = trading_events(&host);
        let [Event::PositionLevelDragged {
            id: 1,
            which: w,
            phase: DragPhase::Done,
            ..
        }] = events[..]
        else {
            panic!("a drop: {events:?}");
        };
        assert_eq!(w, which);
        assert_eq!(level(&host, 1, rgba, Dash::Dashed), Some(y + 10.0));
    }
}

#[test]
fn a_level_that_cannot_be_dragged_leaves_the_press_to_the_chart() {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut commands = Vec::new();
    encode_set_position_line(
        &mut commands,
        &PositionLine {
            id: 9,
            side: TradeSide::Sell,
            flags: 0,
            pnl_sign: -1,
            price: bars[59].close,
            stop: Some(bars[59].close + 1.0),
            target: None,
            since_ms: i64::MIN,
            qty: "",
            pnl: "",
        },
    );
    host.run(&commands);
    let y = level(&host, 1, host.palette.loss, Dash::Dashed).expect("the stop");
    let view = host.engine.view_state();
    host.run(&mouse_move(X, y));
    assert_eq!(host.cursor, Cursor::Crosshair);
    host.run(&mouse(PointerKind::Down, X, y));
    host.run(&held(X + 80.0, y));
    host.run(&mouse(PointerKind::Up, X + 80.0, y));
    assert!(trading_events(&host).is_empty());
    assert_ne!(host.engine.view_state(), view, "the chart panned");
}

#[test]
fn a_trade_s_marker_reports_its_click_and_the_chart_still_pans() {
    let mut host = chart();
    // The entry marker of the first trade: a buy, its tip at the entry price.
    let tip = host.layers[1]
        .iter()
        .find_map(|op| match op {
            DrawOp::Path { fill, points, .. } if *fill == host.palette.buy => Some(points[0]),
            _ => None,
        })
        .expect("the buy markers");
    let view = host.engine.view_state();
    host.run(&mouse_move(tip[0], tip[1] + 3.0));
    assert_eq!(host.cursor, Cursor::Pointer);
    host.run(&mouse(PointerKind::Down, tip[0], tip[1] + 3.0));
    assert_eq!(trading_events(&host), [Event::TradeClicked { index: 0 }]);
    host.run(&held(tip[0] + 60.0, tip[1]));
    host.run(&mouse(PointerKind::Up, tip[0] + 60.0, tip[1]));
    assert_ne!(host.engine.view_state(), view, "the press was not taken");
}

#[test]
fn the_cursor_shows_what_a_press_would_do() {
    let mut host = chart();
    let y = buy_limit(&host);
    host.run(&mouse_move(X, y + 3.0));
    assert_eq!(host.cursor, Cursor::ResizeVertical);
    host.run(&mouse_move(X, y + 12.0));
    assert_eq!(host.cursor, Cursor::Crosshair);
}

#[test]
fn a_drawing_tool_takes_the_press_before_the_overlay() {
    let mut host = chart();
    let y = buy_limit(&host);
    host.run(&draw::tool(10, false));
    host.run(&mouse_move(X, y));
    assert_ne!(host.cursor, Cursor::ResizeVertical);
    host.run(&mouse(PointerKind::Down, X, y));
    host.run(&held(X + 50.0, y + 20.0));
    host.run(&mouse(PointerKind::Up, X + 50.0, y + 20.0));
    assert!(trading_events(&host).is_empty());
    assert_eq!(buy_limit(&host), y);
}

#[test]
fn removing_the_dragged_line_ends_the_drag_without_an_event() {
    let mut host = chart();
    let y = buy_limit(&host);
    host.run(&mouse(PointerKind::Down, X, y));
    let mut remove = Vec::new();
    encode_remove_order_line(&mut remove, 1);
    host.run(&remove);
    assert_eq!(level(&host, 2, host.palette.buy, Dash::Dashed), None);
    host.run(&mouse(PointerKind::Up, X, y + 20.0));
    assert!(trading_events(&host).is_empty());
}

#[test]
fn a_replay_hides_what_comes_after_its_cursor() {
    let bars = sixty_bars();
    let mut host = chart();
    let count = |host: &Host, rgba: u32| -> usize {
        host.layers[1]
            .iter()
            .map(|op| match op {
                DrawOp::Path { fill, points, .. } if *fill == rgba => points.len() / 3,
                _ => 0,
            })
            .sum()
    };
    let palette = host.palette;
    // Two buy entries, one sell entry, one exit at a profit and one at a loss.
    assert_eq!(count(&host, palette.buy), 2);
    assert_eq!(count(&host, palette.sell), 1);
    assert_eq!(count(&host, palette.profit), 1);
    assert_eq!(count(&host, palette.loss), 1);
    assert!(level(&host, 1, palette.profit, Dash::Dashed).is_some());

    // At bar 30: the second trade has entered and not left, the third has not entered,
    // the position (opened at bar 40) is not there yet.
    let mut start = Vec::new();
    encode_replay_start(&mut start, bars[30].time_ms, 0);
    host.run(&start);
    assert_eq!(count(&host, palette.buy), 1);
    assert_eq!(count(&host, palette.sell), 1);
    assert_eq!(count(&host, palette.profit), 1);
    assert_eq!(count(&host, palette.loss), 0, "no exit after the cursor");
    assert_eq!(level(&host, 1, palette.profit, Dash::Dashed), None);
    assert_eq!(level(&host, 1, palette.loss, Dash::Dashed), None);
    assert!(level(&host, 1, palette.buy, Dash::Dashed).is_some());
}

#[test]
fn trades_are_appended_replaced_and_cleared() {
    let bars = sixty_bars();
    let mut host = chart();
    let markers = |host: &Host| -> usize {
        host.layers[1]
            .iter()
            .map(|op| match op {
                DrawOp::Path { points, .. } => points.len() / 3,
                _ => 0,
            })
            .sum()
    };
    assert_eq!(markers(&host), 5);
    let trade = TradeMark {
        entry_ms: bars[50].time_ms,
        entry_price: bars[50].close,
        exit: None,
        side: TradeSide::Sell,
        result: 0,
        label: "",
    };
    let mut append = Vec::new();
    encode_set_trades(&mut append, true, &[trade]);
    host.run(&append);
    assert_eq!(markers(&host), 6);
    let mut replace = Vec::new();
    encode_set_trades(&mut replace, false, &[trade]);
    host.run(&replace);
    assert_eq!(markers(&host), 1);
    // A click on its marker is index 0 of the list now held.
    let mut clear = Vec::new();
    encode_clear_trading(&mut clear, trading_scope::TRADES);
    host.run(&clear);
    assert_eq!(markers(&host), 0);
    assert!(level(&host, 1, host.palette.buy, Dash::Dashed).is_some());
    let mut clear = Vec::new();
    encode_clear_trading(&mut clear, trading_scope::ALL);
    host.run(&clear);
    assert_eq!(level(&host, 1, host.palette.buy, Dash::Dashed), None);
    assert_eq!(level(&host, 1, host.palette.buy, Dash::Solid), None);
}

#[test]
fn a_press_during_a_drag_ends_it_where_it_is() {
    let mut host = chart();
    let y = buy_limit(&host);
    host.run(&mouse(PointerKind::Down, X, y));
    host.run(&held(X, y - 40.0));
    // The release is lost; the pointer leaves and comes back with a new press elsewhere.
    host.run(&mouse(PointerKind::Leave, X, -5.0));
    host.run(&mouse(PointerKind::Down, X + 100.0, 300.0));
    let events = trading_events(&host);
    assert!(
        matches!(
            events[..],
            [Event::OrderLineDragged {
                id: 1,
                phase: DragPhase::Done,
                ..
            }]
        ),
        "{events:?}"
    );
    assert_eq!(buy_limit(&host), y - 40.0);
}

#[test]
fn a_line_or_a_trade_at_the_cursor_is_shown() {
    let bars = sixty_bars();
    let mut host = chart();
    let palette = host.palette;
    // The position, at prices in view at bar 40, and the third trade start at bar 40.
    let price = bars[40].close;
    let mut position = Vec::new();
    encode_set_position_line(
        &mut position,
        &PositionLine {
            id: 1,
            side: TradeSide::Buy,
            flags: 0,
            pnl_sign: 0,
            price,
            stop: Some(price - 0.5),
            target: Some(price + 0.5),
            since_ms: bars[40].time_ms,
            qty: "1",
            pnl: "",
        },
    );
    host.run(&position);
    for (at, shown) in [(39, false), (40, true)] {
        let mut start = Vec::new();
        encode_replay_start(&mut start, bars[at].time_ms, 0);
        host.run(&start);
        assert_eq!(
            level(&host, 1, palette.profit, Dash::Dashed).is_some(),
            shown,
            "bar {at}"
        );
        assert_eq!(
            level(&host, 1, palette.loss, Dash::Dashed).is_some(),
            shown,
            "bar {at}"
        );
        assert_eq!(
            level(&host, 1, palette.buy, Dash::Solid).is_some(),
            shown,
            "bar {at}"
        );
    }
    let buys: usize = host.layers[1]
        .iter()
        .map(|op| match op {
            DrawOp::Path { fill, points, .. } if *fill == palette.buy => points.len() / 3,
            _ => 0,
        })
        .sum();
    assert_eq!(buys, 2);
}

#[test]
fn a_trade_after_the_cursor_takes_no_click() {
    let bars = sixty_bars();
    let mut host = chart();
    let at = |entry_ms| TradeMark {
        entry_ms,
        entry_price: bars[30].close,
        exit: None,
        side: TradeSide::Buy,
        result: 0,
        label: "",
    };
    // The second trade is one millisecond after the cursor, in the same place as the first.
    let mut commands = Vec::new();
    encode_set_trades(
        &mut commands,
        false,
        &[at(bars[30].time_ms), at(bars[30].time_ms + 1)],
    );
    encode_replay_start(&mut commands, bars[30].time_ms, 0);
    host.run(&commands);
    let tips: Vec<[f32; 2]> = host.layers[1]
        .iter()
        .filter_map(|op| match op {
            DrawOp::Path { fill, points, .. } if *fill == host.palette.buy => Some(points[0]),
            _ => None,
        })
        .collect();
    let [tip] = tips[..] else {
        panic!("one marker shown: {tips:?}");
    };
    host.run(&mouse(PointerKind::Down, tip[0], tip[1] + 3.0));
    assert_eq!(trading_events(&host), [Event::TradeClicked { index: 0 }]);
}

#[test]
fn another_pointer_does_not_move_the_drag() {
    let mut host = chart();
    let y = buy_limit(&host);
    host.run(&mouse(PointerKind::Down, X, y));
    let other = |kind, y| pointer_of(kind, PointerType::Touch, 2, X + 50.0, y, 1);
    host.run(&other(PointerKind::Move, y - 40.0));
    host.run(&other(PointerKind::Up, y - 40.0));
    host.run(&other(PointerKind::Cancel, y - 40.0));
    assert!(trading_events(&host).is_empty());
    assert_eq!(level(&host, 2, host.palette.buy, Dash::Dashed), Some(y));
    host.run(&mouse(PointerKind::Up, X, y));
    let events = trading_events(&host);
    assert!(
        matches!(
            events[..],
            [Event::OrderLineDragged {
                id: 1,
                phase: DragPhase::Done,
                ..
            }]
        ),
        "{events:?}"
    );
    assert_eq!(buy_limit(&host), y);
}
