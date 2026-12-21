//! The signal overlay through the whole engine: commands in, drawings in the drawings
//! layer, clicks out. Everything is read back from the frames and the events, as a host
//! sees them.

mod common;

use common::{draw, mouse, mouse_move, set_interval, walk, Host, MINUTE};
use nxt_protocol::{
    encode_clear_signals, encode_set_signal_map_panes, encode_set_signals, Anchor, AnchorRef,
    Direction, DirectionFilter, Event, IntervalUnit, PointerKind, PropKey, PropertyValue,
    RejectCode, SignalScope, SignalSpec, TemplateSpec, PRESET_LEVELS,
};

const TREND_LINE: u32 = 10;
const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0x00FF_00FF;
/// Bar 45 of five-minute bars lies on the 15-minute grid too.
const SIGNAL_BAR: usize = 45;
const OFFSET: i32 = 6;

fn bars() -> Vec<nxt_protocol::Bar> {
    walk(120, 7, 10_000, 100, 5 * MINUTE)
}

fn chart() -> Host {
    Host::with(800.0, 400.0, 1.0, &bars(), 5 * MINUTE)
}

fn price() -> f64 {
    bars()[SIGNAL_BAR].close
}

fn anchor(price: f64) -> Anchor {
    Anchor {
        time_ms: bars()[SIGNAL_BAR].time_ms,
        price,
    }
}

fn r(offset: i32) -> AnchorRef {
    AnchorRef {
        time_point: 0,
        price_source: 0,
        offset,
    }
}

/// The map of [`map`], with the template in `pane`.
fn map_in(pane: u32) -> Vec<u8> {
    let anchors = [r(0), r(OFFSET)];
    let red = [(PropKey::LineColor, PropertyValue::Color(RED))];
    let mut out = Vec::new();
    encode_set_signal_map_panes(
        &mut out,
        "equal_legs",
        &[(
            TemplateSpec {
                tool: TREND_LINE,
                flags: 0,
                direction: DirectionFilter::Any,
                anchors: &anchors,
                properties: &red,
            },
            pane,
        )],
    );
    out
}

/// A map that draws a red horizontal line from the signal's point, `OFFSET` intervals long.
fn map() -> Vec<u8> {
    let anchors = [r(0), r(OFFSET)];
    let red = [(PropKey::LineColor, PropertyValue::Color(RED))];
    let mut out = Vec::new();
    nxt_protocol::encode_set_signal_map(
        &mut out,
        "equal_legs",
        &[TemplateSpec {
            tool: TREND_LINE,
            flags: 0,
            direction: DirectionFilter::Any,
            anchors: &anchors,
            properties: &red,
        }],
    );
    out
}

fn signals(ids: &[u32]) -> Vec<u8> {
    let points = [anchor(price())];
    let specs: Vec<SignalSpec<'_>> = ids
        .iter()
        .map(|&id| SignalSpec {
            id,
            kind: "equal_legs",
            direction: Direction::Long,
            points: &points,
            entry: None,
            stop: None,
            targets: &[],
            label: "",
        })
        .collect();
    let mut out = Vec::new();
    encode_set_signals(&mut out, false, &specs);
    out
}

/// The points of the first path of `layer` stroked in `color`.
fn stroked(host: &Host, layer: usize, color: u32) -> Option<Vec<[f32; 2]>> {
    host.paths(layer)
        .into_iter()
        .find(|(_, stroke, _)| *stroke == color)
        .map(|(_, _, points)| points)
}

fn clicked(host: &Host) -> Vec<u32> {
    host.events
        .iter()
        .filter_map(|event| match event {
            Event::SignalClicked { id } => Some(*id),
            _ => None,
        })
        .collect()
}

fn rejected(host: &Host) -> Vec<(u32, RejectCode)> {
    host.events
        .iter()
        .filter_map(|event| match event {
            Event::DrawingRejected { id, code } => Some((*id, *code)),
            _ => None,
        })
        .collect()
}

