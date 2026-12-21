//! What a frame looks like: where the plot and the axes are, how bars become rectangles
//! and that every edge lands on a device pixel.

mod common;

use common::{bar, fit, resize, set_bars, walk, wheel, Candle, Host, DAY, HOUR, MINUTE};
use nxt_core::{PriceScale, Series, TimeScale};
use nxt_protocol::{Bar, Dash, DrawOp, PRICE_PRECISION_AUTO};
use nxt_scene::theme::DARK;
use nxt_scene::{
    AXIS_PADDING, MIN_PRICE_AXIS_WIDTH, PRICE_MARGIN_BOTTOM, PRICE_MARGIN_TOP, TIME_AXIS_HEIGHT,
    VOLUME_FRACTION,
};

const RATIOS: [f32; 4] = [1.0, 1.5, 2.0, 3.0];

fn hourly(count: usize) -> Vec<Bar> {
    walk(count, 7, 10_000, 100, HOUR)
}

/// Whether `value` CSS pixels is a whole number of device pixels.
fn on_grid(value: f32, dpr: f32) -> bool {
    let device = f64::from(value) * f64::from(dpr);
    (device - device.round()).abs() < 1e-3
}

/// A number of CSS pixels in device pixels.
fn device(value: f32, dpr: f32) -> i64 {
    (f64::from(value) * f64::from(dpr)).round() as i64
}

// --- layout ---

#[test]
fn an_area_without_width_or_height_gives_an_empty_frame() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(60), HOUR);
    for (width, height) in [(0.0, 400.0), (800.0, 0.0), (0.0, 0.0)] {
        host.run(&resize(width, height, 1.0));
        assert!(host.frame.is_empty(), "{width} x {height}");
        assert_eq!(host.asked_now(), [] as [&str; 0]);
    }
    // Back to a size: everything is painted again.
    host.run(&resize(800.0, 400.0, 1.0));
    assert_eq!(host.repainted, [true, true, true]);
    assert_eq!(host.candles().len(), 60);
}

#[test]
fn without_bars_there_is_a_background_and_two_separators() {
    let mut host = Host::new();
    host.run(&resize(800.0, 400.0, 1.0));
    assert_eq!(host.asked_now(), [] as [&str; 0]);
    assert_eq!(host.layers[2], []);
    let plot_width = 800.0 - MIN_PRICE_AXIS_WIDTH as f32;
    let plot_height = 400.0 - TIME_AXIS_HEIGHT as f32;
    assert_eq!(
        host.layers[0],
        [
            DrawOp::RectBatch {
                rgba: DARK.background,
                rects: vec![[0.0, 0.0, 800.0, 400.0]],
            },
            DrawOp::Lines {
                rgba: DARK.separator,
                width: 1.0,
                dash: Dash::Solid,
                lines: vec![
                    [plot_width + 0.5, 0.0, plot_width + 0.5, plot_height],
                    [0.0, plot_height + 0.5, 800.0, plot_height + 0.5],
                ],
            },
        ]
    );
}

#[test]
fn the_plot_is_at_the_top_left_and_the_axes_take_the_rest() {
    let host = Host::with(800.0, 400.0, 1.0, &hourly(60), HOUR);
    // The widest label is "100.00"-like: six characters of 7 pixels, and 8 on each side.
    let axis = 6.0 * 7.0 + 2.0 * AXIS_PADDING as f32;
    assert_eq!(host.plot(), Some([0.0, 0.0, 800.0 - axis, 372.0]));
    for (y, label) in host.price_labels() {
        assert!(y > 0.0 && y < 372.0, "{label} at {y}");
    }
    for text in host.texts(0) {
        if text.style.align == nxt_protocol::Align::Left {
            assert_eq!(text.x, 800.0 - axis + AXIS_PADDING as f32, "{text:?}");
        } else {
            assert_eq!(text.y, 372.0 + TIME_AXIS_HEIGHT as f32 / 2.0, "{text:?}");
            assert!(text.x > 0.0 && text.x < 800.0 - axis, "{text:?}");
        }
    }
    assert!(host.price_labels().len() >= 4);
    assert!(host.time_labels().len() >= 3);
}

#[test]
fn the_price_axis_is_as_wide_as_its_widest_label() {
    // Eight characters: "50000.00".
    let bars = walk(300, 3, 5_000_000, 2_000, MINUTE);
    let host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    assert_eq!(
        host.plot().map(|plot| plot[2]),
        Some(800.0 - (8.0 * 7.0 + 16.0))
    );

    // A wider font makes a wider axis.
    let mut wide = Host::new();
    wide.font = |text, size| text.chars().count() as f32 * 9.5 * size / 12.0;
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&bars, 2, MINUTE));
    wide.run(&commands);
    assert_eq!(
        wide.plot().map(|plot| plot[2]),
        Some(800.0 - (8.0 * 9.5 + 16.0))
    );

    // Few characters: the least width.
    let low: Vec<Bar> = (0..40)
        .map(|i| bar(i, DAY, [3.0, 4.0, 2.0, 3.0 + (i % 2) as f64], 10.0))
        .collect();
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&low, 0, DAY));
    host.run(&commands);
    assert_eq!(
        host.plot().map(|plot| plot[2]),
        Some(800.0 - MIN_PRICE_AXIS_WIDTH as f32)
    );
}

