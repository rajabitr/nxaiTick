//! The table of checks every tool passes: create by code, create with the pointer, move
//! each handle, move the whole drawing, hit and miss, and a JSON round trip.

mod common;

use common::{Rig, TestChart, TestMeasure};
use nxt_drawings::geom::{flatten_parts, Geometry, Piece, P};
use nxt_drawings::tools::{self, to_anchor, Count, Tool};
use nxt_drawings::{Chart, Drawing};
use nxt_protocol::{
    drawing_flag, encode_add_drawing, encode_set_drawing_flags, encode_set_tool, encode_undo,
    Anchor, DrawingHeader, Event, PointerKind, PropertyValue,
};

const ID: u32 = 5;

/// Points the tests place anchors at: spread over pane 0, none on a line with two others.
const POINTS: [P; 7] = [
    [200.0, 150.0],
    [400.0, 250.0],
    [300.0, 330.0],
    [520.0, 110.0],
    [610.0, 290.0],
    [110.0, 270.0],
    [460.0, 40.0],
];

/// The pixels of a tool's anchors in these tests.
fn points(tool: &Tool) -> Vec<P> {
    match tool.count {
        Count::Exactly(n) => POINTS[..n].to_vec(),
        Count::AtLeast(_) => POINTS[..3].to_vec(),
        Count::Stroke => (0..8)
            .map(|i| {
                let t = i as f32;
                [150.0 + 30.0 * t, 200.0 + 40.0 * libm::sinf(t / 2.0)]
            })
            .collect(),
    }
}

fn anchors(chart: &TestChart, tool: &Tool, px: &[P]) -> Vec<Anchor> {
    let plot = chart.plot(0).unwrap();
    px.iter()
        .map(|p| to_anchor(chart, 0, tool.screen, plot, *p))
        .collect()
}

/// A rig with one drawing of `tool`, made by code, with id [`ID`].
fn with_drawing(tool: &Tool) -> Rig {
    let mut rig = Rig::new();
    let anchors = anchors(&rig.chart, tool, &points(tool));
    rig.with(|b| {
        encode_add_drawing(
            b,
            &DrawingHeader {
                id: ID,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &anchors,
            &[],
        )
    });
    rig.take_events();
    rig
}

fn created(events: &[Event]) -> Vec<&nxt_protocol::DrawingRecord> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::DrawingCreated(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn changed(events: &[Event]) -> Vec<&nxt_protocol::DrawingRecord> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::DrawingChanged(r) => Some(r),
            _ => None,
        })
        .collect()
}

/// Runs `check` on every tool that makes a drawing, or on the one named by the
/// environment variable `NXT_TOOL` when it is set.
fn each_tool(mut check: impl FnMut(&'static Tool)) {
    let only = std::env::var("NXT_TOOL").ok();
    for tool in tools::all() {
        if only.as_deref().is_none_or(|name| name == tool.name) {
            check(tool);
        }
    }
}

#[test]
fn there_are_91_tools_with_unique_numbers_and_names() {
    assert_eq!(tools::all().count(), 86, "every tool that makes a drawing");
    let mut ids: Vec<u32> = tools::all().map(|t| t.id).collect();
    ids.extend(tools::CURSOR_TOOLS.iter().map(|(id, _)| *id));
    let mut names: Vec<&str> = tools::all().map(|t| t.name).collect();
    names.extend(tools::CURSOR_TOOLS.iter().map(|(_, name)| *name));
    assert_eq!(ids.len(), 91);
    // Ordered by number.
    assert!(ids[..86].windows(2).all(|w| w[0] < w[1]), "{ids:?}");
    ids.sort_unstable();
    ids.dedup();
    names.sort_unstable();
    names.dedup();
    assert_eq!((ids.len(), names.len()), (91, 91));
    for tool in tools::all() {
        assert_eq!(tools::find(tool.id).map(|t| t.name), Some(tool.name));
        assert_eq!(tools::by_name(tool.name).map(|t| t.id), Some(tool.id));
        let mut props = tool.props.to_vec();
        props.dedup();
        assert_eq!(props.len(), tool.props.len(), "{}", tool.name);
    }
}

#[test]
fn every_tool_is_created_by_code_with_its_defaults() {
    each_tool(|tool| {
        let mut rig = Rig::new();
        let px = points(tool);
        let anchors = anchors(&rig.chart, tool, &px);
        rig.with(|b| {
            encode_add_drawing(
                b,
                &DrawingHeader {
                    id: ID,
                    tool: tool.id,
                    pane: 0,
                    flags: 0,
                    z: 3,
                },
                &anchors,
                &[],
            )
        });
        let events = rig.take_events();
        let records = created(&events);
        assert_eq!(records.len(), 1, "{}", tool.name);
        let record = records[0];
        assert_eq!(record.header.tool, tool.id);
        assert_eq!(record.header.z, 3);
        assert_eq!(record.anchors, anchors, "{}", tool.name);
        let keys: Vec<_> = record.properties.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, tool.props, "{}", tool.name);
        let style = tool.style();
        for (key, value) in &record.properties {
            assert_eq!(*value, style.get(*key), "{} {key:?}", tool.name);
        }
    });
}

