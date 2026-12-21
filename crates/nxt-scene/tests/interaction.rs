//! What the pointer and the wheel do: panning, zooming, the crosshair, the readout and the
//! cursor. Everything is read back from the frames, as a host sees it.

mod common;

use common::{
    bar, fit, mouse, mouse_drag, mouse_move, pointer_of, resize, set_bars, touch, walk, wheel,
    Crosshair, Host, HOUR,
};
use nxt_core::{format_date_time, format_price, format_volume};
use nxt_protocol::{modifier, Bar, Cursor, PointerKind, PointerType};
use nxt_scene::theme::DARK;
use nxt_scene::{AXIS_DRAG_GAIN, PINCH_GAIN, WHEEL_GAIN};

const PLOT_W: f32 = 742.0;
const PLOT_H: f32 = 372.0;

/// Hourly bars. Sixty of them are the series of the golden frames, around 100.00; a longer
/// series walks around 500.00 and stays between 100 and 1,000, so that every label has six
/// characters and the price axis keeps its width wherever the chart is scrolled to.
fn bars(count: usize) -> Vec<Bar> {
    let start = if count <= 60 { 10_000 } else { 50_000 };
    walk(count, 7, start, 100, HOUR)
}

/// A chart of 800 × 400 with `count` hourly bars around 100.00: the plot is 742 × 372.
fn chart(count: usize) -> Host {
    let host = Host::with(800.0, 400.0, 1.0, &bars(count), HOUR);
    assert_eq!(host.plot(), Some([0.0, 0.0, PLOT_W, PLOT_H]));
    host
}

/// The crosshair's time label for bar `index`.
fn time_label(index: usize) -> String {
    let mut label = String::new();
    format_date_time(&mut label, common::START + index as i64 * HOUR, HOUR);
    label
}

/// The bar whose time the crosshair shows.
fn index_of(crosshair: &Crosshair) -> usize {
    (0..100_000)
        .find(|&index| time_label(index) == crosshair.time)
        .expect("a bar with that time")
}

fn hover(host: &mut Host, x: f32, y: f32) -> Crosshair {
    host.hover(x, y).expect("a crosshair")
}

/// Distance between the centers of two neighboring bars, read from the picture.
fn spacing(host: &Host) -> f64 {
    let candles = host.candles();
    assert!(
        candles.len() > 6,
        "too few bars to measure: {}",
        candles.len()
    );
    let inner = &candles[1..candles.len() - 1];
    f64::from(inner[inner.len() - 1].center() - inner[0].center()) / (inner.len() - 1) as f64
}

/// The zoom factor of an amount, as the engine documents it.
fn factor(amount: f64) -> f64 {
    (2.0 + amount) / (2.0 - amount)
}

/// How far two readings of an unchanged bar spacing may differ: the spacing is read from
/// bars drawn on whole pixels.
const SAME: f64 = 0.004;

fn close_to(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual / expected - 1.0).abs() <= tolerance
}

/// Pixels per unit of price, read from the price labels.
fn price_density(host: &Host) -> f64 {
    let labels = host.price_labels();
    let (top, bottom) = (&labels[0], &labels[labels.len() - 1]);
    let prices = top.1.parse::<f64>().unwrap() - bottom.1.parse::<f64>().unwrap();
    f64::from(bottom.0 - top.0) / prices
}

// --- crosshair ---

#[test]
fn the_crosshair_snaps_to_the_middle_of_the_hovered_bar() {
    let mut host = chart(60);
    let candles = host.candles();
    assert_eq!(candles.len(), 60);
    let mut seen = std::collections::BTreeSet::new();
    for step in 0..371 {
        let (x, y) = (1.0 + 2.0 * step as f32, 3.3 + 0.97 * step as f32);
        let crosshair = hover(&mut host, x, y);
        let nearest = candles
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (a.1.center() - x)
                    .abs()
                    .total_cmp(&(b.1.center() - x).abs())
            })
            .map(|(index, _)| index)
            .unwrap();
        // Half a pixel either way: the picture is in whole pixels, the pointer is not.
        let border = (candles[nearest].center() - x).abs() > 5.4;
        if !border {
            assert_eq!(crosshair.x, candles[nearest].center(), "at {x}");
            assert_eq!(crosshair.time, time_label(nearest), "at {x}");
            seen.insert(nearest);
        }
        assert_eq!(
            crosshair.y,
            y.floor() + 0.5,
            "the line is on the pointer's pixel"
        );
    }
    assert_eq!(seen.len(), 60);
    // Left of the first bar and right of the last one it stays on them.
    assert_eq!(hover(&mut host, 0.0, 10.0).time, time_label(0));
    assert_eq!(hover(&mut host, 741.5, 10.0).time, time_label(59));
}

#[test]
fn the_crosshair_lines_are_dashed_and_span_the_plot() {
    let mut host = chart(60);
    hover(&mut host, 300.0, 100.0);
    let lines = host.lines(2);
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert_eq!(line.rgba, DARK.crosshair);
        assert_eq!(line.dash, nxt_protocol::Dash::Dashed);
    }
    assert_eq!([lines[0].at[1], lines[0].at[3]], [0.0, PLOT_H]);
    assert_eq!([lines[1].at[0], lines[1].at[2]], [0.0, PLOT_W]);
}

#[test]
fn the_crosshair_is_shown_only_over_the_plot_and_not_during_a_drag() {
    let mut host = chart(60);
    assert_eq!(host.crosshair(), None, "nothing hovers at first");
    assert!(host.hover(300.0, 100.0).is_some());
    // Over the axes and the corner.
    assert_eq!(host.hover(760.0, 100.0), None);
    assert_eq!(host.hover(300.0, 380.0), None);
    assert_eq!(host.hover(760.0, 380.0), None);
    assert!(host.hover(741.0, 371.0).is_some());
    assert_eq!(
        host.hover(742.0, 100.0),
        None,
        "the first pixel of the axis"
    );
    assert_eq!(host.hover(100.0, 372.0), None);
    assert!(host.hover(0.0, 0.0).is_some());
    assert_eq!(host.hover(-1.0, 5.0), None, "outside the area");

    // Leave hides it.
    host.hover(300.0, 100.0);
    host.run(&mouse(PointerKind::Leave, 300.0, 100.0));
    assert_eq!(host.crosshair(), None);
    assert_eq!(host.repainted, [false, false, true]);

    // A button going down hides it, the button going up brings it back.
    host.hover(300.0, 100.0);
    host.run(&mouse(PointerKind::Down, 300.0, 100.0));
    assert_eq!(host.crosshair(), None);
    host.run(&pointer_of(
        PointerKind::Move,
        PointerType::Mouse,
        1,
        320.0,
        100.0,
        1,
    ));
    assert_eq!(host.crosshair(), None);
    host.run(&mouse(PointerKind::Up, 320.0, 110.0));
    assert_eq!(host.crosshair().map(|c| c.y), Some(110.5));
}

#[test]
fn a_pen_moves_the_crosshair_and_a_finger_does_not() {
    let mut host = chart(60);
    host.run(&pointer_of(
        PointerKind::Move,
        PointerType::Pen,
        4,
        300.0,
        100.0,
        0,
    ));
    assert!(host.crosshair().is_some());
    host.run(&pointer_of(
        PointerKind::Leave,
        PointerType::Pen,
        4,
        300.0,
        100.0,
        0,
    ));
    assert_eq!(host.crosshair(), None);

    let last = host.readout_line();
    for kind in [
        PointerKind::Move,
        PointerKind::Down,
        PointerKind::Move,
        PointerKind::Up,
    ] {
        host.run(&touch(kind, 7, 200.0, 150.0));
        assert_eq!(host.crosshair(), None, "{kind:?}");
        assert_eq!(
            host.readout_line(),
            last,
            "the readout stays on the last bar"
        );
    }
}