#[test]
fn the_price_axis_keeps_its_width_while_only_digits_change() {
    // A font whose digits differ in width: 1 is narrow, the rest are wide.
    let mut host = Host::new();
    host.font = |text, size| {
        let width: f32 = text.chars().map(|c| if c == '1' { 4.0 } else { 8.0 }).sum();
        width * size / 12.0
    };
    let bars = walk(2_000, 5, 11_000, 40, HOUR);
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&bars, 2, HOUR));
    host.run(&commands);
    let width = host.plot().map(|plot| plot[2]);
    // "111.11"-like labels are counted as if every digit were the widest: 5 x 8 + 8 + 16.
    assert_eq!(width, Some(800.0 - 64.0));
    for step in 0..40 {
        host.run(&wheel(300.0, 100.0, -180.0, 0.0, 0));
        assert_eq!(host.plot().map(|plot| plot[2]), width, "pan {step}");
    }
}

#[test]
fn a_narrow_area_leaves_half_of_its_width_to_the_plot() {
    let bars = walk(60, 3, 5_000_000, 2_000, MINUTE);
    let host = Host::with(120.0, 200.0, 1.0, &bars, MINUTE);
    // The labels want 72 pixels; half of the width is 60.
    assert_eq!(host.plot().map(|plot| plot[2]), Some(60.0));
    let tiny = Host::with(60.0, 200.0, 1.0, &bars, MINUTE);
    // Never less than the least width, as long as there is room for it.
    assert_eq!(tiny.plot().map(|plot| plot[2]), Some(12.0));
}

#[test]
fn an_area_too_small_for_a_plot_is_only_a_background() {
    let bars = hourly(60);
    for (width, height) in [(40.0, 200.0), (300.0, 28.0), (300.0, 20.0), (1.0, 1.0)] {
        let host = Host::with(width, height, 1.0, &bars, HOUR);
        assert_eq!(
            host.layers[0],
            [DrawOp::RectBatch {
                rgba: DARK.background,
                rects: vec![[0.0, 0.0, width, height]],
            }],
            "{width} x {height}"
        );
        assert_eq!(host.layers[2], []);
    }
}

// --- volume ---

#[test]
fn volume_fills_the_bottom_fifth_of_the_plot_at_most() {
    for dpr in RATIOS {
        let host = Host::with(800.0, 400.0, dpr, &hourly(60), HOUR);
        let plot = host.plot().expect("a plot");
        let rows = device(plot[3], dpr);
        let most = (rows as f64 * VOLUME_FRACTION).round() as i64;
        let volumes = host.volumes();
        assert_eq!(volumes.len(), 60);
        let mut tallest = 0;
        for rect in &volumes {
            assert_eq!(device(rect[1] + rect[3], dpr), rows, "stands on the bottom");
            let height = device(rect[3], dpr);
            assert!(height >= 1 && height <= most, "{rect:?} at ratio {dpr}");
            tallest = tallest.max(height);
        }
        assert_eq!(
            tallest, most,
            "the largest volume fills the area at ratio {dpr}"
        );
        // Each column is as wide as its candle's body and at the same place.
        for (candle, volume) in host.candles().iter().zip(&volumes) {
            let body = candle.widest();
            assert_eq!((volume[0], volume[2]), (body[0], body[2]));
        }
    }
}

#[test]
fn volume_is_drawn_behind_the_candles_and_see_through() {
    let host = Host::with(800.0, 400.0, 1.0, &hourly(60), HOUR);
    let colors: Vec<u32> = host.layers[0]
        .iter()
        .filter_map(|op| match op {
            DrawOp::RectBatch { rgba, .. } => Some(*rgba),
            _ => None,
        })
        .collect();
    // One batch per color, whatever the number of bars; the tag comes last.
    assert_eq!(
        colors,
        [
            DARK.background,
            DARK.volume_up,
            DARK.volume_down,
            DARK.up,
            DARK.down,
            DARK.down
        ]
    );
    for (volume, solid) in [(DARK.volume_up, DARK.up), (DARK.volume_down, DARK.down)] {
        assert_eq!(volume >> 8, solid >> 8, "the same color");
        assert!(volume & 0xFF < 0x80, "at reduced alpha");
    }
}

#[test]
fn a_bar_without_volume_has_no_column_and_volume_scales_to_the_visible_bars() {
    let mut bars: Vec<Bar> = (0..40)
        .map(|i| bar(i, HOUR, [10.0, 11.0, 9.0, 10.5], 100.0))
        .collect();
    bars[10].volume = 0.0;
    bars[20].volume = 50.0;
    bars[30].volume = 0.001;
    let host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let volumes = host.volumes();
    assert_eq!(volumes.len(), 39);
    let heights: Vec<f32> = volumes.iter().map(|rect| rect[3]).collect();
    // 372 rows: the area is 74 rows high.
    assert_eq!(heights[0], 74.0);
    assert_eq!(
        heights[19], 37.0,
        "bar 20 is the 20th column: bar 10 has none"
    );
    assert_eq!(
        heights[29], 1.0,
        "a volume too small to see is one device pixel"
    );
}

