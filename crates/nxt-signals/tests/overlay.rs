//! The signal overlay: a mapping table and signals in, drawings out.
//!
//! The payload is in the shape of an external signal engine's: numbered points, a type
//! name, entry, stop and targets, a direction and a label. The mapping table is the test's
//! own; the core knows no type names.

use nxt_drawings::tools::id;
use nxt_protocol::{
    decode_commands, decode_events, encode_clear_signals, encode_set_signal_map,
    encode_set_signal_map_panes, encode_set_signals, Anchor, AnchorRef, Direction, DirectionFilter,
    Event, EventList, PropKey, PropertyValue, RejectCode, SignalScope, SignalSpec, TemplateSpec,
    MAX_SIGNALS, NO_DRAWING, PRESET_LEVELS, SOURCE_ENTRY, SOURCE_STOP, SOURCE_TARGET,
    TEMPLATE_LABEL_TEXT,
};
use nxt_signals::{Overlay, MAX_TYPES};

const T0: i64 = 1_800_000_000_000;
const HOUR: i64 = 3_600_000;

fn r(time_point: u32, price_source: u32, offset: i32) -> AnchorRef {
    AnchorRef {
        time_point,
        price_source,
        offset,
    }
}

fn template<'a>(
    tool: u32,
    direction: DirectionFilter,
    anchors: &'a [AnchorRef],
    properties: &'a [(PropKey, PropertyValue<'a>)],
) -> TemplateSpec<'a> {
    TemplateSpec {
        tool,
        flags: 0,
        direction,
        anchors,
        properties,
    }
}

/// The overlay and what it was told.
struct Rig {
    overlay: Overlay,
    interval: i64,
    events: Vec<Event>,
}

impl Rig {
    fn new() -> Self {
        Self {
            overlay: Overlay::new(),
            interval: HOUR,
            events: Vec::new(),
        }
    }

    /// Plays a buffer of commands; returns whether any changed the drawings.
    fn play(&mut self, buf: &[u8]) -> bool {
        let mut list = EventList::new();
        let mut changed = false;
        for command in decode_commands(buf).expect("valid commands") {
            changed |= self.overlay.command(&command, self.interval, &mut list);
        }
        self.events = decode_events(list.as_bytes()).expect("valid events");
        changed
    }

    fn map(&mut self, kind: &str, templates: &[TemplateSpec<'_>]) -> bool {
        let mut buf = Vec::new();
        encode_set_signal_map(&mut buf, kind, templates);
        self.play(&buf)
    }

    fn signals(&mut self, merge: bool, signals: &[SignalSpec<'_>]) -> bool {
        let mut buf = Vec::new();
        encode_set_signals(&mut buf, merge, signals);
        self.play(&buf)
    }

    fn clear(&mut self, scope: SignalScope<'_>) -> bool {
        let mut buf = Vec::new();
        encode_clear_signals(&mut buf, scope);
        self.play(&buf)
    }

    /// The tools of the drawings, with their owners.
    fn tools(&self) -> Vec<(u32, u32)> {
        self.overlay.drawings().map(|(o, d)| (o, d.tool)).collect()
    }

    fn rejected(&self) -> Vec<RejectCode> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Event::DrawingRejected { id, code } => {
                    assert_eq!(*id, NO_DRAWING);
                    Some(*code)
                }
                _ => None,
            })
            .collect()
    }
}

fn points(count: usize) -> Vec<Anchor> {
    (0..count)
        .map(|i| Anchor {
            time_ms: T0 + i as i64 * HOUR,
            price: 100.0 + i as f64,
        })
        .collect()
}

/// A signal shaped like an external engine's: type, five points, levels, a label.
fn equal_legs<'a>(
    id: u32,
    direction: Direction,
    points: &'a [Anchor],
    targets: &'a [f64],
) -> SignalSpec<'a> {
    SignalSpec {
        id,
        kind: "equal_legs",
        direction,
        points,
        entry: Some(100.0),
        stop: Some(98.0),
        targets,
        label: "EL 1.0",
    }
}