#[test]
fn without_bars_there_is_no_crosshair() {
    let mut host = Host::new();
    host.run(&resize(800.0, 400.0, 1.0));
    assert_eq!(host.hover(300.0, 100.0), None);
    assert_eq!(host.layers[2], []);
    assert_eq!(host.cursor, Cursor::Crosshair);
}

#[test]
fn the_crosshair_labels_sit_on_the_axes() {
    let mut host = chart(60);
    let last_close = bars(60)[59].close;
    let line = host.last_line().expect("the line of the last price");
    // The label at the height of the last-price line shows the last close, give or take
    // the price of a pixel (a label step of 2.00 is 72 pixels).
    let crosshair = hover(&mut host, 300.0, line.at[1]);
    let price: f64 = crosshair.price.parse().unwrap();
    assert!(
        (price - last_close).abs() <= 0.03,
        "{price} for {last_close}"
    );
    let above: f64 = hover(&mut host, 300.0, line.at[1] - 36.0)
        .price
        .parse()
        .unwrap();
    assert!(
        (above - price - 1.0).abs() <= 0.03,
        "36 pixels up is 1.00 more: {above}"
    );

    let crosshair = hover(&mut host, 300.0, 100.0);
    let labels = host.rects(2, DARK.crosshair_label);
    assert_eq!(labels.len(), 2);
    // The price label covers the width of the axis around the pointer's height.
    assert_eq!(labels[0], [PLOT_W, 91.0, 800.0 - PLOT_W, 18.0]);
    // The time label is under the bar, in the time axis.
    let [x, y, width, height] = labels[1];
    assert_eq!((y, height), (PLOT_H + 4.0, 20.0));
    assert_eq!(
        width,
        16.0 * 7.0 + 12.0,
        "sixteen characters and the padding"
    );
    assert!((x + width / 2.0 - crosshair.x).abs() <= 0.5);
    let texts = host.texts(2);
    let label = texts
        .iter()
        .find(|text| text.text == crosshair.time)
        .unwrap();
    assert_eq!(
        (label.x, label.y),
        ((x + width / 2.0).round(), PLOT_H + 14.0)
    );

    // At the edges of the plot both labels stay inside.
    hover(&mut host, 1.0, 1.0);
    let labels = host.rects(2, DARK.crosshair_label);
    assert_eq!((labels[0][1], labels[1][0]), (0.0, 0.0));
    hover(&mut host, 741.0, 371.0);
    let labels = host.rects(2, DARK.crosshair_label);
    assert_eq!(labels[0][1] + labels[0][3], PLOT_H);
    assert_eq!(labels[1][0] + labels[1][2], PLOT_W);
}

// --- readout ---

/// The readout the engine must show for bar `index` of `bars`, at two decimals.
fn expected_readout(bars: &[Bar], index: usize) -> String {
    let bar = &bars[index];
    let price = |value: f64| {
        let mut text = String::new();
        format_price(&mut text, value, 2);
        text
    };
    let signed = |value: f64| {
        let text = price(value);
        if value > 0.0 && text.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
            format!("+{text}")
        } else {
            text
        }
    };
    let mut parts = vec![
        "O".to_owned(),
        price(bar.open),
        "H".to_owned(),
        price(bar.high),
        "L".to_owned(),
        price(bar.low),
        "C".to_owned(),
        price(bar.close),
    ];
    if index > 0 {
        let previous = bars[index - 1].close;
        let change = bar.close - previous;
        parts.push(format!(
            "{} ({}%)",
            signed(change),
            signed(change / previous * 100.0)
        ));
    }
    parts.push("Vol".to_owned());
    let mut volume = String::new();
    format_volume(&mut volume, bar.volume);
    parts.push(volume);
    parts.join(" ")
}

#[test]
fn the_readout_shows_the_hovered_bar_or_the_last_one() {
    let bars = bars(60);
    let mut host = chart(60);
    assert_eq!(host.readout_line(), expected_readout(&bars, 59));
    let candles = host.candles();
    for index in 0..60 {
        hover(&mut host, candles[index].center(), 200.0);
        assert_eq!(
            host.readout_line(),
            expected_readout(&bars, index),
            "bar {index}"
        );
        let up = bars[index].close >= bars[index].open;
        assert_eq!(up, candles[index].up);
        let value_color = if up { DARK.up } else { DARK.down };
        for text in host.readout() {
            let letter = ["O", "H", "L", "C", "Vol"].contains(&text.text.as_str());
            assert_eq!(text.rgba, if letter { DARK.axis_text } else { value_color });
            assert_eq!(text.y, 14.0);
        }
    }
    host.run(&mouse(PointerKind::Leave, 0.0, 0.0));
    assert_eq!(host.readout_line(), expected_readout(&bars, 59));
    // The first bar has nothing to change from.
    assert_eq!(expected_readout(&bars, 0).matches('%').count(), 0);
    assert_eq!(expected_readout(&bars, 1).matches('%').count(), 1);
}

#[test]
fn the_readout_writes_changes_with_their_sign() {
    let rows = [
        [100.0, 101.0, 99.0, 100.0],
        [100.0, 112.0, 99.0, 110.0],
        [110.0, 111.0, 98.0, 99.0],
        [99.0, 99.5, 98.5, 99.0],
        [99.0, 99.5, 98.5, 99.001],
        [99.0, 99.5, 98.5, 98.999],
    ];
    let bars: Vec<Bar> = rows
        .iter()
        .enumerate()
        .map(|(i, &ohlc)| bar(i as i64, HOUR, ohlc, 1_234_567.0))
        .collect();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let candles = host.candles();
    let mut changes = Vec::new();
    for candle in &candles {
        host.hover(candle.center(), 200.0);
        let line = host.readout_line();
        assert!(line.ends_with("Vol 1.23M"), "{line}");
        let parts: Vec<String> = host.readout().into_iter().map(|text| text.text).collect();
        changes.push(parts.get(8).filter(|_| parts.len() == 11).cloned());
    }
    assert_eq!(
        changes,
        [
            None,
            Some("+10.00 (+10.00%)".to_owned()),
            Some("-11.00 (-10.00%)".to_owned()),
            Some("0.00 (0.00%)".to_owned()),
            // A change that rounds to nothing has no sign, up or down.
            Some("0.00 (0.00%)".to_owned()),
            Some("0.00 (0.00%)".to_owned()),
        ]
    );
}

#[test]
fn the_readout_is_cut_where_the_plot_ends() {
    let bars = bars(60);
    for (width, groups) in [
        (800.0, 11),
        (438.0, 9),
        (420.0, 8),
        (330.0, 8),
        (200.0, 4),
        (130.0, 2),
        (110.0, 0),
    ] {
        let host = Host::with(width, 400.0, 1.0, &bars, HOUR);
        let plot = host.plot().expect("a plot");
        let readout = host.readout();
        assert_eq!(readout.len(), groups, "width {width}");
        for text in &readout {
            let end = text.x + Host::measure(&text.text, 12.0);
            assert!(
                text.x >= 8.0 && end <= plot[2] - 8.0,
                "{text:?} in {plot:?}"
            );
        }
    }
    // A plot too low for it has none.
    let host = Host::with(800.0, 51.0, 1.0, &bars, HOUR);
    assert_eq!(host.readout(), []);
    let host = Host::with(800.0, 52.0, 1.0, &bars, HOUR);
    assert_eq!(host.readout().len(), 11);
}

// --- panning ---

