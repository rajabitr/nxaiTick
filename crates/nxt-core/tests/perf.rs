//! A cheap check that a frame's worth of queries stays far below a millisecond with
//! 100,000 bars. It is a smoke test, not a benchmark gate, and only means something in
//! release mode:
//!
//! ```text
//! cargo test -p nxt-core --release --test perf -- --ignored --nocapture
//! ```

mod common;

use std::hint::black_box;
use std::time::Instant;

use common::{regular_bars, Rng};
use nxt_core::{price_ticks, time_ticks, PriceScale, Series, TimeScale};

const BARS: usize = 100_000;
const FRAMES: u32 = 1_000;
const MINUTE: i64 = 60_000;

/// Everything the scene asks of this crate to build one frame.
fn frame(
    series: &Series,
    time_scale: &TimeScale,
    price_scale: &mut PriceScale,
    marks: &mut Vec<nxt_core::TimeTick>,
) -> f64 {
    let visible = time_scale.visible_range();
    price_scale.fit(series.high_low(visible.clone()));
    let volume = series.max_volume(visible.clone()).unwrap_or(0.0);
    let ticks = price_ticks(
        price_scale.min(),
        price_scale.max(),
        price_scale.height(),
        48.0,
    );
    if let Some(range) = time_scale.visible_logical_range() {
        time_ticks(series, range, time_scale.bar_spacing(), 80.0, marks);
    }
    volume + ticks.len() as f64 + marks.len() as f64 + visible.len() as f64
}

fn setup() -> (Series, TimeScale, PriceScale) {
    let mut rng = Rng::new(61);
    let bars = regular_bars(&mut rng, BARS, 1_700_000_000_000, MINUTE);
    let mut series = Series::new();
    series.set_bars(&bars, MINUTE, Some(2)).unwrap();
    let mut time_scale = TimeScale::new();
    time_scale.set_width(1_600.0);
    time_scale.set_bar_count(series.len());
    let mut price_scale = PriceScale::new();
    price_scale.set_pane(0.0, 900.0);
    (series, time_scale, price_scale)
}

#[test]
#[ignore = "timing is meaningful in release mode only"]
fn a_thousand_frames_over_100k_bars() {
    let (series, mut time_scale, mut price_scale) = setup();
    let mut marks = Vec::with_capacity(256);
    let mut sink = 0.0;

    // Panning through a zoomed-in view: about 270 bars on screen.
    time_scale.fit_default();
    time_scale.set_bar_spacing(6.0);
    let start = Instant::now();
    for _ in 0..FRAMES {
        time_scale.pan_by_pixels(37.0);
        sink += frame(&series, &time_scale, &mut price_scale, &mut marks);
    }
    let zoomed_in = start.elapsed();

    // Panning with as many bars on screen as the scale allows: 80,000 of them.
    time_scale.fit_all();
    assert!(time_scale.visible_range().len() > 79_000);
    let start = Instant::now();
    for i in 0..FRAMES {
        time_scale.pan_by_pixels(if i % 2 == 0 { 3.0 } else { -2.5 });
        sink += frame(&series, &time_scale, &mut price_scale, &mut marks);
    }
    let zoomed_out = start.elapsed();

    // The scene's sub-pixel path: fold all visible bars into min/max columns, every frame.
    let visible = time_scale.visible_range();
    let start = Instant::now();
    let frames_walked = 100;
    for _ in 0..frames_walked {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for run in black_box(&series).runs(black_box(visible.clone())) {
            for (l, h) in run.low.iter().zip(run.high) {
                low = low.min(*l);
                high = high.max(*h);
            }
        }
        sink += black_box(high - low);
    }
    let walk = start.elapsed() / frames_walked;

    // Appending and replacing the last bar, as live data does.
    let mut live = series.clone();
    let last = live.last().unwrap();
    let start = Instant::now();
    for i in 0..FRAMES as i64 {
        live.replace_last(nxt_core::Bar {
            close: last.close + i as f64,
            ..last
        })
        .unwrap();
        sink += frame(&live, &time_scale, &mut price_scale, &mut marks);
    }
    let live_updates = start.elapsed();

    black_box(sink);
    println!(
        "zoomed in  ({FRAMES} frames): {zoomed_in:?}  = {:?} per frame",
        zoomed_in / FRAMES
    );
    println!(
        "zoomed out ({FRAMES} frames): {zoomed_out:?}  = {:?} per frame",
        zoomed_out / FRAMES
    );
    println!("walk of {} visible bars: {walk:?} per frame", visible.len());
    println!(
        "replace_last + frame ({FRAMES} times): {live_updates:?}  = {:?} each",
        live_updates / FRAMES
    );

    // Generous bounds: a frame's queries must stay well under a millisecond.
    assert!(zoomed_in.as_millis() < 250, "zoomed in: {zoomed_in:?}");
    assert!(zoomed_out.as_millis() < 500, "zoomed out: {zoomed_out:?}");
    assert!(walk.as_micros() < 2_000, "walk: {walk:?}");
    assert!(live_updates.as_millis() < 500, "live: {live_updates:?}");
}

/// The same work with no time limit, so the code path also runs in ordinary test runs.
#[test]
fn a_few_frames_over_100k_bars_give_sane_results() {
    let (series, mut time_scale, mut price_scale) = setup();
    let mut marks = Vec::new();
    time_scale.fit_all();
    for _ in 0..5 {
        time_scale.pan_by_pixels(40.0);
        let score = frame(&series, &time_scale, &mut price_scale, &mut marks);
        assert!(score.is_finite() && score > 0.0);
        assert!(!marks.is_empty() && marks.len() < 40);
        let visible = time_scale.visible_range();
        let (low, high) = series.high_low(visible).unwrap();
        assert!(price_scale.min() < low && price_scale.max() > high);
    }
}
