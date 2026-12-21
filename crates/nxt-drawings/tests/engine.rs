//! The engine: commands and their refusals, selection, keys, the magnet, cursor tools,
//! order, history, panes, and the detector's candidates.

mod common;

use common::{bar, Rig, TestMeasure, MINUTE, T0};
use nxt_drawings::engine::{Crosshair, FIRST_CORE_ID};
use nxt_drawings::tools::id;
use nxt_protocol::*;

fn header(id: u32, tool: u32) -> DrawingHeader {
    DrawingHeader {
        id,
        tool,
        pane: 0,
        flags: 0,
        z: 0,
    }
}

fn at(minutes: i64, price: f64) -> Anchor {
    Anchor {
        time_ms: T0 + minutes * MINUTE,
        price,
    }
}

/// A trend line from bar 10 at 100 to bar 30 at 105: pixels (150, 200) to (350, 100).
fn trend(rig: &mut Rig, id: u32) {
    rig.with(|b| encode_add_drawing(b, &header(id, 10), &[at(10, 100.0), at(30, 105.0)], &[]));
}

fn rejected(rig: &mut Rig) -> Vec<(u32, RejectCode)> {
    rig.take_events()
        .into_iter()
        .filter_map(|e| match e {
            Event::DrawingRejected { id, code } => Some((id, code)),
            _ => None,
        })
        .collect()
}

#[test]
fn commands_that_cannot_apply_are_rejected_with_a_reason_and_change_nothing() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.take_events();
    let cases: Vec<(Vec<u8>, (u32, RejectCode))> = vec![
        (
            {
                let mut b = Vec::new();
                encode_add_drawing(&mut b, &header(1, 10), &[at(0, 1.0), at(1, 1.0)], &[]);
                b
            },
            (1, RejectCode::IdInUse),
        ),
        (
            {
                let mut b = Vec::new();
                encode_add_drawing(&mut b, &header(2, 999), &[at(0, 1.0)], &[]);
                b
            },
            (2, RejectCode::UnknownTool),
        ),
        (
            {
                let mut b = Vec::new();
                encode_add_drawing(&mut b, &header(2, 10), &[at(0, 1.0)], &[]);
                b
            },
            (2, RejectCode::AnchorCount),
        ),
        (
            {
                let mut b = Vec::new();
                encode_add_drawing(
                    &mut b,
                    &header(2, 10),
                    &[at(0, 1.0), at(1, 1.0)],
                    &[(PropKey::Levels, PropertyValue::Levels(&[]))],
                );
                b
            },
            (2, RejectCode::BadProperty),
        ),
        (
            {
                let mut b = Vec::new();
                encode_add_drawing(
                    &mut b,
                    &DrawingHeader {
                        pane: 7,
                        ..header(2, 10)
                    },
                    &[at(0, 1.0), at(1, 1.0)],
                    &[],
                );
                b
            },
            (2, RejectCode::UnknownPane),
        ),
        (
            {
                let mut b = Vec::new();
                encode_update_drawing(&mut b, 9, DEFAULT_PANE, &[], &[]);
                b
            },
            (9, RejectCode::UnknownDrawing),
        ),
        (
            {
                let mut b = Vec::new();
                encode_update_drawing(&mut b, 1, DEFAULT_PANE, &[at(0, 1.0)], &[]);
                b
            },
            (1, RejectCode::AnchorCount),
        ),
        (
            {
                let mut b = Vec::new();
                encode_remove_drawing(&mut b, 9);
                b
            },
            (9, RejectCode::UnknownDrawing),
        ),
        (
            {
                let mut b = Vec::new();
                encode_set_drawing_flags(&mut b, 9, 1, 1);
                b
            },
            (9, RejectCode::UnknownDrawing),
        ),
        (
            {
                let mut b = Vec::new();
                encode_reorder_drawing(&mut b, 9, Reorder::Front);
                b
            },
            (9, RejectCode::UnknownDrawing),
        ),
        (
            {
                let mut b = Vec::new();
                encode_import_drawings(&mut b, false, "{\"version\":1");
                b
            },
            (0, RejectCode::BadJson),
        ),
        (
            {
                let mut b = Vec::new();
                encode_set_tool(&mut b, 5, false);
                b
            },
            (0, RejectCode::UnknownTool),
        ),
        (
            {
                let mut b = Vec::new();
                encode_set_tool_defaults(&mut b, 10, &[(PropKey::Icon, PropertyValue::Integer(1))]);
                b
            },
            (0, RejectCode::BadProperty),
        ),
    ];
    let before = rig.engine.drawings().to_vec();
    for (bytes, expected) in cases {
        rig.send(&bytes);
        assert_eq!(rejected(&mut rig), [expected]);
        assert_eq!(rig.engine.drawings(), before.as_slice());
    }
    assert_eq!(rig.engine.history().len(), 1);
}

