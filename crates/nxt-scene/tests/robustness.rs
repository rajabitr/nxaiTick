//! Long random command sequences. Whatever a host sends, the engine does not panic, every
//! frame decodes and keeps the Layer rule, and no coordinate is NaN, infinite or outside
//! the drawing area. The checks are in the test host, which makes them on every render.

mod common;

use common::{
    draw, fit, invalidate, invalidate_text_metrics, metrics, pointer_of, resize, set_bars, theme,
    walk, wheel, Host, Rng, DAY, HOUR, MINUTE, START,
};
use nxt_protocol::{
    check_frame, decode_display_list, decode_events, modifier, Bar, PointerKind, PointerType,
    Status, Theme, PRICE_PRECISION_AUTO,
};
use nxt_scene::Engine;

const SIDES: [f32; 18] = [
    0.0,
    0.0,
    0.4,
    1.0,
    27.9,
    28.0,
    29.0,
    47.5,
    48.0,
    49.0,
    97.0,
    120.0,
    333.3,
    800.0,
    1920.0,
    10_000.5,
    1.0e7,
    f32::MAX,
];
const RATIOS: [f32; 14] = [
    1.0e-30,
    0.05,
    0.5,
    1.0,
    1.0,
    1.25,
    1.5,
    2.0,
    2.0,
    2.625,
    3.0,
    4.0,
    32.0,
    f32::MAX,
];
const EXTREMES: [f32; 10] = [
    0.0,
    -0.0,
    1.0e-30,
    -1.0e-30,
    1.0e9,
    -1.0e9,
    1.0e30,
    -1.0e30,
    f32::MAX,
    f32::MIN,
];
const KINDS: [PointerKind; 6] = [
    PointerKind::Down,
    PointerKind::Move,
    PointerKind::Up,
    PointerKind::Cancel,
    PointerKind::Leave,
    PointerKind::DoubleClick,
];
const TYPES: [PointerType; 3] = [PointerType::Mouse, PointerType::Touch, PointerType::Pen];
const WORDS: [&str; 12] = [
    "0",
    "1",
    "9",
    ".",
    "-",
    " ",
    "Vol",
    "O",
    "K",
    "Jan",
    "",
    "héllo wörld",
];

fn pick<T: Copy>(rng: &mut Rng, from: &[T]) -> T {
    from[rng.below(from.len() as u64) as usize]
}

/// A coordinate: mostly near the area, sometimes far out.
fn coordinate(rng: &mut Rng, side: f32) -> f32 {
    if rng.chance(12) {
        pick(rng, &EXTREMES)
    } else {
        rng.between(-60.0, f64::from(side.min(4_000.0)) + 60.0) as f32
    }
}

/// A scroll distance: mostly a wheel notch or less, sometimes absurd.
fn distance(rng: &mut Rng) -> f32 {
    match rng.below(10) {
        0 => pick(rng, &EXTREMES),
        1 => 0.0,
        2..=4 => rng.between(-3.0, 3.0) as f32,
        _ => rng.between(-400.0, 400.0) as f32,
    }
}