// --- candles ---

/// The candles of a host, checked against the rules every candle keeps.
fn checked_candles(host: &Host, dpr: f32) -> Vec<Candle> {
    let plot = host.plot().expect("a plot");
    let candles = host.candles();
    let mut previous_right = i64::MIN;
    for candle in &candles {
        let wick = candle.wick;
        let widest = candle.widest();
        let (left, width) = (device(widest[0], dpr), device(widest[2], dpr));
        // A bar at the edge of the plot is cut there, and may have lost its wick.
        let cut = left == 0 || left + width == device(plot[2], dpr);
        if let Some(body) = candle.body.filter(|_| !cut) {
            assert!(width % 2 == 1 && width >= 3, "an odd body: {candle:?}");
            assert!(device(body[3], dpr) >= 1, "a body has a height: {candle:?}");
            // The wick is in the middle of the body and inside its height.
            let wick_width = device(wick[2], dpr);
            assert_eq!(
                device(wick[0], dpr) - left,
                left + width - device(wick[0], dpr) - wick_width,
                "a centered wick: {candle:?}"
            );
            assert!(device(wick[1], dpr) <= device(body[1], dpr), "{candle:?}");
            assert!(
                device(wick[1] + wick[3], dpr) >= device(body[1] + body[3], dpr),
                "{candle:?}"
            );
            assert!(left > previous_right, "a gap between neighbors: {candle:?}");
        }
        assert!(device(wick[3], dpr) >= 1);
        assert!(
            left >= previous_right,
            "neighbors do not overlap: {candle:?}"
        );
        previous_right = left + width;
        assert!(widest[0] >= 0.0 && widest[0] + widest[2] <= plot[2]);
        assert!(wick[1] >= 0.0 && wick[1] + wick[3] <= plot[3]);
    }
    candles
}

#[test]
fn a_candle_is_a_centered_wick_and_an_odd_body_at_every_ratio_and_zoom() {
    for dpr in RATIOS {
        let mut host = Host::with(900.0, 500.0, dpr, &hourly(400), HOUR);
        let mut seen_bodies = 0;
        for step in 0..30 {
            let candles = checked_candles(&host, dpr);
            assert!(!candles.is_empty());
            seen_bodies += candles
                .iter()
                .filter(|candle| candle.body.is_some())
                .count();
            // Zoom in a little around a point that moves.
            host.run(&wheel(100.0 + 20.0 * step as f32, 100.0, 0.0, -90.0, 0));
        }
        assert!(seen_bodies > 500, "ratio {dpr}");
    }
}

#[test]
fn a_bar_that_closes_at_its_open_is_up_and_one_device_pixel_high() {
    let bars: Vec<Bar> = (0..20)
        .map(|i| match i % 3 {
            0 => bar(i, HOUR, [10.0, 11.0, 9.0, 10.0], 5.0),
            1 => bar(i, HOUR, [10.0, 11.0, 9.0, 10.5], 5.0),
            _ => bar(i, HOUR, [10.0, 11.0, 9.0, 9.5], 5.0),
        })
        .collect();
    for dpr in RATIOS {
        let host = Host::with(800.0, 400.0, dpr, &bars, HOUR);
        let candles = checked_candles(&host, dpr);
        assert_eq!(candles.len(), 20);
        for (i, candle) in candles.iter().enumerate() {
            assert_eq!(candle.up, i % 3 != 2, "bar {i}");
            let body = candle.body.expect("a wide bar has a body");
            if i % 3 == 0 {
                assert_eq!(device(body[3], dpr), 1, "a doji is a line");
            } else {
                assert!(device(body[3], dpr) > 1);
            }
        }
    }
}

#[test]
fn bars_too_narrow_for_a_body_are_one_column_each() {
    // 400 bars in a plot of about 740 pixels: less than two pixels a bar.
    let bars = hourly(400);
    for dpr in [1.0, 2.0] {
        let mut host = Host::with(800.0, 400.0, dpr, &bars, HOUR);
        host.run(&fit());
        let candles = checked_candles(&host, dpr);
        assert_eq!(candles.len(), 400, "one column for each bar at ratio {dpr}");
        if dpr == 1.0 {
            assert!(candles.iter().all(|c| c.body.is_none() && c.wick[2] == 1.0));
            assert_eq!(host.rect_count(0), 1 + 400 + 400 + 1);
        } else {
            // Three and a half device pixels: still no room for a body of three and a gap.
            assert!(candles.iter().all(|c| c.body.is_none() && c.wick[2] == 0.5));
        }
    }
}

