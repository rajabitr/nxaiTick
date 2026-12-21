//! What the host sets about the view: the visible range, a price scale's range, the price
//! precision, the calendar and the side of the price axis; and the PanesChanged event.

mod common;

use common::scenes::sixty_bars;
use common::{chart, set_bars, walk, Host, DAY, HOUR};
use nxt_core::Calendar as CoreCalendar;
use nxt_protocol::{
    encode_set_calendar, encode_set_order_line, encode_set_price_axis_side,
    encode_set_price_precision, encode_set_price_range, encode_set_visible_range, Align, Calendar,
    Dash, DrawOp, Event, OrderKind, OrderLine, OrderStyle, PaneState, ScaleMode, Side, Status,
    TradeSide, ORDER_FROM_SINCE, PRICE_PRECISION_AUTO,
};

fn buf(write: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut out = Vec::new();
    write(&mut out);
    out
}

fn panes_events(host: &Host) -> Vec<Vec<PaneState>> {
    host.events
        .iter()
        .filter_map(|event| match event {
            Event::PanesChanged { panes } => Some(panes.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_visible_range_shows_those_bars_edge_to_edge() {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let (from, to) = (bars[10].time_ms, bars[29].time_ms);
    host.run(&buf(|b| encode_set_visible_range(b, from, to)));
    assert_eq!(host.ranges.last(), Some(&(from, to, 10, 29)));
    // A range between bars starts at the next bar and ends at the one before.
    host.run(&buf(|b| {
        encode_set_visible_range(b, from - 1, to + HOUR - 1)
    }));
    assert_eq!(host.ranges.last(), Some(&(from, to, 10, 29)));
}

#[test]
fn a_visible_range_sent_before_the_bars_waits_for_them() {
    let bars = sixty_bars();
    let mut host = Host::new();
    let (from, to) = (bars[5].time_ms, bars[44].time_ms);
    let mut commands = buf(|b| encode_set_visible_range(b, from, to));
    commands.extend(common::resize(800.0, 400.0, 1.0));
    commands.extend(set_bars(&bars, 2, HOUR));
    host.run(&commands);
    assert_eq!(host.ranges.last(), Some(&(from, to, 5, 44)));
}

#[test]
fn a_price_range_is_kept_and_reported_until_the_scale_is_automatic_again() {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    assert!(
        panes_events(&host).is_empty(),
        "an untouched chart reports nothing"
    );
    host.run(&buf(|b| {
        encode_set_price_range(b, 0, Side::Right, Some((90.0, 110.0)))
    }));
    let reports = panes_events(&host);
    assert_eq!(reports.len(), 1);
    let right = reports[0][0].scales[0];
    assert!(!right.auto);
    assert!((right.from - 90.0).abs() < 1e-9 && (right.to - 110.0).abs() < 1e-9);
    let labels = host.price_labels();
    assert!(labels.len() >= 2, "{labels:?}");
    assert!(labels.iter().all(|(_, text)| {
        let value: f64 = text.parse().unwrap();
        (90.0..=110.0).contains(&value)
    }));
    // Nothing changed: nothing reported.
    host.run(&[]);
    assert!(panes_events(&host).is_empty());
    host.run(&buf(|b| encode_set_price_range(b, 0, Side::Right, None)));
    let reports = panes_events(&host);
    assert_eq!(reports.len(), 1);
    assert!(reports[0][0].scales[0].auto);
}

#[test]
fn a_log_scale_takes_its_range_in_prices() {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    host.run(&chart::scale_mode(0, Side::Right, ScaleMode::Log));
    host.run(&buf(|b| {
        encode_set_price_range(b, 0, Side::Right, Some((50.0, 200.0)))
    }));
    let right = panes_events(&host)[0][0].scales[0];
    assert_eq!(right.mode, ScaleMode::Log);
    assert!((right.from - 50.0).abs() < 1e-9 && (right.to - 200.0).abs() < 1e-9);
    // A log range must stay above zero.
    host.run(&buf(|b| {
        encode_set_price_range(b, 0, Side::Right, Some((-1.0, 200.0)))
    }));
    assert!(panes_events(&host).is_empty());
}

#[test]
fn pane_changes_are_reported() {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    host.run(&chart::add_pane(7, 1.0));
    let reports = panes_events(&host);
    assert_eq!(reports.len(), 1);
    let ids: Vec<(u32, f32)> = reports[0].iter().map(|p| (p.pane_id, p.weight)).collect();
    assert_eq!(ids, [(0, 3.0), (7, 1.0)]);
    host.run(&chart::pane_weights(&[(7, 2.0)]));
    assert_eq!(panes_events(&host)[0][1].weight, 2.0);
}

#[test]
fn a_price_range_for_a_pane_that_does_not_exist_is_refused() {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let commands = buf(|b| encode_set_price_range(b, 9, Side::Right, Some((1.0, 2.0))));
    assert_eq!(host.engine.submit(&commands), Status::BadPayload);
}

#[test]
fn a_precision_wins_over_the_bars_and_auto_gives_it_back() {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let two = host.last_tag().expect("a last-price tag").2;
    assert_eq!(two.split('.').nth(1).map(str::len), Some(2));
    host.run(&buf(|b| encode_set_price_precision(b, 4)));
    let four = host.last_tag().expect("a last-price tag").2;
    assert_eq!(four.split('.').nth(1).map(str::len), Some(4), "{four}");
    // New bars keep the forced precision.
    host.run(&set_bars(&sixty_bars(), 2, HOUR));
    let four = host.last_tag().expect("a last-price tag").2;
    assert_eq!(four.split('.').nth(1).map(str::len), Some(4), "{four}");
    host.run(&buf(|b| {
        encode_set_price_precision(b, PRICE_PRECISION_AUTO)
    }));
    assert_eq!(host.last_tag().expect("a last-price tag").2, two);
}

#[test]
fn the_jalali_calendar_labels_the_time_axis_and_the_crosshair() {
    let bars = walk(400, 3, 10_000, 100, DAY);
    let mut host = Host::with(1200.0, 400.0, 1.0, &bars, DAY);
    host.run(&common::fit());
    let gregorian: Vec<String> = host.time_labels().into_iter().map(|l| l.1).collect();
    host.run(&buf(|b| encode_set_calendar(b, Calendar::Jalali)));
    let jalali: Vec<String> = host.time_labels().into_iter().map(|l| l.1).collect();
    assert_ne!(gregorian, jalali);
    let months = [
        "Far", "Ord", "Kho", "Tir", "Mor", "Sha", "Meh", "Aba", "Aza", "Dey", "Bah", "Esf",
    ];
    assert!(jalali.iter().any(|label| months.contains(&label.as_str())));
    assert!(jalali.iter().any(|label| label == "1406"), "{jalali:?}");
    // The crosshair's time label is a Jalali date.
    let center = host.candles()[200].center();
    let crosshair = host.hover(center, 100.0).expect("a crosshair");
    let (y, m, d) = CoreCalendar::Jalali.date_of(bars[200].time_ms);
    assert_eq!(crosshair.time, format!("{y}-{m:02}-{d:02}"));
    host.run(&buf(|b| encode_set_calendar(b, Calendar::Gregorian)));
    let back: Vec<String> = host.time_labels().into_iter().map(|l| l.1).collect();
    assert_eq!(back, gregorian);
}

#[test]
fn the_price_axis_can_be_on_the_left() {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let right_plot = host.plot().expect("a plot");
    host.run(&buf(|b| encode_set_price_axis_side(b, Side::Left)));
    let plot = host.plot().expect("a plot");
    assert!(plot[0] > 0.0, "the plot starts after the axis: {plot:?}");
    assert_eq!(plot[2], right_plot[2], "the plot keeps its width");
    let labels: Vec<_> = host
        .texts(0)
        .into_iter()
        .filter(|t| t.rgba == host.palette.axis_text && t.style.align == Align::Right)
        .collect();
    assert!(!labels.is_empty());
    assert!(labels.iter().all(|t| t.x < plot[0]));
    let tag = host
        .texts(0)
        .into_iter()
        .find(|t| t.rgba == host.palette.last_label_text)
        .expect("a last-price tag");
    assert!(tag.x < plot[0] && tag.style.align == Align::Right);
    host.run(&buf(|b| encode_set_price_axis_side(b, Side::Right)));
    assert_eq!(host.plot(), Some(right_plot));
}

#[test]
fn a_styled_take_profit_line_has_its_colors_width_dash_and_start() {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let line = 0x26a6_9aff;
    let body = 0x1e22_2dff;
    let text = 0xfedc_baff;
    host.run(&buf(|b| {
        encode_set_order_line(
            b,
            &OrderLine {
                id: 1,
                side: TradeSide::Sell,
                kind: OrderKind::TakeProfit,
                flags: 3,
                price: 101.0,
                price2: None,
                since_ms: bars[30].time_ms,
                qty: "2",
                label: "TP",
                style: Some(OrderStyle {
                    line_rgba: line,
                    body_rgba: body,
                    text_rgba: text,
                    dash: 2,
                    line_width: 2.0,
                    flags: ORDER_FROM_SINCE,
                }),
            },
        )
    }));
    let lines = host.lines_of(1, line);
    let across = lines
        .iter()
        .find(|l| l.at[1] == l.at[3] && l.dash == Dash::Dotted)
        .expect("the line");
    assert_eq!(across.width, 2.0);
    let x30 = host.candles()[30].center();
    assert!(
        (across.at[0] - x30).abs() <= 1.0,
        "{} from {x30}",
        across.at[0]
    );
    assert!(
        !host.rects(1, body).is_empty(),
        "the label box has its fill"
    );
    let texts: Vec<String> = host
        .texts(1)
        .into_iter()
        .filter(|t| t.rgba == text)
        .map(|t| t.text)
        .collect();
    assert_eq!(texts, ["TP", "2"]);
    // A take-profit line without a style is dashed in the profit color.
    host.run(&buf(|b| {
        encode_set_order_line(
            b,
            &OrderLine {
                id: 1,
                side: TradeSide::Sell,
                kind: OrderKind::TakeProfit,
                flags: 3,
                price: 101.0,
                price2: None,
                since_ms: i64::MIN,
                qty: "2",
                label: "TP",
                style: None,
            },
        )
    }));
    let profit = host.palette.profit;
    assert!(host.layers[1].iter().any(|op| matches!(
        op,
        DrawOp::Lines { rgba, dash: Dash::Dashed, lines, .. } if *rgba == profit && lines[0][0] == 0.0
    )));
}

#[test]
fn the_host_can_show_the_crosshair_at_a_time_and_a_price() {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&buf(|b| {
        nxt_protocol::encode_set_crosshair(b, Some((bars[20].time_ms, 100.5)))
    }));
    let crosshair = host.crosshair().expect("a crosshair");
    assert_eq!(crosshair.price, "100.50");
    assert!((crosshair.x - host.candles()[20].center()).abs() <= 1.0);
    assert!(host.events.iter().any(|event| matches!(
        event,
        Event::Crosshair {
            index: 20,
            pane: 0,
            ..
        }
    )));
    host.run(&buf(|b| nxt_protocol::encode_set_crosshair(b, None)));
    assert!(host.crosshair().is_none());
    // The user's pointer takes the place of the host's crosshair.
    host.run(&buf(|b| {
        nxt_protocol::encode_set_crosshair(b, Some((bars[20].time_ms, 100.5)))
    }));
    let moved = host.hover(300.0, 120.0).expect("a crosshair");
    assert_ne!(moved.price, "100.50");
}

fn mode(host: &mut Host, mode: nxt_protocol::CrosshairMode) {
    host.run(&buf(|b| nxt_protocol::encode_set_crosshair_mode(b, mode)));
}

#[test]
fn the_magnet_snaps_the_horizontal_line_to_the_nearest_price_of_the_bar() {
    use nxt_protocol::CrosshairMode;
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let candle = host.candles()[20];
    let (x, wick) = (candle.center(), candle.wick);
    let (high, low) = (wick[1], wick[1] + wick[3]);
    // Normal: the line is at the pointer.
    let at = host.hover(x, high + 4.0).expect("crosshair").y;
    assert!((at - (high + 4.0)).abs() <= 1.0 && (at - high).abs() > 2.0);
    mode(&mut host, CrosshairMode::Magnet);
    let near_high = host.hover(x, high + 3.0).expect("crosshair");
    assert!(
        (near_high.y - high).abs() <= 1.0,
        "{} vs {high}",
        near_high.y
    );
    let near_low = host.hover(x, low - 3.0).expect("crosshair");
    assert!((near_low.y - low).abs() <= 1.0, "{} vs {low}", near_low.y);
    // The label shows the price of the line, and differs from that of the pointer's.
    assert_ne!(near_high.price, near_low.price);
    // Back to normal.
    mode(&mut host, CrosshairMode::Normal);
    let at = host.hover(x, high + 4.0).expect("crosshair").y;
    assert!((at - (high + 4.0)).abs() <= 1.0 && (at - high).abs() > 2.0);
}

#[test]
fn a_hidden_crosshair_draws_nothing_but_still_reports_and_reads_out() {
    use nxt_protocol::CrosshairMode;
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    mode(&mut host, CrosshairMode::Hidden);
    // Nor does a crosshair linked by the host show.
    host.run(&buf(|b| {
        nxt_protocol::encode_set_crosshair(b, Some((bars[30].time_ms, 100.5)))
    }));
    assert!(host.crosshair().is_none());
    assert!(host.lines_of(2, host.palette.crosshair).is_empty());
    let x = host.candles()[20].center();
    assert!(host.hover(x, 100.0).is_none());
    assert!(host.lines_of(2, host.palette.crosshair).is_empty());
    assert!(host
        .texts(2)
        .iter()
        .all(|text| text.rgba != host.palette.crosshair_label_text));
    assert!(host.events.iter().any(|event| matches!(
        event,
        Event::Crosshair {
            index: 20,
            pane: 0,
            ..
        }
    )));
    assert!(!host.readout().is_empty());
    mode(&mut host, CrosshairMode::Normal);
    assert!(host.crosshair().is_some());
}