/// Bars of every kind the decoder lets through.
fn some_bars(rng: &mut Rng) -> (Vec<Bar>, u32, i64) {
    let count = pick(
        rng,
        &[0, 0, 1, 1, 2, 3, 10, 149, 150, 151, 400, 1_000, 5_000],
    );
    let interval = pick(
        rng,
        &[1, 1_000, MINUTE, 5 * MINUTE, HOUR, DAY, 7 * DAY, 31 * DAY],
    );
    let precision = pick(rng, &[0, 1, 2, 2, 2, 5, 8, 12, PRICE_PRECISION_AUTO]);
    let seed = rng.next();
    let mut bars = match rng.below(8) {
        // A plain walk, at some price level.
        0..=3 => {
            let start = pick(rng, &[150, 10_000, 5_000_000, 123_456_789_012]);
            walk(count, seed, start, (start / 100).max(2) as u64, interval)
        }
        // Flat, at zero or anywhere.
        4 => {
            let price = pick(rng, &[0.0, 1.0, -5.0, 250.0, 1.0e-12, 6.5e15]);
            walk(count, seed, 10_000, 10, interval)
                .into_iter()
                .map(|bar| Bar {
                    open: price,
                    high: price,
                    low: price,
                    close: price,
                    volume: 0.0,
                    ..bar
                })
                .collect()
        }
        // Anything finite, in any order: the decoder does not check that a high is high.
        _ => {
            let values = [
                0.0,
                -0.0,
                1.0,
                -1.0,
                99.995,
                1.0e-300,
                -1.0e-300,
                1.0e15,
                -1.0e15,
                1.0e300,
                -1.0e300,
                f64::MAX,
                f64::MIN,
                f64::MIN_POSITIVE,
                0.1 + 0.2,
            ];
            walk(count, seed, 10_000, 10, interval)
                .into_iter()
                .map(|bar| Bar {
                    open: pick(rng, &values),
                    high: pick(rng, &values),
                    low: pick(rng, &values),
                    close: pick(rng, &values),
                    volume: pick(rng, &values),
                    ..bar
                })
                .collect()
        }
    };
    // Times anywhere an `i64` can be, still increasing.
    match rng.below(6) {
        0 => {
            for (i, bar) in bars.iter_mut().enumerate() {
                bar.time_ms = i64::MIN + i as i64;
            }
        }
        1 => {
            let count = bars.len() as i64;
            for (i, bar) in bars.iter_mut().enumerate() {
                bar.time_ms = i64::MAX - count + i as i64;
            }
        }
        2 => {
            // Gaps, as a market that closes has them.
            let mut time = START - 400 * DAY;
            for bar in &mut bars {
                time += interval * (1 + rng.below(4) as i64 * rng.below(3) as i64);
                bar.time_ms = time;
            }
        }
        _ => {}
    }
    (bars, precision, interval)
}

/// One random command, or a few that belong together.
fn command(rng: &mut Rng, size: &mut (f32, f32)) -> Vec<u8> {
    match rng.below(100) {
        0..=7 => {
            *size = (pick(rng, &SIDES), pick(rng, &SIDES));
            // Sizes of a real window more often than the odd ones.
            if rng.chance(2) {
                *size = (
                    rng.between(0.0, 1_400.0) as f32,
                    rng.between(0.0, 900.0) as f32,
                );
            }
            resize(size.0, size.1, pick(rng, &RATIOS))
        }
        8..=13 => {
            let (bars, precision, interval) = some_bars(rng);
            set_bars(&bars, precision, interval)
        }
        14..=58 => pointer_of(
            pick(rng, &KINDS),
            pick(rng, &TYPES),
            rng.below(4) as u32,
            coordinate(rng, size.0),
            coordinate(rng, size.1),
            rng.below(8) as u32,
        ),
        // A storm of moves of one pointer, as a real drag sends them.
        59..=66 => {
            let id = rng.below(3) as u32;
            let kind = pick(rng, &TYPES);
            let (mut x, mut y) = (coordinate(rng, size.0), coordinate(rng, size.1));
            let mut out = pointer_of(PointerKind::Down, kind, id, x, y, 1);
            for _ in 0..rng.below(12) {
                x += rng.between(-40.0, 40.0) as f32;
                y += rng.between(-40.0, 40.0) as f32;
                out.extend(pointer_of(PointerKind::Move, kind, id, x, y, 1));
            }
            if !rng.chance(4) {
                out.extend(pointer_of(PointerKind::Up, kind, id, x, y, 0));
            }
            out
        }
        67..=84 => wheel(
            coordinate(rng, size.0),
            coordinate(rng, size.1),
            distance(rng),
            distance(rng),
            rng.below(u64::from(modifier::ALL) + 1) as u32,
        ),
        85..=87 => theme(if rng.chance(2) {
            Theme::Light
        } else {
            Theme::Dark
        }),
        88..=90 => fit(),
        // With and without the flag that says the text metrics changed.
        91..=93 => {
            if rng.chance(2) {
                invalidate_text_metrics()
            } else {
                invalidate()
            }
        }
        _ => {
            let mut out = Vec::new();
            for _ in 0..1 + rng.below(4) {
                let width = pick(rng, &[0.0, 0.5, 7.0, 7.0, 9.25, 400.0, 1.0e30, f32::MAX]);
                let size = pick(rng, &[12.0, 12.0, 12.0, 11.0, 0.0, 1.0e30]);
                out.extend(metrics(pick(rng, &WORDS), size, width));
            }
            out
        }
    }
}