#[test]
fn a_drag_in_the_plot_pans_the_time_scale() {
    let mut host = chart(1_000);
    let before = hover(&mut host, 300.0, 100.0);
    let labels = host.price_labels();
    host.run(&mouse_drag((300.0, 100.0), (400.0, 160.0), 5));
    assert_eq!(host.repainted, [true, true, true]);
    let after = hover(&mut host, 400.0, 100.0);
    assert_eq!(after.time, before.time, "the bar went with the pointer");
    assert_eq!(after.x, before.x + 100.0);
    // To the left as well, and the bar comes back to where it was.
    host.run(&mouse_drag((400.0, 100.0), (300.0, 40.0), 3));
    let back = hover(&mut host, 300.0, 100.0);
    assert_eq!((back.time, back.x), (before.time, before.x));
    // The vertical part of the drag did nothing: the price scale is automatic.
    assert_eq!(host.price_labels(), labels);
}

#[test]
fn the_automatic_price_scale_follows_the_visible_bars() {
    let mut host = chart(1_000);
    let mut ranges = std::collections::BTreeSet::new();
    for _ in 0..12 {
        let candles = host.candles();
        let top = candles.iter().map(|c| c.wick[1]).fold(f32::MAX, f32::min);
        let bottom = candles
            .iter()
            .map(|c| c.wick[1] + c.wick[3])
            .fold(0.0, f32::max);
        // A tenth of the plot stays free above the highest high, a quarter below the
        // lowest low.
        assert_eq!(top, (PLOT_H * 0.1).round(), "the highest high");
        assert_eq!(bottom, PLOT_H * 0.75, "the lowest low");
        ranges.insert(host.price_labels().first().map(|label| label.1.clone()));
        host.run(&mouse_drag((100.0, 100.0), (500.0, 100.0), 2));
    }
    assert!(ranges.len() > 3, "the labels follow the prices: {ranges:?}");
}

#[test]
fn the_scroll_limits_keep_bars_in_view() {
    let mut host = chart(300);
    for dx in [1.0e6, -1.0e6, 3.0e9, -3.0e9, f32::MAX, f32::MIN] {
        host.run(&wheel(300.0, 100.0, dx, 0.0, 0));
        let candles = host.candles();
        assert!((2..=3).contains(&candles.len()), "{dx}: {}", candles.len());
        // Scrolled to the newest bars they are at the left edge, and the other way round.
        let center = candles[0].center();
        assert!(
            if dx > 0.0 {
                center < 12.0
            } else {
                center > 730.0
            },
            "{dx}: {center}"
        );
    }
}

// --- wheel ---

#[test]
fn the_wheel_zooms_around_the_pointer() {
    let mut host = chart(1_000);
    for (x, dy) in [
        (300.0, -100.0),
        (600.0, -40.0),
        (50.0, 100.0),
        (700.0, 250.0),
        (371.0, -900.0),
    ] {
        // Put the pointer on the middle of a bar, so that the anchor is exact.
        let before = hover(&mut host, x, 100.0);
        let was = spacing(&host);
        let anchor = before.x;
        host.run(&wheel(anchor, 100.0, 0.0, dy, 0));
        assert_eq!(host.repainted, [true, true, true]);
        let after = hover(&mut host, anchor, 100.0);
        assert_eq!(
            after.time, before.time,
            "the bar under the pointer stays: {dy}"
        );
        assert!(
            (after.x - before.x).abs() <= 1.0,
            "{} -> {}",
            before.x,
            after.x
        );
        let expected = factor((-f64::from(dy) * WHEEL_GAIN).clamp(-1.0, 1.0));
        let actual = spacing(&host) / was;
        assert!(
            close_to(actual, expected, 0.01),
            "{dy}: {actual} for {expected}"
        );
        assert_eq!(dy < 0.0, actual > 1.0, "up zooms in");
    }
}

#[test]
fn zooming_in_and_out_by_the_same_amount_returns_to_the_same_view() {
    let mut host = chart(1_000);
    let before = host.layers.clone();
    host.run(&wheel(300.0, 100.0, 0.0, -120.0, 0));
    assert_ne!(host.layers, before);
    host.run(&wheel(300.0, 100.0, 0.0, 120.0, 0));
    assert_eq!(host.layers[0], before[0]);
}

#[test]
fn control_and_wheel_zooms_like_a_pinch() {
    let mut host = chart(1_000);
    let before = hover(&mut host, 300.0, 100.0);
    let was = spacing(&host);
    host.run(&wheel(before.x, 100.0, 0.0, -10.0, modifier::CONTROL));
    let after = hover(&mut host, before.x, 100.0);
    assert_eq!(after.time, before.time);
    let actual = spacing(&host) / was;
    assert!(
        close_to(actual, factor(10.0 * PINCH_GAIN), 0.01),
        "{actual}"
    );
    // Control wins over shift and over a horizontal part.
    host.run(&wheel(
        before.x,
        100.0,
        500.0,
        10.0,
        modifier::CONTROL | modifier::SHIFT,
    ));
    assert!(close_to(spacing(&host), was, 0.01));
    assert_eq!(hover(&mut host, before.x, 100.0).time, before.time);
}

#[test]
fn a_horizontal_wheel_or_shift_pans() {
    let mut host = chart(1_000);
    let before = hover(&mut host, 300.0, 100.0);
    let was = spacing(&host);
    let mut at = before.x;
    for (dx, dy, modifiers, moved) in [
        (50.0, 0.0, 0, -50.0),
        (-80.0, 0.0, 0, 80.0),
        (30.0, 20.0, 0, -30.0),
        (0.0, 40.0, modifier::SHIFT, -40.0),
        (0.0, -40.0, modifier::SHIFT, 40.0),
        (25.0, 400.0, modifier::SHIFT, -25.0),
        (-10.0, 5.0, modifier::ALT, 10.0),
    ] {
        host.run(&wheel(300.0, 100.0, dx, dy, modifiers));
        at += moved;
        let after = hover(&mut host, at, 100.0);
        assert_eq!(
            (after.time.as_str(), after.x),
            (before.time.as_str(), at),
            "{dx} {dy}"
        );
        assert!(close_to(spacing(&host), was, SAME), "a pan does not zoom");
    }
    // The larger part decides: this one zooms and does not pan.
    host.run(&wheel(at, 100.0, 20.0, 30.0, 0));
    assert!(spacing(&host) < was);
    assert_eq!(hover(&mut host, at, 100.0).time, before.time);
}

#[test]
fn a_wheel_turn_beside_the_plot_zooms_around_its_edge() {
    let mut inside = chart(1_000);
    let mut outside = chart(1_000);
    inside.run(&wheel(PLOT_W, 100.0, 0.0, -100.0, 0));
    outside.run(&wheel(790.0, 390.0, 0.0, -100.0, 0));
    assert_eq!(inside.layers[0], outside.layers[0]);
    inside.run(&wheel(0.0, 100.0, 0.0, 60.0, 0));
    outside.run(&wheel(-50.0, 100.0, 0.0, 60.0, 0));
    assert_eq!(inside.layers[0], outside.layers[0]);
}

#[test]
fn the_zoom_stops_at_its_limits() {
    let mut host = chart(1_000);
    for _ in 0..80 {
        host.run(&wheel(400.0, 100.0, 0.0, -600.0, 0));
    }
    // 200 pixels a bar at most.
    let candles = host.candles();
    assert!((3..=5).contains(&candles.len()), "{}", candles.len());
    assert!(close_to(
        f64::from(candles[2].center() - candles[1].center()),
        200.0,
        0.006
    ));
    let widest = host.layers[0].clone();
    host.run(&wheel(400.0, 100.0, 0.0, -600.0, 0));
    assert_eq!(host.layers[0], widest);
    assert_eq!(
        host.repainted,
        [false, false, false],
        "nothing changed, nothing is painted"
    );

    for _ in 0..200 {
        host.run(&wheel(400.0, 100.0, 0.0, 600.0, 0));
    }
    // A fiftieth of a pixel a bar at least: 1,000 bars in 20 pixels.
    let candles = host.candles();
    assert!((20..=21).contains(&candles.len()), "{}", candles.len());
}

