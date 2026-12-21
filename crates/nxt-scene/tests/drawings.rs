//! Drawings on the chart: where they are painted, which layer repaints when, and how the
//! pointer and the keys reach them. Everything is read back from the frames and the
//! events, as a host sees them.

mod common;

use common::chart::{indicator, remove_pane, scale_mode};
use common::{draw, mouse, mouse_drag, mouse_move, touch, walk, wheel, Host, HOUR};
use nxt_protocol::{
    drawing_flag, Anchor, Cursor, Event, Key, Magnet, PointerKind, RejectCode, ScaleMode, Side,
    DEFAULT_PANE,
};

const TREND_LINE: u32 = 10;
const HORIZONTAL_LINE: u32 = 13;
const RECTANGLE: u32 = 30;
const ZOOM: u32 = 4;
const DOT: u32 = 1;

/// The handles: white circles.
const HANDLE_FILL: u32 = 0xFFFF_FFFF;

fn bars() -> Vec<nxt_protocol::Bar> {
    walk(60, 7, 10_000, 100, HOUR)
}

fn chart() -> Host {
    Host::with(800.0, 400.0, 1.0, &bars(), HOUR)
}

fn at(index: usize, price: f64) -> Anchor {
    Anchor {
        time_ms: bars()[index].time_ms,
        price,
    }
}

/// The created, changed and removed drawings of the last frame, in order.
fn drawing_events(host: &Host) -> Vec<Event> {
    host.events
        .iter()
        .filter(|event| {
            !matches!(
                event,
                Event::MeasureText { .. }
                    | Event::Cursor { .. }
                    | Event::RangeChanged { .. }
                    | Event::Crosshair { .. }
            )
        })
        .cloned()
        .collect()
}

/// The height of the horizontal line in the drawings layer: its stroke's first point.
fn line_y(host: &Host, layer: usize) -> f32 {
    let paths = host.paths(layer);
    let (_, _, points) = paths
        .iter()
        .find(|(fill, stroke, _)| *fill & 0xFF == 0 && *stroke != 0)
        .expect("a line");
    points[0][1]
}

/// The bodies of the candles, to see whether the chart moved.
fn candles(host: &Host) -> Vec<f32> {
    host.candles()
        .iter()
        .map(|candle| candle.wick[0] + candle.wick[2] / 2.0)
        .collect()
}

#[test]
fn a_drawing_made_by_code_is_painted_on_the_drawings_layer_only() {
    let mut host = chart();
    host.run(&draw::add(1, HORIZONTAL_LINE, 0, 0, &[at(30, 98.0)], &[]));
    assert_eq!(host.repainted, [false, true, true]);
    // The line and its price label on the axis.
    assert_eq!(host.paths(1).len(), 2);
    assert!(host.paths(0).is_empty() && host.paths(2).is_empty());
    let created = drawing_events(&host);
    assert!(matches!(&created[..], [Event::DrawingCreated(record)] if record.header.id == 1));
    // The line is at the price's height: a crosshair there shows 98.00.
    let y = line_y(&host, 1);
    let crosshair = host.hover(300.0, y).expect("a crosshair");
    assert_eq!(crosshair.price, "98.00");
    // Nothing changed: no layer repaints.
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);
}