#[test]
fn random_commands_never_break_a_frame() {
    let mut frames = 0;
    let mut painted = 0;
    for seed in 0..48 {
        let mut rng = Rng::new(0xC0FFEE + seed);
        let mut host = Host::new();
        let mut size = (0.0, 0.0);
        for _ in 0..260 {
            let mut commands = Vec::new();
            for _ in 0..1 + rng.below(4) {
                commands.extend(command(&mut rng, &mut size));
            }
            host.send(&commands);
            // A host that answers every question, one that answers none, one that draws
            // nothing for a while.
            match rng.below(8) {
                0 => continue,
                1 => host.answers = !host.answers,
                _ => {}
            }
            host.paint();
            frames += 1;
            painted += usize::from(!host.frame.is_empty());
            assert!(host.renders <= 3);
        }
    }
    assert!(
        painted * 2 > frames,
        "{painted} of {frames} frames had a size"
    );
}

/// A wheel with a delta that is not a number, which no host may send.
fn wheel_not_finite(rng: &mut Rng) -> Vec<u8> {
    let bad = pick(rng, &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
    if rng.chance(2) {
        wheel(100.0, 100.0, bad, 0.0, 0)
    } else {
        wheel(100.0, 100.0, 0.0, bad, 0)
    }
}

#[test]
fn many_short_sequences_from_a_new_engine_never_break_a_frame() {
    // Hundreds of fresh engines: the first commands of a chart, in any order, are where an
    // engine is least settled.
    for seed in 0..300 {
        let mut rng = Rng::new(0x5EED_0000 + seed);
        let mut host = Host::new();
        let mut size = (0.0, 0.0);
        for _ in 0..1 + rng.below(30) {
            let mut commands = Vec::new();
            for _ in 0..1 + rng.below(4) {
                commands.extend(command(&mut rng, &mut size));
            }
            host.send(&commands);
            if rng.chance(6) {
                // Refused whole, with the valid commands before it.
                commands.extend(wheel_not_finite(&mut rng));
                assert_eq!(host.engine.submit(&commands), Status::BadPayload);
            }
            if rng.chance(5) {
                host.answers = !host.answers;
            }
            host.paint();
            assert!(host.renders <= 3);
        }
    }
}

#[test]
fn a_buffer_that_does_not_decode_changes_nothing() {
    let mut rng = Rng::new(31);
    let mut host = Host::with(640.0, 360.0, 1.5, &walk(500, 1, 10_000, 100, HOUR), HOUR);
    let mut size = (640.0, 360.0);
    for round in 0..300 {
        let mut commands = Vec::new();
        for _ in 0..1 + rng.below(3) {
            commands.extend(command(&mut rng, &mut size));
        }
        // Damage it: cut it short, or overwrite a byte.
        if rng.chance(2) {
            commands.truncate(rng.below(commands.len() as u64) as usize);
        } else {
            let at = rng.below(commands.len() as u64) as usize;
            commands[at] ^= 1 << rng.below(8);
        }
        let before = (host.engine.viewport(), host.layers.clone());
        let status = host.engine.submit(&commands);
        if status != Status::Ok {
            // Nothing of the buffer was applied: an unchanged engine has nothing to paint
            // but what it already owed.
            assert_eq!(host.engine.viewport(), before.0, "round {round}");
            host.paint();
            host.paint();
            assert_eq!(host.repainted, [false, false, false], "round {round}");
        } else {
            host.paint();
        }
    }
}

#[test]
fn an_engine_that_is_only_rendered_keeps_its_rules_without_a_host() {
    // No answers, no host procedure: just submit and render, as a careless caller would.
    for seed in 0..12 {
        let mut rng = Rng::new(900 + seed);
        let mut engine = Engine::new();
        let mut size = (0.0, 0.0);
        for _ in 0..400 {
            let commands = command(&mut rng, &mut size);
            assert_eq!(engine.submit(&commands), Status::Ok);
            for _ in 0..rng.below(3) {
                let frame = engine.render().to_vec();
                assert_eq!(check_frame(&frame), Ok(()));
                let ops = decode_display_list(&frame).expect("a frame decodes");
                let (width, height, dpr) = engine.viewport();
                common::check_coordinates(&ops, width, height, dpr);
                decode_events(engine.events_bytes()).expect("events decode");
            }
        }
    }
}

#[test]
fn the_largest_area_at_the_largest_ratio_is_painted() {
    let bars = walk(5_000, 3, 10_000, 100, MINUTE);
    for (width, height, dpr) in [
        (f32::MAX, f32::MAX, f32::MAX),
        (1.0e7, 1.0e7, 32.0),
        (1.0e7, 100.0, 0.01),
        (100.0, 1.0e7, 3.0),
    ] {
        let mut host = Host::with(width, height, dpr, &bars, MINUTE);
        assert!(host.plot().is_some());
        assert!(!host.candles().is_empty(), "{width} x {height}");
        host.run(&fit());
        host.hover(20.0, 50.0);
        assert!(host.crosshair().is_some());
        host.run(&wheel(50.0, 50.0, 0.0, 500.0, 0));
        host.run(&wheel(50.0, 50.0, 1.0e30, 0.0, 0));
    }
}

/// One random command about chart types, panes, scales, sources or styles. Ids are taken
/// from small sets, so that commands meet the panes and sources of earlier ones; many are
/// refused, which is part of what is tested.
fn chart_command(rng: &mut Rng) -> Vec<u8> {
    use common::chart;
    use nxt_protocol::{ChartType, Dash, PlotKind, PlotStyle, ScaleMode, Side, StyleKey};
    let side = || [Side::Right, Side::Left];
    let pane = |rng: &mut Rng| pick(rng, &[0, 1, 2, 3, 7, 9, nxt_protocol::DEFAULT_PANE]);
    let id = |rng: &mut Rng| 1 + rng.below(12) as u32;
    let value = |rng: &mut Rng| {
        let wide = rng.between(-500.0, 500.0);
        let near = rng.between(90.0, 110.0);
        pick(
            rng,
            &[
                f64::NAN,
                0.0,
                -1.0,
                1.0e-300,
                1.0e300,
                -1.0e300,
                100.0,
                wide,
                near,
            ],
        )
    };
    match rng.below(16) {
        0 => chart::chart_type(ChartType::from_wire(rng.below(14) as u32).expect("a chart type")),
        1 => chart::add_pane(pick(rng, &[1, 2, 3, 7, 9]), rng.between(0.01, 5.0) as f32),
        2 => chart::remove_pane(pick(rng, &[1, 2, 3, 7, 9])),
        3 => chart::pane_weights(&[(0, rng.between(0.1, 4.0) as f32), (pane(rng), 1.0)]),
        4 => chart::scale_mode(
            pane(rng),
            pick(rng, &side()),
            ScaleMode::from_wire(rng.below(4) as u32).expect("a mode"),
        ),
        5..=7 => {
            let params: Vec<f64> = (0..rng.below(4))
                .map(|_| value(rng).abs().min(60.0))
                .collect();
            let mut out = Vec::new();
            nxt_protocol::encode_add_indicator(
                &mut out,
                id(rng),
                rng.below(25) as u32,
                pane(rng),
                pick(rng, &side()),
                &params,
            );
            out
        }
        8 => chart::indicator_params(id(rng), &[rng.between(0.0, 50.0).round()]),
        9 => chart::remove_source(id(rng)),
        10 => chart::plot_style(
            id(rng),
            rng.below(12) as u32,
            &PlotStyle {
                rgba: rng.next() as u32,
                width: rng.between(0.1, 16.0) as f32,
                dash: pick(rng, &[Dash::Solid, Dash::Dashed, Dash::Dotted]),
                hidden: rng.chance(4),
            },
        ),
        11 => {
            let kinds = [
                PlotKind::Line,
                PlotKind::StepLine,
                PlotKind::Histogram,
                PlotKind::Columns,
                PlotKind::Dots,
                PlotKind::Level,
                PlotKind::Hidden,
            ];
            let plots: Vec<(PlotKind, u32)> = (0..1 + rng.below(4))
                .map(|_| (pick(rng, &kinds), rng.next() as u32))
                .collect();
            chart::custom(id(rng), pane(rng), pick(rng, &side()), &plots, "host")
        }
        12 | 13 => {
            let values: Vec<f64> = (0..rng.below(400)).map(|_| value(rng)).collect();
            let start = rng.below(300) as i32 - 50;
            chart::plot_data(id(rng), rng.below(4) as u32, start, &values)
        }
        14 => {
            let interval = pick(rng, &[MINUTE, HOUR, DAY, 7 * DAY]);
            let count = rng.below(300) as usize;
            let mut bars = walk(count, rng.next(), 5_000, 300, interval);
            for bar in &mut bars {
                bar.time_ms -= rng.below(200) as i64 * interval;
            }
            bars.sort_by_key(|bar| bar.time_ms);
            bars.dedup_by_key(|bar| bar.time_ms);
            chart::compare(id(rng), rng.next() as u32, interval, &bars, "other")
        }
        _ => chart::style(
            StyleKey::from_wire(rng.below(31) as u32).expect("a key"),
            rng.next() as u32,
        ),
    }
}

#[test]
fn random_chart_commands_never_break_a_frame() {
    let mut accepted = 0;
    let mut refused = 0;
    for seed in 0..40 {
        let mut rng = Rng::new(0xFACADE + seed);
        let mut host = Host::new();
        let mut size = (800.0, 500.0);
        host.send(&resize(size.0, size.1, pick(&mut rng, &RATIOS)));
        for _ in 0..200 {
            let mut commands = Vec::new();
            for _ in 0..1 + rng.below(3) {
                if rng.chance(3) {
                    commands.extend(command(&mut rng, &mut size));
                } else {
                    commands.extend(chart_command(&mut rng));
                }
            }
            match host.engine.submit(&commands) {
                Status::Ok => accepted += 1,
                Status::BadPayload => refused += 1,
                other => panic!("{other:?}"),
            }
            if rng.chance(4) {
                continue;
            }
            host.paint();
            assert!(host.renders <= 3);
        }
    }
    assert!(
        accepted > refused / 2,
        "{accepted} accepted, {refused} refused"
    );
}

// --- drawings ---

/// A time: near the bars most often, sometimes far before or after them, sometimes at the
/// ends of `i64`.
fn drawing_time(rng: &mut Rng) -> i64 {
    match rng.below(10) {
        0 => pick(rng, &[i64::MIN, i64::MAX, 0, -1]),
        1 => START + (rng.next() as i64 >> 8),
        _ => START + rng.between(-50.0, 500.0) as i64 * HOUR + rng.below(HOUR as u64) as i64,
    }
}

fn drawing_price(rng: &mut Rng) -> f64 {
    match rng.below(10) {
        0 => pick(
            rng,
            &[
                0.0,
                -0.0,
                1e-300,
                -1e300,
                1e300,
                f64::MAX,
                f64::MIN_POSITIVE,
            ],
        ),
        1 => rng.between(-1e6, 1e6),
        _ => rng.between(80.0, 120.0),
    }
}

fn drawing_anchors(
    rng: &mut Rng,
    tool: &nxt_scene::drawings::tools::Tool,
) -> Vec<nxt_protocol::Anchor> {
    use nxt_scene::drawings::tools::Count;
    let count = match tool.count {
        Count::Exactly(n) => n,
        Count::AtLeast(n) => n + rng.below(5) as usize,
        Count::Stroke => 2 + rng.below(40) as usize,
    };
    (0..count)
        .map(|_| {
            if tool.screen && !rng.chance(8) {
                nxt_protocol::Anchor {
                    time_ms: rng.below(1_000_001) as i64,
                    price: rng.unit(),
                }
            } else {
                nxt_protocol::Anchor {
                    time_ms: drawing_time(rng),
                    price: drawing_price(rng),
                }
            }
        })
        .collect()
}

/// One property of a tool, with a valid value.
fn drawing_property(
    rng: &mut Rng,
    key: nxt_protocol::PropKey,
) -> nxt_protocol::PropertyValue<'static> {
    use nxt_protocol::{PropKey, PropertyValue, ValueKind};
    const TEXTS: [&str; 5] = [
        "",
        "Hi",
        "two\nlines",
        "€ 12 🙂",
        "a long text that goes on and on and on",
    ];
    match key.kind() {
        ValueKind::Color => PropertyValue::Color(rng.next() as u32),
        ValueKind::Number => PropertyValue::Number(match key {
            PropKey::LineWidth => pick(rng, &[0.0, 0.5, 1.0, 4.0, 16.0]),
            PropKey::FontSize => pick(rng, &[4.0, 12.0, 96.0]),
            PropKey::StopRatio => pick(rng, &[0.01, 0.5, 3.0, 100.0]),
            PropKey::ScaleRatio => pick(rng, &[0.01, 0.25, 1.0, 50.0]),
            _ => rng.between(-10.0, 10.0),
        }),
        ValueKind::Integer => PropertyValue::Integer(match key {
            PropKey::Icon => rng.below(256) as i64,
            _ => rng.below(3) as i64,
        }),
        ValueKind::Boolean => PropertyValue::Boolean(rng.chance(2)),
        ValueKind::String => PropertyValue::Text(pick(rng, &TEXTS)),
        ValueKind::Levels => PropertyValue::Levels(pick(
            rng,
            &[
                &[][..],
                &[nxt_protocol::Level {
                    ratio: 0.5,
                    rgba: 0xFF00_00FF,
                    visible: true,
                    label: Some("half"),
                }][..],
                &[
                    nxt_protocol::Level {
                        ratio: -1.0,
                        rgba: 0x00FF_00FF,
                        visible: true,
                        label: None,
                    },
                    nxt_protocol::Level {
                        ratio: 4.236,
                        rgba: 0x0000_FFFF,
                        visible: false,
                        label: None,
                    },
                ][..],
            ],
        )),
    }
}