#[test]
fn update_changes_only_what_it_names() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.take_events();
    rig.with(|b| {
        encode_update_drawing(
            b,
            1,
            DEFAULT_PANE,
            &[],
            &[(PropKey::LineWidth, PropertyValue::Number(5.0))],
        )
    });
    let d = rig.engine.get(1).unwrap();
    assert_eq!(d.style.line_width, 5.0);
    assert_eq!(d.anchors, [at(10, 100.0), at(30, 105.0)]);
    assert!(matches!(&rig.take_events()[..], [Event::DrawingChanged(r)] if r.header.id == 1));
    // Moved to the second pane.
    rig.with(|b| encode_update_drawing(b, 1, 1, &[], &[]));
    assert_eq!(rig.engine.get(1).unwrap().pane, 1);
}

#[test]
fn removing_every_drawing_is_one_step() {
    let mut rig = Rig::new();
    for id in 1..=3 {
        trend(&mut rig, id);
    }
    rig.take_events();
    rig.with(|b| encode_remove_drawing(b, ALL_DRAWINGS));
    assert!(rig.engine.drawings().is_empty());
    assert_eq!(
        rig.take_events(),
        [3, 2, 1].map(|id| Event::DrawingRemoved { id })
    );
    rig.with(encode_undo);
    assert_eq!(rig.engine.drawings().len(), 3);
}

#[test]
fn a_locked_drawing_is_selected_but_not_moved_nor_deleted_by_key() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::LOCKED, drawing_flag::LOCKED));
    let before = rig.engine.get(1).unwrap().clone();
    rig.drag([250.0, 150.0], [300.0, 200.0]);
    assert_eq!(rig.engine.selected(), 1);
    assert_eq!(rig.engine.get(1).unwrap(), &before);
    rig.with(|b| encode_key(b, Key::Delete, 0));
    assert!(rig.engine.get(1).is_some());
}

#[test]
fn a_hidden_drawing_is_not_hit() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    assert_eq!(
        rig.engine
            .hit_test(&rig.chart, &mut TestMeasure, [250.0, 150.0]),
        Some(1)
    );
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::HIDDEN, drawing_flag::HIDDEN));
    assert_eq!(
        rig.engine
            .hit_test(&rig.chart, &mut TestMeasure, [250.0, 150.0]),
        None
    );
}

#[test]
fn keys_delete_escape_undo_redo_and_clone() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.click([250.0, 150.0]);
    assert_eq!(rig.engine.selected(), 1);
    // A locked drawing gives an unlocked copy, one bar to the right at the same prices,
    // and the copy is selected.
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::LOCKED, drawing_flag::LOCKED));
    rig.with(|b| encode_key(b, Key::Clone, 0));
    let clone = rig.engine.selected();
    assert!(clone >= FIRST_CORE_ID);
    let moved: Vec<Anchor> = rig
        .engine
        .get(1)
        .unwrap()
        .anchors
        .iter()
        .map(|a| Anchor {
            time_ms: a.time_ms + MINUTE,
            price: a.price,
        })
        .collect();
    assert_eq!(rig.engine.get(clone).unwrap().anchors, moved);
    assert!(!rig.engine.get(clone).unwrap().locked);
    assert!(rig.engine.get(1).unwrap().locked);
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::LOCKED, 0));
    rig.with(|b| encode_key(b, Key::Delete, 0));
    assert!(rig.engine.get(clone).is_none());
    rig.with(|b| encode_key(b, Key::Undo, 0));
    assert!(rig.engine.get(clone).is_some());
    rig.with(|b| encode_key(b, Key::Redo, 0));
    assert!(rig.engine.get(clone).is_none());
    // Escape: first the selection goes...
    rig.click([250.0, 150.0]);
    rig.with(|b| encode_key(b, Key::Escape, 0));
    assert_eq!(rig.engine.selected(), 0);
    // ...and with a tool chosen, the tool goes first, then a drawing half placed.
    rig.with(|b| encode_set_tool(b, id::TREND_LINE, true));
    rig.click([100.0, 100.0]);
    assert!(rig.engine.busy());
    rig.with(|b| encode_key(b, Key::Escape, 0));
    assert!(!rig.engine.busy());
    assert_eq!(rig.engine.tool(), id::TREND_LINE);
    rig.with(|b| encode_key(b, Key::Escape, 0));
    assert_eq!(rig.engine.tool(), id::CURSOR);
}

