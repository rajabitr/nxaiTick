//! A small chart for the engine's tests: bars one minute apart, 10 pixels each, prices 90
//! to 110 over a 400-pixel pane, and a second pane below it.
#![allow(dead_code)]

use core::fmt::Write as _;

use nxt_drawings::geom::{Rect, P};
use nxt_drawings::{Chart, Engine, Measure};
use nxt_protocol::{
    decode_commands, decode_events, encode_pointer, Event, EventList, Pointer, PointerKind,
    PointerType,
};

pub const T0: i64 = 1_767_225_600_000;
pub const MINUTE: i64 = 60_000;
pub const BARS: i64 = 60;

pub struct TestChart {
    /// When false, the chart has no bars: the magnet finds nothing.
    pub bars: bool,
}

impl Default for TestChart {
    fn default() -> Self {
        Self { bars: true }
    }
}

pub fn bar(i: i64) -> [f64; 4] {
    let base = 100.0 + ((i * 7) % 11) as f64 - 5.0;
    [base, base + 2.0, base - 2.0, base + 1.0]
}

/// The volume of bar `i`.
pub fn volume(i: i64) -> f64 {
    100.0 + ((i * 13) % 7) as f64 * 25.0
}

impl TestChart {
    fn pane_box(pane: u32) -> Option<Rect> {
        match pane {
            0 => Some(Rect {
                x0: 0.0,
                y0: 0.0,
                x1: 700.0,
                y1: 400.0,
            }),
            1 => Some(Rect {
                x0: 0.0,
                y0: 401.0,
                x1: 700.0,
                y1: 551.0,
            }),
            _ => None,
        }
    }
}

impl Chart for TestChart {
    fn x(&self, time: i64) -> f32 {
        (50.0 + (time - T0) as f64 / MINUTE as f64 * 10.0) as f32
    }
    fn time(&self, x: f32) -> i64 {
        T0 + ((f64::from(x) - 50.0) / 10.0 * MINUTE as f64).round() as i64
    }
    fn index(&self, time: i64) -> f64 {
        (time - T0) as f64 / MINUTE as f64
    }
    fn bar_after(&self, time: i64) -> i64 {
        time + MINUTE
    }
    fn y(&self, pane: u32, price: f64) -> f32 {
        match pane {
            0 => (400.0 - (price - 90.0) * 20.0) as f32,
            _ => (551.0 - price * 1.5) as f32,
        }
    }
    fn price(&self, pane: u32, y: f32) -> f64 {
        match pane {
            0 => 90.0 + (400.0 - f64::from(y)) / 20.0,
            _ => (551.0 - f64::from(y)) / 1.5,
        }
    }
    fn plot(&self, pane: u32) -> Option<Rect> {
        Self::pane_box(pane)
    }
    fn pane_at(&self, p: P) -> Option<u32> {
        (0..2).find(|pane| Self::pane_box(*pane).is_some_and(|r| r.near(p, 0.0)))
    }
    fn format_price(&self, _: u32, price: f64, out: &mut String) {
        let _ = write!(out, "{price:.2}");
    }
    fn bar_near(&self, pane: u32, x: f32) -> Option<(i64, [f64; 4])> {
        if pane != 0 || !self.bars {
            return None;
        }
        let i = ((f64::from(x) - 50.0) / 10.0).round() as i64;
        (0..BARS).contains(&i).then(|| (T0 + i * MINUTE, bar(i)))
    }
    fn bars(&self, from: i64, to: i64, each: &mut dyn FnMut(i64, [f64; 4], f64)) {
        if !self.bars {
            return;
        }
        for i in 0..BARS {
            let t = T0 + i * MINUTE;
            if t >= from && t <= to {
                each(t, bar(i), volume(i));
            }
        }
    }
}

/// Every character is 7 pixels wide at 12 pixels.
pub struct TestMeasure;

impl Measure for TestMeasure {
    fn width(&mut self, text: &str) -> f32 {
        text.chars().count() as f32 * 7.0
    }
}

/// An engine with its chart, and the events of everything done so far.
pub struct Rig {
    pub engine: Engine,
    pub chart: TestChart,
    pub events: Vec<Event>,
}

impl Default for Rig {
    fn default() -> Self {
        Self::new()
    }
}

impl Rig {
    pub fn new() -> Self {
        Self {
            engine: Engine::new(),
            chart: TestChart::default(),
            events: Vec::new(),
        }
    }

    /// Decodes the command buffer `buf` and gives every command to the engine.
    pub fn send(&mut self, buf: &[u8]) {
        let mut list = EventList::new();
        for command in decode_commands(buf).expect("valid commands") {
            match &command {
                nxt_protocol::Command::Pointer(p) => {
                    self.engine
                        .pointer(p, &self.chart, &mut TestMeasure, &mut list);
                }
                command => {
                    assert!(self.engine.command(command, &self.chart, &mut list));
                }
            }
        }
        self.events
            .extend(decode_events(list.as_bytes()).expect("valid events"));
    }

    /// One command, built by `encode`.
    pub fn with(&mut self, encode: impl FnOnce(&mut Vec<u8>)) {
        let mut buf = Vec::new();
        encode(&mut buf);
        self.send(&buf);
    }

    pub fn pointer_as(
        &mut self,
        kind: PointerKind,
        p: P,
        pointer_type: PointerType,
        modifiers: u32,
    ) -> nxt_drawings::Reply {
        let pointer = Pointer {
            kind,
            pointer_id: 1,
            x: p[0],
            y: p[1],
            buttons: u32::from(kind == PointerKind::Down || kind == PointerKind::Move),
            modifiers,
            pointer_type,
        };
        // Through the wire, to use the same values the core would see.
        let mut buf = Vec::new();
        encode_pointer(&mut buf, &pointer);
        let decoded = match decode_commands(&buf).unwrap().next().unwrap() {
            nxt_protocol::Command::Pointer(p) => p,
            _ => unreachable!(),
        };
        let mut list = EventList::new();
        let reply = self
            .engine
            .pointer(&decoded, &self.chart, &mut TestMeasure, &mut list);
        self.events
            .extend(decode_events(list.as_bytes()).expect("valid events"));
        reply
    }

    pub fn pointer(&mut self, kind: PointerKind, p: P) -> nxt_drawings::Reply {
        self.pointer_as(kind, p, PointerType::Mouse, 0)
    }

    pub fn click(&mut self, p: P) {
        self.pointer(PointerKind::Down, p);
        self.pointer(PointerKind::Up, p);
    }

    /// Press at `from`, move in steps to `to`, release.
    pub fn drag(&mut self, from: P, to: P) {
        self.pointer(PointerKind::Down, from);
        for i in 1..=4 {
            let t = i as f32 / 4.0;
            self.pointer(
                PointerKind::Move,
                [
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t,
                ],
            );
        }
        self.pointer(PointerKind::Up, to);
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        core::mem::take(&mut self.events)
    }
}