fn drawing_command(rng: &mut Rng, size: (f32, f32)) -> Vec<u8> {
    use common::draw;
    use nxt_protocol::{drawing_flag, Key, Magnet};
    let tools: Vec<_> = nxt_scene::drawings::tools::all().collect();
    let id = 1 + rng.below(6) as u32;
    match rng.below(20) {
        0..=4 => {
            let tool = pick(rng, &tools);
            let mut properties = Vec::new();
            for key in tool.props {
                if rng.chance(3) {
                    properties.push((*key, drawing_property(rng, *key)));
                }
            }
            draw::add(
                id,
                tool.id,
                pick(rng, &[0, 0, 0, 1, 2, 9]),
                rng.below(u64::from(drawing_flag::ALL) + 1) as u32,
                &drawing_anchors(rng, tool),
                &properties,
            )
        }
        5 => {
            let tool = pick(rng, &tools);
            draw::update(id, &drawing_anchors(rng, tool), &[])
        }
        6 => draw::remove(pick(rng, &[id, u32::MAX])),
        7 => draw::flags(id, drawing_flag::ALL, rng.below(8) as u32),
        8..=10 => {
            let tool = if rng.chance(3) {
                rng.below(5) as u32
            } else {
                pick(rng, &tools).id
            };
            draw::tool(tool, rng.chance(2))
        }
        11 => draw::key(pick(
            rng,
            &[Key::Delete, Key::Escape, Key::Enter, Key::Undo, Key::Redo, Key::Clone],
        )),
        12 => draw::magnet(pick(rng, &[Magnet::Off, Magnet::Weak, Magnet::Strong])),
        13 => draw::undo(),
        14 => draw::redo(),
        15 => draw::export(rng.below(9) as u32),
        16 => draw::import(
            rng.chance(2),
            pick(
                rng,
                &[
                    "{\"version\":1,\"drawings\":[]}",
                    "{\"version\":1,\"drawings\":[{\"id\":3,\"tool\":\"rectangle\",\"anchors\":[{\"time\":1797724800000,\"price\":99},{\"time\":1797760800000,\"price\":101}]}]}",
                    "not json",
                ],
            ),
        ),
        // Clicks where drawings are likely to be: a tool places its anchors with them.
        _ => {
            let (x, y) = (
                rng.between(0.0, f64::from(size.0)) as f32,
                rng.between(0.0, f64::from(size.1)) as f32,
            );
            let kind = pick(rng, &TYPES);
            let mut out = pointer_of(PointerKind::Down, kind, 1, x, y, 1);
            out.extend(pointer_of(
                PointerKind::Move,
                kind,
                1,
                x + rng.between(-30.0, 30.0) as f32,
                y + rng.between(-30.0, 30.0) as f32,
                1,
            ));
            out.extend(pointer_of(PointerKind::Up, kind, 1, x, y, 0));
            if rng.chance(4) {
                out.extend(pointer_of(PointerKind::DoubleClick, kind, 1, x, y, 0));
            }
            out
        }
    }
}