#[test]
fn a_tool_that_stays_draws_again() {
    let mut rig = Rig::new();
    rig.with(|b| encode_set_tool(b, id::HORIZONTAL_LINE, true));
    rig.click([100.0, 100.0]);
    rig.click([100.0, 200.0]);
    assert_eq!(rig.engine.drawings().len(), 2);
    assert_eq!(rig.engine.tool(), id::HORIZONTAL_LINE);
}

#[test]
fn a_press_drag_release_places_both_anchors_of_a_line() {
    let mut rig = Rig::new();
    rig.with(|b| encode_set_tool(b, id::TREND_LINE, false));
    rig.drag([150.0, 200.0], [350.0, 100.0]);
    let d = &rig.engine.drawings()[0];
    assert_eq!(d.anchors, [at(10, 100.0), at(30, 105.0)]);
}

#[test]
fn the_magnet_snaps_to_the_nearest_price_of_the_bar() {
    let mut rig = Rig::new();
    rig.with(|b| encode_set_magnet(b, Magnet::Weak));
    rig.with(|b| encode_set_tool(b, id::HORIZONTAL_LINE, false));
    // Bar 10 is at x 150; its high is bar(10)[1].
    let high = bar(10)[1];
    let y = (400.0 - (high - 90.0) * 20.0) as f32;
    rig.click([153.0, y + 5.0]);
    assert_eq!(rig.engine.drawings()[0].anchors, [at(10, high)]);
    // Weak: too far, no snap.
    rig.with(|b| encode_set_tool(b, id::HORIZONTAL_LINE, false));
    rig.click([153.0, 20.0]);
    assert_eq!(
        rig.engine.drawings()[1].anchors[0].price,
        90.0 + 380.0 / 20.0
    );
    // Strong: always.
    rig.with(|b| encode_set_magnet(b, Magnet::Strong));
    rig.with(|b| encode_set_tool(b, id::HORIZONTAL_LINE, false));
    rig.click([153.0, 20.0]);
    let snapped = rig.engine.drawings()[2].anchors[0];
    assert!(bar(10).contains(&snapped.price));
    // The magnet does not reach the second pane.
    rig.with(|b| encode_set_tool(b, id::HORIZONTAL_LINE, false));
    rig.click([153.0, 500.0]);
    assert_eq!(rig.engine.drawings()[3].pane, 1);
    assert_eq!(
        rig.engine.drawings()[3].anchors[0].time_ms,
        rig.engine.drawings()[3].anchors[0].time_ms
    );
}

#[test]
fn shift_keeps_a_line_at_45_degree_steps() {
    let mut rig = Rig::new();
    rig.with(|b| encode_set_tool(b, id::TREND_LINE, false));
    rig.click([150.0, 200.0]);
    let shift = modifier::SHIFT;
    rig.pointer_as(PointerKind::Down, [250.0, 110.0], PointerType::Mouse, shift);
    let d = &rig.engine.drawings()[0];
    // 100 right and 90 up is nearest the 45° line: 95 right and 95 up, at (245, 105).
    let a = d.anchors[1];
    assert_eq!(a.time_ms, T0 + 19 * MINUTE + MINUTE / 2);
    assert!((a.price - (100.0 + 95.0 / 20.0)).abs() < 1e-5);
}

#[test]
fn the_eraser_removes_what_it_touches() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.with(|b| encode_set_tool(b, id::ERASER, false));
    let reply = rig.pointer(PointerKind::Move, [250.0, 150.0]);
    assert_eq!(reply.cursor, Some(Cursor::Pointer));
    rig.click([10.0, 10.0]);
    assert!(rig.engine.get(1).is_some());
    rig.click([250.0, 150.0]);
    assert!(rig.engine.get(1).is_none());
}

#[test]
fn the_zoom_tool_reports_the_range_dragged() {
    let mut rig = Rig::new();
    rig.with(|b| encode_set_tool(b, id::ZOOM, false));
    rig.pointer(PointerKind::Down, [300.0, 100.0]);
    rig.pointer(PointerKind::Move, [200.0, 120.0]);
    let reply = rig.pointer(PointerKind::Up, [200.0, 120.0]);
    assert_eq!(reply.zoom, Some((200.0, 300.0)));
    assert!(reply.consumed);
    assert_eq!(rig.engine.tool(), id::CURSOR);
}

