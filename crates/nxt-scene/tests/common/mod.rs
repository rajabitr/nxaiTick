//! Shared by the test files: a deterministic bar generator, command builders and a host
//! that follows the frame procedure of the specification with a fake font.
//!
//! Each test file is its own program and uses only some of this.
#![allow(dead_code)]

pub mod scenes;

use nxt_protocol::{
    check_frame, decode_display_list, decode_events, dump_display_list, dump_events, encode_fit,
    encode_invalidate, encode_invalidate_text_metrics, encode_pointer, encode_prepend_bars,
    encode_resize, encode_set_bars, encode_set_feed_state, encode_set_interval, encode_set_symbol,
    encode_set_theme, encode_set_time_zone, encode_text_metrics, encode_tick, encode_update_bars,
    encode_wheel, Align, Bar, Cursor, Dash, DrawOp, Event, FeedState, Interval, IntervalUnit,
    Pointer, PointerKind, PointerType, Status, TextStyle, Theme, ZoneEntry,
};
use nxt_scene::theme::{Palette, DARK};
use nxt_scene::{Engine, MAX_RATIO, MAX_SIDE, MIN_RATIO};

/// Whether `NXT_PICTURES` names a folder to write the picture of each golden scene to,
/// for a person to look at.
pub fn wants_pictures() -> bool {
    std::env::var_os("NXT_PICTURES").is_some()
}

thread_local! {
    /// The picture of the host that painted last on this thread, kept while
    /// [`wants_pictures`].
    pub static PICTURE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub const MINUTE: i64 = 60_000;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
/// 2026-12-20 00:00 UTC.
pub const START: i64 = 1_797_724_800_000;

/// Width of every character of the fake font at 12 pixels.
pub const CHAR_WIDTH: f32 = 7.0;

/// A small deterministic generator (SplitMix64). The same on every target.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n`. `n` must not be 0.
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A number in `0.0..1.0`.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number in `low..high`.
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    pub fn chance(&mut self, one_in: u64) -> bool {
        self.below(one_in) == 0
    }
}

/// `count` bars of a random walk that starts at `start_cents` hundredths. Each bar opens
/// at the close before it and moves by up to `step_cents` either way; prices have two
/// decimals and stay above zero. Everything is computed in integers.
pub fn walk(
    count: usize,
    seed: u64,
    start_cents: i64,
    step_cents: u64,
    interval_ms: i64,
) -> Vec<Bar> {
    let mut rng = Rng::new(seed);
    let mut close = start_cents;
    (0..count)
        .map(|i| {
            let open = close;
            let step = rng.below(2 * step_cents + 1) as i64 - step_cents as i64;
            close = (open + step).max(100);
            let high = open.max(close) + rng.below(step_cents / 2 + 1) as i64;
            let low = (open.min(close) - rng.below(step_cents / 2 + 1) as i64).max(1);
            Bar {
                time_ms: START + i as i64 * interval_ms,
                open: open as f64 / 100.0,
                high: high as f64 / 100.0,
                low: low as f64 / 100.0,
                close: close as f64 / 100.0,
                volume: (500 + rng.below(4_500)) as f64,
            }
        })
        .collect()
}

/// One bar with the given prices at position `i` of a series with `interval_ms`.
pub fn bar(i: i64, interval_ms: i64, ohlc: [f64; 4], volume: f64) -> Bar {
    Bar {
        time_ms: START + i * interval_ms,
        open: ohlc[0],
        high: ohlc[1],
        low: ohlc[2],
        close: ohlc[3],
        volume,
    }
}

// --- commands ---

/// The commands of M3, each as a buffer of its own.
pub mod chart {
    use nxt_protocol::{
        encode_add_compare, encode_add_custom_source, encode_add_indicator, encode_add_pane,
        encode_remove_pane, encode_remove_source, encode_set_chart_type,
        encode_set_indicator_params, encode_set_pane_weights, encode_set_plot_data,
        encode_set_plot_style, encode_set_scale_mode, encode_set_style, Bar, ChartType, PlotKind,
        PlotStyle, ScaleMode, Side, StyleKey,
    };