/// The table of the test: a trend line from point 0 to 1, a Fibonacci from 1 to 2, the label
/// as text near point 4, and the levels preset over points 2 to 4 with an offset.
fn install_map(rig: &mut Rig) {
    let line = [r(0, 0, 0), r(1, 1, 0)];
    let fib = [r(1, 1, 0), r(2, 2, 0)];
    let text = [r(4, 4, 2)];
    let levels = [r(2, 2, 0), r(4, 4, 3)];
    let red = [(PropKey::LineColor, PropertyValue::Color(0xFF00_00FF))];
    let mut label = template(id::TEXT, DirectionFilter::Any, &text, &[]);
    label.flags = TEMPLATE_LABEL_TEXT;
    let ok = rig.map(
        "equal_legs",
        &[
            template(id::TREND_LINE, DirectionFilter::Any, &line, &red),
            template(id::FIB_RETRACEMENT, DirectionFilter::Any, &fib, &[]),
            label,
            template(PRESET_LEVELS, DirectionFilter::Any, &levels, &[]),
        ],
    );
    assert!(ok);
    assert!(rig.rejected().is_empty());
}

#[test]
fn a_signal_expands_through_its_map() {
    let mut rig = Rig::new();
    install_map(&mut rig);
    let pts = points(5);
    assert!(rig.signals(
        false,
        &[equal_legs(7, Direction::Long, &pts, &[104.0, 106.0])]
    ));
    // Trend line, Fibonacci, label text, position, then a line and a text for the entry,
    // the stop and the two targets.
    let want = [
        id::TREND_LINE,
        id::FIB_RETRACEMENT,
        id::TEXT,
        id::LONG_POSITION,
        id::TREND_LINE,
        id::TEXT,
        id::TREND_LINE,
        id::TEXT,
        id::TREND_LINE,
        id::TEXT,
        id::TREND_LINE,
        id::TEXT,
    ];
    let got: Vec<(u32, u32)> = rig.tools();
    assert_eq!(got, want.iter().map(|t| (7, *t)).collect::<Vec<_>>());

    let drawings: Vec<_> = rig.overlay.drawings().map(|(_, d)| d.clone()).collect();
    // Indexes are the ids inside the set.
    assert_eq!(drawings[5].id, 5);
    // The trend line: point 0's time and price, point 1's time and price, the template's color.
    assert_eq!(
        drawings[0].anchors,
        vec![
            Anchor {
                time_ms: T0,
                price: 100.0
            },
            Anchor {
                time_ms: T0 + HOUR,
                price: 101.0
            },
        ]
    );
    assert_eq!(drawings[0].style.line_color, 0xFF00_00FF);
    assert_eq!(drawings[0].pane, 0);
    // The label is the text, two intervals after point 4.
    assert_eq!(drawings[2].style.text, "EL 1.0");
    assert_eq!(
        drawings[2].anchors,
        vec![Anchor {
            time_ms: T0 + 6 * HOUR,
            price: 104.0
        }]
    );
    // The position: entry at point 2's time, first target at point 4's time and three
    // intervals; the stop is half as far as the target.
    assert_eq!(
        drawings[3].anchors,
        vec![
            Anchor {
                time_ms: T0 + 2 * HOUR,
                price: 100.0
            },
            Anchor {
                time_ms: T0 + 7 * HOUR,
                price: 104.0
            },
        ]
    );
    assert_eq!(drawings[3].style.stop_ratio, 0.5);
    // The level lines run from t0 to t1 and the texts sit at t1.
    for (k, price) in [100.0, 98.0, 104.0, 106.0].into_iter().enumerate() {
        let line = &drawings[4 + 2 * k];
        assert_eq!(
            line.anchors,
            vec![
                Anchor {
                    time_ms: T0 + 2 * HOUR,
                    price
                },
                Anchor {
                    time_ms: T0 + 7 * HOUR,
                    price
                },
            ]
        );
        assert_eq!(
            drawings[5 + 2 * k].anchors,
            vec![Anchor {
                time_ms: T0 + 7 * HOUR,
                price
            }]
        );
    }
    let names: Vec<&str> = (0..4)
        .map(|k| drawings[5 + 2 * k].style.text.as_str())
        .collect();
    assert_eq!(names, ["Entry", "Stop", "TP1", "TP2"]);
}