#[test]
fn cursor_tools_change_the_crosshair() {
    let mut rig = Rig::new();
    assert_eq!(rig.engine.crosshair(), Crosshair::Lines);
    rig.with(|b| encode_set_tool(b, id::DOT, true));
    assert_eq!(rig.engine.crosshair(), Crosshair::Dot);
    rig.with(|b| encode_set_tool(b, id::ARROW_CURSOR, true));
    assert_eq!(rig.engine.crosshair(), Crosshair::Hidden);
    // The dot and the arrow still select and move drawings.
    trend(&mut rig, 1);
    rig.click([250.0, 150.0]);
    assert_eq!(rig.engine.selected(), 1);
}

#[test]
fn a_press_away_from_drawings_is_left_to_the_chart() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    assert!(!rig.pointer(PointerKind::Down, [600.0, 300.0]).consumed);
    rig.pointer(PointerKind::Up, [600.0, 300.0]);
    assert!(rig.pointer(PointerKind::Down, [250.0, 150.0]).consumed);
    rig.pointer(PointerKind::Up, [250.0, 150.0]);
    // Hovering: a pointer over the drawing, a grab over a handle of the selected one.
    assert_eq!(
        rig.pointer(PointerKind::Move, [250.0, 150.0]).cursor,
        Some(Cursor::Pointer)
    );
    assert_eq!(
        rig.pointer(PointerKind::Move, [151.0, 201.0]).cursor,
        Some(Cursor::Grab)
    );
    assert_eq!(rig.pointer(PointerKind::Move, [600.0, 300.0]).cursor, None);
}

#[test]
fn touch_reaches_further_than_a_mouse() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    // 8 pixels off the line: too far for a mouse, near enough for a finger.
    let off = [250.0 + 8.0 * 0.447, 150.0 + 8.0 * 0.894];
    rig.click(off);
    assert_eq!(rig.engine.selected(), 0);
    rig.pointer_as(PointerKind::Down, off, PointerType::Touch, 0);
    rig.pointer_as(PointerKind::Up, off, PointerType::Touch, 0);
    assert_eq!(rig.engine.selected(), 1);
}

#[test]
fn reordering_moves_a_drawing_in_paint_order() {
    let mut rig = Rig::new();
    for id in 1..=3 {
        trend(&mut rig, id);
    }
    let order = |rig: &Rig| {
        rig.engine
            .drawings()
            .iter()
            .map(|d| d.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&rig), [1, 2, 3]);
    rig.with(|b| encode_reorder_drawing(b, 1, Reorder::Front));
    assert_eq!(order(&rig), [2, 3, 1]);
    rig.with(|b| encode_reorder_drawing(b, 1, Reorder::Backward));
    assert_eq!(order(&rig), [2, 1, 3]);
    rig.with(|b| encode_reorder_drawing(b, 3, Reorder::Back));
    assert_eq!(order(&rig), [3, 2, 1]);
    rig.with(|b| encode_reorder_drawing(b, 3, Reorder::Forward));
    assert_eq!(order(&rig), [2, 3, 1]);
    // The topmost of drawings on top of each other is hit.
    assert_eq!(
        rig.engine
            .hit_test(&rig.chart, &mut TestMeasure, [250.0, 150.0]),
        Some(1)
    );
    for _ in 0..4 {
        rig.with(encode_undo);
    }
    assert_eq!(order(&rig), [1, 2, 3]);
}

#[test]
fn tool_defaults_apply_to_new_drawings_only() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.with(|b| {
        encode_set_tool_defaults(
            b,
            10,
            &[(PropKey::LineColor, PropertyValue::Color(0xFF00_00FF))],
        )
    });
    trend(&mut rig, 2);
    assert_ne!(rig.engine.get(1).unwrap().style.line_color, 0xFF00_00FF);
    assert_eq!(rig.engine.get(2).unwrap().style.line_color, 0xFF00_00FF);
}

#[test]
fn a_drawing_lives_in_the_pane_it_was_started_in() {
    let mut rig = Rig::new();
    rig.with(|b| encode_set_tool(b, id::TREND_LINE, false));
    rig.click([100.0, 450.0]);
    rig.click([300.0, 500.0]);
    let d = &rig.engine.drawings()[0];
    assert_eq!(d.pane, 1);
    assert!((d.anchors[0].price - (551.0 - 450.0) / 1.5).abs() < 1e-9);
}

#[test]
fn export_answers_with_the_document() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.take_events();
    rig.with(|b| encode_export_drawings(b, 77));
    let events = rig.take_events();
    let [Event::Exported {
        request_id: 77,
        json,
    }] = &events[..]
    else {
        panic!("{events:?}")
    };
    assert!(json.starts_with("{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"trend_line\""));
}