#[test]
fn the_form_of_a_bar_follows_the_width_of_its_slot() {
    // Slots of exactly n device pixels: `count` bars with a margin of half a bar... the fit
    // leaves 3% of the bars free on the right, so the slot is read back from the picture.
    let bars = hourly(1_000);
    let mut host = Host::with(1_000.0, 400.0, 1.0, &bars, HOUR);
    let mut forms = Vec::new();
    for _ in 0..60 {
        let candles = checked_candles(&host, 1.0);
        if candles.len() > 4 {
            // The first and the last may be cut by the edge of the plot.
            let inner = &candles[1..candles.len() - 1];
            let slot =
                (inner[inner.len() - 1].center() - inner[0].center()) / (inner.len() - 1) as f32;
            let bodies = inner.iter().filter(|c| c.body.is_some()).count();
            assert!(bodies == 0 || bodies == inner.len(), "one form in a frame");
            forms.push((slot, bodies > 0, inner[0].widest()[2]));
        }
        host.run(&wheel(500.0, 100.0, 0.0, 60.0, 0));
    }
    for &(slot, has_body, width) in &forms {
        if slot >= 4.05 {
            assert!(has_body, "slot {slot}");
            assert!(width >= 3.0 && width <= slot - 1.0 + 0.05 && width <= slot * 0.8 + 0.05);
        }
        if slot <= 3.95 {
            assert!(!has_body && width == 1.0, "slot {slot}");
        }
    }
    assert!(forms.iter().any(|&(slot, ..)| slot > 5.0));
    assert!(forms.iter().any(|&(slot, ..)| slot < 2.0));
    // A wide slot gives the widest odd body under 80% of it.
    let mut host = Host::with(1_000.0, 400.0, 1.0, &hourly(20), HOUR);
    host.run(&fit());
    let candles = checked_candles(&host, 1.0);
    let slot = candles[1].center() - candles[0].center();
    let body = candles[0].widest()[2];
    assert!(
        body <= slot * 0.8 && body + 2.0 > slot * 0.8,
        "{body} of {slot}"
    );
}

// --- folding ---

/// What the engine must draw for a fitted series whose bars are narrower than a device
/// pixel, worked out the slow way: every bar is placed on its own.
fn folded_by_hand(
    bars: &[Bar],
    plot: [f32; 4],
    dpr: f32,
) -> (Vec<[i64; 4]>, Vec<[i64; 4]>, Vec<bool>) {
    let ratio = f64::from(dpr);
    let mut series = Series::new();
    let core_bars = bars.iter().map(|bar| nxt_core::Bar {
        time: bar.time_ms,
        open: bar.open,
        high: bar.high,
        low: bar.low,
        close: bar.close,
        volume: bar.volume,
    });
    series
        .set_bars(core_bars, MINUTE, Some(2))
        .expect("valid bars");
    let mut time = TimeScale::new();
    time.set_width(f64::from(plot[2]));
    time.set_bar_count(bars.len());
    time.fit_all();
    let visible = time.visible_range();
    let mut price = PriceScale::new();
    price.set_margins(PRICE_MARGIN_TOP, PRICE_MARGIN_BOTTOM);
    price.set_pane(0.0, f64::from(plot[3]));
    price.fit(series.high_low(visible.clone()));
    let rows = (f64::from(plot[3]) * ratio).round();
    let volume_rows = (rows * VOLUME_FRACTION).round();
    let max_volume = bars[visible.clone()]
        .iter()
        .map(|bar| bar.volume)
        .fold(0.0, f64::max);

    struct Column {
        at: i64,
        high: f64,
        low: f64,
        open: f64,
        close: f64,
        volume: f64,
    }
    let mut columns: Vec<Column> = Vec::new();
    for index in visible {
        let bar = &bars[index];
        let at = (time.index_to_x(index as f64) * ratio + 1e-6).floor() as i64;
        match columns.last_mut() {
            Some(column) if column.at == at => {
                column.high = column.high.max(bar.high);
                column.low = column.low.min(bar.low);
                column.close = bar.close;
                column.volume = column.volume.max(bar.volume);
            }
            _ => columns.push(Column {
                at,
                high: bar.high,
                low: bar.low,
                open: bar.open,
                close: bar.close,
                volume: bar.volume,
            }),
        }
    }
    let row = |value: f64| (price.price_to_y(value) * ratio).round() as i64;
    let mut candles = Vec::new();
    let mut volumes = Vec::new();
    let mut ups = Vec::new();
    for column in &columns {
        let top = row(column.high);
        let bottom = row(column.low).max(top + 1);
        candles.push([column.at, top, 1, bottom - top]);
        let height = ((column.volume / max_volume) * volume_rows)
            .round()
            .max(1.0) as i64;
        volumes.push([column.at, rows as i64 - height, 1, height]);
        ups.push(column.close >= column.open);
    }
    (candles, volumes, ups)
}

fn in_device(rect: [f32; 4], dpr: f32) -> [i64; 4] {
    rect.map(|value| device(value, dpr))
}

#[test]
fn bars_narrower_than_a_device_pixel_are_folded_into_one_column_per_pixel() {
    let bars = walk(20_000, 11, 5_000_000, 2_000, MINUTE);
    for (width, dpr) in [(480.0, 1.0), (480.0, 2.0), (700.0, 1.5), (333.0, 3.0)] {
        let mut host = Host::with(width, 240.0, dpr, &bars, MINUTE);
        host.run(&fit());
        let plot = host.plot().expect("a plot");
        let (candles, volumes, ups) = folded_by_hand(&bars, plot, dpr);
        let columns = device(plot[2], dpr) as usize;
        assert!(candles.len() <= columns && candles.len() + 2 >= columns);

        let drawn = host.candles();
        assert_eq!(drawn.len(), candles.len(), "{width} at ratio {dpr}");
        for ((candle, expected), up) in drawn.iter().zip(&candles).zip(&ups) {
            assert_eq!(candle.body, None);
            assert_eq!(in_device(candle.wick, dpr), *expected);
            assert_eq!(candle.up, *up, "column {expected:?}");
        }
        let drawn: Vec<[i64; 4]> = host
            .volumes()
            .into_iter()
            .map(|rect| in_device(rect, dpr))
            .collect();
        assert_eq!(drawn, volumes, "{width} at ratio {dpr}");
        // Every column is drawn once, in the color of its move.
        let up_rects = host.rects(0, DARK.volume_up).len();
        assert_eq!(up_rects, ups.iter().filter(|&&up| up).count());
    }
}