/// A click: press and release.
fn click(host: &mut Host, x: f32, y: f32) {
    host.run(&mouse_move(x, y));
    host.run(&mouse(PointerKind::Down, x, y));
    host.run(&mouse(PointerKind::Up, x, y));
}

/// The middle of the signal's line.
fn middle(host: &Host) -> (f32, f32) {
    let line = stroked(host, 1, RED).expect("the signal's line");
    ((line[0][0] + line[line.len() - 1][0]) / 2.0, line[0][1])
}

#[test]
fn signal_drawings_are_painted_under_the_users_drawings() {
    let mut host = chart();
    host.run(&map());
    // A map alone draws nothing.
    assert!(host.paths(1).is_empty());
    let mut commands = signals(&[7]);
    commands.extend(draw::add(
        1,
        TREND_LINE,
        0,
        0,
        &[anchor(price()), anchor(price() + 0.5)],
        &[(PropKey::LineColor, PropertyValue::Color(GREEN))],
    ));
    host.run(&commands);
    assert_eq!(host.repainted, [false, true, true]);
    let order: Vec<u32> = host
        .paths(1)
        .iter()
        .map(|(_, stroke, _)| *stroke)
        .filter(|stroke| *stroke == RED || *stroke == GREEN)
        .collect();
    assert_eq!(order, [RED, GREEN]);
    // Only the drawings layer repaints for a signal command.
    host.run(&signals(&[7, 8]));
    assert_eq!(host.repainted, [false, true, false]);
    assert_eq!(
        host.paths(1)
            .iter()
            .filter(|(_, stroke, _)| *stroke == RED)
            .count(),
        2
    );
    // Nothing changed: nothing repaints.
    host.paint();
    assert_eq!(host.repainted, [false, false, false]);
    // Clearing the signals removes their drawings and leaves the user's.
    let mut clear = Vec::new();
    encode_clear_signals(&mut clear, SignalScope::All);
    host.run(&clear);
    assert!(stroked(&host, 1, RED).is_none());
    assert!(stroked(&host, 1, GREEN).is_some());
}

#[test]
fn a_click_on_a_signal_drawing_reports_its_signal() {
    let mut host = chart();
    host.run(&map());
    host.run(&signals(&[7]));
    let (x, y) = middle(&host);
    click(&mut host, x, y);
    // The press reported it; the release does not.
    host.run(&mouse(PointerKind::Down, x, y));
    assert_eq!(clicked(&host), [7]);
    host.run(&mouse(PointerKind::Up, x, y));
    assert!(clicked(&host).is_empty());
    // A few pixels away still hits, a far point does not.
    host.run(&mouse(PointerKind::Down, x, y + 3.0));
    assert_eq!(clicked(&host), [7]);
    host.run(&mouse(PointerKind::Up, x, y + 3.0));
    host.run(&mouse(PointerKind::Down, x, y + 60.0));
    assert!(clicked(&host).is_empty());
    host.run(&mouse(PointerKind::Up, x, y + 60.0));
    // Past the end of the line.
    let line = stroked(&host, 1, RED).expect("a line");
    let end = line[line.len() - 1][0];
    host.run(&mouse(PointerKind::Down, end + 40.0, y));
    assert!(clicked(&host).is_empty());
}

#[test]
fn the_topmost_signal_is_the_one_clicked() {
    let mut host = chart();
    host.run(&map());
    // Two signals draw the same line: the later one is on top.
    host.run(&signals(&[7, 9]));
    let (x, y) = middle(&host);
    host.run(&mouse(PointerKind::Down, x, y));
    assert_eq!(clicked(&host), [9]);
}

