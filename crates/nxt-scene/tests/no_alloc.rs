//! A frame in steady state allocates nothing: the engine keeps its scratch buffers, its
//! frame and its events, and uses them again.
//!
//! This file is its own program, so its allocator counts for these tests only. `unsafe` is
//! needed to install an allocator and for nothing else, so the file opts out of the
//! workspace lint.
#![allow(unsafe_code)]

use nxt_protocol::{
    decode_events, encode_fit, encode_invalidate, encode_pointer, encode_resize, encode_set_bars,
    encode_set_interval, encode_set_theme, encode_text_metrics, encode_tick, encode_update_bars,
    encode_wheel, Bar, Event, Interval, IntervalUnit, Pointer, PointerKind, PointerType, Status,
    Theme,
};
use nxt_scene::Engine;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    /// Allocations made by this thread. Tests run on their own threads, so one test does
    /// not see the allocations of another.
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

/// The system allocator, counting every request for memory.
struct Counting;

fn count() {
    // `try_with`: a thread that is shutting down may allocate after its counter is gone.
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// How many times `body` asks for memory.
fn allocations(body: impl FnOnce()) -> u64 {
    let before = ALLOCATIONS.with(Cell::get);
    body();
    ALLOCATIONS.with(Cell::get) - before
}

fn bars(count: i64) -> Vec<u8> {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            // A zigzag, so that bars rise and fall and both colors are in every frame.
            let base = 200.0 + ((i * 7) % 40) as f64 + (i / 50) as f64 * 0.5;
            let close = base + if i % 3 == 0 { -1.25 } else { 0.75 };
            Bar {
                time_ms: 1_797_724_800_000 + i * 60_000,
                open: base,
                high: base.max(close) + 1.5,
                low: base.min(close) - 1.0,
                close,
                volume: 100.0 + ((i * 13) % 900) as f64,
            }
        })
        .collect();
    let mut out = Vec::new();
    encode_set_bars(&mut out, 2, 60_000, &bars);
    out
}

fn wheel(x: f32, dx: f32, dy: f32, modifiers: u32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_wheel(&mut out, x, 200.0, dx, dy, modifiers);
    out
}

fn pointer(kind: PointerKind, x: f32, y: f32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_pointer(
        &mut out,
        &Pointer {
            kind,
            pointer_id: 1,
            x,
            y,
            buttons: u32::from(kind != PointerKind::Up),
            modifiers: 0,
            pointer_type: PointerType::Mouse,
        },
    );
    out
}