#[test]
fn the_detectors_candidates_become_drawings_as_they_are() {
    let mut rig = Rig::new();
    let mut kinds = std::collections::BTreeSet::new();
    let mut count = 0;
    for name in ["btcusdt_1h.csv", "btcusdt_4h.csv", "btcusdt_1d.csv"] {
        let path = format!(
            "{}/../nxt-patterns/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let bars: Vec<nxt_patterns::Bar> = std::fs::read_to_string(path)
            .expect("fixture")
            .lines()
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let f: Vec<f64> = l.split(',').map(|v| v.trim().parse().unwrap()).collect();
                nxt_patterns::Bar {
                    time: f[0] as i64,
                    open: f[1],
                    high: f[2],
                    low: f[3],
                    close: f[4],
                    volume: f[5],
                }
            })
            .collect();
        for c in nxt_patterns::detect(&bars, 0..bars.len(), nxt_patterns::ALL, 1.0) {
            let tool = nxt_drawings::tools::by_name(c.tool).expect("a tool of the engine");
            let anchors: Vec<Anchor> = c
                .anchors
                .iter()
                .map(|p| Anchor {
                    time_ms: p.time,
                    price: p.price,
                })
                .collect();
            count += 1;
            rig.with(|b| encode_add_drawing(b, &header(count, tool.id), &anchors, &[]));
            kinds.insert(c.tool);
        }
    }
    // A rising channel and a flat range (its edges are levels): zigzags between two parallel
    // lines.
    for slope in [0.05, 0.0] {
        let bars: Vec<nxt_patterns::Bar> = (0..300)
            .map(|i| {
                let phase = (i % 24) as f64;
                let wave = if phase < 12.0 { phase } else { 24.0 - phase } / 12.0 * 10.0;
                let p = 100.0 + slope * i as f64 + wave;
                nxt_patterns::Bar {
                    time: T0 + i * MINUTE,
                    open: p,
                    high: p + 0.4,
                    low: p - 0.4,
                    close: p,
                    volume: 1.0,
                }
            })
            .collect();
        let kinds_wanted = nxt_patterns::CHANNEL | nxt_patterns::LEVEL;
        for c in nxt_patterns::detect(&bars, 0..bars.len(), kinds_wanted, 1.0) {
            let tool = nxt_drawings::tools::by_name(c.tool).expect("a tool of the engine");
            let anchors: Vec<Anchor> = c
                .anchors
                .iter()
                .map(|p| Anchor {
                    time_ms: p.time,
                    price: p.price,
                })
                .collect();
            count += 1;
            rig.with(|b| encode_add_drawing(b, &header(count, tool.id), &anchors, &[]));
            kinds.insert(c.tool);
        }
    }
    assert_eq!(rejected(&mut rig), []);
    assert_eq!(rig.engine.drawings().len(), count as usize);
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [
            "fib_retracement",
            "horizontal_line",
            "parallel_channel",
            "trend_line",
            "triangle_pattern"
        ]
    );
}

#[test]
fn a_new_step_after_undo_drops_what_could_be_redone() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.with(encode_undo);
    assert!(rig.engine.get(1).is_none());
    trend(&mut rig, 2);
    rig.with(encode_redo);
    assert!(
        rig.engine.get(1).is_none(),
        "the undone line does not come back"
    );
    assert!(rig.engine.get(2).is_some());
}

#[test]
fn a_press_that_moves_less_than_the_drag_start_selects_without_moving() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    let before = rig.engine.get(1).unwrap().clone();
    rig.pointer(PointerKind::Down, [250.0, 150.0]);
    rig.pointer(PointerKind::Move, [252.0, 151.5]);
    rig.pointer(PointerKind::Up, [252.0, 151.5]);
    assert_eq!(rig.engine.selected(), 1);
    assert_eq!(rig.engine.get(1).unwrap(), &before);
    // Past the drag start it moves.
    rig.drag([250.0, 150.0], [260.0, 150.0]);
    assert_ne!(rig.engine.get(1).unwrap().anchors, before.anchors);
}

#[test]
fn a_channel_lower_edge_passes_through_its_third_anchor_at_any_time() {
    let mut rig = Rig::new();
    // Upper edge from (150, 200) to (350, 120); the third anchor at bar 20, price 98:
    // (250, 240). The upper edge is at 102 there, so the lower edge is 4 lower:
    // from 96 at bar 10 (150, 280) to 100 at bar 30 (350, 200).
    rig.with(|b| {
        encode_add_drawing(
            b,
            &header(1, id::PARALLEL_CHANNEL),
            &[at(10, 100.0), at(30, 104.0), at(20, 98.0)],
            &[],
        )
    });
    let handles = rig.engine.handles(&rig.chart, 1);
    assert_eq!(handles.len(), 4);
    for (got, want) in handles[2..].iter().zip([[150.0, 280.0], [350.0, 200.0]]) {
        assert!(
            (got[0] - want[0]).abs() < 0.01 && (got[1] - want[1]).abs() < 0.01,
            "{got:?} != {want:?}"
        );
    }
}