// --- axes ---

#[test]
fn a_drag_on_the_price_axis_scales_the_prices_around_the_middle() {
    let mut host = chart(60);
    let automatic = host.price_labels();
    let density = price_density(&host);
    let middle = hover(&mut host, 300.0, PLOT_H / 2.0).price;
    let bar = hover(&mut host, 300.0, 100.0);

    // Up: the prices are stretched apart.
    host.run(&mouse_drag((760.0, 200.0), (760.0, 100.0), 1));
    assert_eq!(host.repainted, [true, true, true]);
    let expected = factor(100.0 * AXIS_DRAG_GAIN);
    let actual = price_density(&host) / density;
    assert!(close_to(actual, expected, 0.01), "{actual} for {expected}");
    assert_eq!(hover(&mut host, 300.0, PLOT_H / 2.0).price, middle);
    // The time scale did not move.
    let after = hover(&mut host, 300.0, 100.0);
    assert_eq!((after.time, after.x), (bar.time, bar.x));

    // Down by as much: back to the same scale, in several steps or one.
    host.run(&mouse_drag((770.0, 50.0), (10.0, 150.0), 1));
    assert!(close_to(price_density(&host), density, 0.01));
    host.run(&mouse_drag((770.0, 50.0), (770.0, 150.0), 1));
    let actual = price_density(&host) / density;
    assert!(close_to(actual, 1.0 / expected, 0.01), "{actual}");
    assert_eq!(hover(&mut host, 300.0, PLOT_H / 2.0).price, middle);

    // The scale is manual now: panning the time scale does not refit it...
    let manual = host.price_labels();
    host.run(&wheel(300.0, 100.0, 200.0, 0.0, 0));
    assert_eq!(host.price_labels(), manual);
    // ... and a double click on the axis makes it automatic again.
    host.run(&wheel(300.0, 100.0, -200.0, 0.0, 0));
    host.run(&mouse(PointerKind::DoubleClick, 760.0, 30.0));
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.price_labels(), automatic);
}

#[test]
fn a_drag_in_the_plot_pans_a_manual_price_scale() {
    let mut host = chart(60);
    // A small drag on the axis hands the scale over without changing it much.
    host.run(&mouse_drag((760.0, 200.0), (760.0, 199.0), 1));
    let before = host.price_labels();
    let label = before[2].clone();
    host.run(&mouse_drag((300.0, 100.0), (300.0, 140.0), 4));
    let after = host.price_labels();
    let moved = after
        .iter()
        .find(|(_, text)| *text == label.1)
        .expect("still there");
    assert_eq!(
        moved.0,
        label.0 + 40.0,
        "the prices went down with the pointer"
    );
    // Both directions at once.
    let crosshair = hover(&mut host, 300.0, 140.0);
    host.run(&mouse_drag((300.0, 140.0), (360.0, 110.0), 3));
    let after = hover(&mut host, 360.0, 110.0);
    assert_eq!((after.time, after.x), (crosshair.time, crosshair.x + 60.0));
    assert_eq!(
        after.price, crosshair.price,
        "the price under the pointer went with it"
    );
}

#[test]
fn a_drag_on_the_time_axis_zooms_from_the_right_edge() {
    let mut host = chart(1_000);
    let last = hover(&mut host, 741.0, 100.0);
    assert_eq!(last.time, time_label(999));
    let was = spacing(&host);
    let labels = host.price_labels();

    // To the left: the bars are stretched, the last one stays where it is.
    host.run(&mouse_drag((400.0, 385.0), (300.0, 385.0), 1));
    assert_eq!(host.repainted, [true, true, true]);
    let expected = factor(100.0 * AXIS_DRAG_GAIN);
    let actual = spacing(&host) / was;
    assert!(close_to(actual, expected, 0.01), "{actual} for {expected}");
    // The margin right of it is a number of bars, so it is stretched with them.
    let after = hover(&mut host, 741.0, 100.0);
    assert_eq!(after.time, last.time);
    let margin = f64::from(PLOT_W - after.x) / f64::from(PLOT_W - last.x);
    assert!(
        close_to(margin, expected, 0.05),
        "{} -> {}",
        last.x,
        after.x
    );

    // To the right: squeezed. The vertical part of the drag does nothing.
    host.run(&mouse_drag((300.0, 385.0), (400.0, 300.0), 1));
    assert!(close_to(spacing(&host), was, 0.01));
    assert_eq!(host.price_labels(), labels);
    host.run(&mouse_drag((300.0, 385.0), (400.0, 385.0), 1));
    let actual = spacing(&host) / was;
    assert!(close_to(actual, 1.0 / expected, 0.01), "{actual}");
}

#[test]
fn a_drag_in_the_corner_does_nothing() {
    let mut host = chart(1_000);
    let before = host.layers[0].clone();
    host.run(&mouse_drag((760.0, 385.0), (300.0, 100.0), 4));
    assert_eq!(host.layers[0], before);
    host.run(&mouse(PointerKind::DoubleClick, 760.0, 385.0));
    host.run(&mouse(PointerKind::DoubleClick, 300.0, 385.0));
    assert_eq!(host.layers[0], before);
}

// --- ownership of a drag ---

#[test]
fn a_drag_belongs_to_the_region_it_started_in() {
    // From the plot onto the price axis and beyond the area: it still pans.
    let mut host = chart(1_000);
    let before = hover(&mut host, 700.0, 100.0);
    let labels = host.price_labels();
    host.send(&mouse(PointerKind::Down, 700.0, 100.0));
    for (x, y) in [(730.0, 100.0), (760.0, 60.0), (790.0, 20.0), (850.0, -40.0)] {
        host.run(&pointer_of(
            PointerKind::Move,
            PointerType::Mouse,
            1,
            x,
            y,
            1,
        ));
        assert_eq!(host.cursor, Cursor::Grabbing);
    }
    host.run(&mouse(PointerKind::Up, 850.0, -40.0));
    assert_eq!(host.cursor, Cursor::Default, "the pointer is outside now");
    // The scale is automatic and the same bars are in view at other places, so the price
    // labels may differ; the bar moved by exactly the distance dragged.
    host.run(&wheel(0.0, 0.0, 150.0, 0.0, 0));
    let after = hover(&mut host, 700.0, 100.0);
    assert_eq!((after.time, after.x), (before.time, before.x));
    let _ = labels;

    // From the price axis into the plot: it still scales the prices and pans nothing.
    let mut host = chart(1_000);
    let before = hover(&mut host, 300.0, 100.0);
    let density = price_density(&host);
    host.send(&mouse(PointerKind::Down, 760.0, 200.0));
    for (x, y) in [(600.0, 180.0), (300.0, 150.0), (100.0, 100.0)] {
        host.run(&pointer_of(
            PointerKind::Move,
            PointerType::Mouse,
            1,
            x,
            y,
            1,
        ));
        assert_eq!(host.cursor, Cursor::ResizeVertical);
        assert_eq!(host.crosshair(), None);
    }
    host.run(&mouse(PointerKind::Up, 100.0, 100.0));
    assert_eq!(host.cursor, Cursor::Crosshair);
    let actual = price_density(&host) / density;
    assert!(
        close_to(actual, factor(0.1) * factor(0.15) * factor(0.25), 0.01),
        "{actual}"
    );
    let after = hover(&mut host, 300.0, 100.0);
    assert_eq!((after.time, after.x), (before.time, before.x));

    // From the time axis into the plot: it still zooms from the right.
    let mut host = chart(1_000);
    let was = spacing(&host);
    host.send(&mouse(PointerKind::Down, 400.0, 385.0));
    host.run(&pointer_of(
        PointerKind::Move,
        PointerType::Mouse,
        1,
        300.0,
        100.0,
        1,
    ));
    assert_eq!(host.cursor, Cursor::ResizeHorizontal);
    host.run(&mouse(PointerKind::Up, 300.0, 100.0));
    assert!(close_to(spacing(&host) / was, factor(0.5), 0.01));
}