#[test]
fn the_levels_preset_takes_colors_and_clamps_the_stop_ratio() {
    let mut rig = Rig::new();
    let levels = [r(0, 0, 0), r(1, 1, 0)];
    let props = [
        (PropKey::LineColor, PropertyValue::Color(0x1111_11FF)),
        (PropKey::TargetColor, PropertyValue::Color(0x2222_22FF)),
        (PropKey::StopColor, PropertyValue::Color(0x3333_33FF)),
        (PropKey::TextColor, PropertyValue::Color(0x4444_44FF)),
        (PropKey::FontSize, PropertyValue::Number(9.0)),
        (PropKey::LineWidth, PropertyValue::Number(3.0)),
    ];
    rig.map(
        "equal_legs",
        &[template(
            PRESET_LEVELS,
            DirectionFilter::Any,
            &levels,
            &props,
        )],
    );
    let pts = points(2);
    // A stop 200 times the target distance clamps to 100.
    let mut far = equal_legs(1, Direction::Short, &pts, &[99.99]);
    far.stop = Some(120.0);
    rig.signals(false, &[far]);
    let d: Vec<_> = rig.overlay.drawings().map(|(_, d)| d.clone()).collect();
    assert_eq!(d[0].tool, id::SHORT_POSITION);
    assert_eq!(d[0].style.stop_ratio, 100.0);
    assert_eq!(d[0].style.target_color, 0x2222_22FF);
    assert_eq!(d[0].style.stop_color, 0x3333_33FF);
    // Entry line in line_color, stop in stop_color, target in target_color.
    assert_eq!(d[1].style.line_color, 0x1111_11FF);
    assert_eq!(d[1].style.line_width, 3.0);
    assert_eq!(d[2].style.text_color, 0x4444_44FF);
    assert_eq!(d[2].style.font_size, 9.0);
    assert_eq!(d[3].style.line_color, 0x3333_33FF);
    assert_eq!(d[5].style.line_color, 0x2222_22FF);
    // A stop almost at the entry clamps to 0.01.
    let mut near = equal_legs(1, Direction::Long, &pts, &[110.0]);
    near.stop = Some(99.999);
    rig.signals(true, &[near]);
    let first = rig
        .overlay
        .drawings()
        .next()
        .map(|(_, d)| d.clone())
        .expect("a drawing");
    assert_eq!(first.tool, id::LONG_POSITION);
    assert_eq!(first.style.stop_ratio, 0.01);
}

#[test]
fn the_preset_draws_no_box_without_a_direction_a_target_or_distance() {
    let mut rig = Rig::new();
    let levels = [r(0, 0, 0), r(1, 1, 0)];
    rig.map(
        "equal_legs",
        &[template(PRESET_LEVELS, DirectionFilter::Any, &levels, &[])],
    );
    let pts = points(2);
    // No direction: lines only (entry, stop, one target: 6 drawings).
    rig.signals(false, &[equal_legs(1, Direction::None, &pts, &[104.0])]);
    assert_eq!(rig.overlay.drawings().count(), 6);
    assert!(rig
        .overlay
        .drawings()
        .all(|(_, d)| d.tool != id::LONG_POSITION));
    // Target on the entry: no box.
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[100.0])]);
    assert_eq!(rig.overlay.drawings().count(), 6);
    // No target: no box, entry and stop only.
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[])]);
    assert_eq!(rig.overlay.drawings().count(), 4);
    // No entry: a stop and a target line, and no box.
    let mut s = equal_legs(1, Direction::Long, &pts, &[104.0]);
    s.entry = None;
    rig.signals(false, &[s]);
    assert_eq!(rig.overlay.drawings().count(), 4);
}