#[test]
fn a_folded_column_spans_all_of_its_bars_and_shows_their_largest_volume() {
    // About ten bars to a column. In every ten bars one spikes up, another spikes down and
    // one has nine times the volume of the others.
    let mut bars = Vec::new();
    for i in 0..4_000i64 {
        let group = i / 10;
        let rises = group % 2 == 0;
        let mut ohlc = [100.0, 100.5, 99.5, 100.0];
        match i % 10 {
            0 => ohlc = [100.0, 100.5, 99.5, 100.2],
            3 => ohlc[1] = 108.0,
            6 => ohlc[2] = 93.0,
            9 => ohlc = [100.0, 100.5, 99.5, if rises { 100.4 } else { 99.6 }],
            _ => {}
        }
        // Inside a rising group most bars fall, so the color cannot come from a vote.
        if i % 10 == 4 {
            ohlc = if rises {
                [100.3, 100.5, 99.5, 99.7]
            } else {
                [99.7, 100.5, 99.5, 100.3]
            };
        }
        let volume = if i % 10 == 7 { 900.0 } else { 100.0 };
        bars.push(bar(i, MINUTE, ohlc, volume));
    }
    let mut host = Host::with(458.0, 300.0, 1.0, &bars, MINUTE);
    host.run(&fit());
    let candles = host.candles();
    assert!(
        candles.len() <= 410 && candles.len() >= 390,
        "{}",
        candles.len()
    );
    // Away from the edges every column has a spike in each direction (or nearly: a column
    // boundary can split a group), so nearly all of them are tall and equally tall.
    let tall = candles
        .iter()
        .filter(|candle| candle.wick[3] >= candles[5].wick[3] - 1.0)
        .count();
    assert!(
        tall * 10 >= candles.len() * 9,
        "{tall} of {}",
        candles.len()
    );
    // The largest volume of a column, not the sum: every full column is as tall as the
    // tallest.
    let volumes = host.volumes();
    let tallest = volumes.iter().map(|rect| rect[3]).fold(0.0, f32::max);
    let full = volumes.iter().filter(|rect| rect[3] == tallest).count();
    assert!(
        full * 10 >= volumes.len() * 9,
        "{full} of {}",
        volumes.len()
    );
}

#[test]
fn the_number_of_rectangles_is_bounded_by_the_width_in_device_pixels() {
    let bars = walk(100_000, 21, 3_000_000, 1_500, MINUTE);
    for dpr in [1.0, 2.0] {
        // At the least bar spacing 100,000 bars need 2,000 CSS pixels.
        let mut host = Host::with(2_400.0, 600.0, dpr, &bars, MINUTE);
        host.run(&fit());
        let plot = host.plot().expect("a plot");
        let columns = device(plot[2], dpr) as usize;
        let candles = host.candles().len();
        assert!(candles <= columns, "{candles} of {columns}");
        assert!(
            candles * 10 >= columns * 8,
            "all bars are in view: {candles}"
        );
        assert!(host.rect_count(0) <= 2 * columns + 2);
        assert_eq!(host.batch_count(0), 6, "a handful of batches");
        // The first and the last bar are both on screen: the readout shows the last one,
        // and the first label of the time axis is of the first day.
        assert!(host.readout_line().contains("C "));
    }
}

// --- snapping ---

#[test]
fn every_edge_is_on_a_device_pixel_at_every_ratio() {
    let bars = hourly(300);
    for dpr in RATIOS {
        // A size that is not a whole number of device pixels at every ratio.
        let mut host = Host::with(801.3, 401.7, dpr, &bars, HOUR);
        for step in 0..12 {
            host.run(&common::mouse_move(
                123.4 + 31.7 * step as f32,
                77.7 + 9.3 * step as f32,
            ));
            for layer in 0..2 {
                for op in &host.layers[layer] {
                    check_snapped(op, dpr, host.plot().expect("a plot"));
                }
            }
            host.run(&wheel(400.0, 100.0, 13.3, 0.0, 0));
            host.run(&wheel(410.0, 100.0, 0.0, 37.0, 0));
        }
    }
}