#[test]
fn a_tool_places_a_drawing_and_the_chart_does_not_pan() {
    let mut host = chart();
    let before = candles(&host);
    host.run(&draw::tool(TREND_LINE, false));
    assert!(matches!(
        drawing_events(&host)[..],
        [Event::ToolChanged {
            tool: TREND_LINE,
            stays: false
        }]
    ));
    let mut commands = mouse(PointerKind::Down, 200.0, 150.0);
    commands.extend(mouse(PointerKind::Up, 200.0, 150.0));
    commands.extend(mouse_move(300.0, 200.0));
    host.run(&commands);
    // Placing: the line follows the pointer on the overlay.
    assert_eq!(host.paths(1).len(), 0);
    assert!(!host.paths(2).is_empty());
    let mut commands = mouse_move(400.0, 250.0);
    commands.extend(mouse(PointerKind::Down, 400.0, 250.0));
    commands.extend(mouse(PointerKind::Up, 400.0, 250.0));
    host.run(&commands);
    let events = drawing_events(&host);
    let created = events
        .iter()
        .find_map(|event| match event {
            Event::DrawingCreated(record) => Some(record.clone()),
            _ => None,
        })
        .expect("a drawing");
    assert_eq!(created.header.tool, TREND_LINE);
    assert_eq!(created.anchors.len(), 2);
    assert!(events.contains(&Event::SelectionChanged {
        id: created.header.id
    }));
    // The tool is put down after one drawing.
    assert!(events.contains(&Event::ToolChanged {
        tool: 0,
        stays: false
    }));
    assert_eq!(candles(&host), before, "the chart did not pan");
    assert_eq!(host.paths(1).len(), 1);
}

#[test]
fn a_press_away_from_every_drawing_still_pans_the_chart() {
    let mut host = chart();
    host.run(&draw::add(1, HORIZONTAL_LINE, 0, 0, &[at(30, 98.0)], &[]));
    let y = line_y(&host, 1);
    let before = candles(&host);
    host.run(&mouse_drag((300.0, y + 60.0), (200.0, y + 60.0), 4));
    assert_ne!(candles(&host), before);
    assert!(!drawing_events(&host)
        .iter()
        .any(|event| matches!(event, Event::DrawingChanged(_))));
}

#[test]
fn dragging_a_drawing_repaints_only_the_overlay_until_it_is_let_go() {
    let mut host = chart();
    host.run(&draw::add(1, HORIZONTAL_LINE, 0, 0, &[at(30, 98.0)], &[]));
    let y = line_y(&host, 1);
    let before = candles(&host);
    // The press selects it: its handle shows on the overlay.
    host.run(&mouse(PointerKind::Down, 300.0, y));
    assert_eq!(host.repainted, [false, false, true]);
    // The first move takes it off the drawings layer onto the overlay; the moves after
    // that repaint the overlay alone.
    for step in 1..=5 {
        host.run(&mouse(PointerKind::Move, 300.0, y + 8.0 * step as f32));
        let drawings = step == 1;
        assert_eq!(host.repainted, [false, drawings, true], "step {step}");
        assert!(host.paths(1).is_empty());
        assert!((line_y(&host, 2) - (y + 8.0 * step as f32)).abs() < 0.01);
    }
    host.run(&mouse(PointerKind::Up, 300.0, y + 40.0));
    assert_eq!(host.repainted, [false, true, true]);
    assert!((line_y(&host, 1) - (y + 40.0)).abs() < 0.01);
    let changed: Vec<_> = drawing_events(&host)
        .into_iter()
        .filter_map(|event| match event {
            Event::DrawingChanged(record) => Some(record),
            _ => None,
        })
        .collect();
    assert_eq!(changed.len(), 1, "one change for the whole drag");
    assert!(changed[0].anchors[0].price < 98.0);
    assert_eq!(candles(&host), before, "the chart did not pan");
}