    pub fn chart_type(chart_type: ChartType) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_chart_type(&mut out, chart_type);
        out
    }

    /// A chart type with its parameters.
    pub fn chart_type_with(chart_type: ChartType, params: nxt_protocol::ChartParams) -> Vec<u8> {
        let mut out = Vec::new();
        nxt_protocol::encode_set_chart_type_params(&mut out, chart_type, params);
        out
    }

    pub fn add_pane(pane_id: u32, weight: f32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_add_pane(&mut out, pane_id, weight);
        out
    }

    pub fn remove_pane(pane_id: u32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_remove_pane(&mut out, pane_id);
        out
    }

    pub fn pane_weights(weights: &[(u32, f32)]) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_pane_weights(&mut out, weights);
        out
    }

    pub fn scale_mode(pane_id: u32, side: Side, mode: ScaleMode) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_scale_mode(&mut out, pane_id, side, mode);
        out
    }

    pub fn indicator(id: u32, kind: u32, pane_id: u32, params: &[f64]) -> Vec<u8> {
        let mut out = Vec::new();
        encode_add_indicator(&mut out, id, kind, pane_id, Side::Right, params);
        out
    }

    pub fn indicator_params(id: u32, params: &[f64]) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_indicator_params(&mut out, id, params);
        out
    }

    pub fn remove_source(id: u32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_remove_source(&mut out, id);
        out
    }

    pub fn plot_style(id: u32, plot: u32, style: &PlotStyle) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_plot_style(&mut out, id, plot, style);
        out
    }

    pub fn custom(
        id: u32,
        pane_id: u32,
        side: Side,
        plots: &[(PlotKind, u32)],
        name: &str,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        encode_add_custom_source(&mut out, id, pane_id, side, plots, name);
        out
    }

    pub fn plot_data(id: u32, plot: u32, start: i32, values: &[f64]) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_plot_data(&mut out, id, plot, start, values);
        out
    }

    pub fn compare(id: u32, rgba: u32, interval_ms: i64, bars: &[Bar], name: &str) -> Vec<u8> {
        let mut out = Vec::new();
        encode_add_compare(&mut out, id, rgba, interval_ms, bars, name);
        out
    }

    pub fn style(key: StyleKey, rgba: u32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_style(&mut out, key, rgba);
        out
    }
}

/// The drawing commands of M4, each as a buffer of its own.
pub mod draw {
    use nxt_protocol::{
        encode_add_drawing, encode_export_drawings, encode_import_drawings, encode_key,
        encode_redo, encode_remove_drawing, encode_set_drawing_flags, encode_set_magnet,
        encode_set_tool, encode_undo, encode_update_drawing, Anchor, DrawingHeader, Key, Magnet,
        PropKey, PropertyValue,
    };

    pub fn add(
        id: u32,
        tool: u32,
        pane: u32,
        flags: u32,
        anchors: &[Anchor],
        properties: &[(PropKey, PropertyValue<'_>)],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let header = DrawingHeader {
            id,
            tool,
            pane,
            flags,
            z: 0,
        };
        encode_add_drawing(&mut out, &header, anchors, properties);
        out
    }

    pub fn update(
        id: u32,
        anchors: &[Anchor],
        properties: &[(PropKey, PropertyValue<'_>)],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        encode_update_drawing(&mut out, id, u32::MAX, anchors, properties);
        out
    }

    pub fn remove(id: u32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_remove_drawing(&mut out, id);
        out
    }

    pub fn flags(id: u32, mask: u32, values: u32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_drawing_flags(&mut out, id, mask, values);
        out
    }

    pub fn tool(tool: u32, stays: bool) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_tool(&mut out, tool, stays);
        out
    }

    pub fn key(key: Key) -> Vec<u8> {
        let mut out = Vec::new();
        encode_key(&mut out, key, 0);
        out
    }

    pub fn magnet(mode: Magnet) -> Vec<u8> {
        let mut out = Vec::new();
        encode_set_magnet(&mut out, mode);
        out
    }

    pub fn undo() -> Vec<u8> {
        let mut out = Vec::new();
        encode_undo(&mut out);
        out
    }

    pub fn redo() -> Vec<u8> {
        let mut out = Vec::new();
        encode_redo(&mut out);
        out
    }

    pub fn import(replace: bool, json: &str) -> Vec<u8> {
        let mut out = Vec::new();
        encode_import_drawings(&mut out, replace, json);
        out
    }

    pub fn export(request_id: u32) -> Vec<u8> {
        let mut out = Vec::new();
        encode_export_drawings(&mut out, request_id);
        out
    }
}

pub fn resize(width: f32, height: f32, dpr: f32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_resize(&mut out, width, height, dpr);
    out
}

pub fn set_bars(bars: &[Bar], precision: u32, interval_ms: i64) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_bars(&mut out, precision, interval_ms, bars);
    out
}

pub fn update_bars(bars: &[Bar]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_update_bars(&mut out, bars);
    out
}

pub fn prepend_bars(no_more: bool, bars: &[Bar]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_prepend_bars(&mut out, no_more, bars);
    out
}

pub fn tick(time_ms: i64, price: f64, size: f64) -> Vec<u8> {
    let mut out = Vec::new();
    encode_tick(&mut out, time_ms, price, size);
    out
}

pub fn set_interval(unit: IntervalUnit, count: u32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_interval(&mut out, Interval { unit, count });
    out
}

/// A SetTimeZone of `(from_ms, offset_seconds)` entries.
pub fn set_time_zone(entries: &[(i64, i32)]) -> Vec<u8> {
    let entries: Vec<ZoneEntry> = entries
        .iter()
        .map(|&(from_ms, offset_seconds)| ZoneEntry {
            from_ms,
            offset_seconds,
        })
        .collect();
    let mut out = Vec::new();
    encode_set_time_zone(&mut out, &entries);
    out
}

pub fn feed_state(state: FeedState) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_feed_state(&mut out, state);
    out
}