#[test]
fn a_drag_ends_with_up_or_cancel_and_not_with_leave() {
    let mut host = chart(1_000);
    let before = hover(&mut host, 300.0, 100.0);
    let held = |x: f32| pointer_of(PointerKind::Move, PointerType::Mouse, 1, x, 100.0, 1);

    host.send(&mouse(PointerKind::Down, 300.0, 100.0));
    host.send(&held(320.0));
    host.send(&mouse(PointerKind::Leave, 320.0, 100.0));
    host.send(&held(350.0));
    host.run(&mouse(PointerKind::Up, 350.0, 100.0));
    let after = hover(&mut host, 350.0, 100.0);
    assert_eq!(
        (after.time.as_str(), after.x),
        (before.time.as_str(), before.x + 50.0)
    );

    // After the button is up, moving pans nothing.
    host.run(&held(450.0));
    assert_eq!(hover(&mut host, 350.0, 100.0).x, after.x);

    // A cancelled drag keeps what it did and stops.
    host.send(&mouse(PointerKind::Down, 350.0, 100.0));
    host.send(&held(360.0));
    host.run(&pointer_of(
        PointerKind::Cancel,
        PointerType::Mouse,
        1,
        0.0,
        0.0,
        0,
    ));
    assert_eq!(host.cursor, Cursor::Crosshair);
    host.run(&held(500.0));
    let after = hover(&mut host, 360.0, 100.0);
    assert_eq!(
        (after.time.as_str(), after.x),
        (before.time.as_str(), before.x + 60.0)
    );

    // An up without a down, and an up of another pointer, change nothing.
    let picture = host.layers[0].clone();
    host.run(&mouse(PointerKind::Up, 10.0, 10.0));
    host.send(&mouse(PointerKind::Down, 360.0, 100.0));
    host.send(&pointer_of(
        PointerKind::Up,
        PointerType::Mouse,
        99,
        0.0,
        0.0,
        0,
    ));
    host.send(&held(370.0));
    host.run(&mouse(PointerKind::Up, 370.0, 100.0));
    assert_ne!(
        host.layers[0], picture,
        "pointer 99 did not end the drag of pointer 1"
    );
}

#[test]
fn a_second_down_of_the_same_pointer_starts_over_from_there() {
    let mut host = chart(1_000);
    let before = hover(&mut host, 300.0, 100.0);
    host.send(&mouse(PointerKind::Down, 300.0, 100.0));
    host.send(&mouse(PointerKind::Down, 500.0, 100.0));
    host.send(&pointer_of(
        PointerKind::Move,
        PointerType::Mouse,
        1,
        510.0,
        100.0,
        1,
    ));
    host.run(&mouse(PointerKind::Up, 510.0, 100.0));
    let after = hover(&mut host, 310.0, 100.0);
    assert_eq!((after.time, after.x), (before.time, before.x + 10.0));

    // Also in another region: the second down is on the price axis, so the drag scales.
    let labels = host.price_labels();
    host.send(&mouse(PointerKind::Down, 300.0, 100.0));
    host.send(&mouse(PointerKind::Down, 760.0, 100.0));
    host.send(&pointer_of(
        PointerKind::Move,
        PointerType::Mouse,
        1,
        760.0,
        50.0,
        1,
    ));
    host.run(&mouse(PointerKind::Up, 760.0, 50.0));
    assert_ne!(host.price_labels(), labels);
    assert_eq!(hover(&mut host, 310.0, 100.0).x, after.x);
}

#[test]
fn only_the_primary_button_drags() {
    let mut host = chart(1_000);
    let picture = host.layers[0].clone();
    // The secondary button (2) and the middle one (4).
    for buttons in [2, 4, 6] {
        host.send(&pointer_of(
            PointerKind::Down,
            PointerType::Mouse,
            1,
            300.0,
            100.0,
            buttons,
        ));
        host.send(&pointer_of(
            PointerKind::Move,
            PointerType::Mouse,
            1,
            400.0,
            100.0,
            buttons,
        ));
        host.run(&pointer_of(
            PointerKind::Up,
            PointerType::Mouse,
            1,
            400.0,
            100.0,
            0,
        ));
        assert_eq!(host.layers[0], picture, "buttons {buttons}");
        assert_eq!(host.cursor, Cursor::Crosshair);
    }
    // The primary one, alone, with another, or not reported at all.
    for buttons in [1, 3, 0] {
        let mut host = chart(1_000);
        host.send(&pointer_of(
            PointerKind::Down,
            PointerType::Mouse,
            1,
            300.0,
            100.0,
            buttons,
        ));
        host.send(&pointer_of(
            PointerKind::Move,
            PointerType::Mouse,
            1,
            400.0,
            100.0,
            buttons,
        ));
        host.run(&pointer_of(
            PointerKind::Up,
            PointerType::Mouse,
            1,
            400.0,
            100.0,
            0,
        ));
        assert_ne!(host.layers[0], picture, "buttons {buttons}");
    }
}

// --- touch ---

/// A chart, the bar under x = 350 and the bar spacing.
fn before_touch() -> (Host, Crosshair, f64) {
    let mut host = chart(1_000);
    let crosshair = hover(&mut host, 350.0, 100.0);
    let was = spacing(&host);
    host.run(&mouse(PointerKind::Leave, 0.0, 0.0));
    (host, crosshair, was)
}

/// Where the bar that `crosshair` was on is now, found with the mouse.
fn find(host: &mut Host, crosshair: &Crosshair) -> f32 {
    let target = index_of(crosshair);
    let mut x = crosshair.x.clamp(1.0, 740.0);
    for _ in 0..40 {
        let here = hover(host, x, 100.0);
        if here.time == crosshair.time {
            host.run(&mouse(PointerKind::Leave, 0.0, 0.0));
            return here.x;
        }
        let step = (target as f32 - index_of(&here) as f32) * spacing(host) as f32;
        x = (here.x + step).clamp(1.0, 740.0);
    }
    panic!("bar {target} is not in view");
}

#[test]
fn one_finger_pans() {
    let (mut host, bar, was) = before_touch();
    host.send(&touch(PointerKind::Down, 7, 200.0, 150.0));
    host.send(&touch(PointerKind::Move, 7, 230.0, 120.0));
    host.run(&touch(PointerKind::Move, 7, 275.0, 300.0));
    assert_eq!(host.cursor, Cursor::Grabbing);
    host.run(&touch(PointerKind::Up, 7, 275.0, 300.0));
    assert_eq!(host.cursor, Cursor::Default);
    assert_eq!(find(&mut host, &bar), bar.x + 75.0);
    assert!(close_to(spacing(&host), was, SAME));
}