#[test]
fn a_selected_drawing_shows_its_handles_on_the_overlay_and_the_keys_act_on_it() {
    let mut host = chart();
    host.run(&draw::add(
        1,
        RECTANGLE,
        0,
        0,
        &[at(20, 99.0), at(40, 96.0)],
        &[],
    ));
    let handles = |host: &Host| {
        host.paths(2)
            .iter()
            .filter(|(fill, _, _)| *fill == HANDLE_FILL)
            .count()
    };
    assert_eq!(handles(&host), 0);
    // A click on its edge selects it.
    let top = host.paths(1)[0]
        .2
        .iter()
        .map(|p| p[1])
        .fold(f32::MAX, f32::min);
    let left = host.paths(1)[0]
        .2
        .iter()
        .map(|p| p[0])
        .fold(f32::MAX, f32::min);
    let mut click = mouse(PointerKind::Down, left + 40.0, top);
    click.extend(mouse(PointerKind::Up, left + 40.0, top));
    host.run(&click);
    assert!(drawing_events(&host).contains(&Event::SelectionChanged { id: 1 }));
    assert_eq!(handles(&host), 8);
    // Escape lets go of it.
    host.run(&draw::key(Key::Escape));
    assert!(drawing_events(&host).contains(&Event::SelectionChanged { id: 0 }));
    assert_eq!(handles(&host), 0);
    // Delete removes the selected drawing; undo brings it back, redo removes it again.
    host.run(&click);
    host.run(&draw::key(Key::Delete));
    assert!(drawing_events(&host).contains(&Event::DrawingRemoved { id: 1 }));
    assert!(host.paths(1).is_empty() && handles(&host) == 0);
    host.run(&draw::undo());
    assert!(matches!(&drawing_events(&host)[..], [Event::DrawingCreated(r)] if r.header.id == 1));
    assert_eq!(host.paths(1).len(), 1);
    host.run(&draw::redo());
    assert_eq!(drawing_events(&host), [Event::DrawingRemoved { id: 1 }]);
    // Nothing is selected: Delete does nothing.
    host.run(&draw::undo());
    host.run(&draw::key(Key::Delete));
    assert!(drawing_events(&host).is_empty());
}

#[test]
fn a_finger_reaches_further_than_a_mouse() {
    let mut host = chart();
    host.run(&draw::add(1, HORIZONTAL_LINE, 0, 0, &[at(30, 98.0)], &[]));
    let y = line_y(&host, 1);
    // Nine pixels away: a mouse misses, so the press pans the chart.
    let mut click = mouse(PointerKind::Down, 300.0, y + 9.0);
    click.extend(mouse(PointerKind::Up, 300.0, y + 9.0));
    host.run(&click);
    assert!(drawing_events(&host).is_empty());
    // A finger hits.
    let mut tap = touch(PointerKind::Down, 7, 300.0, y + 9.0);
    tap.extend(touch(PointerKind::Up, 7, 300.0, y + 9.0));
    host.run(&tap);
    assert!(drawing_events(&host).contains(&Event::SelectionChanged { id: 1 }));
}

/// The last-price tag's middle, on the axis.
fn tag_y(host: &Host) -> f32 {
    let (rect, _, _) = host.last_tag().expect("a last-price tag");
    rect[1] + rect[3] / 2.0
}

#[test]
fn a_line_at_the_last_price_meets_the_tag_in_every_scale_mode() {
    let last = *bars().last().unwrap();
    for mode in [
        ScaleMode::Normal,
        ScaleMode::Log,
        ScaleMode::Percent,
        ScaleMode::Indexed,
    ] {
        let mut host = chart();
        host.run(&scale_mode(0, Side::Right, mode));
        host.run(&draw::add(
            1,
            HORIZONTAL_LINE,
            0,
            0,
            &[at(59, last.close)],
            &[],
        ));
        let (line, tag) = (line_y(&host, 1), tag_y(&host));
        assert!(
            (line - tag).abs() <= 1.0,
            "{mode:?}: line {line}, tag {tag}"
        );
    }
}

#[test]
fn a_drawing_in_a_pane_stays_in_it_and_goes_with_it() {
    let mut host = Host::with(800.0, 500.0, 1.0, &bars(), HOUR);
    host.run(&indicator(1, 14, DEFAULT_PANE, &[]));
    host.run(&draw::add(2, HORIZONTAL_LINE, 1, 0, &[at(30, 50.0)], &[]));
    let y = line_y(&host, 1);
    // The pane's clip is set before the line.
    let clip = host.layers[1]
        .iter()
        .find_map(|op| match op {
            nxt_protocol::DrawOp::ClipSet { y, height, .. } => Some((*y, *height)),
            _ => None,
        })
        .expect("a clip");
    assert!(
        clip.0 > 300.0 && y > clip.0 && y < clip.0 + clip.1,
        "{clip:?} {y}"
    );
    // A crosshair at the line's height in that pane reads 50.
    let crosshair = host.hover(300.0, y).expect("a crosshair");
    assert_eq!(crosshair.price, "50.00");
    // A drawing in a pane that does not exist is refused.
    host.run(&draw::add(3, HORIZONTAL_LINE, 9, 0, &[at(30, 50.0)], &[]));
    assert!(matches!(
        drawing_events(&host)[..],
        [Event::DrawingRejected { id: 3, .. }]
    ));
    // When the pane goes, its drawings are no longer painted.
    host.run(&remove_pane(1));
    assert!(host.paths(1).is_empty());
}