// --- UNSELECTABLE, NO_EXPORT and NO_UNDO ---

fn flagged(rig: &mut Rig, id: u32, flags: u32) {
    let h = DrawingHeader {
        flags,
        ..header(id, 10)
    };
    rig.with(|b| encode_add_drawing(b, &h, &[at(10, 100.0), at(30, 105.0)], &[]));
}

#[test]
fn an_unselectable_drawing_is_not_hit_selected_moved_nor_erased_by_pointer_or_key() {
    let mut rig = Rig::new();
    flagged(&mut rig, 1, drawing_flag::UNSELECTABLE);
    let before = rig.engine.get(1).unwrap().clone();
    assert_eq!(
        rig.engine
            .hit_test(&rig.chart, &mut TestMeasure, [250.0, 150.0]),
        None
    );
    // The press passes through to the chart.
    assert!(!rig.pointer(PointerKind::Down, [250.0, 150.0]).consumed);
    rig.pointer(PointerKind::Up, [250.0, 150.0]);
    assert_eq!(rig.engine.selected(), 0);
    assert_eq!(rig.pointer(PointerKind::Move, [250.0, 150.0]).cursor, None);
    rig.drag([250.0, 150.0], [300.0, 200.0]);
    assert_eq!(rig.engine.get(1).unwrap(), &before);
    // Even selected by command, a key does not delete it and its handles are not grabbed.
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::SELECTED, drawing_flag::SELECTED));
    assert_eq!(rig.engine.selected(), 1);
    assert!(!rig.pointer(PointerKind::Down, [151.0, 201.0]).consumed);
    rig.pointer(PointerKind::Up, [151.0, 201.0]);
    rig.with(|b| encode_key(b, Key::Delete, 0));
    assert!(rig.engine.get(1).is_some());
    rig.with(|b| encode_set_tool(b, id::ERASER, false));
    rig.click([250.0, 150.0]);
    assert!(rig.engine.get(1).is_some());
    // Commands still change it.
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::HIDDEN, drawing_flag::HIDDEN));
    assert!(rig.engine.get(1).unwrap().hidden);
    rig.with(|b| encode_set_drawing_flags(b, 1, drawing_flag::UNSELECTABLE, 0));
    assert_eq!(
        rig.engine.get(1).unwrap().header(false).flags & drawing_flag::UNSELECTABLE,
        0
    );
    rig.with(|b| encode_remove_drawing(b, 1));
    assert!(rig.engine.get(1).is_none());
}

#[test]
fn an_unselectable_drawing_lets_the_press_reach_the_drawing_under_it() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    flagged(&mut rig, 2, drawing_flag::UNSELECTABLE);
    assert_eq!(
        rig.engine
            .hit_test(&rig.chart, &mut TestMeasure, [250.0, 150.0]),
        Some(1)
    );
    rig.click([250.0, 150.0]);
    assert_eq!(rig.engine.selected(), 1);
}

#[test]
fn a_drawing_without_export_is_left_out_of_the_document() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    flagged(&mut rig, 2, drawing_flag::NO_EXPORT);
    rig.take_events();
    rig.with(|b| encode_export_drawings(b, 5));
    let events = rig.take_events();
    let [Event::Exported { json, .. }] = &events[..] else {
        panic!("{events:?}")
    };
    assert!(json.contains("\"id\":1,"));
    assert!(!json.contains("\"id\":2,"));
}

#[test]
fn a_drawing_without_undo_is_never_a_step_nor_touched_by_one() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    flagged(&mut rig, 2, drawing_flag::NO_UNDO);
    assert_eq!(rig.engine.history().len(), 1);
    // A change by command is no step either.
    rig.with(|b| encode_set_drawing_flags(b, 2, drawing_flag::LOCKED, drawing_flag::LOCKED));
    assert_eq!(rig.engine.history().len(), 1);
    // Undoing the step recorded before it was added leaves it alone.
    rig.with(|b| encode_key(b, Key::Undo, 0));
    assert!(rig.engine.get(1).is_none());
    assert!(rig.engine.get(2).unwrap().locked);
    rig.with(|b| encode_key(b, Key::Redo, 0));
    assert!(rig.engine.get(1).is_some());
    assert!(rig.engine.get(2).is_some());
    // Removing it is no step; removing everything records only the others.
    rig.with(|b| encode_remove_drawing(b, ALL_DRAWINGS));
    assert_eq!(rig.engine.history().len(), 2);
    assert!(rig.engine.get(2).is_none());
    rig.with(|b| encode_key(b, Key::Undo, 0));
    assert!(rig.engine.get(1).is_some());
    assert!(rig.engine.get(2).is_none());
}