#[test]
fn two_fingers_zoom_around_their_middle_and_pan_with_it() {
    let (mut host, bar, was) = before_touch();
    host.send(&touch(PointerKind::Down, 7, 300.0, 100.0));
    host.send(&touch(PointerKind::Down, 8, 400.0, 100.0));
    // Apart, one after the other, to twice the distance around the same middle.
    host.send(&touch(PointerKind::Move, 7, 250.0, 100.0));
    host.run(&touch(PointerKind::Move, 8, 450.0, 100.0));
    assert!(
        close_to(spacing(&host), was * 2.0, 0.01),
        "{}",
        spacing(&host)
    );
    // Both to the right by 60: the middle moves by 60 and the distance stays.
    host.send(&touch(PointerKind::Move, 7, 310.0, 100.0));
    host.run(&touch(PointerKind::Move, 8, 510.0, 100.0));
    assert!(close_to(spacing(&host), was * 2.0, 0.01));
    // Together again, at an angle: the distance is the one along the line between them.
    host.send(&touch(PointerKind::Move, 7, 380.0, 60.0));
    host.run(&touch(PointerKind::Move, 8, 440.0, 140.0));
    assert!(close_to(spacing(&host), was, 0.01), "{}", spacing(&host));
    host.send(&touch(PointerKind::Up, 7, 380.0, 60.0));
    host.run(&touch(PointerKind::Up, 8, 440.0, 140.0));
    // The bar that was under the middle (350) is under the middle (410).
    let x = find(&mut host, &bar);
    assert!((x - (bar.x + 60.0)).abs() <= 1.0, "{} -> {x}", bar.x);
}

#[test]
fn when_one_finger_lifts_the_other_goes_on_panning_without_a_jump() {
    for lifted in [7, 8] {
        let (mut host, bar, was) = before_touch();
        host.send(&touch(PointerKind::Down, 7, 300.0, 100.0));
        host.send(&touch(PointerKind::Down, 8, 400.0, 100.0));
        host.run(&touch(PointerKind::Up, lifted, 0.0, 0.0));
        assert_eq!(
            host.repainted,
            [false, false, false],
            "lifting a finger moves nothing"
        );
        let rest = if lifted == 7 { 8 } else { 7 };
        let from = if lifted == 7 { 400.0 } else { 300.0 };
        host.run(&touch(PointerKind::Move, rest, from + 30.0, 100.0));
        host.run(&touch(PointerKind::Move, lifted, 700.0, 100.0));
        host.run(&touch(PointerKind::Up, rest, from + 30.0, 100.0));
        assert_eq!(
            find(&mut host, &bar),
            bar.x + 30.0,
            "finger {lifted} lifted"
        );
        assert!(close_to(spacing(&host), was, SAME));
    }
}

#[test]
fn fingers_too_close_together_pan_and_do_not_zoom() {
    let (mut host, bar, was) = before_touch();
    host.send(&touch(PointerKind::Down, 7, 300.0, 100.0));
    host.send(&touch(PointerKind::Down, 8, 304.0, 100.0));
    // From 4 pixels apart to 7.9: a ratio of nearly two, and no zoom.
    host.send(&touch(PointerKind::Move, 8, 307.9, 100.0));
    // From 7.9 to 100: the distance before the move was too small to divide by.
    host.run(&touch(PointerKind::Move, 8, 400.0, 100.0));
    assert!(close_to(spacing(&host), was, SAME));
    // From 100 to 200: now it zooms.
    host.run(&touch(PointerKind::Move, 8, 500.0, 100.0));
    assert!(close_to(spacing(&host), was * 2.0, 0.01));
    host.send(&touch(PointerKind::Up, 7, 300.0, 100.0));
    host.run(&touch(PointerKind::Up, 8, 500.0, 100.0));
    let _ = bar;
}

#[test]
fn a_third_finger_is_not_part_of_the_gesture() {
    let (mut host, bar, was) = before_touch();
    host.send(&touch(PointerKind::Down, 7, 300.0, 100.0));
    host.run(&touch(PointerKind::Down, 8, 400.0, 100.0));
    host.send(&touch(PointerKind::Down, 9, 100.0, 100.0));
    host.send(&touch(PointerKind::Move, 9, 600.0, 300.0));
    host.run(&touch(PointerKind::Up, 9, 600.0, 300.0));
    assert_eq!(host.repainted, [false, false, false]);
    host.send(&touch(PointerKind::Up, 7, 300.0, 100.0));
    host.run(&touch(PointerKind::Up, 8, 400.0, 100.0));
    assert_eq!(find(&mut host, &bar), bar.x);
    assert!(close_to(spacing(&host), was, SAME));
}

#[test]
fn a_second_finger_joins_a_drag_in_the_plot_only() {
    let mut host = chart(1_000);
    let density = price_density(&host);
    let was = spacing(&host);
    // One finger scales the prices on the axis; a second one in the plot is ignored.
    host.send(&touch(PointerKind::Down, 7, 760.0, 200.0));
    host.send(&touch(PointerKind::Down, 8, 300.0, 100.0));
    host.run(&touch(PointerKind::Move, 8, 500.0, 300.0));
    assert_eq!(host.repainted, [false, false, false]);
    host.run(&touch(PointerKind::Move, 7, 760.0, 100.0));
    assert!(close_to(price_density(&host) / density, factor(0.5), 0.01));
    host.send(&touch(PointerKind::Up, 8, 500.0, 300.0));
    host.run(&touch(PointerKind::Up, 7, 760.0, 100.0));
    assert!(close_to(spacing(&host), was, SAME));

    // A second finger on an axis joins a drag that started in the plot.
    host.send(&touch(PointerKind::Down, 7, 300.0, 360.0));
    host.send(&touch(PointerKind::Down, 8, 400.0, 380.0));
    host.run(&touch(PointerKind::Move, 8, 500.0, 380.0));
    assert!(spacing(&host) > was * 1.5);
}

// --- fit ---

#[test]
fn fit_shows_the_whole_series_with_an_automatic_price_scale() {
    let mut host = chart(1_000);
    // Leave the default view and take over the price scale first.
    host.run(&wheel(300.0, 100.0, 0.0, -300.0, 0));
    host.run(&mouse_drag((760.0, 200.0), (760.0, 100.0), 1));
    host.run(&fit());
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(hover(&mut host, 0.0, 100.0).time, time_label(0));
    assert_eq!(hover(&mut host, 741.0, 100.0).time, time_label(999));
    // Less than a pixel a bar: about one column for each pixel, with a margin on the right.
    let candles = host.candles();
    assert!(
        candles.len() > 715 && candles.len() <= 742,
        "{}",
        candles.len()
    );
    let top = candles.iter().map(|c| c.wick[1]).fold(f32::MAX, f32::min);
    assert_eq!(
        top,
        (PLOT_H * 0.1).round(),
        "the price scale is fitted again"
    );
    host.run(&mouse(PointerKind::Leave, 0.0, 0.0));
    let fitted = host.layers.clone();

    // A double click in the plot does the same, whatever the view was.
    let mut other = chart(1_000);
    other.run(&wheel(100.0, 100.0, 700.0, 0.0, 0));
    other.run(&mouse_drag((760.0, 200.0), (760.0, 300.0), 1));
    other.send(&mouse(PointerKind::DoubleClick, 300.0, 100.0));
    other.run(&mouse(PointerKind::Leave, 0.0, 0.0));
    assert_eq!(other.layers, fitted);

    // Fitting a fitted chart changes nothing.
    other.run(&fit());
    assert_eq!(other.repainted, [false, false, false]);
}