pub fn set_symbol(precision: u32, session_seconds: u32, name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_symbol(&mut out, precision, session_seconds, name, "");
    out
}

pub fn pointer_of(
    kind: PointerKind,
    pointer_type: PointerType,
    pointer_id: u32,
    x: f32,
    y: f32,
    buttons: u32,
) -> Vec<u8> {
    let mut out = Vec::new();
    encode_pointer(
        &mut out,
        &Pointer {
            kind,
            pointer_id,
            x,
            y,
            buttons,
            modifiers: 0,
            pointer_type,
        },
    );
    out
}

/// A mouse event. The primary button is reported as held for everything but a plain move,
/// a leave and an up.
pub fn mouse(kind: PointerKind, x: f32, y: f32) -> Vec<u8> {
    let buttons = u32::from(kind == PointerKind::Down);
    pointer_of(kind, PointerType::Mouse, 1, x, y, buttons)
}

pub fn mouse_move(x: f32, y: f32) -> Vec<u8> {
    mouse(PointerKind::Move, x, y)
}

/// A mouse drag from one point to another in `steps` moves, button down to button up.
pub fn mouse_drag(from: (f32, f32), to: (f32, f32), steps: u32) -> Vec<u8> {
    let mut out = mouse(PointerKind::Down, from.0, from.1);
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let x = from.0 + (to.0 - from.0) * t;
        let y = from.1 + (to.1 - from.1) * t;
        out.extend(pointer_of(
            PointerKind::Move,
            PointerType::Mouse,
            1,
            x,
            y,
            1,
        ));
    }
    out.extend(mouse(PointerKind::Up, to.0, to.1));
    out
}

pub fn touch(kind: PointerKind, id: u32, x: f32, y: f32) -> Vec<u8> {
    pointer_of(kind, PointerType::Touch, id, x, y, 1)
}

pub fn wheel(x: f32, y: f32, dx: f32, dy: f32, modifiers: u32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_wheel(&mut out, x, y, dx, dy, modifiers);
    out
}

pub fn theme(theme: Theme) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_theme(&mut out, theme);
    out
}

pub fn fit() -> Vec<u8> {
    let mut out = Vec::new();
    encode_fit(&mut out);
    out
}

pub fn invalidate() -> Vec<u8> {
    let mut out = Vec::new();
    encode_invalidate(&mut out);
    out
}

/// An Invalidate that says the text metrics changed.
pub fn invalidate_text_metrics() -> Vec<u8> {
    let mut out = Vec::new();
    encode_invalidate_text_metrics(&mut out);
    out
}

pub fn metrics(text: &str, size: f32, width: f32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_text_metrics(&mut out, 0, size, width, text);
    out
}

// --- the host ---

/// A text as a host draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub rgba: u32,
    pub style: TextStyle,
    pub x: f32,
    pub y: f32,
    pub text: String,
}

/// A line segment as a host draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub rgba: u32,
    pub width: f32,
    pub dash: Dash,
    pub at: [f32; 4],
}