fn check_snapped(op: &DrawOp, dpr: f32, plot: [f32; 4]) {
    match op {
        DrawOp::RectBatch { rects, .. } => {
            for rect in rects {
                let [x, y, w, h] = *rect;
                // The background reaches the edge of the area, which may be between pixels
                // only if the host's surface is; the engine rounds it up to a whole pixel.
                for value in [x, y, x + w, y + h] {
                    assert!(on_grid(value, dpr), "{rect:?} at ratio {dpr}");
                }
            }
        }
        DrawOp::Lines { width, lines, .. } => {
            assert!(on_grid(*width, dpr), "width {width} at ratio {dpr}");
            let pixels = device(*width, dpr);
            assert!(
                pixels >= 1 && pixels % 2 == 1,
                "width {width} at ratio {dpr}"
            );
            for line in lines {
                let [x1, y1, x2, y2] = *line;
                assert!(x1 == x2 || y1 == y2, "{line:?}");
                // The two edges of the stroke are on pixel edges; so are its ends.
                if x1 == x2 {
                    assert!(on_grid(x1 - width / 2.0, dpr), "{line:?} at ratio {dpr}");
                    assert!(on_grid(y1, dpr) && on_grid(y2, dpr), "{line:?}");
                } else {
                    assert!(on_grid(y1 - width / 2.0, dpr), "{line:?} at ratio {dpr}");
                    assert!(on_grid(x1, dpr) && on_grid(x2, dpr), "{line:?}");
                }
            }
        }
        DrawOp::Text { x, y, .. } => {
            assert!(
                on_grid(*x, dpr) && on_grid(*y, dpr),
                "{op:?} at ratio {dpr}"
            );
        }
        DrawOp::ClipSet {
            x,
            y,
            width,
            height,
        } => {
            assert_eq!([*x, *y, *width, *height], plot);
            assert!(on_grid(*width, dpr) && on_grid(*height, dpr));
        }
        // Lines through values are drawn smooth, not on the grid.
        DrawOp::Polyline { .. } | DrawOp::Polygon { .. } | DrawOp::Path { .. } => {}
        DrawOp::Layer { .. } | DrawOp::ClipClear => {}
    }
}

#[test]
fn lines_are_one_device_pixel_wide_until_the_ratio_reaches_three() {
    for (dpr, width) in [
        (1.0, 1.0),
        (1.5, 1.0 / 1.5),
        (2.0, 0.5),
        (2.9, 1.0 / 2.9),
        (3.0, 1.0),
        (4.0, 0.75),
    ] {
        let mut host = Host::with(800.0, 400.0, dpr, &hourly(60), HOUR);
        host.hover(300.0, 100.0);
        for layer in 0..3 {
            for line in host.lines(layer) {
                assert!((line.width - width).abs() < 1e-6, "{line:?} at ratio {dpr}");
            }
        }
        // A wick is as wide as a line.
        let candles = host.candles();
        assert!((candles[0].wick[2] - width).abs() < 1e-6, "ratio {dpr}");
    }
}

// --- clipping and draw order ---

#[test]
fn the_series_the_grid_and_the_crosshair_are_clipped_to_the_plot() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(60), HOUR);
    host.hover(300.0, 100.0);
    let plot = host.plot().expect("a plot");
    for layer in &host.layers {
        let mut clipped = false;
        for op in layer {
            match op {
                DrawOp::ClipSet { .. } => clipped = true,
                DrawOp::ClipClear => clipped = false,
                DrawOp::Lines { rgba, lines, .. } => {
                    let inside = *rgba != DARK.separator;
                    assert_eq!(clipped, inside, "{op:?}");
                    if inside {
                        for line in lines {
                            assert!(line[0] >= 0.0 && line[2] <= plot[2]);
                            assert!(line[1] >= 0.0 && line[3] <= plot[3]);
                        }
                    }
                }
                DrawOp::RectBatch { rgba, rects } => {
                    let series = [DARK.volume_up, DARK.volume_down].contains(rgba)
                        || ([DARK.up, DARK.down].contains(rgba) && rects.len() > 1);
                    assert_eq!(clipped, series, "{op:?}");
                }
                DrawOp::Text { .. } => assert!(!clipped),
                DrawOp::Polyline { .. } | DrawOp::Polygon { .. } | DrawOp::Path { .. } => {
                    assert!(clipped, "{op:?}")
                }
                DrawOp::Layer { .. } => {}
            }
        }
        assert!(!clipped, "the clip is cleared before the layer ends");
    }
}

#[test]
fn the_grid_has_a_line_for_every_label() {
    let host = Host::with(800.0, 400.0, 1.0, &hourly(60), HOUR);
    let grid = host.lines_of(0, DARK.grid);
    let horizontal: Vec<f32> = grid
        .iter()
        .filter(|l| l.at[1] == l.at[3])
        .map(|l| l.at[1])
        .collect();
    let vertical: Vec<f32> = grid
        .iter()
        .filter(|l| l.at[0] == l.at[2])
        .map(|l| l.at[0])
        .collect();
    for (y, label) in host.price_labels() {
        assert!(
            horizontal.iter().any(|line| (line - y).abs() <= 0.5),
            "{label} at {y}: {horizontal:?}"
        );
    }
    for (x, label) in host.time_labels() {
        assert!(
            vertical.iter().any(|line| (line - x).abs() <= 0.5),
            "{label} at {x}: {vertical:?}"
        );
    }
    assert!(horizontal.len() >= host.price_labels().len());
    assert!(vertical.len() >= host.time_labels().len());
    // Lines run across the plot.
    for line in grid {
        if line.at[1] == line.at[3] {
            assert_eq!((line.at[0], line.at[2]), (0.0, 742.0));
        } else {
            assert_eq!((line.at[1], line.at[3]), (0.0, 372.0));
        }
    }
}