#[test]
fn the_dot_tool_shows_a_dot_instead_of_the_crosshair_lines() {
    let mut host = chart();
    host.run(&draw::tool(DOT, true));
    host.hover(300.0, 150.0);
    assert!(host.crosshair().is_none());
    assert!(host
        .paths(2)
        .iter()
        .any(|(_, _, points)| points.iter().all(|p| (p[0] - 300.0).abs() < 4.0)));
    assert_eq!(host.cursor, Cursor::None);
    host.run(&draw::key(Key::Escape));
    assert!(host.hover(310.0, 150.0).is_some());
    assert_eq!(host.cursor, Cursor::Crosshair);
}

#[test]
fn the_zoom_tool_shows_the_bars_between_the_ends_of_its_drag() {
    let mut host = chart();
    let before = candles(&host);
    host.run(&draw::tool(ZOOM, false));
    host.run(&mouse_drag((200.0, 150.0), (400.0, 150.0), 4));
    let after = candles(&host);
    assert_ne!(after, before);
    // The bars that were between 200 and 400 now fill the plot.
    let inside = before
        .iter()
        .filter(|x| **x >= 200.0 && **x <= 400.0)
        .count();
    let shown = after.iter().filter(|x| **x >= 0.0 && **x <= 742.0).count();
    assert!(shown.abs_diff(inside) <= 1, "{inside} bars, {shown} shown");
}

#[test]
fn the_wheel_zooms_while_a_tool_is_held() {
    let mut host = chart();
    host.run(&draw::tool(TREND_LINE, true));
    let before = candles(&host);
    host.run(&wheel(400.0, 150.0, 0.0, -100.0, 0));
    assert_ne!(candles(&host), before);
}

#[test]
fn the_strong_magnet_puts_an_anchor_on_the_nearest_price_of_a_bar() {
    let mut host = chart();
    host.run(&draw::magnet(Magnet::Strong));
    host.run(&draw::tool(HORIZONTAL_LINE, false));
    let x = candles(&host)[30];
    let mut click = mouse(PointerKind::Down, x, 100.0);
    click.extend(mouse(PointerKind::Up, x, 100.0));
    host.run(&click);
    let price = drawing_events(&host)
        .iter()
        .find_map(|event| match event {
            Event::DrawingCreated(record) => Some(record.anchors[0].price),
            _ => None,
        })
        .expect("a drawing");
    let bar = bars()
        .into_iter()
        .find(|bar| [bar.open, bar.high, bar.low, bar.close].contains(&price));
    assert!(bar.is_some(), "{price} is a price of a bar");
}

#[test]
fn drawings_are_exported_and_imported_through_commands() {
    let mut host = chart();
    host.run(&draw::add(
        1,
        RECTANGLE,
        0,
        drawing_flag::SELECTED,
        &[at(20, 99.0), at(40, 96.0)],
        &[],
    ));
    host.run(&draw::export(77));
    let json = host
        .events
        .iter()
        .find_map(|event| match event {
            Event::Exported {
                request_id: 77,
                json,
            } => Some(json.clone()),
            _ => None,
        })
        .expect("an export");
    assert!(json.starts_with("{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"rectangle\""));
    let mut other = chart();
    other.run(&draw::import(true, &json));
    assert_eq!(other.paths(1), host.paths(1));
}