#[test]
fn a_click_on_a_users_drawing_is_not_a_signal_click() {
    let mut host = chart();
    host.run(&map());
    host.run(&signals(&[7]));
    let (x, y) = middle(&host);
    // The user's line lies over the signal's.
    host.run(&draw::add(
        1,
        TREND_LINE,
        0,
        0,
        &[
            anchor(price()),
            Anchor {
                time_ms: anchor(0.0).time_ms + 6 * 5 * MINUTE,
                price: price(),
            },
        ],
        &[(PropKey::LineColor, PropertyValue::Color(GREEN))],
    ));
    host.run(&mouse(PointerKind::Down, x, y));
    assert!(clicked(&host).is_empty());
    host.run(&mouse(PointerKind::Up, x, y));
    // Removed, the signal answers again.
    host.run(&draw::remove(1));
    host.run(&mouse(PointerKind::Down, x, y));
    assert_eq!(clicked(&host), [7]);
}

#[test]
fn a_drawing_tool_in_hand_does_not_click_signals() {
    let mut host = chart();
    host.run(&map());
    host.run(&signals(&[7]));
    let (x, y) = middle(&host);
    host.run(&draw::tool(TREND_LINE, false));
    host.run(&mouse(PointerKind::Down, x, y));
    assert!(clicked(&host).is_empty());
}

#[test]
fn a_rejected_map_reaches_the_host_as_an_event() {
    let mut host = chart();
    let anchors = [r(0)];
    let mut commands = Vec::new();
    nxt_protocol::encode_set_signal_map(
        &mut commands,
        "equal_legs",
        &[TemplateSpec {
            tool: PRESET_LEVELS,
            flags: 0,
            direction: DirectionFilter::Any,
            anchors: &anchors,
            properties: &[],
        }],
    );
    host.run(&commands);
    assert_eq!(rejected(&host), [(0, RejectCode::AnchorCount)]);
}

/// How many bars wide the signal's line is.
fn bars_wide(host: &Host) -> f32 {
    let line = stroked(host, 1, RED).expect("the signal's line");
    let candles = host.candles();
    let spacing = candles[1].center() - candles[0].center();
    (line[line.len() - 1][0] - line[0][0]) / spacing
}

#[test]
fn a_new_interval_moves_the_offsets() {
    let mut host = chart();
    host.run(&map());
    host.run(&signals(&[7]));
    assert!(
        (bars_wide(&host) - OFFSET as f32).abs() < 0.05,
        "{}",
        bars_wide(&host)
    );
    // Fifteen minute bars: the offset is six intervals of 15 minutes, still six bars. Without
    // the interval being known the line would be two bars wide.
    host.run(&set_interval(IntervalUnit::Minute, 15));
    assert!(
        (bars_wide(&host) - OFFSET as f32).abs() < 0.05,
        "{}",
        bars_wide(&host)
    );
    host.run(&set_interval(IntervalUnit::Minute, 5));
    assert!(
        (bars_wide(&host) - OFFSET as f32).abs() < 0.05,
        "{}",
        bars_wide(&host)
    );
}

#[test]
fn no_chart_crate_source_names_a_product() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let crates = [
        "nxt-core",
        "nxt-protocol",
        "nxt-drawings",
        "nxt-signals",
        "nxt-scene",
        "nxt-abi",
        "nxt-wasm",
        "nxt-patterns",
    ];
    let mut scanned = 0;
    let mut stack: Vec<std::path::PathBuf> =
        crates.iter().map(|c| root.join(c).join("src")).collect();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).expect("a readable folder") {
                stack.push(entry.expect("an entry").path());
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file");
            assert!(
                !text.to_lowercase().contains("bergix"),
                "{} names a product",
                path.display()
            );
            scanned += 1;
        }
    }
    assert!(scanned > 50, "only {scanned} files scanned");
}

#[test]
fn a_template_in_a_pane_that_does_not_exist_draws_nothing_until_it_does() {
    let mut host = chart();
    host.run(&map_in(1));
    host.run(&signals(&[7]));
    // No pane 1: nothing is drawn, and nothing is rejected.
    assert!(stroked(&host, 1, RED).is_none());
    assert!(rejected(&host).is_empty());
    // The main pane's template draws as before.
    host.run(&map_in(0));
    assert!(stroked(&host, 1, RED).is_some());
}