#[test]
fn undo_does_not_collide_with_an_id_a_drawing_without_undo_took() {
    let mut rig = Rig::new();
    trend(&mut rig, 1);
    rig.with(|b| encode_remove_drawing(b, 1));
    flagged(&mut rig, 1, drawing_flag::NO_UNDO);
    // Undo of the removal would create id 1 again: it does not.
    rig.with(|b| encode_key(b, Key::Undo, 0));
    let count = rig.engine.drawings().iter().filter(|d| d.id == 1).count();
    assert_eq!(count, 1);
    assert!(rig.engine.get(1).unwrap().header(false).flags & drawing_flag::NO_UNDO != 0);
}

#[test]
fn the_new_flags_travel_in_the_events_and_the_document() {
    let mut rig = Rig::new();
    let flags = drawing_flag::UNSELECTABLE | drawing_flag::NO_UNDO;
    flagged(&mut rig, 1, flags);
    let events = rig.take_events();
    assert!(events.iter().any(|e| matches!(
        e,
        Event::DrawingCreated(r) if r.header.flags == flags
    )));
    rig.with(|b| encode_export_drawings(b, 1));
    let events = rig.take_events();
    let [Event::Exported { json, .. }] = &events[..] else {
        panic!("{events:?}")
    };
    assert!(json.contains("\"selectable\":false"));
    assert!(json.contains("\"excludeFromUndo\":true"));
    let mut other = Rig::new();
    other.with(|b| encode_import_drawings(b, true, json));
    let d = other.engine.get(1).unwrap();
    assert_eq!(d.header(false).flags, flags);
    // Left out when not set.
    let mut plain = Rig::new();
    trend(&mut plain, 1);
    plain.take_events();
    plain.with(|b| encode_export_drawings(b, 1));
    let events = plain.take_events();
    let [Event::Exported { json, .. }] = &events[..] else {
        panic!()
    };
    assert!(!json.contains("selectable") && !json.contains("excludeFromUndo"));
}

// --- text on lines and boxes, rectangle extension, trend line prices ---

use nxt_drawings::geom::Piece;
use nxt_drawings::Chart as _;

/// Text pieces `(text, at, align, baseline)` of drawing `id`, after painting.
fn texts(rig: &mut Rig, id: u32) -> Vec<(String, [f32; 2], Align, Baseline, f32)> {
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [0.0, 0.0]);
    let (g, pieces) = rig.engine.geometry(id).expect("drawing has geometry");
    pieces
        .filter_map(|i| match &g.pieces[i] {
            Piece::Text {
                at,
                text,
                align,
                baseline,
                size,
                ..
            } => Some((
                g.text[text.start as usize..text.end as usize].to_owned(),
                *at,
                *align,
                *baseline,
                *size,
            )),
            _ => None,
        })
        .collect()
}

fn add_with(
    rig: &mut Rig,
    id: u32,
    tool: u32,
    anchors: &[Anchor],
    props: &[(PropKey, PropertyValue)],
) {
    rig.with(|b| encode_add_drawing(b, &header(id, tool), anchors, props));
}