/// How many MeasureText and Cursor events `events` holds, read without allocating. The
/// events about the data in view (RangeChanged, NeedHistory) are not counted: a pan is
/// meant to change the range.
fn questions(events: &[u8]) -> usize {
    let mut count = 0;
    let mut at = 0;
    while let Some(header) = events.get(at..at + 8) {
        let tag = u16::from_le_bytes([header[0], header[1]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if tag == nxt_protocol::tag::EVENT_MEASURE_TEXT || tag == nxt_protocol::tag::EVENT_CURSOR {
            count += 1;
        }
        at += 8 + len;
    }
    count
}

/// Renders as a host does: answers every `MeasureText` and renders again.
fn paint(engine: &mut Engine) {
    for _ in 0..3 {
        engine.render();
        let mut answers = Vec::new();
        for event in decode_events(engine.events_bytes()).expect("the events decode") {
            if let Event::MeasureText { font, size, text } = event {
                let width = text.chars().count() as f32 * 7.0 * size / 12.0;
                encode_text_metrics(&mut answers, font, size, width, &text);
            }
        }
        if answers.is_empty() {
            return;
        }
        assert_eq!(engine.submit(&answers), Status::Ok);
    }
    panic!("the engine keeps asking");
}

/// An engine with 6,000 bars at 1200 × 600 and ratio 2, painted once.
fn chart() -> Engine {
    let mut engine = Engine::new();
    let mut resize = Vec::new();
    encode_resize(&mut resize, 1200.0, 600.0, 2.0);
    assert_eq!(engine.submit(&resize), Status::Ok);
    assert_eq!(engine.submit(&bars(6_000)), Status::Ok);
    paint(&mut engine);
    engine
}

/// Plays `steps` twice with the host's answers, so that every buffer has its size and
/// every text its width, then counts the allocations of playing them `rounds` more times
/// with nothing but `submit` and `render`.
fn steady(engine: &mut Engine, steps: &[Vec<u8>], rounds: usize) -> u64 {
    for _ in 0..2 {
        for step in steps {
            assert_eq!(engine.submit(step), Status::Ok);
            paint(engine);
        }
    }
    let mut frames = 0usize;
    let mut asked = 0usize;
    let count = allocations(|| {
        for _ in 0..rounds {
            for step in steps {
                engine.submit(step);
                frames += usize::from(engine.render().len() > 32);
                asked += questions(engine.events_bytes());
            }
        }
    });
    // The frames were real ones, and none of them had a question or a new cursor.
    assert_eq!(frames, rounds * steps.len(), "every step paints");
    assert_eq!(asked, 0);
    count
}

#[test]
fn panning_allocates_nothing() {
    let mut engine = chart();
    let steps = [
        wheel(600.0, 40.0, 0.0, 0),
        wheel(600.0, 25.0, 0.0, 0),
        wheel(600.0, -65.0, 0.0, 0),
    ];
    assert_eq!(steady(&mut engine, &steps, 50), 0);
}

#[test]
fn zooming_allocates_nothing() {
    let mut engine = chart();
    // Out until the bars are folded into columns, and back in to candles.
    let mut steps = Vec::new();
    for _ in 0..12 {
        steps.push(wheel(500.0, 0.0, 400.0, 0));
    }
    for _ in 0..12 {
        steps.push(wheel(500.0, 0.0, -400.0, 0));
    }
    assert_eq!(steady(&mut engine, &steps, 10), 0);
}

#[test]
fn moving_the_pointer_allocates_nothing() {
    let mut engine = chart();
    let steps: Vec<Vec<u8>> = (0..40)
        .map(|i| {
            pointer(
                PointerKind::Move,
                100.0 + 23.5 * i as f32,
                80.0 + 9.25 * i as f32,
            )
        })
        .collect();
    assert_eq!(steady(&mut engine, &steps, 10), 0);
}

#[test]
fn dragging_allocates_nothing() {
    let mut engine = chart();
    let steps = [
        pointer(PointerKind::Down, 600.0, 300.0),
        pointer(PointerKind::Move, 640.0, 310.0),
        pointer(PointerKind::Move, 700.0, 290.0),
        pointer(PointerKind::Move, 600.0, 300.0),
        pointer(PointerKind::Up, 600.0, 300.0),
        pointer(PointerKind::Move, 610.0, 300.0),
    ];
    // The cursor changes while dragging, so these frames have events; only the count of
    // allocations is asked for here.
    for _ in 0..2 {
        for step in &steps {
            assert_eq!(engine.submit(step), Status::Ok);
            paint(&mut engine);
        }
    }
    let count = allocations(|| {
        for _ in 0..20 {
            for step in &steps {
                engine.submit(step);
                engine.render();
            }
        }
    });
    assert_eq!(count, 0);
}

#[test]
fn repainting_and_switching_the_theme_allocate_nothing() {
    let mut engine = chart();
    let mut invalidate = Vec::new();
    encode_invalidate(&mut invalidate);
    let mut light = Vec::new();
    encode_set_theme(&mut light, Theme::Light);
    let mut dark = Vec::new();
    encode_set_theme(&mut dark, Theme::Dark);
    let mut resize = Vec::new();
    encode_resize(&mut resize, 1200.0, 600.0, 2.0);
    let steps = [invalidate, light, dark, resize];
    assert_eq!(steady(&mut engine, &steps, 25), 0);
}

#[test]
fn fitting_and_loading_the_same_bars_again_allocate_nothing_in_the_frame() {
    let mut engine = chart();
    let mut fit = Vec::new();
    encode_fit(&mut fit);
    // Fit, then a pan that leaves the fitted view, so that the next Fit changes it again.
    let steps = [fit, wheel(600.0, 300.0, 0.0, 0)];
    assert_eq!(steady(&mut engine, &steps, 25), 0);
}

// --- live data ---

/// Time of the last bar of [`chart`].
const FIRST: i64 = 1_797_724_800_000;
const LAST: i64 = FIRST + 5_999 * 60_000;

fn tick(time_ms: i64, price: f64) -> Vec<u8> {
    let mut out = Vec::new();
    encode_tick(&mut out, time_ms, price, 1.5);
    out
}

fn one_bar(time_ms: i64, close: f64) -> Vec<u8> {
    let mut out = Vec::new();
    encode_update_bars(
        &mut out,
        &[Bar {
            time_ms,
            open: 210.0,
            high: 212.0,
            low: 208.0,
            close,
            volume: 300.0,
        }],
    );
    out
}

/// Plays `buffers` once as a host does, loads the chart's bars again with `reset`, then
/// counts the allocations of playing `buffers` a second time with `submit` and `render`.
///
/// New bars change every frame, so a frame can be larger than any before it and a
/// per-frame buffer can grow. The first pass lets every such buffer reach the size this
/// sequence needs; `reset` replaces the series (allocating, before the count starts) and
/// keeps those buffers. The buffers are built before counting starts.
fn rehearsed(engine: &mut Engine, reset: &[u8], buffers: &[Vec<u8>]) -> u64 {
    for buffer in buffers {
        assert_eq!(engine.submit(buffer), Status::Ok);
        paint(engine);
    }
    assert_eq!(engine.submit(reset), Status::Ok);
    paint(engine);
    let mut asked = 0;
    let count = allocations(|| {
        for buffer in buffers {
            assert_eq!(engine.submit(buffer), Status::Ok);
            engine.render();
            asked += questions(engine.events_bytes());
        }
    });
    assert_eq!(asked, 0);
    count
}

#[test]
fn a_tick_into_the_last_candle_allocates_nothing() {
    let mut engine = chart();
    let steps = [tick(LAST + 1_000, 210.5), tick(LAST + 2_000, 209.25)];
    assert_eq!(steady(&mut engine, &steps, 50), 0);
}

#[test]
fn a_one_bar_update_that_replaces_the_last_bar_allocates_nothing() {
    let mut engine = chart();
    let steps = [one_bar(LAST, 211.0), one_bar(LAST, 209.5)];
    assert_eq!(steady(&mut engine, &steps, 50), 0);
}

/// New candles, by trades or by one-bar updates, each followed by a render: nothing is
/// allocated until a storage chunk of 1,024 bars fills, and then exactly the new chunk's
/// six columns. The chart has 6,000 bars, so its last chunk has room for 144 more.
#[test]
fn new_candles_allocate_only_a_new_storage_chunk() {
    for by_trade in [true, false] {
        let bar = |k: i64| {
            let time = LAST + k * 60_000;
            let price = 210.0 + (k % 7) as f64 * 0.25;
            if by_trade {
                tick(time + 30_000, price)
            } else {
                one_bar(time, price)
            }
        };
        let mut engine = chart();
        let within: Vec<Vec<u8>> = (1..=144).map(bar).collect();
        assert_eq!(
            rehearsed(&mut engine, &bars(6_000), &within),
            0,
            "by trade: {by_trade}"
        );
        assert_eq!(engine.base().len(), 6_144);

        let mut engine = chart();
        let crossing: Vec<Vec<u8>> = (1..=145).map(bar).collect();
        assert_eq!(
            rehearsed(&mut engine, &bars(6_000), &crossing),
            6,
            "by trade: {by_trade}"
        );
    }
}

#[test]
fn trades_on_a_resampled_chart_allocate_nothing() {
    let mut engine = chart();
    let mut reset = bars(6_000);
    encode_set_interval(
        &mut reset,
        Interval {
            unit: IntervalUnit::Minute,
            count: 15,
        },
    );
    assert_eq!(engine.submit(&reset), Status::Ok);
    paint(&mut engine);
    let trades: Vec<Vec<u8>> = (1..=140)
        .map(|k| tick(LAST + k * 60_000 + 1_000, 210.0 + (k % 5) as f64))
        .collect();
    assert_eq!(rehearsed(&mut engine, &reset, &trades), 0);
    assert_eq!(engine.displayed().len(), 400 + 10);
}

// --- with indicators ---

/// Ten indicators of every drawing kind: lines, a band, a cloud with offsets, dots, step
/// lines, a profile, levels, a histogram and columns, in the main pane and in four panes.
fn ten_indicators() -> Vec<u8> {
    let mut out = Vec::new();
    for (id, kind) in [1u32, 2, 5, 6, 8, 11, 12, 14, 15, 13]
        .into_iter()
        .enumerate()
    {
        nxt_protocol::encode_add_indicator(
            &mut out,
            id as u32 + 1,
            kind,
            nxt_protocol::DEFAULT_PANE,
            nxt_protocol::Side::Right,
            &[],
        );
    }
    out
}

/// The chart of [`chart`] with [`ten_indicators`], a host source on the left scale and a
/// compare series, painted once.
fn chart_with_sources() -> Engine {
    let mut engine = chart();
    let mut sources = ten_indicators();
    nxt_protocol::encode_add_custom_source(
        &mut sources,
        50,
        0,
        nxt_protocol::Side::Left,
        &[(nxt_protocol::PlotKind::Line, 0xFF00_00FF)],
        "host",
    );
    let values: Vec<f64> = (0..6_000).map(|i| f64::from(i % 100)).collect();
    nxt_protocol::encode_set_plot_data(&mut sources, 50, 0, 0, &values);
    // Two-minute bars of another instrument over the same hours, and one more.
    let other: Vec<Bar> = (0..3_001)
        .map(|k| Bar {
            time_ms: 1_797_724_800_000 + k * 120_000,
            open: 50.0,
            high: 51.0 + (k % 3) as f64,
            low: 49.0,
            close: 50.0 + (k % 5) as f64 * 0.5,
            volume: 10.0,
        })
        .collect();
    nxt_protocol::encode_add_compare(&mut sources, 60, 0x00FF_FFFF, 120_000, &other, "OTHER");
    assert_eq!(engine.submit(&sources), Status::Ok);
    paint(&mut engine);
    engine
}

#[test]
fn panning_with_indicators_allocates_nothing() {
    let mut engine = chart_with_sources();
    let steps = [
        wheel(600.0, 40.0, 0.0, 0),
        wheel(600.0, 25.0, 0.0, 0),
        wheel(600.0, -65.0, 0.0, 0),
    ];
    assert_eq!(steady(&mut engine, &steps, 50), 0);
}

#[test]
fn zooming_out_to_folded_lines_with_indicators_allocates_nothing() {
    let mut engine = chart_with_sources();
    let mut steps = Vec::new();
    for _ in 0..8 {
        steps.push(wheel(500.0, 0.0, 400.0, 0));
    }
    for _ in 0..8 {
        steps.push(wheel(500.0, 0.0, -400.0, 0));
    }
    assert_eq!(steady(&mut engine, &steps, 5), 0);
}

#[test]
fn moving_the_crosshair_over_panes_with_indicators_allocates_nothing() {
    let mut engine = chart_with_sources();
    let steps: Vec<Vec<u8>> = (0..12)
        .map(|k| {
            pointer(
                PointerKind::Move,
                100.0 + k as f32 * 70.0,
                40.0 + k as f32 * 45.0,
            )
        })
        .collect();
    assert_eq!(steady(&mut engine, &steps, 10), 0);
}

#[test]
fn a_tick_with_indicators_allocates_nothing() {
    let mut engine = chart_with_sources();
    let steps = [
        tick(LAST + 1_000, 210.5),
        tick(LAST + 2_000, 209.25),
        one_bar(LAST, 211.0),
    ];
    assert_eq!(steady(&mut engine, &steps, 50), 0);
}

#[test]
fn new_candles_with_indicators_allocate_only_storage_chunks() {
    let mut engine = chart_with_sources();
    let mut reset = bars(6_000);
    let mut sources = Vec::new();
    for id in 1..=10 {
        nxt_protocol::encode_remove_source(&mut sources, id);
    }
    sources.extend(ten_indicators());
    reset.extend(sources);
    let within: Vec<Vec<u8>> = (1..=144)
        .map(|k| tick(LAST + k * 60_000 + 30_000, 210.0 + (k % 7) as f64 * 0.25))
        .collect();
    assert_eq!(rehearsed(&mut engine, &reset, &within), 0);
}

// --- drawings ---

/// An engine as [`chart`] makes it, with 100 drawings over the bars in view: every kind of
/// drawing tool in turn, texts and labels included. The last one is selected, so the
/// overlay shows its handles.
fn chart_with_drawings() -> Engine {
    use nxt_scene::drawings::tools::{all, Count};
    let mut engine = chart();
    let tools: Vec<_> = all().collect();
    let mut commands = Vec::new();
    for k in 0..100u32 {
        let tool = tools[k as usize % tools.len()];
        let n = match tool.count {
            Count::Exactly(n) => n,
            Count::AtLeast(n) => n.max(3),
            Count::Stroke => 12,
        };
        let anchors: Vec<nxt_protocol::Anchor> = (0..n)
            .map(|i| {
                let bar = 5_850 + ((k as i64 * 13 + i as i64 * 29) % 140);
                if tool.screen {
                    nxt_protocol::Anchor {
                        time_ms: (bar - 5_850) * 7_000,
                        price: 0.1 + 0.8 * ((k + i as u32) % 10) as f64 / 10.0,
                    }
                } else {
                    nxt_protocol::Anchor {
                        time_ms: 1_797_724_800_000 + bar * 60_000,
                        price: 260.0 + ((k * 7 + i as u32 * 11) % 40) as f64,
                    }
                }
            })
            .collect();
        let flags = if k == 99 {
            nxt_protocol::drawing_flag::SELECTED
        } else {
            0
        };
        nxt_protocol::encode_add_drawing(
            &mut commands,
            &nxt_protocol::DrawingHeader {
                id: k + 1,
                tool: tool.id,
                pane: 0,
                flags,
                z: 0,
            },
            &anchors,
            &[],
        );
    }
    assert_eq!(engine.submit(&commands), Status::Ok);
    paint(&mut engine);
    engine
}

#[test]
fn panning_with_100_drawings_allocates_nothing() {
    let mut engine = chart_with_drawings();
    let steps = [
        wheel(600.0, 40.0, 0.0, 0),
        wheel(600.0, 25.0, 0.0, 0),
        wheel(600.0, -65.0, 0.0, 0),
    ];
    assert_eq!(steady(&mut engine, &steps, 30), 0);
}

#[test]
fn moving_the_crosshair_over_100_drawings_allocates_nothing() {
    let mut engine = chart_with_drawings();
    let steps: Vec<Vec<u8>> = (0..30)
        .map(|i| {
            pointer(
                PointerKind::Move,
                100.0 + 33.5 * i as f32,
                60.0 + 15.25 * i as f32,
            )
        })
        .collect();
    // The cursor changes as the pointer goes over drawings and off them, so these frames
    // have events; only the count of allocations is asked for here.
    assert_eq!(counted(&mut engine, &steps, 10), 0);
}

/// Plays `steps` twice with the host's answers, then counts the allocations of playing
/// them `rounds` more times with nothing but `submit` and `render`.
fn counted(engine: &mut Engine, steps: &[Vec<u8>], rounds: usize) -> u64 {
    for _ in 0..2 {
        for step in steps {
            assert_eq!(engine.submit(step), Status::Ok);
            paint(engine);
        }
    }
    allocations(|| {
        for _ in 0..rounds {
            for step in steps {
                engine.submit(step);
                engine.render();
            }
        }
    })
}

#[test]
fn dragging_a_drawing_among_100_allocates_nothing_after_the_press() {
    let mut engine = chart_with_drawings();
    // A horizontal line at 280, on top of the others.
    let mut line = Vec::new();
    nxt_protocol::encode_add_drawing(
        &mut line,
        &nxt_protocol::DrawingHeader {
            id: 500,
            tool: 13,
            pane: 0,
            flags: 0,
            z: 100,
        },
        &[nxt_protocol::Anchor {
            time_ms: 1_797_724_800_000 + 5_900 * 60_000,
            price: 280.0,
        }],
        &[],
    );
    assert_eq!(engine.submit(&line), Status::Ok);
    paint(&mut engine);
    let mut invalidate = Vec::new();
    encode_invalidate(&mut invalidate);
    assert_eq!(engine.submit(&invalidate), Status::Ok);
    engine.render();
    // Its height: the last level two-point path of the drawings layer.
    let ops = nxt_protocol::decode_display_list(engine.display_bytes()).unwrap();
    let y = ops
        .iter()
        .rev()
        .find_map(|op| match op {
            nxt_protocol::DrawOp::Path { points, .. }
                if points.len() == 2 && points[0][1] == points[1][1] =>
            {
                Some(points[0][1])
            }
            _ => None,
        })
        .expect("the line");
    // The press copies the drawing it takes; the moves after it allocate nothing.
    assert_eq!(
        engine.submit(&pointer(PointerKind::Down, 1000.0, y)),
        Status::Ok
    );
    paint(&mut engine);
    let steps: Vec<Vec<u8>> = (0..20)
        .map(|i| {
            pointer(
                PointerKind::Move,
                1000.0 - 9.0 * i as f32,
                y + 4.0 * (i % 5) as f32,
            )
        })
        .collect();
    assert_eq!(counted(&mut engine, &steps, 5), 0);
    // It was the line that moved, not the chart.
    assert_eq!(
        engine.submit(&pointer(PointerKind::Up, 1000.0, y + 30.0)),
        Status::Ok
    );
    engine.render();
    let moved = decode_events(engine.events_bytes())
        .unwrap()
        .into_iter()
        .any(|event| matches!(event, Event::DrawingChanged(record) if record.header.id == 500));
    assert!(moved);
}

// --- signals and alerts ---

/// An engine as [`chart_with_drawings`] makes it (every M4 and M5 tool among the 100
/// drawings), with 40 signals drawn through a two-type mapping table (a labeled trend
/// line, and the levels preset) and 100 alerts that cross on every other price: 50 on
/// horizontal lines at 210 and 50 on the first edge of a channel around 210.
fn chart_with_signals_and_alerts() -> Engine {
    use nxt_protocol::{
        encode_add_drawing, encode_set_alert, encode_set_signal_map, encode_set_signals,
        AlertCondition, AlertRepeat, Anchor, AnchorRef, Direction, DirectionFilter, DrawingHeader,
        PropKey, PropertyValue, SignalSpec, TemplateSpec, PRESET_LEVELS, TEMPLATE_LABEL_TEXT,
    };
    let mut engine = chart_with_drawings();
    let mut commands = Vec::new();
    let point = |time_point, price_source, offset| AnchorRef {
        time_point,
        price_source,
        offset,
    };
    encode_set_signal_map(
        &mut commands,
        "swing",
        &[TemplateSpec {
            tool: 17,
            flags: TEMPLATE_LABEL_TEXT,
            direction: DirectionFilter::Any,
            anchors: &[point(0, 0, 0), point(1, 1, 0)],
            properties: &[(PropKey::LineColor, PropertyValue::Color(0x2962_FFFF))],
        }],
    );
    encode_set_signal_map(
        &mut commands,
        "trade",
        &[TemplateSpec {
            tool: PRESET_LEVELS,
            flags: 0,
            direction: DirectionFilter::Any,
            anchors: &[point(0, 0, 0), point(0, 0, 12)],
            properties: &[],
        }],
    );
    let at = |bar: i64| 1_797_724_800_000 + bar * 60_000;
    let points: Vec<[Anchor; 2]> = (0..40)
        .map(|k| {
            [
                Anchor {
                    time_ms: at(5_850 + k * 3),
                    price: 265.0 + (k % 9) as f64,
                },
                Anchor {
                    time_ms: at(5_860 + k * 3),
                    price: 275.0 - (k % 7) as f64,
                },
            ]
        })
        .collect();
    let signals: Vec<SignalSpec<'_>> = (0..40)
        .map(|k| SignalSpec {
            id: k as u32 + 1,
            kind: if k % 2 == 0 { "swing" } else { "trade" },
            direction: if k % 4 == 1 {
                Direction::Short
            } else {
                Direction::Long
            },
            points: &points[k],
            entry: Some(270.0),
            stop: Some(if k % 4 == 1 { 274.0 } else { 266.0 }),
            targets: &[278.0, 262.0],
            label: "S",
        })
        .collect();
    encode_set_signals(&mut commands, false, &signals);
    for k in 0..50u32 {
        encode_add_drawing(
            &mut commands,
            &DrawingHeader {
                id: 1_000 + k,
                tool: 13,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &[Anchor {
                time_ms: at(5_900),
                price: 210.0,
            }],
            &[],
        );
        encode_add_drawing(
            &mut commands,
            &DrawingHeader {
                id: 2_000 + k,
                tool: 20,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &[
                Anchor {
                    time_ms: at(5_900),
                    price: 210.0,
                },
                Anchor {
                    time_ms: at(5_950),
                    price: 210.0,
                },
                Anchor {
                    time_ms: at(5_920),
                    price: 190.0,
                },
            ],
            &[(PropKey::ExtendRight, PropertyValue::Boolean(true))],
        );
        encode_set_alert(
            &mut commands,
            1 + k,
            1_000 + k,
            0,
            AlertCondition::Crossing,
            AlertRepeat::EveryTime,
            "level",
        );
        encode_set_alert(
            &mut commands,
            100 + k,
            2_000 + k,
            0,
            AlertCondition::Crossing,
            AlertRepeat::EveryTime,
            "channel",
        );
    }
    assert_eq!(engine.submit(&commands), Status::Ok);
    paint(&mut engine);
    let rejected = decode_events(engine.events_bytes())
        .unwrap()
        .into_iter()
        .any(|event| matches!(event, Event::DrawingRejected { .. }));
    assert!(!rejected);
    engine
}

/// How many AlertFired events `events` holds, read without allocating.
fn fired(events: &[u8]) -> usize {
    let mut count = 0;
    let mut at = 0;
    while let Some(header) = events.get(at..at + 8) {
        let tag = u16::from_le_bytes([header[0], header[1]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        count += usize::from(tag == nxt_protocol::tag::EVENT_ALERT_FIRED);
        at += 8 + len;
    }
    count
}

#[test]
fn panning_with_drawings_signals_and_alerts_allocates_nothing() {
    let mut engine = chart_with_signals_and_alerts();
    let steps = [
        wheel(600.0, 40.0, 0.0, 0),
        wheel(600.0, 25.0, 0.0, 0),
        wheel(600.0, -65.0, 0.0, 0),
    ];
    assert_eq!(steady(&mut engine, &steps, 30), 0);
}

#[test]
fn moving_the_crosshair_over_signals_and_alerts_allocates_nothing() {
    let mut engine = chart_with_signals_and_alerts();
    let steps: Vec<Vec<u8>> = (0..30)
        .map(|i| {
            pointer(
                PointerKind::Move,
                100.0 + 33.5 * i as f32,
                60.0 + 15.25 * i as f32,
            )
        })
        .collect();
    assert_eq!(counted(&mut engine, &steps, 10), 0);
}

#[test]
fn ticks_that_fire_100_alerts_allocate_nothing() {
    let mut engine = chart_with_signals_and_alerts();
    let steps = [tick(LAST + 1_000, 209.0), tick(LAST + 2_000, 211.0)];
    for step in &steps {
        assert_eq!(engine.submit(step), Status::Ok);
        paint(&mut engine);
    }
    let mut all = 0;
    let count = allocations(|| {
        for _ in 0..20 {
            for step in &steps {
                engine.submit(step);
                engine.render();
                all += fired(engine.events_bytes());
            }
        }
    });
    assert_eq!(all, 40 * 100, "every tick crosses every line");
    assert_eq!(count, 0);
}

// --- in replay ---

/// The chart with sources in a replay at bar `at`, painted.
fn replaying_at(at: i64) -> Engine {
    let mut engine = chart_with_sources();
    let mut start = Vec::new();
    nxt_protocol::encode_replay_start(&mut start, FIRST + at * 60_000, 0);
    assert_eq!(engine.submit(&start), Status::Ok);
    paint(&mut engine);
    engine
}

#[test]
fn panning_in_a_replay_allocates_nothing() {
    let mut engine = replaying_at(4_000);
    let steps = [
        wheel(600.0, 40.0, 0.0, 0),
        wheel(600.0, 25.0, 0.0, 0),
        wheel(600.0, -65.0, 0.0, 0),
    ];
    assert_eq!(steady(&mut engine, &steps, 50), 0);
}

/// Steps forward, one bar each and a render after each, across a storage chunk's end and
/// a checkpoint (both at bar 3,072): once the replay has been there, stepping there again
/// allocates nothing.
#[test]
fn stepping_forward_in_a_replay_allocates_nothing() {
    let mut engine = replaying_at(2_999);
    let mut seek = Vec::new();
    nxt_protocol::encode_replay_seek(&mut seek, FIRST + 2_999 * 60_000);
    let steps: Vec<Vec<u8>> = (0..300)
        .map(|_| {
            let mut step = Vec::new();
            nxt_protocol::encode_replay_step(&mut step, 1);
            step
        })
        .collect();
    assert_eq!(rehearsed(&mut engine, &seek, &steps), 0);
    assert_eq!(engine.base().len(), 3_300);
}

/// Playing: Advance commands at 60 frames a second and 120 bars a second.
#[test]
fn playing_a_replay_allocates_nothing() {
    let mut engine = replaying_at(2_999);
    let mut seek = Vec::new();
    nxt_protocol::encode_replay_seek(&mut seek, FIRST + 2_999 * 60_000);
    nxt_protocol::encode_replay_play(&mut seek, 120.0);
    assert_eq!(engine.submit(&seek), Status::Ok);
    let frames: Vec<Vec<u8>> = (0..150)
        .map(|_| {
            let mut advance = Vec::new();
            nxt_protocol::encode_advance(&mut advance, 1_000.0 / 60.0);
            advance
        })
        .collect();
    assert_eq!(rehearsed(&mut engine, &seek, &frames), 0);
    let shown = engine.base().len();
    assert!((3_290..=3_300).contains(&shown), "{shown}");
}

/// Forty order lines, ten positions with both levels and 1,000 trades over the last 2,000
/// bars of the chart.
fn trading_overlay() -> Vec<u8> {
    use nxt_protocol::{OrderKind, OrderLine, PositionLine, TradeMark, TradeSide};
    let mut out = Vec::new();
    for i in 0..40u32 {
        nxt_protocol::encode_set_order_line(
            &mut out,
            &OrderLine {
                id: i + 1,
                side: if i % 2 == 0 {
                    TradeSide::Buy
                } else {
                    TradeSide::Sell
                },
                kind: [OrderKind::Limit, OrderKind::Stop, OrderKind::StopLimit][i as usize % 3],
                flags: 3,
                price: 265.0 + f64::from(i) * 0.6,
                price2: (i % 3 == 2).then(|| 265.3 + f64::from(i) * 0.6),
                since_ms: i64::MIN,
                qty: "0.10",
                label: "Limit",
                // Every fourth line has its own style.
                style: (i % 4 == 0).then_some(nxt_protocol::OrderStyle {
                    line_rgba: 0x26a6_9aff,
                    body_rgba: 0x1e22_2dff,
                    text_rgba: 0xffff_ffff,
                    dash: 1,
                    line_width: 2.0,
                    flags: 0,
                }),
            },
        );
    }
    for i in 0..10u32 {
        let price = 270.0 + f64::from(i);
        nxt_protocol::encode_set_position_line(
            &mut out,
            &PositionLine {
                id: i + 1,
                side: TradeSide::Buy,
                flags: 4 | 8 | 16,
                pnl_sign: 1,
                price,
                stop: Some(price - 3.0),
                target: Some(price + 4.0),
                since_ms: i64::MIN,
                qty: "1.00",
                pnl: "+12.50",
            },
        );
    }
    let labels: Vec<String> = (0..1000).map(|i| format!("#{i}")).collect();
    let trades: Vec<TradeMark<'_>> = (0..1000i64)
        .map(|i| {
            let entry = 1_797_724_800_000 + (4_000 + i * 2) * 60_000;
            TradeMark {
                entry_ms: entry,
                entry_price: 270.0 + (i % 20) as f64,
                exit: (i % 7 != 0).then_some((entry + 60_000, 271.0 + (i % 20) as f64)),
                side: if i % 2 == 0 {
                    TradeSide::Buy
                } else {
                    TradeSide::Sell
                },
                result: (i % 3) as i32 - 1,
                label: &labels[i as usize],
            }
        })
        .collect();
    nxt_protocol::encode_set_trades(&mut out, false, &trades);
    out
}

/// The chart with the trading overlay, painted, and the height of a buy limit's line.
fn trading_chart() -> (Engine, f32) {
    let mut engine = chart();
    assert_eq!(engine.submit(&trading_overlay()), Status::Ok);
    paint(&mut engine);
    let buy = nxt_scene::theme::DARK.buy;
    let ops = nxt_protocol::decode_display_list(engine.display_bytes()).expect("a frame");
    let y = ops
        .iter()
        .find_map(|op| match op {
            nxt_protocol::DrawOp::Lines {
                rgba, dash, lines, ..
            } if *rgba == buy && *dash == nxt_protocol::Dash::Dashed => Some(lines[0][1]),
            _ => None,
        })
        .expect("a buy limit's line");
    (engine, y)
}

#[test]
fn panning_with_50_lines_and_1000_trades_allocates_nothing() {
    let (mut engine, _) = trading_chart();
    let steps = [
        wheel(600.0, 40.0, 0.0, 0),
        wheel(600.0, 25.0, 0.0, 0),
        wheel(600.0, -65.0, 0.0, 0),
    ];
    assert_eq!(steady(&mut engine, &steps, 30), 0);
}

#[test]
fn dragging_a_line_among_1000_trades_allocates_nothing() {
    let (mut engine, y) = trading_chart();
    let steps = [
        pointer(PointerKind::Down, 300.0, y),
        pointer(PointerKind::Move, 300.0, y + 20.0),
        pointer(PointerKind::Move, 300.0, y - 15.0),
        pointer(PointerKind::Move, 300.0, y),
        pointer(PointerKind::Up, 300.0, y),
        pointer(PointerKind::Move, 310.0, y + 100.0),
    ];
    for _ in 0..2 {
        for step in &steps {
            assert_eq!(engine.submit(step), Status::Ok);
            paint(&mut engine);
        }
    }
    let mut dragged = 0;
    let count = allocations(|| {
        for _ in 0..20 {
            for step in &steps {
                engine.submit(step);
                engine.render();
                dragged +=
                    usize::from(engine.events_bytes().chunks(8).any(|c| {
                        c[..2] == nxt_protocol::tag::EVENT_ORDER_LINE_DRAGGED.to_le_bytes()
                    }));
            }
        }
    });
    assert_eq!(count, 0);
    assert!(dragged >= 20 * 4, "the steps drag the line: {dragged}");
}

/// The chart of [`chart`] as one of the derived chart types, painted once.
fn derived_chart(chart_type: nxt_protocol::ChartType, params: nxt_protocol::ChartParams) -> Engine {
    let mut engine = chart();
    let mut command = Vec::new();
    nxt_protocol::encode_set_chart_type_params(&mut command, chart_type, params);
    assert_eq!(engine.submit(&command), Status::Ok);
    paint(&mut engine);
    engine
}

/// Every derived chart type: the defaults, and Point & Figure with boxes big enough for
/// marks and small enough for columns.
fn derived_charts() -> Vec<(nxt_protocol::ChartType, nxt_protocol::ChartParams)> {
    use nxt_protocol::{ChartParams, ChartType};
    let mut charts: Vec<_> = [
        ChartType::Renko,
        ChartType::Kagi,
        ChartType::LineBreak,
        ChartType::PointFigure,
    ]
    .into_iter()
    .map(|chart| (chart, ChartParams::default_for(chart)))
    .collect();
    for value in [0.25, 4.0] {
        charts.push((
            ChartType::PointFigure,
            ChartParams {
                value,
                count: 1,
                ..ChartParams::NONE
            },
        ));
    }
    charts.push((
        ChartType::Renko,
        ChartParams {
            value: 0.5,
            flags: nxt_protocol::RENKO_WICKS,
            ..ChartParams::NONE
        },
    ));
    charts
}

#[test]
fn panning_and_zooming_a_derived_chart_allocate_nothing() {
    for (chart_type, params) in derived_charts() {
        let mut engine = derived_chart(chart_type, params);
        assert!(engine.displayed().len() > 50, "{chart_type:?} {params:?}");
        let mut steps = vec![
            wheel(600.0, 40.0, 0.0, 0),
            wheel(600.0, 25.0, 0.0, 0),
            wheel(600.0, -65.0, 0.0, 0),
        ];
        for _ in 0..4 {
            steps.push(wheel(500.0, 0.0, 300.0, 0));
        }
        for _ in 0..4 {
            steps.push(wheel(500.0, 0.0, -300.0, 0));
        }
        assert_eq!(
            steady(&mut engine, &steps, 10),
            0,
            "{chart_type:?} {params:?}"
        );
    }
}

#[test]
fn a_tick_into_the_last_bar_of_a_derived_chart_allocates_nothing() {
    for (chart_type, params) in derived_charts() {
        let mut engine = derived_chart(chart_type, params);
        // Back and forth across bricks, lines, boxes and turns.
        let steps = [
            tick(LAST + 1_000, 214.0),
            tick(LAST + 2_000, 196.0),
            tick(LAST + 3_000, 205.5),
        ];
        assert_eq!(
            steady(&mut engine, &steps, 20),
            0,
            "{chart_type:?} {params:?}"
        );
    }
}