#[test]
fn a_missing_point_skips_only_that_template() {
    let mut rig = Rig::new();
    install_map(&mut rig);
    // Three points: the trend line and the Fibonacci fit; the label and the preset name
    // point 4.
    let pts = points(3);
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[104.0])]);
    assert_eq!(
        rig.tools(),
        vec![(1, id::TREND_LINE), (1, id::FIB_RETRACEMENT)]
    );
    // A template naming a level the signal lacks draws nothing either.
    let to_target = [r(0, 0, 0), r(1, SOURCE_TARGET + 1, 0)];
    let to_entry = [r(0, 0, 0), r(1, SOURCE_ENTRY, 0)];
    let to_stop = [r(0, 0, 0), r(1, SOURCE_STOP, 0)];
    rig.map(
        "equal_legs",
        &[
            template(id::TREND_LINE, DirectionFilter::Any, &to_target, &[]),
            template(id::TREND_LINE, DirectionFilter::Any, &to_entry, &[]),
            template(id::TREND_LINE, DirectionFilter::Any, &to_stop, &[]),
        ],
    );
    // One target: target 1 does not exist; entry and stop do.
    assert_eq!(rig.tools(), vec![(1, id::TREND_LINE), (1, id::TREND_LINE)]);
    let d: Vec<_> = rig.overlay.drawings().map(|(_, d)| d.clone()).collect();
    assert_eq!(d[0].anchors[1].price, 100.0);
    assert_eq!(d[1].anchors[1].price, 98.0);
}

#[test]
fn a_template_filters_by_direction() {
    let mut rig = Rig::new();
    let line = [r(0, 0, 0), r(1, 1, 0)];
    rig.map(
        "equal_legs",
        &[
            template(id::TREND_LINE, DirectionFilter::Any, &line, &[]),
            template(id::RECTANGLE, DirectionFilter::Long, &line, &[]),
            template(id::CIRCLE, DirectionFilter::Short, &line, &[]),
        ],
    );
    assert!(rig.rejected().is_empty());
    let pts = points(2);
    rig.signals(
        false,
        &[
            equal_legs(1, Direction::Long, &pts, &[]),
            equal_legs(2, Direction::Short, &pts, &[]),
            equal_legs(3, Direction::None, &pts, &[]),
        ],
    );
    assert_eq!(
        rig.tools(),
        vec![
            (1, id::TREND_LINE),
            (1, id::RECTANGLE),
            (2, id::TREND_LINE),
            (2, id::CIRCLE),
            (3, id::TREND_LINE),
        ]
    );
}

#[test]
fn offsets_follow_the_interval() {
    let mut rig = Rig::new();
    let at = [r(0, 0, 0), r(1, 1, -2)];
    rig.map(
        "equal_legs",
        &[template(id::TREND_LINE, DirectionFilter::Any, &at, &[])],
    );
    let pts = points(2);
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[])]);
    let time = |rig: &Rig| {
        rig.overlay
            .drawings()
            .next()
            .map(|(_, d)| d.anchors[1].time_ms)
    };
    assert_eq!(time(&rig), Some(T0 + HOUR - 2 * HOUR));
    // The same interval again: nothing changes.
    assert!(!rig.overlay.set_interval(HOUR));
    // A 15 minute chart: the offset is 15 minute bars now.
    assert!(rig.overlay.set_interval(15 * 60_000));
    assert_eq!(time(&rig), Some(T0 + HOUR - 30 * 60_000));
    // A signals command after it uses the interval it is given.
    rig.interval = HOUR;
    rig.signals(true, &[equal_legs(2, Direction::Long, &pts, &[])]);
    assert_eq!(time(&rig), Some(T0 + HOUR - 2 * HOUR));
    // No drawings, no change to report.
    rig.clear(SignalScope::All);
    assert!(!rig.overlay.set_interval(60_000));
}