#[test]
fn clone_copies_one_bar_to_the_right_at_the_same_prices() {
    let mut host = chart();
    let last = bars().len() - 1;
    host.run(&draw::add(
        1,
        TREND_LINE,
        0,
        drawing_flag::SELECTED | drawing_flag::LOCKED,
        &[at(20, 99.0), at(last, 96.0)],
        &[],
    ));
    host.run(&draw::key(Key::Clone));
    let created: Vec<_> = drawing_events(&host)
        .into_iter()
        .filter_map(|e| match e {
            Event::DrawingCreated(r) => Some(r),
            _ => None,
        })
        .collect();
    assert_eq!(created.len(), 1);
    let copy = &created[0];
    // After the last bar the next bar's time comes from the interval.
    let beyond = Anchor {
        time_ms: bars()[last].time_ms + HOUR,
        price: 96.0,
    };
    assert_eq!(copy.anchors, [at(21, 99.0), beyond]);
    assert_eq!(copy.header.flags & drawing_flag::LOCKED, 0);
    assert!(drawing_events(&host).contains(&Event::SelectionChanged { id: copy.header.id }));
}

#[test]
fn an_imported_drawing_in_a_pane_the_chart_does_not_have_fails_the_document() {
    let json = concat!(
        "{\"version\":1,\"drawings\":[",
        "{\"id\":1,\"tool\":\"horizontal_line\",\"pane\":0,\"z\":0,\"locked\":false,",
        "\"hidden\":false,\"anchors\":[{\"time\":1797800000000,\"price\":100}]},",
        "{\"id\":2,\"tool\":\"horizontal_line\",\"pane\":9,\"z\":1,\"locked\":false,",
        "\"hidden\":false,\"anchors\":[{\"time\":1797800000000,\"price\":50}]}]}"
    );
    let mut host = chart();
    host.run(&draw::import(false, json));
    assert_eq!(
        drawing_events(&host),
        [Event::DrawingRejected {
            id: 0,
            code: RejectCode::BadJson
        }]
    );
    // With the pane added first, both drawings come in.
    host.run(&common::chart::add_pane(9, 1.0));
    host.run(&draw::import(false, json));
    let created = drawing_events(&host)
        .iter()
        .filter(|e| matches!(e, Event::DrawingCreated(_)))
        .count();
    assert_eq!(created, 2);
}

const VERTICAL_LINE: u32 = 15;

/// The x of the vertical line in a layer: the first path whose two ends share an x.
fn vertical_x(host: &Host, layer: usize) -> f32 {
    host.paths(layer)
        .iter()
        .find_map(|(_, _, points)| {
            (points.len() == 2 && points[0][0] == points[1][0]).then_some(points[0][0])
        })
        .expect("a vertical line")
}

#[test]
fn a_press_on_an_axis_with_a_tool_armed_places_nothing() {
    let mut host = chart();
    let [x, y, width, _] = host.plot().expect("a plot");
    host.run(&draw::tool(TREND_LINE, false));
    let axis = x + width + 20.0;
    let mut commands = mouse(PointerKind::Down, axis, y + 100.0);
    commands.extend(mouse(PointerKind::Up, axis, y + 100.0));
    commands.extend(mouse_move(x + 200.0, y + 150.0));
    host.run(&commands);
    assert!(host.paths(2).is_empty(), "no line is being placed");
    assert!(!drawing_events(&host)
        .iter()
        .any(|event| matches!(event, Event::DrawingCreated(_))));
}

#[test]
fn a_drawing_dragged_over_the_axis_keeps_following_the_pointer() {
    let mut host = chart();
    let [x, _, width, _] = host.plot().expect("a plot");
    host.run(&draw::add(1, HORIZONTAL_LINE, 0, 0, &[at(30, 98.0)], &[]));
    let y = line_y(&host, 1);
    let before = candles(&host);
    host.run(&mouse(PointerKind::Down, 300.0, y));
    host.run(&mouse(PointerKind::Move, 300.0, y + 10.0));
    let mut commands = mouse(PointerKind::Move, x + width + 20.0, y + 40.0);
    commands.extend(mouse(PointerKind::Up, x + width + 20.0, y + 40.0));
    host.run(&commands);
    assert!((line_y(&host, 1) - (y + 40.0)).abs() < 0.01);
    assert!(drawing_events(&host)
        .iter()
        .any(|event| matches!(event, Event::DrawingChanged(record) if record.header.id == 1)));
    assert_eq!(candles(&host), before, "the chart did not pan");
}