#[test]
fn new_bars_are_shown_in_the_default_view_of_about_150_bars() {
    let mut host = chart(1_000);
    let first = index_of(&hover(&mut host, 0.0, 100.0));
    assert_eq!(first, 850, "the last 150 bars");
    assert_eq!(hover(&mut host, 741.0, 100.0).time, time_label(999));
    // A margin of 4.5 bars is left on the right.
    assert!(close_to(spacing(&host), f64::from(PLOT_W) / 154.5, 0.01));
}

#[test]
fn a_fitted_view_is_fitted_again_when_the_width_changes_until_the_user_moves_it() {
    // The default view.
    let mut host = chart(1_000);
    host.run(&resize(1_200.0, 400.0, 1.0));
    assert_eq!(index_of(&hover(&mut host, 0.0, 100.0)), 850);
    assert!(close_to(spacing(&host), 1_142.0 / 154.5, 0.01));

    // The whole series.
    host.run(&fit());
    host.run(&resize(600.0, 400.0, 1.0));
    assert_eq!(index_of(&hover(&mut host, 0.0, 100.0)), 0);
    assert_eq!(hover(&mut host, 541.0, 100.0).time, time_label(999));

    // After a pan the bar spacing is kept and the right edge stays.
    let mut host = chart(1_000);
    host.run(&wheel(300.0, 100.0, 48.0, 0.0, 0));
    let was = spacing(&host);
    let last = hover(&mut host, 741.0, 100.0);
    host.run(&resize(1_200.0, 400.0, 1.0));
    assert!(close_to(spacing(&host), was, SAME));
    let after = hover(&mut host, 1_141.0, 100.0);
    assert_eq!((after.time, after.x), (last.time, last.x + 400.0));
    // A zoom ends the fit as well.
    let mut host = chart(1_000);
    host.run(&wheel(300.0, 100.0, 0.0, -50.0, 0));
    let was = spacing(&host);
    host.run(&resize(1_200.0, 400.0, 1.0));
    assert!(close_to(spacing(&host), was, SAME));
    // So does a drag on the time axis.
    let mut host = chart(1_000);
    host.run(&mouse_drag((400.0, 385.0), (390.0, 385.0), 1));
    let was = spacing(&host);
    host.run(&resize(1_200.0, 400.0, 1.0));
    assert!(close_to(spacing(&host), was, SAME));
}

// --- cursor ---

#[test]
fn the_cursor_follows_the_region_and_the_drag() {
    let mut host = chart(60);
    assert_eq!((host.cursor, host.cursor_events), (Cursor::Default, 0));
    let expect = |host: &mut Host, commands: Vec<u8>, cursor: Cursor, changed: bool| {
        let events = host.cursor_events;
        host.run(&commands);
        assert_eq!(host.cursor, cursor);
        assert_eq!(
            host.cursor_events - events,
            usize::from(changed),
            "{cursor:?}"
        );
        assert_eq!(
            host.cursors_now(),
            if changed { vec![cursor] } else { vec![] }
        );
    };
    let held = |x: f32, y: f32| pointer_of(PointerKind::Move, PointerType::Mouse, 1, x, y, 1);
    expect(&mut host, mouse_move(300.0, 100.0), Cursor::Crosshair, true);
    expect(
        &mut host,
        mouse_move(310.0, 120.0),
        Cursor::Crosshair,
        false,
    );
    expect(
        &mut host,
        mouse_move(760.0, 120.0),
        Cursor::ResizeVertical,
        true,
    );
    expect(
        &mut host,
        mouse_move(770.0, 20.0),
        Cursor::ResizeVertical,
        false,
    );
    expect(&mut host, mouse_move(760.0, 380.0), Cursor::Default, true);
    expect(
        &mut host,
        mouse_move(300.0, 380.0),
        Cursor::ResizeHorizontal,
        true,
    );
    expect(
        &mut host,
        mouse_move(100.0, 399.0),
        Cursor::ResizeHorizontal,
        false,
    );
    expect(&mut host, mouse_move(300.0, 100.0), Cursor::Crosshair, true);
    expect(
        &mut host,
        mouse(PointerKind::Down, 300.0, 100.0),
        Cursor::Grabbing,
        true,
    );
    expect(&mut host, held(500.0, 100.0), Cursor::Grabbing, false);
    expect(&mut host, held(780.0, 390.0), Cursor::Grabbing, false);
    expect(
        &mut host,
        mouse(PointerKind::Up, 780.0, 390.0),
        Cursor::Default,
        true,
    );
    expect(
        &mut host,
        mouse(PointerKind::Down, 760.0, 100.0),
        Cursor::ResizeVertical,
        true,
    );
    expect(&mut host, held(300.0, 100.0), Cursor::ResizeVertical, false);
    expect(
        &mut host,
        mouse(PointerKind::Up, 300.0, 100.0),
        Cursor::Crosshair,
        true,
    );
    expect(
        &mut host,
        mouse(PointerKind::Down, 300.0, 390.0),
        Cursor::ResizeHorizontal,
        true,
    );
    expect(
        &mut host,
        mouse(PointerKind::Up, 300.0, 390.0),
        Cursor::ResizeHorizontal,
        false,
    );
    expect(
        &mut host,
        mouse(PointerKind::Down, 770.0, 390.0),
        Cursor::Default,
        true,
    );
    expect(&mut host, held(300.0, 100.0), Cursor::Default, false);
    expect(
        &mut host,
        mouse(PointerKind::Up, 300.0, 100.0),
        Cursor::Crosshair,
        true,
    );
    expect(
        &mut host,
        mouse(PointerKind::Leave, 300.0, 100.0),
        Cursor::Default,
        true,
    );
    expect(
        &mut host,
        mouse(PointerKind::Leave, 300.0, 100.0),
        Cursor::Default,
        false,
    );
    // Several changes between two frames are one event: the last cursor.
    let mut commands = mouse_move(300.0, 100.0);
    commands.extend(mouse_move(760.0, 100.0));
    commands.extend(mouse_move(300.0, 390.0));
    expect(&mut host, commands, Cursor::ResizeHorizontal, true);
    // And none when the cursor is the same again at the frame.
    let mut commands = mouse_move(300.0, 100.0);
    commands.extend(mouse_move(300.0, 390.0));
    expect(&mut host, commands, Cursor::ResizeHorizontal, false);
}

#[test]
fn the_cursor_is_reported_while_the_area_has_no_size() {
    let mut host = Host::new();
    host.run(&mouse_move(10.0, 10.0));
    assert!(host.frame.is_empty());
    // Without a plot every point is in the corner.
    assert_eq!(host.cursors_now(), []);
    host.run(&set_bars(&bars(10), 2, HOUR));
    host.send(&resize(800.0, 400.0, 1.0));
    host.run(&mouse_move(10.0, 10.0));
    assert_eq!(host.cursor, Cursor::Crosshair);
}

// --- last price ---

#[test]
fn the_last_price_has_a_dotted_line_and_a_tag_in_the_color_of_the_last_bar() {
    for (close, rgba) in [(100.5, DARK.up), (99.5, DARK.down), (100.0, DARK.up)] {
        let mut bars = bars(60);
        bars[59] = bar(59, HOUR, [100.0, 101.0, 99.0, close], 10.0);
        let host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
        let line = host.last_line().expect("a line");
        assert_eq!(line.rgba, rgba);
        assert_eq!((line.at[0], line.at[2]), (0.0, PLOT_W));
        let (rect, tag_rgba, text) = host.last_tag().expect("a tag");
        assert_eq!(tag_rgba, rgba);
        assert_eq!(text, format!("{close:.2}"));
        assert_eq!((rect[0], rect[2], rect[3]), (PLOT_W, 800.0 - PLOT_W, 18.0));
        let middle = rect[1] + rect[3] / 2.0;
        assert!((middle - line.at[1]).abs() <= 1.0, "the tag is at the line");
        // The line is at the close: the top or the bottom of the last body.
        let last = host.candles()[59];
        let body = last.body.expect("a body");
        let edge = if close >= 100.0 {
            body[1]
        } else {
            body[1] + body[3]
        };
        assert!((line.at[1] - edge).abs() <= 1.0, "{} at {edge}", line.at[1]);
    }
}