/// A host with a fake font. It keeps the picture of each layer as a list of draw
/// operations, runs the frame procedure of the specification and checks on every frame
/// what must hold for every frame.
pub struct Host {
    pub engine: Engine,
    /// The picture each layer shows now: the operations of its last repaint.
    pub layers: [Vec<DrawOp>; 3],
    /// Whether the frame that was painted last repainted each layer.
    pub repainted: [bool; 3],
    /// The frame that was painted last, as bytes.
    pub frame: Vec<u8>,
    /// The events of every render of the last `frame` call, in order.
    pub events: Vec<Event>,
    /// Every string the engine has asked to have measured, in order, with repeats.
    pub asked: Vec<String>,
    /// How many times `render` ran in the last `frame` call.
    pub renders: usize,
    /// How many `Cursor` events arrived in total.
    pub cursor_events: usize,
    /// The cursor the engine last asked for.
    pub cursor: Cursor,
    /// What the golden files hold: the events of each render of the last `frame` call and
    /// the frame that was painted.
    pub transcript: String,
    /// Whether the host answers `MeasureText`. Switched off to test a host that does not.
    pub answers: bool,
    /// The font: the width of a string at a size. [`Host::measure`] unless a test says so.
    pub font: fn(&str, f32) -> f32,
    /// The palette the accessors look colors up in. Dark unless a test says so.
    pub palette: Palette,
    /// Every NeedHistory received, as `(before_ms, count)`.
    pub history_requests: Vec<(i64, u32)>,
    /// Every RangeChanged received, as `(from_ms, to_ms, first_index, last_index)`.
    pub ranges: Vec<(i64, i64, i32, i32)>,
    /// Every SourceError received, as `(id, code, message)`.
    pub source_errors: Vec<(u32, u32, String)>,
    /// Answers the third render of a frame still asked for; sent with the next frame.
    owed: Vec<u8>,
    /// The layers the previous render repainted while asking for a text width.
    owes_repaint: [bool; 3],
    /// The dump of each layer's picture, kept while [`wants_pictures`].
    dumps: [String; 3],
}

impl Default for Host {
    fn default() -> Self {
        Host::new()
    }
}

impl Host {
    pub fn new() -> Host {
        Host {
            engine: Engine::new(),
            layers: [Vec::new(), Vec::new(), Vec::new()],
            repainted: [false; 3],
            frame: Vec::new(),
            events: Vec::new(),
            asked: Vec::new(),
            renders: 0,
            cursor_events: 0,
            source_errors: Vec::new(),
            cursor: Cursor::Default,
            transcript: String::new(),
            answers: true,
            font: Host::measure,
            palette: DARK,
            history_requests: Vec::new(),
            ranges: Vec::new(),
            owed: Vec::new(),
            owes_repaint: [false; 3],
            dumps: Default::default(),
        }
    }

    /// A host whose first frame has been painted: an area of the given size, with `bars`
    /// at two decimals when there are any.
    pub fn with(width: f32, height: f32, dpr: f32, bars: &[Bar], interval_ms: i64) -> Host {
        let mut host = Host::new();
        let mut commands = resize(width, height, dpr);
        if !bars.is_empty() {
            commands.extend(set_bars(bars, 2, interval_ms));
        }
        host.run(&commands);
        host
    }

    /// The width the fake font gives a string.
    pub fn measure(text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * CHAR_WIDTH * size / 12.0
    }

    /// Submits commands and expects them to be accepted.
    pub fn send(&mut self, commands: &[u8]) {
        assert_eq!(self.engine.submit(commands), Status::Ok);
    }

    /// Submits commands and runs one frame.
    pub fn run(&mut self, commands: &[u8]) -> &mut Host {
        self.send(commands);
        self.paint()
    }

    /// One frame, as "A frame, step by step" of the specification has it: render, read the
    /// events, answer the measurements and render again, three times at most, then paint.
    pub fn paint(&mut self) -> &mut Host {
        self.events.clear();
        self.transcript.clear();
        self.renders = 0;
        if !self.owed.is_empty() {
            let owed = std::mem::take(&mut self.owed);
            self.send(&owed);
        }
        loop {
            let answers = self.render();
            if answers.is_empty() {
                break;
            }
            if self.renders == 3 {
                self.owed = answers;
                break;
            }
            self.send(&answers);
        }
        self.transcript.push_str("# frame\n");
        self.transcript.push_str(&dump_display_list(&self.frame));
        self.paint_frame();
        if wants_pictures() {
            let mut layer = None;
            for line in dump_display_list(&self.frame).lines() {
                if let Some(rest) = line.strip_prefix("layer ") {
                    let mut words = rest.split(' ');
                    let n: usize = words.next().and_then(|n| n.parse().ok()).expect("a layer");
                    layer = (words.next() == Some("repaint")).then_some(n);
                    if let Some(n) = layer {
                        self.dumps[n].clear();
                    }
                } else if let Some(n) = layer {
                    self.dumps[n].push_str(line);
                    self.dumps[n].push('\n');
                }
            }
            PICTURE.with(|picture| *picture.borrow_mut() = self.picture());
        }
        self
    }