// --- the trading overlay ---

/// A trading command: lines and trades at any valid times and prices, or a press and drag
/// where lines are likely to be.
fn trading_command(rng: &mut Rng, size: (f32, f32), bars: &[Bar]) -> Vec<u8> {
    use nxt_protocol::{
        encode_clear_trading, encode_remove_order_line, encode_remove_position_line,
        encode_set_order_line, encode_set_position_line, encode_set_trades, OrderKind, OrderLine,
        OrderStyle, PositionLine, TradeMark, TradeSide,
    };
    // Mostly at the prices and times of the last bars, so that lines and trades are in
    // view.
    let bars = &bars[bars.len().saturating_sub(50)..];
    let price = |rng: &mut Rng| match bars.get(rng.below(bars.len() as u64 + 1) as usize) {
        Some(bar) if !rng.chance(5) => rng.between(bar.low, bar.high),
        _ => drawing_price(rng),
    };
    let time = |rng: &mut Rng| match bars.get(rng.below(bars.len() as u64 + 1) as usize) {
        Some(bar) if !rng.chance(5) => bar.time_ms,
        _ => drawing_time(rng),
    };
    let id = 1 + rng.below(4) as u32;
    let side = pick(rng, &[TradeSide::Buy, TradeSide::Sell]);
    let text = pick(
        rng,
        &["", "1", "Buy limit", "+12,345.67 USD", "\u{d7}\u{d7}"],
    );
    let mut out = Vec::new();
    match rng.below(10) {
        0 | 1 => encode_set_order_line(
            &mut out,
            &OrderLine {
                id,
                side,
                kind: pick(
                    rng,
                    &[
                        OrderKind::Limit,
                        OrderKind::Stop,
                        OrderKind::StopLimit,
                        OrderKind::MarketPending,
                        OrderKind::TakeProfit,
                    ],
                ),
                flags: rng.below(4) as u32,
                price: price(rng),
                price2: rng.chance(3).then(|| price(rng)),
                since_ms: time(rng),
                qty: text,
                label: text,
                style: rng.chance(2).then(|| OrderStyle {
                    line_rgba: rng.below(1 << 32) as u32,
                    body_rgba: rng.below(1 << 32) as u32,
                    text_rgba: rng.below(1 << 32) as u32,
                    dash: rng.below(4) as u32,
                    line_width: rng.below(9) as f32,
                    flags: rng.below(2) as u32,
                }),
            },
        ),
        2 | 3 => {
            let stop = rng.chance(2).then(|| price(rng));
            let target = rng.chance(2).then(|| price(rng));
            let mut flags = rng.below(2) as u32 * 16;
            if stop.is_some() {
                flags |= rng.below(2) as u32 * 4;
            }
            if target.is_some() {
                flags |= rng.below(2) as u32 * 8;
            }
            encode_set_position_line(
                &mut out,
                &PositionLine {
                    id,
                    side,
                    flags,
                    pnl_sign: rng.below(3) as i32 - 1,
                    price: price(rng),
                    stop,
                    target,
                    since_ms: time(rng),
                    qty: text,
                    pnl: text,
                },
            );
        }
        4 => encode_remove_order_line(&mut out, id),
        5 => encode_remove_position_line(&mut out, id),
        6 => {
            let trades: Vec<TradeMark<'_>> = (0..rng.below(30))
                .map(|_| {
                    let entry_ms = time(rng);
                    TradeMark {
                        entry_ms,
                        entry_price: price(rng),
                        exit: rng.chance(2).then(|| {
                            (
                                entry_ms.saturating_add(rng.below(100) as i64 * HOUR),
                                price(rng),
                            )
                        }),
                        side: pick(rng, &[TradeSide::Buy, TradeSide::Sell]),
                        result: rng.below(3) as i32 - 1,
                        label: text,
                    }
                })
                .collect();
            encode_set_trades(&mut out, rng.chance(2), &trades);
        }
        7 => encode_clear_trading(&mut out, 1 + rng.below(7) as u32),
        // A press and a drag where the label boxes and lines are likely to be.
        _ => {
            let x = if rng.chance(2) {
                size.0 - rng.between(60.0, 120.0) as f32
            } else {
                rng.between(0.0, f64::from(size.0)) as f32
            };
            let y = rng.between(0.0, f64::from(size.1)) as f32;
            let kind = pick(rng, &TYPES);
            out.extend(pointer_of(PointerKind::Down, kind, 1, x, y, 1));
            for _ in 0..rng.below(4) {
                out.extend(pointer_of(
                    PointerKind::Move,
                    kind,
                    1,
                    x,
                    y + rng.between(-300.0, 300.0) as f32,
                    1,
                ));
            }
            let end = pick(
                rng,
                &[PointerKind::Up, PointerKind::Cancel, PointerKind::Leave],
            );
            out.extend(pointer_of(end, kind, 1, x, y, 0));
        }
    }
    out
}