#[test]
fn price_labels_use_the_precision_of_the_series_or_of_the_tick_step() {
    let bars = hourly(60);
    let labels = |precision: u32| {
        let mut host = Host::new();
        let mut commands = resize(800.0, 400.0, 1.0);
        commands.extend(set_bars(&bars, precision, HOUR));
        host.run(&commands);
        let labels: Vec<String> = host
            .price_labels()
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let tag = host.last_tag().expect("a tag").2;
        let readout = host.readout_line();
        let crosshair = host.hover(300.0, 150.0).expect("a crosshair").price;
        (labels, tag, readout, crosshair)
    };
    let (ticks, tag, readout, crosshair) = labels(3);
    assert_eq!(ticks, ["102.000", "100.000", "98.000", "96.000", "94.000"]);
    assert_eq!(tag, "100.600");
    assert!(readout.starts_with("O 101.570 H 101.970 L 100.280 C 100.600 -0.970 (-0.96%)"));
    assert_eq!(
        crosshair.split('.').nth(1).map(str::len),
        Some(3),
        "{crosshair}"
    );
    // Automatic: the ticks use the decimals of their step, 2, which needs none. The tag,
    // the readout and the crosshair label use the decimals the prices are written with.
    let (ticks, tag, readout, crosshair) = labels(PRICE_PRECISION_AUTO);
    assert_eq!(ticks, ["102", "100", "98", "96", "94"]);
    assert_eq!(tag, "100.60");
    assert!(
        readout.starts_with("O 101.57 H 101.97 L 100.28 C 100.60 -0.97 (-0.96%)"),
        "{readout}"
    );
    assert_eq!(
        crosshair.split('.').nth(1).map(str::len),
        Some(2),
        "{crosshair}"
    );
}

#[test]
fn the_price_axis_is_wide_enough_for_a_tag_with_more_decimals_than_the_ticks() {
    // Prices from 40,000 to 50,000 in cents: the ticks need no decimals, the tag needs two.
    let bars: Vec<Bar> = (0..60)
        .map(|i| {
            let base = 40_000.15 + f64::from(i) * 170.25;
            bar(
                i64::from(i),
                HOUR,
                [base, base + 50.5, base - 40.25, base + 20.1],
                100.0,
            )
        })
        .collect();
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&bars, PRICE_PRECISION_AUTO, HOUR));
    host.run(&commands);
    let ticks = host.price_labels();
    assert!(!ticks.is_empty());
    assert!(
        ticks.iter().all(|(_, text)| !text.contains('.')),
        "{ticks:?}"
    );
    let plot = host.plot().expect("a plot");
    let axis = 800.0 - plot[2];
    let room = |text: &str| Host::measure(text, 12.0) + 2.0 * AXIS_PADDING as f32;

    let (rect, _, tag) = host.last_tag().expect("a tag");
    assert_eq!(tag.split('.').nth(1).map(str::len), Some(2), "{tag}");
    assert_eq!(rect[2], axis);
    assert!(room(&tag) <= axis, "{tag} needs {} of {axis}", room(&tag));
    for (y, label) in [(10.0, "top"), (300.0, "bottom")] {
        let price = host.hover(300.0, y).expect("a crosshair").price;
        assert_eq!(
            price.split('.').nth(1).map(str::len),
            Some(2),
            "{label}: {price}"
        );
        assert!(
            room(&price) <= axis,
            "{price} needs {} of {axis}",
            room(&price)
        );
    }
}

// --- found by mutation testing ---

#[test]
fn price_labels_keep_clear_of_the_top_and_the_bottom_of_the_plot() {
    use common::mouse_drag;
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(60), HOUR);
    let plot = host.plot().expect("a plot");
    // A manual price scale, moved three pixels at a time: every grid line passes the top
    // and the bottom of the plot on its way.
    host.run(&mouse_drag((770.0, 200.0), (770.0, 190.0), 2));
    let (mut near_top, mut near_bottom) = (0, 0);
    for step in 0..80 {
        let dy = if step < 40 { 3.0 } else { -3.0 };
        host.run(&mouse_drag((300.0, 200.0), (300.0, 200.0 + dy), 1));
        let labels = host.price_labels();
        assert!(!labels.is_empty());
        for (y, label) in &labels {
            assert!(*y >= 7.0 && *y <= plot[3] - 7.0, "{label} at {y}");
        }
        // A grid line without a label is one that came too close to an edge.
        for line in host.lines_of(0, DARK.grid) {
            let y = line.at[1];
            if line.at[1] == line.at[3] && !labels.iter().any(|(at, _)| (at - y).abs() < 1.0) {
                near_top += usize::from(y < 8.0);
                near_bottom += usize::from(y > plot[3] - 8.0);
            }
        }
    }
    assert!(near_top > 0 && near_bottom > 0, "{near_top} {near_bottom}");
}