/// Plays the pointer script that draws `tool` through `px`.
fn draw(rig: &mut Rig, tool: &Tool, px: &[P]) {
    match tool.count {
        Count::Exactly(_) => {
            for p in px {
                rig.pointer(PointerKind::Move, *p);
                rig.click(*p);
            }
        }
        Count::AtLeast(_) => {
            for p in px {
                rig.pointer(PointerKind::Move, *p);
                rig.click(*p);
            }
            let last = *px.last().unwrap();
            rig.click(last);
            rig.pointer(PointerKind::DoubleClick, last);
        }
        Count::Stroke => {
            rig.pointer(PointerKind::Down, px[0]);
            for p in &px[1..] {
                rig.pointer(PointerKind::Move, *p);
            }
            rig.pointer(PointerKind::Up, *px.last().unwrap());
        }
    }
}

#[test]
fn every_tool_is_created_with_the_pointer() {
    each_tool(|tool| {
        let mut rig = Rig::new();
        rig.with(|b| encode_set_tool(b, tool.id, false));
        let px = points(tool);
        draw(&mut rig, tool, &px);
        let events = rig.take_events();
        let records = created(&events);
        assert_eq!(records.len(), 1, "{}: {events:?}", tool.name);
        assert_eq!(
            records[0].anchors,
            anchors(&rig.chart, tool, &px),
            "{}",
            tool.name
        );
        // The tool goes back to the cursor, and the new drawing is selected.
        assert!(events.contains(&Event::ToolChanged {
            tool: 0,
            stays: false
        }));
        assert_eq!(rig.engine.selected(), records[0].header.id);
        assert_eq!(rig.engine.history().len(), 1);
        assert!(!rig.engine.busy());
    });
}

#[test]
fn every_tool_is_created_with_a_finger() {
    each_tool(|tool| {
        let mut rig = Rig::new();
        rig.with(|b| encode_set_tool(b, tool.id, false));
        let px = points(tool);
        let touch = nxt_protocol::PointerType::Touch;
        match tool.count {
            Count::Stroke => {
                rig.pointer_as(PointerKind::Down, px[0], touch, 0);
                for p in &px[1..] {
                    rig.pointer_as(PointerKind::Move, *p, touch, 0);
                }
                rig.pointer_as(PointerKind::Up, *px.last().unwrap(), touch, 0);
            }
            _ => {
                // The finger lands short of each point, slides to it and lifts there.
                for p in &px {
                    rig.pointer_as(PointerKind::Down, [p[0] - 20.0, p[1] + 20.0], touch, 0);
                    rig.pointer_as(PointerKind::Move, *p, touch, 0);
                    rig.pointer_as(PointerKind::Up, *p, touch, 0);
                }
                if matches!(tool.count, Count::AtLeast(_)) {
                    let mut buf = Vec::new();
                    nxt_protocol::encode_key(&mut buf, nxt_protocol::Key::Enter, 0);
                    rig.send(&buf);
                }
            }
        }
        let events = rig.take_events();
        let records = created(&events);
        assert_eq!(records.len(), 1, "{}: {events:?}", tool.name);
        assert_eq!(
            records[0].anchors,
            anchors(&rig.chart, tool, &px),
            "{}",
            tool.name
        );
    });
}