    /// What the host shows now, every layer, written like a frame that repaints them all.
    pub fn picture(&self) -> String {
        let mut out = String::from("# frame\n");
        for (layer, dump) in self.dumps.iter().enumerate() {
            out.push_str(&format!("layer {layer} repaint\n"));
            out.push_str(dump);
        }
        out
    }

    /// One render. Checks the frame and the events, and returns the answers to the
    /// measurements it asked for.
    fn render(&mut self) -> Vec<u8> {
        self.renders += 1;
        self.frame = self.engine.render().to_vec();
        let events = self.engine.events_bytes().to_vec();
        assert_eq!(self.engine.display_bytes(), self.frame.as_slice());

        let ops = decode_display_list(&self.frame).expect("the frame decodes");
        assert_eq!(
            check_frame(&self.frame),
            Ok(()),
            "the frame keeps the Layer rule"
        );
        let (width, height, dpr) = self.engine.viewport();
        assert_eq!(
            self.frame.is_empty(),
            width == 0.0 || height == 0.0,
            "a frame is empty exactly when the area is"
        );
        check_coordinates(&ops, width, height, dpr);

        // A layer that was repainted with estimated widths is repainted by the next frame.
        let repainted = repainted_layers(&ops);
        if !self.frame.is_empty() {
            for layer in 0..3 {
                assert!(
                    !self.owes_repaint[layer] || repainted[layer],
                    "layer {layer} was painted with estimates and not painted again"
                );
            }
        }

        let decoded = decode_events(&events).expect("the events decode");
        self.transcript
            .push_str(&format!("# render {} events\n", self.renders));
        self.transcript.push_str(&dump_events(&events));
        let mut answers = Vec::new();
        let mut asked_now: Vec<&str> = Vec::new();
        for event in &decoded {
            match event {
                Event::Cursor { cursor } => {
                    assert_ne!(*cursor, self.cursor, "a Cursor event changes the cursor");
                    self.cursor = *cursor;
                    self.cursor_events += 1;
                }
                Event::MeasureText { font, size, text } => {
                    assert_eq!(*font, 0);
                    // What the specification promises about `size`.
                    assert!(size.is_finite() && *size >= 0.0, "size {size}");
                    assert!(
                        !asked_now.contains(&text.as_str()),
                        "{text:?} is asked for twice in one render"
                    );
                    asked_now.push(text);
                    self.asked.push(text.clone());
                    if self.answers {
                        let width = (self.font)(text, *size);
                        encode_text_metrics(&mut answers, *font, *size, width, text);
                    }
                }
                Event::NeedHistory { before_ms, count } => {
                    assert!(*count > 0, "a NeedHistory asks for bars");
                    self.history_requests.push((*before_ms, *count));
                }
                Event::RangeChanged {
                    from_ms,
                    to_ms,
                    first_index,
                    last_index,
                } => {
                    let range = (*from_ms, *to_ms, *first_index, *last_index);
                    assert_ne!(
                        self.ranges.last(),
                        Some(&range),
                        "a RangeChanged reports a change"
                    );
                    self.ranges.push(range);
                }
                Event::SourceError { id, code, message } => {
                    assert!((1..=6).contains(code), "error code {code}");
                    assert!(!message.is_empty(), "a SourceError says what is wrong");
                    self.source_errors.push((*id, *code, message.clone()));
                }
                // The drawing events are kept in `events` for the tests that look.
                Event::DrawingCreated(_)
                | Event::DrawingChanged(_)
                | Event::DrawingRemoved { .. }
                | Event::SelectionChanged { .. }
                | Event::ToolChanged { .. }
                | Event::Exported { .. }
                | Event::DrawingRejected { .. }
                | Event::AlertFired(_)
                | Event::Detected { .. }
                | Event::SignalClicked { .. }
                | Event::Crosshair { .. }
                | Event::Values { .. }
                | Event::ReplayState { .. }
                | Event::NeedSubBars { .. }
                | Event::OrderLineDragged { .. }
                | Event::OrderCancelClicked { .. }
                | Event::PositionCloseClicked { .. }
                | Event::PositionLevelDragged { .. }
                | Event::TradeClicked { .. }
                | Event::PanesChanged { .. } => {}
            }
        }
        let asked = !asked_now.is_empty();
        if !self.frame.is_empty() {
            self.owes_repaint = if asked { repainted } else { [false; 3] };
        }
        self.events.extend(decoded);
        answers
    }