#[test]
fn bars_a_whole_number_of_pixels_apart_stay_evenly_spaced_wherever_they_are_panned() {
    // 1545 pixels of plot for the default view of 154.5 bars: ten pixels a bar, a number
    // the bars' positions cannot be computed from without rounding once the chart has
    // been panned by a fraction of a bar.
    let bars = walk(300, 7, 50_000, 100, HOUR);
    let mut host = Host::with(1603.0, 400.0, 1.0, &bars, HOUR);
    assert_eq!(host.plot(), Some([0.0, 0.0, 1545.0, 372.0]));
    for step in 0..120 {
        let dx = if step < 60 { 1.0 } else { -3.0 };
        host.run(&wheel(400.0, 100.0, dx, 0.0, 0));
        // Without the bars that the edge of the plot cut.
        let wicks: Vec<f32> = host
            .candles()
            .iter()
            .filter(|candle| candle.widest()[0] > 0.0 && candle.widest()[0] + 9.0 < 1545.0)
            .map(|candle| candle.wick[0])
            .collect();
        assert!(wicks.len() > 140, "{}", wicks.len());
        for pair in wicks.windows(2) {
            assert_eq!(pair[1] - pair[0], 10.0, "step {step}: {pair:?}");
        }
    }
}

#[test]
fn no_part_of_a_bar_reaches_into_the_slot_of_its_neighbor() {
    // From ratio 3 a line is three device pixels wide, from ratio 5 five: wider than the
    // narrowest body there is, and wider than a bar four pixels from the next may be.
    for dpr in [1.0, 3.0, 5.0, 7.0] {
        let mut host = Host::with(800.0, 400.0, dpr, &hourly(3_000), HOUR);
        host.run(&fit());
        let plot = host.plot().expect("a plot");
        let (mut narrow, mut wide) = (0, 0);
        for _ in 0..70 {
            host.run(&wheel(400.0, 100.0, 0.0, -60.0, 0));
            // Every rectangle of a bar, as (left, width) in device pixels, without those
            // the edge of the plot cut.
            let mut rects: Vec<(i64, i64)> = host
                .rects(0, DARK.up)
                .into_iter()
                .chain(host.rects(0, DARK.down))
                .filter(|rect| rect[0] > 0.0 && rect[0] + rect[2] < plot[2])
                .map(|rect| (device(rect[0], dpr), device(rect[2], dpr)))
                .collect();
            rects.sort_unstable();
            // Twice the center of each, so that it is a whole number: a wick and its body
            // share one, and neighbors are a slot apart.
            let mut centers: Vec<i64> =
                rects.iter().map(|(left, width)| 2 * left + width).collect();
            centers.dedup();
            let Some(slot) = centers.windows(2).map(|pair| (pair[1] - pair[0]) / 2).min() else {
                continue;
            };
            let widest = rects.iter().map(|rect| rect.1).max().unwrap_or(0);
            assert!(
                widest <= (slot - 1).max(1),
                "{dpr}: {widest} in a slot of {slot}"
            );
            narrow += usize::from((4..7).contains(&slot));
            wide += usize::from(slot >= 12);
        }
        assert!(narrow > 0 && wide > 0, "{dpr}: {narrow} {wide}");
    }
}

#[test]
fn a_folded_column_that_ends_where_it_began_is_an_up_column() {
    // Every bar is flat at the same price, so every column closes at its open.
    let bars: Vec<Bar> = (0..5_000)
        .map(|i| bar(i, MINUTE, [50.0, 50.0, 50.0, 50.0], 10.0))
        .collect();
    let mut host = Host::with(480.0, 240.0, 1.0, &bars, MINUTE);
    host.run(&fit());
    let plot = host.plot().expect("a plot");
    let up: Vec<[f32; 4]> = host
        .rects(0, DARK.up)
        .into_iter()
        .filter(|rect| rect[0] < plot[2])
        .collect();
    assert!(up.len() > 300 && up.iter().all(|rect| rect[2] == 1.0));
    assert_eq!(host.rects(0, DARK.down), [] as [[f32; 4]; 0]);
    assert_eq!(host.rects(0, DARK.volume_down), [] as [[f32; 4]; 0]);
}

#[test]
fn volume_is_scaled_to_the_bars_in_view_and_not_to_the_series() {
    // Old bars with a volume a thousand times that of the bars the default view shows.
    let bars: Vec<Bar> = (0..600)
        .map(|i| {
            let volume = if i < 300 {
                500_000.0
            } else {
                250.0 + (i % 5) as f64 * 62.5
            };
            bar(i, HOUR, [10.0, 11.0, 9.0, 10.5], volume)
        })
        .collect();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let heights = |host: &Host| -> Vec<f32> { host.volumes().iter().map(|rect| rect[3]).collect() };
    // 372 rows: the largest volume in view, 500, fills the 74 rows of the volume area.
    let shown = heights(&host);
    assert!(shown.len() >= 150);
    assert_eq!(shown.iter().copied().fold(0.0, f32::max), 74.0);
    assert_eq!(shown.iter().copied().fold(f32::MAX, f32::min), 37.0);

    // With the old bars in view, the new ones are a pixel high beside them.
    host.run(&fit());
    let shown = heights(&host);
    assert_eq!(shown.iter().copied().fold(0.0, f32::max), 74.0);
    assert_eq!(shown.iter().copied().fold(f32::MAX, f32::min), 1.0);
}