/// A point on the drawing: the middle of its first stroke, or inside its first fill, or
/// the middle of its first text.
fn point_on(g: &Geometry, pieces: core::ops::Range<usize>) -> P {
    for piece in &g.pieces[pieces.clone()] {
        if let Piece::Path {
            verbs,
            points,
            stroke,
            ..
        } = piece
        {
            if stroke.visible() {
                let mut first = None;
                flatten_parts(
                    &g.verbs[verbs.start as usize..verbs.end as usize],
                    &g.points[points.start as usize..points.end as usize],
                    |a, b, closing| {
                        if first.is_none() && !closing && a != b {
                            first = Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
                        }
                    },
                );
                if let Some(p) = first {
                    return p;
                }
            }
        }
    }
    match g.pieces[pieces].first().expect("no pieces") {
        Piece::Text { bounds, .. } => bounds.center(),
        Piece::Path { points, .. } => {
            let pts = &g.points[points.start as usize..points.end as usize];
            let n = pts.len() as f32;
            [
                pts.iter().map(|p| p[0]).sum::<f32>() / n,
                pts.iter().map(|p| p[1]).sum::<f32>() / n,
            ]
        }
    }
}

/// A point of the plot far from every piece of the drawing.
fn point_off(g: &Geometry, pieces: core::ops::Range<usize>) -> P {
    for y in (5..400).step_by(15) {
        for x in (5..700).step_by(15) {
            let p = [x as f32, y as f32];
            if !g.hit(pieces.clone(), p, 25.0) {
                return p;
            }
        }
    }
    panic!("the drawing covers the whole plot");
}

#[test]
fn every_tool_is_hit_on_its_geometry_and_missed_away_from_it() {
    each_tool(|tool| {
        let mut rig = with_drawing(tool);
        assert_eq!(
            rig.engine
                .hit_test(&rig.chart, &mut TestMeasure, [-50.0, -50.0]),
            None
        );
        let (g, pieces) = rig.engine.geometry(ID).expect("built");
        assert!(!pieces.is_empty(), "{}", tool.name);
        let (on, off) = (point_on(g, pieces.clone()), point_off(g, pieces));
        assert_eq!(
            rig.engine.hit_test(&rig.chart, &mut TestMeasure, on),
            Some(ID),
            "{} at {on:?}",
            tool.name
        );
        assert_eq!(
            rig.engine.hit_test(&rig.chart, &mut TestMeasure, off),
            None,
            "{} at {off:?}",
            tool.name
        );
        // A click on it selects it; a click away deselects it.
        rig.click(on);
        assert_eq!(rig.engine.selected(), ID, "{}", tool.name);
        rig.click(off);
        assert_eq!(rig.engine.selected(), 0, "{}", tool.name);
    });
}

fn select(rig: &mut Rig) {
    rig.with(|b| encode_set_drawing_flags(b, ID, drawing_flag::SELECTED, drawing_flag::SELECTED));
}

#[test]
fn every_handle_of_every_tool_moves_its_drawing_and_undo_puts_it_back() {
    each_tool(|tool| {
        let rig = with_drawing(tool);
        let original: Drawing = rig.engine.get(ID).unwrap().clone();
        let mut rig = rig;
        let handles = rig.engine.handles(&rig.chart, ID);
        if tool.count == Count::Stroke {
            assert!(handles.is_empty(), "{}", tool.name);
        } else {
            assert!(handles.len() >= tool.props.len().min(1), "{}", tool.name);
        }
        for (i, h) in handles.iter().enumerate() {
            let mut rig = with_drawing(tool);
            select(&mut rig);
            rig.take_events();
            rig.drag(*h, [h[0] + 15.0, h[1] + 10.0]);
            let events = rig.take_events();
            assert_eq!(
                changed(&events).len(),
                1,
                "{} handle {i}: {events:?}",
                tool.name
            );
            let moved = rig.engine.get(ID).unwrap().clone();
            assert_ne!(moved, original, "{} handle {i}", tool.name);
            assert_eq!(rig.engine.history().len(), 2, "one step for the drag");
            rig.with(encode_undo);
            assert_eq!(
                rig.engine.get(ID).unwrap(),
                &original,
                "{} handle {i}",
                tool.name
            );
        }
    });
}