#[test]
fn random_trading_commands_never_break_a_frame() {
    let mut events = 0;
    for seed in 0..40 {
        let mut rng = Rng::new(0x7EAD_0000 + seed);
        let mut host = Host::new();
        let mut size = (800.0, 500.0);
        let (bars, precision, interval) = some_bars(&mut rng);
        let mut start = resize(size.0, size.1, pick(&mut rng, &RATIOS));
        start.extend(set_bars(&bars, precision, interval));
        host.send(&start);
        for _ in 0..200 {
            let mut commands = Vec::new();
            for _ in 0..1 + rng.below(3) {
                // Resizes and drawing tools are rare: they hide the overlay or take the
                // presses.
                match rng.below(24) {
                    0 => commands.extend(command(&mut rng, &mut size)),
                    1 => commands.extend(chart_command(&mut rng)),
                    2 => commands.extend(drawing_command(&mut rng, size)),
                    _ => commands.extend(trading_command(&mut rng, size, &bars)),
                }
            }
            // A press and a drag on a line of the last frame.
            let lines: Vec<f32> = host.layers[1]
                .iter()
                .filter_map(|op| match op {
                    nxt_protocol::DrawOp::Lines { lines, .. } if lines[0][1] == lines[0][3] => {
                        Some(lines[0][1])
                    }
                    _ => None,
                })
                .collect();
            if !lines.is_empty() && rng.chance(2) {
                let y = pick(&mut rng, &lines);
                let x = rng.between(0.0, f64::from(size.0)) as f32;
                let kind = pick(&mut rng, &TYPES);
                commands.extend(pointer_of(PointerKind::Down, kind, 1, x, y, 1));
                let to = y + rng.between(-200.0, 200.0) as f32;
                commands.extend(pointer_of(PointerKind::Move, kind, 1, x, to, 1));
                if rng.chance(3) {
                    commands.extend(draw::key(nxt_protocol::Key::Escape));
                }
                commands.extend(pointer_of(PointerKind::Up, kind, 1, x, to, 0));
            }
            let _ = host.engine.submit(&commands);
            if rng.chance(4) {
                continue;
            }
            host.paint();
            assert!(host.renders <= 3);
            events += host
                .events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        nxt_protocol::Event::OrderLineDragged { .. }
                            | nxt_protocol::Event::PositionLevelDragged { .. }
                            | nxt_protocol::Event::OrderCancelClicked { .. }
                            | nxt_protocol::Event::PositionCloseClicked { .. }
                            | nxt_protocol::Event::TradeClicked { .. }
                    )
                })
                .count();
        }
    }
    assert!(events > 100, "{events} trading events");
}

#[test]
fn random_drawing_commands_never_break_a_frame() {
    let mut drawn = 0;
    for seed in 0..40 {
        let mut rng = Rng::new(0xD12A_3000 + seed);
        let mut host = Host::new();
        let mut size = (800.0, 500.0);
        let (bars, precision, interval) = some_bars(&mut rng);
        let mut start = resize(size.0, size.1, pick(&mut rng, &RATIOS));
        start.extend(set_bars(&bars, precision, interval));
        host.send(&start);
        for _ in 0..200 {
            let mut commands = Vec::new();
            for _ in 0..1 + rng.below(3) {
                match rng.below(6) {
                    0 => commands.extend(command(&mut rng, &mut size)),
                    1 => commands.extend(chart_command(&mut rng)),
                    _ => commands.extend(drawing_command(&mut rng, size)),
                }
            }
            // A buffer with a chart command the chart refuses is refused whole.
            let _ = host.engine.submit(&commands);
            if rng.chance(4) {
                continue;
            }
            host.paint();
            assert!(host.renders <= 3);
            drawn += host.paths(1).len();
        }
    }
    assert!(drawn > 1_000, "{drawn} paths drawn");
}