#[test]
fn signals_replace_merge_and_clear() {
    let mut rig = Rig::new();
    let line = [r(0, 0, 0), r(1, 1, 0)];
    rig.map(
        "equal_legs",
        &[template(id::TREND_LINE, DirectionFilter::Any, &line, &[])],
    );
    rig.map(
        "other",
        &[template(id::RECTANGLE, DirectionFilter::Any, &line, &[])],
    );
    let pts = points(2);
    let mut other = equal_legs(3, Direction::Long, &pts, &[]);
    other.kind = "other";
    rig.signals(
        false,
        &[
            equal_legs(1, Direction::Long, &pts, &[]),
            equal_legs(2, Direction::Long, &pts, &[]),
            other,
        ],
    );
    let owners = |rig: &Rig| rig.tools().iter().map(|(o, _)| *o).collect::<Vec<_>>();
    assert_eq!(owners(&rig), [1, 2, 3]);
    // Merge: id 2 is replaced in place (its type changes), 4 is appended.
    let mut moved = equal_legs(2, Direction::Long, &pts, &[]);
    moved.kind = "other";
    rig.signals(true, &[moved, equal_legs(4, Direction::Long, &pts, &[])]);
    assert_eq!(
        rig.tools(),
        vec![
            (1, id::TREND_LINE),
            (2, id::RECTANGLE),
            (3, id::RECTANGLE),
            (4, id::TREND_LINE)
        ]
    );
    // Within one command the last of an id wins.
    rig.signals(
        false,
        &[equal_legs(5, Direction::Long, &pts, &[]), {
            let mut s = equal_legs(5, Direction::Long, &pts, &[]);
            s.kind = "other";
            s
        }],
    );
    assert_eq!(rig.tools(), vec![(5, id::RECTANGLE)]);
    // Without merge everything is replaced.
    rig.signals(false, &[equal_legs(6, Direction::Long, &pts, &[])]);
    assert_eq!(rig.tools(), vec![(6, id::TREND_LINE)]);
    rig.signals(true, &[equal_legs(7, Direction::Long, &pts, &[])]);
    // An unknown id clears nothing.
    assert!(!rig.clear(SignalScope::Id(99)));
    assert!(rig.rejected().is_empty());
    assert!(rig.clear(SignalScope::Id(6)));
    assert_eq!(owners(&rig), [7]);
    rig.signals(
        true,
        &[equal_legs(8, Direction::Long, &pts, &[]), {
            let mut s = equal_legs(9, Direction::Long, &pts, &[]);
            s.kind = "other";
            s
        }],
    );
    assert!(rig.clear(SignalScope::Kind("other")));
    assert_eq!(owners(&rig), [7, 8]);
    assert!(!rig.clear(SignalScope::Kind("nothing")));
    assert!(rig.clear(SignalScope::All));
    assert!(rig.overlay.is_empty());
    assert_eq!(rig.overlay.signal_count(), 0);
}

#[test]
fn a_type_without_a_map_draws_nothing_until_its_map_arrives() {
    let mut rig = Rig::new();
    let pts = points(2);
    assert!(rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[])]));
    assert!(rig.overlay.is_empty());
    assert_eq!(rig.overlay.signal_count(), 1);
    let line = [r(0, 0, 0), r(1, 1, 0)];
    assert!(rig.map(
        "equal_legs",
        &[template(id::TREND_LINE, DirectionFilter::Any, &line, &[])]
    ));
    assert_eq!(rig.tools(), vec![(1, id::TREND_LINE)]);
    // No templates removes the type: the signal stays, drawing nothing.
    assert!(rig.map("equal_legs", &[]));
    assert!(rig.overlay.is_empty());
    assert_eq!(rig.overlay.signal_count(), 1);
    // Removing a type that has no map changes nothing.
    assert!(!rig.map("equal_legs", &[]));
    assert!(rig.rejected().is_empty());
}