#[test]
fn a_press_in_the_same_buffer_as_a_pan_sees_the_drawing_where_the_pan_put_it() {
    let mut host = chart();
    host.run(&draw::add(1, VERTICAL_LINE, 0, 0, &[at(30, 98.0)], &[]));
    let old = vertical_x(&host, 1);
    // A pan and a press where the line was, in one buffer: the line has moved away, so
    // the press misses it.
    let mut commands = wheel(400.0, 200.0, 120.0, 0.0, 0);
    commands.extend(mouse(PointerKind::Down, old, 150.0));
    commands.extend(mouse(PointerKind::Up, old, 150.0));
    host.run(&commands);
    let new = vertical_x(&host, 1);
    assert!(
        (new - old).abs() > 10.0,
        "the pan moved the line: {old} → {new}"
    );
    assert!(!drawing_events(&host)
        .iter()
        .any(|event| matches!(event, Event::SelectionChanged { id: 1 })));
    // And a press where it is now selects it.
    let mut commands = mouse(PointerKind::Down, new, 150.0);
    commands.extend(mouse(PointerKind::Up, new, 150.0));
    host.run(&commands);
    assert!(drawing_events(&host).contains(&Event::SelectionChanged { id: 1 }));
}

#[test]
fn putting_the_cursor_tool_down_cancels_a_drawing_being_placed() {
    let mut host = chart();
    host.run(&draw::tool(TREND_LINE, false));
    let mut commands = mouse(PointerKind::Down, 200.0, 150.0);
    commands.extend(mouse(PointerKind::Up, 200.0, 150.0));
    commands.extend(mouse_move(300.0, 200.0));
    host.run(&commands);
    assert!(!host.paths(2).is_empty(), "the line follows the pointer");
    // The pointer leaves for the tool bar, where the cursor tool is picked.
    host.run(&mouse(PointerKind::Leave, 300.0, 200.0));
    host.run(&draw::tool(0, false));
    assert!(host.paths(2).is_empty(), "the half-drawn line is gone");
    let mut commands = mouse_move(400.0, 250.0);
    commands.extend(mouse(PointerKind::Down, 400.0, 250.0));
    commands.extend(mouse(PointerKind::Up, 400.0, 250.0));
    host.run(&commands);
    assert!(!drawing_events(&host)
        .iter()
        .any(|event| matches!(event, Event::DrawingCreated(_))));
}

#[test]
fn the_first_click_on_a_fresh_chart_places_the_first_point() {
    // The tool is set before the first frame and the pointer comes straight down, with no
    // move before it, as on a page that was just loaded.
    let mut host = Host::new();
    let mut commands = common::resize(800.0, 400.0, 1.0);
    commands.extend(common::set_bars(&bars(), 2, HOUR));
    commands.extend(draw::tool(TREND_LINE, false));
    host.run(&commands);
    // The pointer went over the chart and out to a tool bar before it came back to click.
    host.run(&mouse_move(600.0, 300.0));
    host.run(&mouse(PointerKind::Leave, 600.0, 300.0));
    let mut commands = mouse(PointerKind::Down, 200.0, 150.0);
    commands.extend(mouse(PointerKind::Up, 200.0, 150.0));
    commands.extend(mouse_move(300.0, 200.0));
    host.run(&commands);
    assert!(!host.paths(2).is_empty(), "the line follows the pointer");
    let mut commands = mouse(PointerKind::Down, 400.0, 250.0);
    commands.extend(mouse(PointerKind::Up, 400.0, 250.0));
    host.run(&commands);
    assert!(drawing_events(&host)
        .iter()
        .any(|event| matches!(event, Event::DrawingCreated(_))));
}