#[test]
fn every_tool_moves_whole_when_dragged_by_its_body() {
    each_tool(|tool| {
        let mut rig = with_drawing(tool);
        let before = rig.engine.get(ID).unwrap().clone();
        rig.engine
            .hit_test(&rig.chart, &mut TestMeasure, [0.0, 0.0]);
        let (g, pieces) = rig.engine.geometry(ID).unwrap();
        let on = point_on(g, pieces);
        // Away from the handles, so the press grabs the body.
        let handles = rig.engine.handles(&rig.chart, ID);
        if handles
            .iter()
            .any(|h| nxt_drawings::geom::distance(*h, on) < 8.0)
        {
            return;
        }
        rig.drag(on, [on[0] + 20.0, on[1] + 15.0]);
        let after = rig.engine.get(ID).unwrap().clone();
        assert_eq!(after.anchors.len(), before.anchors.len());
        let plot = rig.chart.plot(0).unwrap();
        for (a, b) in before.anchors.iter().zip(&after.anchors) {
            let pa = tools::to_px(&rig.chart, 0, tool.screen, plot, *a);
            let pb = tools::to_px(&rig.chart, 0, tool.screen, plot, *b);
            assert!(
                (pb[0] - pa[0] - 20.0).abs() < 0.6 && (pb[1] - pa[1] - 15.0).abs() < 0.6,
                "{}: {pa:?} to {pb:?}",
                tool.name
            );
        }
    });
}

#[test]
fn every_tool_survives_a_json_round_trip() {
    each_tool(|tool| {
        let mut rig = with_drawing(tool);
        // A changed property, so the document carries more than the defaults.
        if let Some(key) = tool.props.first() {
            let value = match key.kind() {
                nxt_protocol::ValueKind::Color => PropertyValue::Color(0x1234_56FF),
                nxt_protocol::ValueKind::Number => PropertyValue::Number(3.0),
                nxt_protocol::ValueKind::Integer => PropertyValue::Integer(1),
                nxt_protocol::ValueKind::Boolean => PropertyValue::Boolean(true),
                nxt_protocol::ValueKind::String => PropertyValue::Text("a \"b\"\n€"),
                nxt_protocol::ValueKind::Levels => PropertyValue::Levels(&[]),
            };
            rig.with(|b| {
                nxt_protocol::encode_update_drawing(
                    b,
                    ID,
                    nxt_protocol::DEFAULT_PANE,
                    &[],
                    &[(*key, value)],
                )
            });
        }
        let text = rig.engine.export();
        let doc = nxt_drawings::json::read_document(&text).expect("reads back");
        assert_eq!(doc.drawings.len(), 1);
        let mut read = doc.drawings[0].clone();
        let original = rig.engine.get(ID).unwrap();
        read.seq = original.seq;
        assert_eq!(&read, original, "{}: {text}", tool.name);
        // Written again, the text is the same.
        let mut again = String::new();
        nxt_drawings::json::write_document(&mut again, &doc.drawings, &doc.unknown);
        assert_eq!(again, text);
    });
}

#[test]
fn a_retracement_fills_only_between_its_visible_levels() {
    let tool = nxt_drawings::tools::find(nxt_drawings::tools::id::FIB_RETRACEMENT).unwrap();
    let mut rig = Rig::new();
    // From 100 at bar 10 to 110 at bar 30: the visible levels run from y 200 to y 0.
    let anchors = [
        Anchor {
            time_ms: common::T0 + 10 * common::MINUTE,
            price: 100.0,
        },
        Anchor {
            time_ms: common::T0 + 30 * common::MINUTE,
            price: 110.0,
        },
    ];
    rig.with(|b| {
        encode_add_drawing(
            b,
            &DrawingHeader {
                id: ID,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &anchors,
            &[],
        )
    });
    let (top, bottom) = (rig.chart.y(0, 110.0), rig.chart.y(0, 100.0));
    // A hit-test builds the geometry.
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [-50.0, -50.0]);
    let (g, pieces) = rig.engine.geometry(ID).expect("built");
    let mut bands = 0;
    for piece in &g.pieces[pieces] {
        if let Piece::Path { fill, .. } = piece {
            if fill & 0xFF != 0 {
                bands += 1;
                let b = g.piece_bounds(piece);
                assert!(b.y0 >= top - 1.0 && b.y1 <= bottom + 1.0, "{b:?}");
            }
        }
    }
    // Seven visible levels make six bands; the hidden extensions make none.
    assert_eq!(bands, 6);
}