#[test]
fn a_bad_template_rejects_the_whole_map_and_changes_nothing() {
    let mut rig = Rig::new();
    install_map(&mut rig);
    let pts = points(5);
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[104.0])]);
    let before = rig.tools();
    let two = [r(0, 0, 0), r(1, 1, 0)];
    let one = [r(0, 0, 0)];
    let three = [r(0, 0, 0), r(1, 1, 0), r(2, 2, 0)];
    let good = template(id::TREND_LINE, DirectionFilter::Any, &two, &[]);
    let bad_prop = [(PropKey::StopRatio, PropertyValue::Number(1.0))];
    let preset_bad_prop = [(PropKey::FillColor, PropertyValue::Color(1))];
    let mut label_on_fib = template(id::FIB_RETRACEMENT, DirectionFilter::Any, &two, &[]);
    label_on_fib.flags = TEMPLATE_LABEL_TEXT;
    let cases: [(TemplateSpec<'_>, RejectCode); 8] = [
        (
            template(9_999, DirectionFilter::Any, &two, &[]),
            RejectCode::UnknownTool,
        ),
        // A cursor tool is not a drawing tool.
        (
            template(0, DirectionFilter::Any, &two, &[]),
            RejectCode::UnknownTool,
        ),
        (
            template(id::TREND_LINE, DirectionFilter::Any, &one, &[]),
            RejectCode::AnchorCount,
        ),
        (
            template(PRESET_LEVELS, DirectionFilter::Any, &three, &[]),
            RejectCode::AnchorCount,
        ),
        (
            template(id::TREND_LINE, DirectionFilter::Any, &two, &bad_prop),
            RejectCode::BadProperty,
        ),
        (
            template(PRESET_LEVELS, DirectionFilter::Any, &two, &preset_bad_prop),
            RejectCode::BadProperty,
        ),
        (label_on_fib, RejectCode::BadProperty),
        (
            template(id::TRIANGLE, DirectionFilter::Any, &two, &[]),
            RejectCode::AnchorCount,
        ),
    ];
    for (bad, code) in cases {
        // A good template first: the whole command is not applied.
        assert!(!rig.map("equal_legs", &[good, bad]), "{code:?}");
        assert_eq!(rig.rejected(), vec![code]);
        assert_eq!(rig.tools(), before);
    }
    // A polyline wants at least two anchors; a stroke tool at least two.
    let polyline = template(id::POLYLINE, DirectionFilter::Any, &one, &[]);
    assert!(!rig.map("fresh", &[polyline]));
    assert_eq!(rig.rejected(), vec![RejectCode::AnchorCount]);
    let polyline = template(id::POLYLINE, DirectionFilter::Any, &three, &[]);
    assert!(rig.map("fresh", &[polyline]));
    assert!(rig.rejected().is_empty());
}

#[test]
fn at_most_256_types_have_a_map() {
    let mut rig = Rig::new();
    let line = [r(0, 0, 0), r(1, 1, 0)];
    let templates = [template(id::TREND_LINE, DirectionFilter::Any, &line, &[])];
    for k in 0..MAX_TYPES {
        assert!(rig.map(&format!("t{k}"), &templates));
    }
    assert!(!rig.map("one_too_many", &templates));
    assert_eq!(rig.rejected(), vec![RejectCode::TooMany]);
    // A type that has a map can be replaced, and removed to make room.
    assert!(rig.map("t0", &templates));
    assert!(rig.rejected().is_empty());
    assert!(rig.map("t1", &[]));
    assert!(rig.map("one_now", &templates));
    assert!(rig.rejected().is_empty());
}