    /// Paints the last frame: replaces the picture of every layer it repaints.
    fn paint_frame(&mut self) {
        let ops = decode_display_list(&self.frame).expect("the frame decodes");
        if ops.is_empty() {
            return;
        }
        self.repainted = repainted_layers(&ops);
        let mut target = 0;
        for op in ops {
            match op {
                DrawOp::Layer { layer, repaint } => {
                    target = layer as usize;
                    if repaint {
                        self.layers[target].clear();
                    }
                }
                op => self.layers[target].push(op),
            }
        }
    }

    // --- what is on screen ---

    /// The strings this `frame` call asked to have measured.
    pub fn asked_now(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::MeasureText { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The cursors this `frame` call asked for.
    pub fn cursors_now(&self) -> Vec<Cursor> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Cursor { cursor } => Some(*cursor),
                _ => None,
            })
            .collect()
    }

    /// Every rectangle of a layer in one color.
    pub fn rects(&self, layer: usize, color: u32) -> Vec<[f32; 4]> {
        self.layers[layer]
            .iter()
            .filter_map(|op| match op {
                DrawOp::RectBatch { rgba, rects } if *rgba == color => Some(rects.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// Number of rectangles in a layer, in every color.
    pub fn rect_count(&self, layer: usize) -> usize {
        self.layers[layer]
            .iter()
            .map(|op| match op {
                DrawOp::RectBatch { rects, .. } => rects.len(),
                _ => 0,
            })
            .sum()
    }

    /// Number of `RectBatch` operations in a layer.
    pub fn batch_count(&self, layer: usize) -> usize {
        self.layers[layer]
            .iter()
            .filter(|op| matches!(op, DrawOp::RectBatch { .. }))
            .count()
    }

    /// Every line segment of a layer.
    pub fn lines(&self, layer: usize) -> Vec<Line> {
        self.layers[layer]
            .iter()
            .filter_map(|op| match op {
                DrawOp::Lines {
                    rgba,
                    width,
                    dash,
                    lines,
                } => Some(lines.iter().map(|&at| Line {
                    rgba: *rgba,
                    width: *width,
                    dash: *dash,
                    at,
                })),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// Every line segment of a layer in one color.
    pub fn lines_of(&self, layer: usize, color: u32) -> Vec<Line> {
        self.lines(layer)
            .into_iter()
            .filter(|line| line.rgba == color)
            .collect()
    }

    /// Every text of a layer.
    pub fn texts(&self, layer: usize) -> Vec<Text> {
        self.layers[layer]
            .iter()
            .filter_map(|op| match op {
                DrawOp::Text { style, x, y, text } => Some(Text {
                    rgba: style.rgba,
                    style: *style,
                    x: *x,
                    y: *y,
                    text: text.clone(),
                }),
                _ => None,
            })
            .collect()
    }

    /// Every path of a layer, as `(fill, stroke, points)`.
    pub fn paths(&self, layer: usize) -> Vec<(u32, u32, Vec<[f32; 2]>)> {
        self.layers[layer]
            .iter()
            .filter_map(|op| match op {
                DrawOp::Path {
                    fill,
                    stroke,
                    points,
                    ..
                } => Some((*fill, *stroke, points.clone())),
                _ => None,
            })
            .collect()
    }

    /// The strings of a layer's texts.
    pub fn strings(&self, layer: usize) -> Vec<String> {
        self.texts(layer)
            .into_iter()
            .map(|text| text.text)
            .collect()
    }

    /// The plot as the base layer clips to it: `[x, y, width, height]`. `None` when the
    /// base layer has no clip, which is when there are no bars or no room.
    pub fn plot(&self) -> Option<[f32; 4]> {
        self.layers[0].iter().find_map(|op| match op {
            DrawOp::ClipSet {
                x,
                y,
                width,
                height,
            } => Some([*x, *y, *width, *height]),
            _ => None,
        })
    }
}

/// The crosshair as the overlay shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Crosshair {
    /// Center of the vertical line.
    pub x: f32,
    /// Center of the horizontal line.
    pub y: f32,
    /// Text of the label on the price axis.
    pub price: String,
    /// Text of the label on the time axis.
    pub time: String,
}

/// One bar as the base layer shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candle {
    /// The wick, or the whole column of a bar too narrow for a body.
    pub wick: [f32; 4],
    /// The body, when the bar has one.
    pub body: Option<[f32; 4]>,
    pub up: bool,
}

impl Candle {
    /// Center of the bar.
    pub fn center(&self) -> f32 {
        self.wick[0] + self.wick[2] / 2.0
    }

    /// The widest rectangle of the bar.
    pub fn widest(&self) -> [f32; 4] {
        self.body.unwrap_or(self.wick)
    }
}

impl Host {
    /// Moves the mouse to a point, runs a frame and returns the crosshair it shows.
    pub fn hover(&mut self, x: f32, y: f32) -> Option<Crosshair> {
        self.run(&mouse_move(x, y));
        self.crosshair()
    }

    /// The crosshair on screen, if there is one.
    pub fn crosshair(&self) -> Option<Crosshair> {
        let lines = self.lines_of(2, self.palette.crosshair);
        let vertical = lines.iter().find(|line| line.at[0] == line.at[2])?;
        let horizontal = lines.iter().find(|line| line.at[1] == line.at[3])?;
        let labels: Vec<Text> = self
            .texts(2)
            .into_iter()
            .filter(|text| text.rgba == self.palette.crosshair_label_text)
            .collect();
        Some(Crosshair {
            x: vertical.at[0],
            y: horizontal.at[1],
            price: labels.first().map(|text| text.text.clone())?,
            time: labels.get(1).map(|text| text.text.clone())?,
        })
    }

    /// The readout: the overlay's texts that are not labels of the crosshair.
    pub fn readout(&self) -> Vec<Text> {
        self.texts(2)
            .into_iter()
            .filter(|text| text.rgba != self.palette.crosshair_label_text)
            .collect()
    }

    /// The readout as one string, its parts separated by a space.
    pub fn readout_line(&self) -> String {
        let parts: Vec<String> = self.readout().into_iter().map(|text| text.text).collect();
        parts.join(" ")
    }

    /// The labels of the price ticks: `(y, text)`, from the top.
    pub fn price_labels(&self) -> Vec<(f32, String)> {
        let mut labels: Vec<(f32, String)> = self
            .texts(0)
            .into_iter()
            .filter(|text| text.rgba == self.palette.axis_text && text.style.align == Align::Left)
            .map(|text| (text.y, text.text))
            .collect();
        labels.sort_by(|a, b| a.0.total_cmp(&b.0));
        labels
    }

    /// The labels of the time ticks: `(x, text)`, from the left.
    pub fn time_labels(&self) -> Vec<(f32, String)> {
        self.texts(0)
            .into_iter()
            .filter(|text| text.style.align == Align::Center)
            .map(|text| (text.x, text.text))
            .collect()
    }

    /// The last-price tag: its rectangle, its color and its text.
    pub fn last_tag(&self) -> Option<([f32; 4], u32, String)> {
        let text = self
            .texts(0)
            .into_iter()
            .find(|text| text.rgba == self.palette.last_label_text)?;
        let plot = self.plot()?;
        let (rect, rgba) = [self.palette.up, self.palette.down]
            .into_iter()
            .find_map(|rgba| {
                let rect = self.rects(0, rgba).into_iter().find(|r| r[0] >= plot[2])?;
                Some((rect, rgba))
            })?;
        Some((rect, rgba, text.text))
    }

    /// The dotted line of the last price, if it is drawn.
    pub fn last_line(&self) -> Option<Line> {
        self.lines(0)
            .into_iter()
            .find(|line| line.dash == Dash::Dotted)
    }

    /// The rectangles of the bars in one direction, without the last-price tag.
    fn bar_rects(&self, rgba: u32) -> Vec<[f32; 4]> {
        let right = self.plot().map_or(f32::MAX, |plot| plot[2]);
        self.rects(0, rgba)
            .into_iter()
            .filter(|rect| rect[0] < right)
            .collect()
    }

    /// The bars on screen, from the left. A rectangle that is followed by a wider one
    /// which covers its width is a wick with its body.
    pub fn candles(&self) -> Vec<Candle> {
        let mut candles = Vec::new();
        for (rgba, up) in [(self.palette.up, true), (self.palette.down, false)] {
            let rects = self.bar_rects(rgba);
            let mut at = 0;
            while let Some(&wick) = rects.get(at) {
                let body = rects.get(at + 1).copied().filter(|body| {
                    body[2] > wick[2]
                        && body[0] <= wick[0]
                        && body[0] + body[2] >= wick[0] + wick[2]
                });
                at += if body.is_some() { 2 } else { 1 };
                candles.push(Candle { wick, body, up });
            }
        }
        candles.sort_by(|a, b| a.center().total_cmp(&b.center()));
        candles
    }

    /// The volume columns, from the left.
    pub fn volumes(&self) -> Vec<[f32; 4]> {
        let mut rects = self.rects(0, self.palette.volume_up);
        rects.extend(self.rects(0, self.palette.volume_down));
        rects.sort_by(|a, b| a[0].total_cmp(&b[0]));
        rects
    }
}

/// Which layers a frame repaints.
pub fn repainted_layers(ops: &[DrawOp]) -> [bool; 3] {
    let mut repainted = [false; 3];
    for op in ops {
        if let DrawOp::Layer { layer, repaint } = op {
            repainted[*layer as usize] = *repaint;
        }
    }
    repainted
}

/// Every coordinate of a frame is finite and inside the drawing area, give or take a
/// device pixel.
pub fn check_coordinates(ops: &[DrawOp], width: f32, height: f32, dpr: f32) {
    let ratio = f64::from(dpr).clamp(MIN_RATIO, MAX_RATIO);
    let slack = (1.0 / ratio).max(1.0) + 1e-3;
    let right = f64::from(width).min(MAX_SIDE) + slack;
    let bottom = f64::from(height).min(MAX_SIDE) + slack;
    let inside = |x: f32, y: f32, what: &DrawOp| {
        assert!(x.is_finite() && y.is_finite(), "not finite: {what:?}");
        let (x, y) = (f64::from(x), f64::from(y));
        assert!(
            x >= -slack && x <= right && y >= -slack && y <= bottom,
            "({x}, {y}) is outside {width} x {height}: {what:?}"
        );
    };
    let mut clipped = false;
    for op in ops {
        match op {
            DrawOp::ClipSet { .. } => clipped = true,
            DrawOp::ClipClear | DrawOp::Layer { .. } => clipped = false,
            _ => {}
        }
        match op {
            DrawOp::RectBatch { rects, .. } => {
                for &[x, y, w, h] in rects {
                    assert!(w.is_finite() && h.is_finite(), "not finite: {op:?}");
                    assert!(w > 0.0 && h > 0.0, "an empty rectangle: {op:?}");
                    inside(x, y, op);
                    inside(x + w, y + h, op);
                }
            }
            DrawOp::Lines { width, lines, .. } => {
                assert!(width.is_finite() && *width > 0.0, "line width: {op:?}");
                for &[x1, y1, x2, y2] in lines {
                    inside(x1, y1, op);
                    inside(x2, y2, op);
                }
            }
            DrawOp::Text { style, x, y, .. } => {
                assert!(style.size.is_finite() && style.size > 0.0, "size: {op:?}");
                // A drawing's text that reaches into its pane may start outside it; the
                // pane's clip cuts it.
                if clipped {
                    assert!(x.is_finite() && y.is_finite(), "not finite: {op:?}");
                } else {
                    inside(*x, *y, op);
                }
            }
            DrawOp::ClipSet {
                x,
                y,
                width,
                height,
            } => {
                assert!(width.is_finite() && height.is_finite(), "{op:?}");
                inside(*x, *y, op);
                inside(x + width, y + height, op);
            }
            DrawOp::Polyline { width, points, .. } => {
                assert!(width.is_finite() && *width > 0.0, "line width: {op:?}");
                assert!(points.len() >= 2, "a polyline has two points: {op:?}");
                for &[x, y] in points {
                    inside(x, y, op);
                }
            }
            DrawOp::Polygon { points, .. } => {
                assert!(points.len() >= 3, "a polygon has three points: {op:?}");
                for &[x, y] in points {
                    inside(x, y, op);
                }
            }
            DrawOp::Path {
                width,
                verbs,
                points,
                ..
            } => {
                // A drawing may reach past the area; the pane's clip cuts it.
                assert!(width.is_finite() && *width >= 0.0, "line width: {op:?}");
                assert!(!verbs.is_empty(), "an empty path: {op:?}");
                for &[x, y] in points {
                    assert!(x.is_finite() && y.is_finite(), "not finite: {op:?}");
                }
            }
            DrawOp::Layer { .. } | DrawOp::ClipClear => {}
        }
    }
}