#[test]
fn lines_and_boxes_draw_their_text_and_empty_text_draws_nothing() {
    let mut rig = Rig::new();
    let plot = rig.chart.plot(0).unwrap();
    let text = (PropKey::Text, PropertyValue::Text("Hi"));
    // Horizontal line: above the line, at the right of the plot by default.
    add_with(&mut rig, 1, 13, &[at(10, 100.0)], &[text]);
    let y = rig.chart.y(0, 100.0);
    let t = texts(&mut rig, 1);
    let hit = t.iter().find(|t| t.0 == "Hi").expect("text");
    assert_eq!(hit.2, Align::Right);
    assert_eq!(hit.1[0], plot.x1 - 4.0 - 2.0);
    assert!(hit.1[1] < y);
    // Left and center.
    for (align, expect) in [(0i64, Align::Left), (1, Align::Center)] {
        add_with(
            &mut rig,
            10 + align as u32,
            13,
            &[at(10, 100.0)],
            &[text, (PropKey::TextAlign, PropertyValue::Integer(align))],
        );
        let t = texts(&mut rig, 10 + align as u32);
        assert_eq!(t.iter().find(|t| t.0 == "Hi").unwrap().2, expect);
    }
    // No text, no text piece: only the price box.
    add_with(&mut rig, 2, 13, &[at(10, 100.0)], &[]);
    let only: Vec<String> = texts(&mut rig, 2).into_iter().map(|t| t.0).collect();
    assert_eq!(only, ["100.00"]);
    // Vertical line: beside the line, near the top.
    add_with(
        &mut rig,
        3,
        15,
        &[at(20, 100.0)],
        &[text, (PropKey::TextAlign, PropertyValue::Integer(0))],
    );
    let x = rig.chart.x(T0 + 20 * MINUTE);
    let t = texts(&mut rig, 3);
    assert_eq!(t.len(), 1);
    assert!(t[0].1[0] > x && t[0].1[1] < plot.y0 + 30.0);
    // Trend line: above the middle of the segment, in the line's color by default.
    add_with(&mut rig, 4, 10, &[at(10, 100.0), at(30, 100.0)], &[text]);
    let t = texts(&mut rig, 4);
    let mid = (rig.chart.x(T0 + 10 * MINUTE) + rig.chart.x(T0 + 30 * MINUTE)) / 2.0;
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].1[0], mid);
    assert!(t[0].1[1] < rig.chart.y(0, 100.0));
    assert_eq!(t[0].4, 12.0);
    // Rectangle: inside, at the top.
    add_with(
        &mut rig,
        5,
        30,
        &[at(10, 105.0), at(30, 95.0)],
        &[text, (PropKey::TextAlign, PropertyValue::Integer(0))],
    );
    let t = texts(&mut rig, 5);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].2, Align::Left);
    assert!(t[0].1[0] > rig.chart.x(T0 + 10 * MINUTE));
    assert!(t[0].1[1] > rig.chart.y(0, 105.0) && t[0].1[1] < rig.chart.y(0, 95.0));
}

#[test]
fn a_rectangle_extends_to_the_edges_of_the_plot() {
    let mut rig = Rig::new();
    let plot = rig.chart.plot(0).unwrap();
    add_with(
        &mut rig,
        1,
        30,
        &[at(10, 105.0), at(30, 95.0)],
        &[
            (PropKey::ExtendLeft, PropertyValue::Boolean(true)),
            (PropKey::ExtendRight, PropertyValue::Boolean(true)),
        ],
    );
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [0.0, 0.0]);
    let (g, pieces) = rig.engine.geometry(1).unwrap();
    let pts: Vec<[f32; 2]> = pieces
        .filter_map(|i| match &g.pieces[i] {
            Piece::Path { points, .. } => {
                Some(g.points[points.start as usize..points.end as usize].to_vec())
            }
            _ => None,
        })
        .flatten()
        .collect();
    assert!(pts.iter().any(|p| p[0] == plot.x0));
    assert!(pts.iter().any(|p| p[0] == plot.x1));
    // A body hit far from the anchors, inside the box.
    assert_eq!(
        rig.engine.hit_test(
            &rig.chart,
            &mut TestMeasure,
            [plot.x0, rig.chart.y(0, 105.0)]
        ),
        Some(1)
    );
}

#[test]
fn a_trend_line_shows_the_prices_of_both_ends_on_request() {
    let mut rig = Rig::new();
    add_with(&mut rig, 1, 10, &[at(10, 100.0), at(30, 105.0)], &[]);
    assert!(texts(&mut rig, 1).is_empty(), "off by default");
    add_with(
        &mut rig,
        2,
        10,
        &[at(10, 100.0), at(30, 105.0)],
        &[(PropKey::ShowPrice, PropertyValue::Boolean(true))],
    );
    let t = texts(&mut rig, 2);
    let prices: Vec<&str> = t.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(prices, ["100.00", "105.00"]);
}

#[test]
fn the_text_of_a_line_follows_its_line_color_unless_given_one() {
    let mut rig = Rig::new();
    let red = (PropKey::LineColor, PropertyValue::Color(0xFF00_00FF));
    add_with(&mut rig, 1, 13, &[at(10, 100.0)], &[red]);
    rig.take_events();
    rig.with(|b| encode_export_drawings(b, 1));
    let events = rig.take_events();
    let [Event::Exported { json, .. }] = &events[..] else {
        panic!()
    };
    assert!(json.contains("\"text_color\":\"#ff0000ff\""), "{json}");
}