#[test]
fn at_most_10000_signals_are_held() {
    let mut rig = Rig::new();
    let line = [r(0, 0, 0), r(1, 1, 0)];
    rig.map(
        "equal_legs",
        &[template(id::TREND_LINE, DirectionFilter::Any, &line, &[])],
    );
    let pts = points(2);
    let batch = |from: u32, count: u32| -> Vec<SignalSpec<'_>> {
        (from..from + count)
            .map(|i| equal_legs(i, Direction::Long, &pts, &[]))
            .collect()
    };
    assert!(rig.signals(false, &batch(1, MAX_SIGNALS)));
    assert_eq!(rig.overlay.signal_count(), MAX_SIGNALS as usize);
    // One more is rejected, and the held ones stay.
    assert!(!rig.signals(true, &batch(MAX_SIGNALS + 1, 1)));
    assert_eq!(rig.rejected(), vec![RejectCode::TooMany]);
    assert_eq!(rig.overlay.signal_count(), MAX_SIGNALS as usize);
    assert_eq!(rig.overlay.drawings().count(), MAX_SIGNALS as usize);
    // Replacing an id held does not add one.
    assert!(rig.signals(true, &batch(1, 5)));
    assert!(rig.rejected().is_empty());
    assert_eq!(rig.overlay.signal_count(), MAX_SIGNALS as usize);
    // Without merge the count is the command's own.
    assert!(rig.signals(false, &batch(1, 3)));
    assert_eq!(rig.overlay.signal_count(), 3);
}

#[test]
fn a_template_draws_in_its_pane_and_reads_prices_on_that_pane() {
    let mut rig = Rig::new();
    let one = [r(0, 0, 0)];
    let two = [r(0, 0, 0), r(1, 1, 0)];
    let line = template(id::TREND_LINE, DirectionFilter::Any, &two, &[]);
    let hline = template(id::HORIZONTAL_LINE, DirectionFilter::Any, &one, &[]);
    let levels = template(PRESET_LEVELS, DirectionFilter::Any, &two, &[]);
    let mut buf = Vec::new();
    encode_set_signal_map_panes(
        &mut buf,
        "equal_legs",
        &[(line, 0), (hline, 2), (levels, 1)],
    );
    rig.play(&buf);
    assert!(rig.rejected().is_empty());
    let pts = points(5);
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[110.0])]);
    let panes: Vec<(u32, u32)> = rig
        .overlay
        .drawings()
        .map(|(_, d)| (d.tool, d.pane))
        .collect();
    assert_eq!(panes[0], (id::TREND_LINE, 0));
    assert_eq!(panes[1], (id::HORIZONTAL_LINE, 2));
    // The levels preset's drawings (the position box, the lines and their texts) are all
    // in the pane it names.
    assert!(panes[2..].len() >= 3 && panes[2..].iter().all(|(_, pane)| *pane == 1));
}

#[test]
fn the_label_text_flag_reaches_the_lines_and_the_rectangle() {
    let mut rig = Rig::new();
    let one = [r(0, 0, 0)];
    let two = [r(0, 0, 0), r(1, 1, 0)];
    let red = [(PropKey::LineColor, PropertyValue::Color(0xFF00_00FF))];
    let mut templates = Vec::new();
    for (tool, anchors) in [
        (id::TREND_LINE, &two[..]),
        (id::HORIZONTAL_LINE, &one[..]),
        (id::VERTICAL_LINE, &one[..]),
        (id::RECTANGLE, &two[..]),
    ] {
        let mut t = template(tool, DirectionFilter::Any, anchors, &red);
        t.flags = TEMPLATE_LABEL_TEXT;
        templates.push(t);
    }
    assert!(rig.map("equal_legs", &templates));
    assert!(rig.rejected().is_empty());
    let pts = points(5);
    rig.signals(false, &[equal_legs(1, Direction::Long, &pts, &[110.0])]);
    let all: Vec<_> = rig.overlay.drawings().collect();
    assert_eq!(all.len(), 4);
    for (_, d) in all {
        assert_eq!(d.style.text, "EL 1.0");
        // The text is the color of the line the template gave.
        assert_eq!(d.style.text_color, 0xFF00_00FF);
    }
}