#[test]
fn the_last_price_tag_is_hidden_when_the_price_is_out_of_range() {
    let mut host = chart(1_000);
    let (mut shown, mut hidden) = (0, 0);
    for _ in 0..25 {
        match host.last_tag() {
            Some((rect, ..)) => {
                shown += 1;
                assert!(rect[1] >= 0.0 && rect[1] + rect[3] <= PLOT_H);
                let line = host.last_line().expect("a line with the tag");
                assert!(line.at[1] > 0.0 && line.at[1] < PLOT_H);
                // No tick label is half covered by the tag.
                for (y, label) in host.price_labels() {
                    assert!(
                        y + 6.0 <= rect[1] || y - 6.0 >= rect[1] + rect[3],
                        "{label} at {y} under the tag at {}",
                        rect[1]
                    );
                }
            }
            None => {
                hidden += 1;
                assert_eq!(host.last_line(), None, "no line without the tag");
                // Not clamped to an edge either: nothing but labels is on the axis.
                let on_axis = host.layers[0]
                    .iter()
                    .filter_map(|op| match op {
                        nxt_protocol::DrawOp::RectBatch { rects, .. } => Some(rects),
                        _ => None,
                    })
                    .flatten()
                    .filter(|rect| rect[0] >= PLOT_W)
                    .count();
                assert_eq!(on_axis, 0);
            }
        }
        host.run(&wheel(300.0, 100.0, -230.0, 0.0, 0));
    }
    assert!(shown >= 3 && hidden >= 3, "{shown} shown, {hidden} hidden");

    // With a manual scale the same: push the last close out of the top and bring it back.
    let mut host = chart(60);
    host.run(&mouse_drag((760.0, 200.0), (760.0, 199.0), 1));
    assert!(host.last_tag().is_some());
    host.run(&mouse_drag((300.0, 100.0), (300.0, -20.0), 2));
    assert_eq!(host.last_tag(), None);
    assert_eq!(host.last_line(), None);
    host.run(&mouse_drag((300.0, 100.0), (300.0, 220.0), 2));
    assert!(host.last_tag().is_some());
    // Out of the bottom.
    host.run(&mouse_drag((300.0, 100.0), (300.0, 420.0), 2));
    assert_eq!(host.last_tag(), None);
}

#[test]
fn zooming_at_a_limit_moves_nothing() {
    // Away from the newest bar, with the pointer off the middle, so that keeping the bar
    // under the pointer is real arithmetic and not a multiplication by zero.
    for (dy, x) in [(600.0, 233.0), (-600.0, 517.0)] {
        let mut host = chart(3_000);
        host.run(&wheel(400.0, 100.0, 4_000.0, 0.0, 0));
        for _ in 0..80 {
            host.run(&wheel(x, 100.0, 0.0, dy, 0));
        }
        let at_the_limit = host.layers[0].clone();
        for turn in 0..40 {
            host.run(&wheel(x + turn as f32 * 3.7, 100.0, 0.0, dy, 0));
            assert_eq!(host.repainted, [false, false, false], "{dy} turn {turn}");
        }
        assert_eq!(host.layers[0], at_the_limit);
    }
}

// --- found by mutation testing ---

#[test]
fn the_regions_meet_exactly_at_the_edges_of_the_plot_and_of_the_area() {
    let mut host = chart(60);
    let mut cursor_at = |x: f32, y: f32| {
        host.run(&mouse_move(x, y));
        host.cursor
    };
    // The last half pixel of the plot, and the first of what lies beside and below it.
    assert_eq!(cursor_at(PLOT_W - 0.5, 100.0), Cursor::Crosshair);
    assert_eq!(cursor_at(PLOT_W, 100.0), Cursor::ResizeVertical);
    assert_eq!(cursor_at(100.0, PLOT_H - 0.5), Cursor::Crosshair);
    assert_eq!(cursor_at(100.0, PLOT_H), Cursor::ResizeHorizontal);
    assert_eq!(cursor_at(PLOT_W, PLOT_H), Cursor::Default);
    assert_eq!(cursor_at(PLOT_W - 0.5, PLOT_H), Cursor::ResizeHorizontal);
    assert_eq!(cursor_at(PLOT_W, PLOT_H - 0.5), Cursor::ResizeVertical);
    // The area is 800 × 400: a point on its far edge is outside it.
    assert_eq!(cursor_at(799.5, 100.0), Cursor::ResizeVertical);
    assert_eq!(cursor_at(800.0, 100.0), Cursor::Default);
    assert_eq!(cursor_at(100.0, 399.5), Cursor::ResizeHorizontal);
    assert_eq!(cursor_at(100.0, 400.0), Cursor::Default);
    assert_eq!(cursor_at(-0.5, 100.0), Cursor::Default);
    assert_eq!(cursor_at(100.0, -0.5), Cursor::Default);
    assert_eq!(cursor_at(0.0, 0.0), Cursor::Crosshair);
}

#[test]
fn a_drag_in_the_plot_does_not_move_an_automatic_price_scale() {
    // Straight down: nothing moves, and the scale stays automatic.
    let mut host = chart(300);
    let before = host.layers[0].clone();
    host.run(&mouse_drag((300.0, 100.0), (300.0, 260.0), 4));
    assert_eq!(host.layers[0], before);

    // Sideways and down is the same picture as sideways alone: the prices are those of
    // the bars in view, not those the pointer dragged along.
    let mut level = chart(300);
    level.run(&mouse_drag((300.0, 100.0), (520.0, 100.0), 4));
    host.run(&mouse_drag((300.0, 100.0), (520.0, 260.0), 4));
    assert_ne!(host.layers[0], before);
    assert_eq!(host.layers[0], level.layers[0]);
}

#[test]
fn two_fingers_move_the_prices_too_when_the_scale_is_manual() {
    let mut host = chart(60);
    // A drag on the price axis makes the scale manual.
    host.run(&mouse_drag((770.0, 100.0), (770.0, 110.0), 2));
    let (before, _, _) = host.last_tag().expect("a last-price tag");

    host.run(&touch(PointerKind::Down, 1, 300.0, 150.0));
    host.run(&touch(PointerKind::Down, 2, 400.0, 150.0));
    // Both fingers 30 pixels down, one after the other: the middle moves 15 and 15.
    host.run(&touch(PointerKind::Move, 1, 300.0, 180.0));
    host.run(&touch(PointerKind::Move, 2, 400.0, 180.0));
    host.run(&touch(PointerKind::Up, 1, 300.0, 180.0));
    host.run(&touch(PointerKind::Up, 2, 400.0, 180.0));

    let (after, _, _) = host.last_tag().expect("a last-price tag");
    assert_eq!(after[1], before[1] + 30.0);

    // On an automatic scale the same gesture leaves the prices where they are.
    let mut host = chart(60);
    let (before, _, _) = host.last_tag().expect("a last-price tag");
    host.run(&touch(PointerKind::Down, 1, 300.0, 150.0));
    host.run(&touch(PointerKind::Down, 2, 400.0, 150.0));
    host.run(&touch(PointerKind::Move, 1, 300.0, 180.0));
    host.run(&touch(PointerKind::Move, 2, 400.0, 180.0));
    let (after, _, _) = host.last_tag().expect("a last-price tag");
    assert_eq!(after[1], before[1]);
}
