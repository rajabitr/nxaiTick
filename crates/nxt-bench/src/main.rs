//! Benchmarks with no dependencies. Each prints `{"name":…,"ns_per_iter":…}` on its own line,
//! so CI can read the results and later compare them with budgets.
//!
//! The frame benchmarks play the host as the specification describes it: they answer every
//! `MeasureText` with a fake font and render again, until the engine has nothing to ask.
//! That is done before the clock starts, so what is measured is a frame in steady state.

use nxt_core::{Clock, Period, Resampler, TimeZone};
use nxt_protocol::{
    decode_events, encode_add_drawing, encode_fit, encode_pointer, encode_prepend_bars,
    encode_resize, encode_set_bars, encode_set_interval, encode_text_metrics, encode_tick,
    encode_update_bars, encode_wheel, Anchor, Bar, DisplayList, DrawingHeader, Event, Interval,
    IntervalUnit, Pointer, PointerKind, PointerType, Status,
};
use nxt_scene::Engine;
use std::hint::black_box;
use std::time::{Duration, Instant};

fn bench(name: &str, iterations: u32, mut body: impl FnMut()) {
    for _ in 0..iterations / 10 + 1 {
        body();
    }
    let start = Instant::now();
    for _ in 0..iterations {
        body();
    }
    let ns = start.elapsed().as_nanos() / u128::from(iterations);
    println!("{{\"name\":\"{name}\",\"ns_per_iter\":{ns}}}");
}

/// Prints the result of a benchmark whose body times itself.
fn report(name: &str, iterations: u32, total: Duration) {
    let ns = total.as_nanos() / u128::from(iterations);
    println!("{{\"name\":\"{name}\",\"ns_per_iter\":{ns}}}");
}

/// `count` one-minute bars of a random walk around 30,000.00, from a fixed seed.
fn bars(count: usize) -> Vec<Bar> {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move |below: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    };
    let mut close: i64 = 3_000_000;
    (0..count)
        .map(|i| {
            let open = close;
            close = (open + next(3_001) as i64 - 1_500).max(100);
            let high = open.max(close) + next(800) as i64;
            let low = (open.min(close) - next(800) as i64).max(1);
            Bar {
                time_ms: 1_797_724_800_000 + i as i64 * 60_000,
                open: open as f64 / 100.0,
                high: high as f64 / 100.0,
                low: low as f64 / 100.0,
                close: close as f64 / 100.0,
                volume: (500 + next(4_500)) as f64,
            }
        })
        .collect()
}

fn submit(engine: &mut Engine, commands: &[u8]) {
    assert_eq!(engine.submit(commands), Status::Ok);
}

/// One frame as a host makes it: render, answer the measurements with a font in which every
/// character is 7 pixels wide at 12 pixels, render again. Returns how often it rendered.
fn frame(engine: &mut Engine, answers: &mut Vec<u8>) -> u32 {
    let mut renders = 0;
    loop {
        black_box(engine.render());
        renders += 1;
        if engine.events_bytes().is_empty() || renders == 3 {
            return renders;
        }
        answers.clear();
        for event in decode_events(engine.events_bytes()).unwrap_or_default() {
            if let Event::MeasureText { font, size, text } = event {
                let width = text.chars().count() as f32 * 7.0 * size / 12.0;
                encode_text_metrics(answers, font, size, width, &text);
            }
        }
        if answers.is_empty() {
            return renders;
        }
        submit(engine, answers);
    }
}

/// An engine of 1600 × 900 at ratio 2 with `bars` loaded and its first frames painted.
fn chart(bars: &[u8], answers: &mut Vec<u8>) -> Engine {
    let mut engine = Engine::new();
    let mut commands = Vec::new();
    encode_resize(&mut commands, 1600.0, 900.0, 2.0);
    submit(&mut engine, &commands);
    submit(&mut engine, bars);
    frame(&mut engine, answers);
    engine
}

fn wheel(dx: f32) -> Vec<u8> {
    let mut commands = Vec::new();
    encode_wheel(&mut commands, 800.0, 400.0, dx, 0.0, 0);
    commands
}

fn pointer_move(x: f32, y: f32) -> Vec<u8> {
    let mut commands = Vec::new();
    encode_pointer(
        &mut commands,
        &Pointer {
            kind: PointerKind::Move,
            pointer_id: 1,
            x,
            y,
            buttons: 0,
            modifiers: 0,
            pointer_type: PointerType::Mouse,
        },
    );
    commands
}

/// Pans back and forth by `step` pixels and renders after each pan: the base layer is
/// painted every time.
fn bench_pan(name: &str, engine: &mut Engine, answers: &mut Vec<u8>, step: f32) {
    let pans = [wheel(step), wheel(-step)];
    // Both views once before the clock starts, so that every text is measured.
    for pan in &pans {
        submit(engine, pan);
        frame(engine, answers);
    }
    let mut turn = 0;
    bench(name, 5_000, || {
        submit(engine, &pans[turn % 2]);
        turn += 1;
        // A frame in steady state is one render: nothing is asked.
        assert_eq!(frame(engine, answers), 1);
    });
}

fn main() {
    let rects: Vec<[f32; 4]> = (0..10_000).map(|i| [i as f32, 0.0, 1.0, 10.0]).collect();
    let mut list = DisplayList::new();
    bench("rect_batch_encode_10k", 2_000, || {
        list.clear();
        list.rect_batch(0x3B82_F6FF, black_box(&rects));
        black_box(list.as_bytes());
    });

    let mut engine = Engine::new();
    let mut resize = Vec::new();
    encode_resize(&mut resize, 1280.0, 720.0, 2.0);
    bench("resize_and_render", 200_000, || {
        engine.submit(black_box(&resize));
        black_box(engine.render());
    });

    let mut answers = Vec::new();
    let mut set_bars = Vec::new();
    encode_set_bars(&mut set_bars, 2, 60_000, &bars(100_000));

    // The default view of 100,000 bars: the last 150 or so, as candles.
    let mut engine = chart(&set_bars, &mut answers);
    bench_pan("frame_100k_pan", &mut engine, &mut answers, 3.0);

    // The pointer moves over that chart: only the overlay is painted.
    let moves = [pointer_move(700.25, 300.5), pointer_move(912.0, 411.75)];
    for pointer in &moves {
        submit(&mut engine, pointer);
        frame(&mut engine, &mut answers);
    }
    let mut turn = 0;
    bench("crosshair_move", 200_000, || {
        submit(&mut engine, &moves[turn % 2]);
        turn += 1;
        assert_eq!(frame(&mut engine, &mut answers), 1);
    });

    // Fitted: as many bars as the least bar spacing lets into the plot, folded into one
    // column for each device pixel.
    let mut engine = chart(&set_bars, &mut answers);
    let mut fit = Vec::new();
    encode_fit(&mut fit);
    submit(&mut engine, &fit);
    frame(&mut engine, &mut answers);
    bench_pan("frame_100k_fit", &mut engine, &mut answers, 1.0);

    // Decoding 100,000 bars and loading them into the series.
    let mut engine = chart(&set_bars, &mut answers);
    bench("set_bars_100k", 200, || {
        submit(&mut engine, black_box(&set_bars));
    });

    // Live data on the default view of 100,000 bars: a trade into the last candle, then a
    // frame. The price moves, so the base layer is painted every time.
    let last = 1_797_724_800_000 + 99_999 * 60_000;
    let mut engine = chart(&set_bars, &mut answers);
    let trades: Vec<Vec<u8>> = (0..64)
        .map(|k| {
            let mut commands = Vec::new();
            encode_tick(
                &mut commands,
                last + 500 + k * 900,
                30_000.0 + (k % 9) as f64,
                0.5,
            );
            commands
        })
        .collect();
    for trade in &trades {
        submit(&mut engine, trade);
        frame(&mut engine, &mut answers);
    }
    let mut turn = 0;
    bench("tick_and_render", 100_000, || {
        submit(&mut engine, &trades[turn % trades.len()]);
        turn += 1;
        frame(&mut engine, &mut answers);
    });

    // The same with the exchange's view of the last bar: a one-bar UpdateBars.
    let mut engine = chart(&set_bars, &mut answers);
    let updates: Vec<Vec<u8>> = (0..16)
        .map(|k| {
            let close = 30_000.0 + k as f64 * 1.25;
            let mut commands = Vec::new();
            encode_update_bars(
                &mut commands,
                &[Bar {
                    time_ms: last,
                    open: 30_000.0,
                    high: 30_050.0,
                    low: 29_950.0,
                    close,
                    volume: 1_000.0 + k as f64,
                }],
            );
            commands
        })
        .collect();
    for update in &updates {
        submit(&mut engine, update);
        frame(&mut engine, &mut answers);
    }
    let mut turn = 0;
    bench("update_last_bar_and_render", 100_000, || {
        submit(&mut engine, &updates[turn % updates.len()]);
        turn += 1;
        frame(&mut engine, &mut answers);
    });

    // 5,000 older bars put in front of 100,000. Each round loads the 100,000 again first,
    // which is not timed.
    let older: Vec<Bar> = bars(5_000)
        .into_iter()
        .enumerate()
        .map(|(i, bar)| Bar {
            time_ms: 1_797_724_800_000 - (5_000 - i as i64) * 60_000,
            ..bar
        })
        .collect();
    let mut prepend = Vec::new();
    encode_prepend_bars(&mut prepend, false, &older);
    let mut engine = chart(&set_bars, &mut answers);
    let rounds = 200;
    let mut total = Duration::ZERO;
    for round in 0..rounds + 20 {
        submit(&mut engine, &set_bars);
        let start = Instant::now();
        submit(&mut engine, black_box(&prepend));
        if round >= 20 {
            total += start.elapsed();
        }
    }
    report("prepend_5k_into_100k", rounds, total);

    // The resampler alone: 100,000 one-minute bars into 1,667 hourly bars.
    let engine = chart(&set_bars, &mut answers);
    let zone = TimeZone::utc();
    let clock = Clock {
        zone: &zone,
        session_ms: 0,
    };
    let mut resampler = Resampler::new(Period::Millis(3_600_000));
    bench("resample_100k_1m_to_1h", 500, || {
        resampler.rebuild(black_box(engine.base()), clock);
        black_box(resampler.bars().len());
    });

    // SetInterval on 100,000 one-minute bars, between 1 hour and 15 minutes, and the frame
    // of the new default view.
    let mut engine = chart(&set_bars, &mut answers);
    let intervals: Vec<Vec<u8>> = [(IntervalUnit::Hour, 1), (IntervalUnit::Minute, 15)]
        .into_iter()
        .map(|(unit, count)| {
            let mut commands = Vec::new();
            encode_set_interval(&mut commands, Interval { unit, count });
            commands
        })
        .collect();
    for interval in &intervals {
        submit(&mut engine, interval);
        frame(&mut engine, &mut answers);
    }
    let mut turn = 0;
    bench("set_interval_100k", 500, || {
        submit(&mut engine, &intervals[turn % 2]);
        turn += 1;
        frame(&mut engine, &mut answers);
    });

    // --- with indicators ---

    // Ten indicators of mixed kinds on the default view of 100,000 bars: averages, bands,
    // a cloud, dots, step lines, a profile, and four oscillator panes.
    let indicators = ten_indicators();
    let mut engine = chart(&set_bars, &mut answers);
    submit(&mut engine, &indicators);
    frame(&mut engine, &mut answers);
    bench_pan(
        "frame_100k_pan_10_indicators",
        &mut engine,
        &mut answers,
        3.0,
    );

    // A trade into the last candle updates every indicator with a replaced bar, then a
    // frame.
    let mut turn = 0;
    for trade in &trades {
        submit(&mut engine, trade);
        frame(&mut engine, &mut answers);
    }
    bench("tick_and_render_10_indicators", 100_000, || {
        submit(&mut engine, &trades[turn % trades.len()]);
        turn += 1;
        frame(&mut engine, &mut answers);
    });

    // One RSI added to 100,000 bars, computed over all of them, and removed again.
    let mut engine = chart(&set_bars, &mut answers);
    let mut add = Vec::new();
    nxt_protocol::encode_add_indicator(
        &mut add,
        99,
        14,
        nxt_protocol::DEFAULT_PANE,
        nxt_protocol::Side::Right,
        &[14.0],
    );
    let mut remove = Vec::new();
    nxt_protocol::encode_remove_source(&mut remove, 99);
    let mut total = Duration::ZERO;
    let rounds = 200;
    for _ in 0..rounds {
        let start = Instant::now();
        submit(&mut engine, black_box(&add));
        total += start.elapsed();
        submit(&mut engine, &remove);
    }
    report("add_indicator_100k", rounds, total);

    drawing_benches(&set_bars, &mut answers);
    trading_benches(&set_bars, &mut answers);
    m5_benches(&set_bars, &mut answers);
    m6_benches(&set_bars, &mut answers);
    m9_benches(&bars(100_000), &set_bars, &mut answers);
    sim_benches();
}

/// Milestone 9: Renko, Kagi, Line Break and Point & Figure over 100,000 bars: a full build
/// of the elements, a pan of the default view, and a trade into the last bar with its frame
/// (the last element is read again from its checkpoint).
fn m9_benches(raw: &[Bar], set_bars: &[u8], answers: &mut Vec<u8>) {
    use nxt_core::{BoxSize, Derived, Reversal, Series, Transform};
    use nxt_protocol::{encode_set_chart_type_params, ChartParams, ChartType};
    let mut series = Series::new();
    for bar in raw {
        let _ = series.append(nxt_core::Bar {
            time: bar.time_ms,
            open: bar.open,
            high: bar.high,
            low: bar.low,
            close: bar.close,
            volume: bar.volume,
        });
    }
    let cases = [
        (
            "renko",
            ChartType::Renko,
            ChartParams::default_for(ChartType::Renko),
            Transform::Renko {
                size: BoxSize::Atr(14),
                wicks: false,
            },
        ),
        (
            "kagi",
            ChartType::Kagi,
            ChartParams::default_for(ChartType::Kagi),
            Transform::Kagi {
                reversal: Reversal::Atr(14),
            },
        ),
        (
            "line_break",
            ChartType::LineBreak,
            ChartParams::default_for(ChartType::LineBreak),
            Transform::LineBreak { lines: 3 },
        ),
        (
            "point_figure",
            ChartType::PointFigure,
            ChartParams {
                value: 10.0,
                count: 3,
                ..ChartParams::NONE
            },
            Transform::PointFigure {
                size: 10.0,
                reversal: 3,
            },
        ),
    ];
    let last = 1_797_724_800_000 + 99_999 * 60_000;
    let close = raw.last().map_or(30_000.0, |bar| bar.close);
    for (name, chart_type, params, transform) in cases {
        let mut derived = Derived::new(transform);
        bench(&format!("{name}_build_100k"), 20, || {
            derived.rebuild(black_box(&series));
        });
        let mut engine = chart(set_bars, answers);
        let mut command = Vec::new();
        encode_set_chart_type_params(&mut command, chart_type, params);
        submit(&mut engine, &command);
        frame(&mut engine, answers);
        bench_pan(&format!("{name}_100k_pan"), &mut engine, answers, 3.0);
        let trades = [
            {
                let mut out = Vec::new();
                encode_tick(&mut out, last + 1_000, close + 60.0, 1.0);
                out
            },
            {
                let mut out = Vec::new();
                encode_tick(&mut out, last + 2_000, close - 60.0, 1.0);
                out
            },
        ];
        for trade in &trades {
            submit(&mut engine, trade);
            frame(&mut engine, answers);
        }
        let mut turn = 0;
        bench(&format!("{name}_100k_tick_and_frame"), 5_000, || {
            submit(&mut engine, &trades[turn % 2]);
            turn += 1;
            frame(&mut engine, answers);
        });
    }
}

/// Milestone 7: the simulator through its ABI, natively: a backtest of the built-in SMA
/// cross over 100,000 bars, from its BacktestRun to its BacktestResult. The WebAssembly build
/// of the same code is timed under Node as `sim_wasm_backtest_100k_bars`.
fn sim_benches() {
    use nxt_sim_abi::commands::{encode_backtest_run, encode_sim_bars};
    use nxt_sim_abi::events::{decode_events, result_status, Event as SimEvent};
    let bars: Vec<nxt_sim::SimBar> = bars(100_000)
        .iter()
        .map(|bar| {
            let bar = nxt_core::Bar {
                time: bar.time_ms,
                open: bar.open,
                high: bar.high,
                low: bar.low,
                close: bar.close,
                volume: bar.volume,
            };
            nxt_sim::SimBar::from_bar(&bar).expect("a bar the simulator takes")
        })
        .collect();
    let mut engine = nxt_sim_abi::Engine::new();
    let mut load = Vec::new();
    encode_sim_bars(&mut load, false, &bars);
    assert_eq!(engine.submit(&load), nxt_sim_abi::Status::Ok);
    engine.step(0);
    let mut run = Vec::new();
    encode_backtest_run(&mut run, 1, true, i64::MIN, i64::MAX, 0, "sma-cross", "{}");
    assert_eq!(engine.submit(&run), nxt_sim_abi::Status::Ok);
    engine.step(0);
    let ok = decode_events(engine.events_bytes())
        .expect("events")
        .iter()
        .any(|event| {
            matches!(event, SimEvent::BacktestResult { status, .. } if *status == result_status::OK)
        });
    assert!(ok, "the backtest ends with a result");
    bench("sim_abi_backtest_100k_bars", 20, || {
        engine.submit(black_box(&run));
        engine.step(0);
        black_box(engine.events_bytes().len());
    });
}

/// A replay of the 100,000 bars with ten indicators, at `at` (a bar index).
fn replay_chart(set_bars: &[u8], answers: &mut Vec<u8>, at: usize) -> Engine {
    let all_bars = bars(100_000);
    let mut engine = chart(set_bars, answers);
    submit(&mut engine, &ten_indicators());
    let mut start = Vec::new();
    nxt_protocol::encode_replay_start(&mut start, all_bars[at].time_ms, 0);
    submit(&mut engine, &start);
    frame(&mut engine, answers);
    engine
}

fn m6_benches(set_bars: &[u8], answers: &mut Vec<u8>) {
    use nxt_protocol::{encode_detect, encode_replay_seek, encode_replay_step, DETECT_ALL};
    let all_bars = bars(100_000);
    let last = all_bars.last().map_or(0, |bar| bar.time_ms);
    let step = |steps: i32| {
        let mut commands = Vec::new();
        encode_replay_step(&mut commands, steps);
        commands
    };

    // One step forward and the frame that shows it: the live path, one bar.
    let mut engine = replay_chart(set_bars, answers, 50_000);
    let forward = step(1);
    bench("replay_step_100k_10_indicators", 20_000, || {
        submit(&mut engine, &forward);
        frame(&mut engine, answers);
    });

    // One step back and its frame: a jump that restores the indicators' checkpoints.
    let mut engine = replay_chart(set_bars, answers, 99_000);
    let back = step(-1);
    bench("replay_step_back_100k_10_indicators", 5_000, || {
        submit(&mut engine, &back);
        frame(&mut engine, answers);
    });

    // Seeks between two places 60,000 bars apart, each with its frame.
    let mut engine = replay_chart(set_bars, answers, 20_000);
    let seeks: Vec<Vec<u8>> = [80_000usize, 20_000]
        .iter()
        .map(|&k| {
            let mut commands = Vec::new();
            encode_replay_seek(&mut commands, all_bars[k].time_ms);
            commands
        })
        .collect();
    let mut turn = 0;
    bench("replay_seek_100k_10_indicators", 2_000, || {
        submit(&mut engine, &seeks[turn % 2]);
        turn += 1;
        frame(&mut engine, answers);
    });

    // The pattern detector at the highest sensitivity over the last 1,000 bars.
    let mut engine = chart(set_bars, answers);
    let mut detect = Vec::new();
    encode_detect(&mut detect, 1, DETECT_ALL, last - 999 * 60_000, last, 1.0);
    bench("detect_1000_bars_sens_1", 200, || {
        submit(&mut engine, &detect);
        black_box(engine.render());
    });
}

/// `count` drawings over the last 150 bars of the 100,000, at prices within 60 of
/// `around`: every drawing tool in turn, with texts and labels.
fn drawings(count: u32, around: f64) -> Vec<u8> {
    drawings_of(count, around, |_| true)
}

/// As [`drawings`], with the tools whose number `keep` accepts.
fn drawings_of(count: u32, around: f64, keep: impl Fn(u32) -> bool) -> Vec<u8> {
    use nxt_scene::drawings::tools::{all, Count};
    let tools: Vec<_> = all().filter(|tool| keep(tool.id)).collect();
    let mut out = Vec::new();
    for k in 0..count {
        let tool = tools[k as usize % tools.len()];
        let n = match tool.count {
            Count::Exactly(n) => n,
            Count::AtLeast(n) => n.max(3),
            Count::Stroke => 12,
        };
        let anchors: Vec<Anchor> = (0..n)
            .map(|i| {
                let bar = 99_850 + ((i64::from(k) * 13 + i as i64 * 29) % 140);
                if tool.screen {
                    Anchor {
                        time_ms: (bar - 99_850) * 7_000,
                        price: 0.1 + 0.8 * f64::from((k + i as u32) % 10) / 10.0,
                    }
                } else {
                    Anchor {
                        time_ms: 1_797_724_800_000 + bar * 60_000,
                        price: around - 60.0 + f64::from((k * 7 + i as u32 * 11) % 120),
                    }
                }
            })
            .collect();
        encode_add_drawing(
            &mut out,
            &DrawingHeader {
                id: k + 1,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &anchors,
            &[],
        );
    }
    out
}

fn pointer(kind: PointerKind, x: f32, y: f32) -> Vec<u8> {
    let mut commands = Vec::new();
    encode_pointer(
        &mut commands,
        &Pointer {
            kind,
            pointer_id: 1,
            x,
            y,
            buttons: u32::from(kind != PointerKind::Up && kind != PointerKind::Move),
            modifiers: 0,
            pointer_type: PointerType::Mouse,
        },
    );
    commands
}

fn drawing_benches(set_bars: &[u8], answers: &mut Vec<u8>) {
    // The pan of `frame_100k_pan` with 200 drawings in view: the base layer and the
    // drawings layer are painted every time.
    let mut engine = chart(set_bars, answers);
    let last_close = bars(100_000).last().map_or(30_000.0, |bar| bar.close);
    let add = drawings(200, last_close);
    submit(&mut engine, &add);
    frame(&mut engine, answers);
    bench_pan("frame_100k_pan_200_drawings", &mut engine, answers, 3.0);

    // One frame of a handle drag among 200 drawings: the selected trend line's first
    // handle follows the pointer; only the overlay is painted.
    let mut engine = chart(set_bars, answers);
    submit(&mut engine, &add);
    let mut line = Vec::new();
    encode_add_drawing(
        &mut line,
        &DrawingHeader {
            id: 9_999,
            tool: 10,
            pane: 0,
            flags: nxt_protocol::drawing_flag::SELECTED,
            z: 1_000,
        },
        &[
            Anchor {
                time_ms: 1_797_724_800_000 + 99_880 * 60_000,
                price: last_close,
            },
            Anchor {
                time_ms: 1_797_724_800_000 + 99_960 * 60_000,
                price: last_close + 20.0,
            },
        ],
        &[],
    );
    submit(&mut engine, &line);
    frame(&mut engine, answers);
    let handle = first_handle(engine.display_bytes());
    submit(
        &mut engine,
        &pointer(PointerKind::Down, handle[0], handle[1]),
    );
    frame(&mut engine, answers);
    let moves = [
        pointer(PointerKind::Move, handle[0] + 12.0, handle[1] + 7.0),
        pointer(PointerKind::Move, handle[0] - 9.0, handle[1] - 5.0),
    ];
    for step in &moves {
        submit(&mut engine, step);
        frame(&mut engine, answers);
    }
    let mut turn = 0;
    bench("drag_handle_200_drawings", 20_000, || {
        submit(&mut engine, &moves[turn % 2]);
        turn += 1;
        assert_eq!(frame(&mut engine, answers), 1);
    });

    // Hit-testing 1,000 drawings: a pointer move over the plot, which looks for the
    // drawing under it to choose the cursor. No frame is rendered.
    let mut engine = chart(set_bars, answers);
    let add = drawings(1_000, last_close);
    submit(&mut engine, &add);
    frame(&mut engine, answers);
    let hovers = [
        pointer(PointerKind::Move, 1_100.25, 300.5),
        pointer(PointerKind::Move, 1_212.0, 411.75),
    ];
    let mut turn = 0;
    bench("hit_test_1000_drawings", 20_000, || {
        submit(&mut engine, &hovers[turn % 2]);
        turn += 1;
    });
}

/// The trading overlay over the 100,000 bars: forty order lines and ten positions with a
/// stop-loss and a take-profit around the last close, and 1,000 trades over the last 2,000
/// bars.
fn trading_overlay() -> Vec<u8> {
    use nxt_protocol::{OrderKind, OrderLine, PositionLine, TradeMark, TradeSide};
    let all = bars(100_000);
    let last = all.last().map_or(30_000.0, |bar| bar.close);
    let mut out = Vec::new();
    for i in 0..40u32 {
        let price = last + (f64::from(i) - 20.0) * 4.0;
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
                price,
                price2: (i % 3 == 2).then_some(price + 2.0),
                since_ms: i64::MIN,
                qty: "0.10",
                label: "Limit",
                style: None,
            },
        );
    }
    for i in 0..10u32 {
        let price = last + (f64::from(i) - 5.0) * 10.0;
        nxt_protocol::encode_set_position_line(
            &mut out,
            &PositionLine {
                id: i + 1,
                side: TradeSide::Buy,
                flags: 4 | 8 | 16,
                pnl_sign: 1,
                price,
                stop: Some(price - 30.0),
                target: Some(price + 40.0),
                since_ms: i64::MIN,
                qty: "1.00",
                pnl: "+12.50",
            },
        );
    }
    let labels: Vec<String> = (0..1_000).map(|i| format!("#{i}")).collect();
    let trades: Vec<TradeMark<'_>> = (0..1_000)
        .map(|i| {
            let entry = &all[98_000 + i * 2];
            let exit = &all[98_001 + i * 2];
            TradeMark {
                entry_ms: entry.time_ms,
                entry_price: entry.close,
                exit: (i % 7 != 0).then_some((exit.time_ms, exit.close)),
                side: if i % 2 == 0 {
                    TradeSide::Buy
                } else {
                    TradeSide::Sell
                },
                result: (i % 3) as i32 - 1,
                label: &labels[i],
            }
        })
        .collect();
    nxt_protocol::encode_set_trades(&mut out, false, &trades);
    out
}

fn trading_benches(set_bars: &[u8], answers: &mut Vec<u8>) {
    // The pan of `frame_100k_pan` with the trading overlay: the base layer and the
    // drawings layer are painted every time.
    let mut engine = chart(set_bars, answers);
    submit(&mut engine, &trading_overlay());
    frame(&mut engine, answers);
    bench_pan(
        "frame_100k_pan_50_lines_1000_trades",
        &mut engine,
        answers,
        3.0,
    );
}

/// The center of the first handle in a frame: the first white circle.
fn first_handle(frame: &[u8]) -> [f32; 2] {
    let ops = nxt_protocol::decode_display_list(frame).expect("a frame");
    ops.iter()
        .find_map(|op| match op {
            nxt_protocol::DrawOp::Path { fill, points, .. } if *fill == 0xFFFF_FFFF => {
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for p in points {
                    x0 = x0.min(p[0]);
                    y0 = y0.min(p[1]);
                    x1 = x1.max(p[0]);
                    y1 = y1.max(p[1]);
                }
                Some([(x0 + x1) / 2.0, (y0 + y1) / 2.0])
            }
            _ => None,
        })
        .expect("a handle")
}

/// Ten indicators of mixed kinds, the core choosing their panes: SMA, EMA, Bollinger
/// bands, Ichimoku, parabolic SAR, pivot points, volume profile, RSI, MACD and volume.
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

/// The tools that milestone 5 added: Fibonacci beyond the retracement, pitchforks and
/// Gann, patterns, cycles, and the trading and measuring tools after `measure`.
fn m5_tool(id: u32) -> bool {
    (71..=107).contains(&id) || (113..=120).contains(&id)
}

fn m5_benches(set_bars: &[u8], answers: &mut Vec<u8>) {
    use nxt_protocol::{encode_detect, encode_set_alert, AlertCondition, AlertRepeat, DETECT_ALL};
    let all_bars = bars(100_000);
    let last = all_bars.last().map_or(0, |bar| bar.time_ms);
    let last_close = all_bars.last().map_or(30_000.0, |bar| bar.close);

    // The pan of `frame_100k_pan` with 200 drawings of the 40 new tools in view.
    let mut engine = chart(set_bars, answers);
    submit(&mut engine, &drawings_of(200, last_close, m5_tool));
    frame(&mut engine, answers);
    bench_pan("frame_100k_pan_200_m5_drawings", &mut engine, answers, 3.0);

    // A trade into the last bar with 100 alerts on horizontal lines at the last close.
    // The trades alternate above and below, so every alert fires on every trade.
    let mut engine = chart(set_bars, answers);
    let mut commands = Vec::new();
    for k in 0..100u32 {
        encode_add_drawing(
            &mut commands,
            &DrawingHeader {
                id: k + 1,
                tool: 13,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &[Anchor {
                time_ms: last - 30 * 60_000,
                price: last_close,
            }],
            &[],
        );
        encode_set_alert(
            &mut commands,
            k + 1,
            k + 1,
            0,
            AlertCondition::Crossing,
            AlertRepeat::EveryTime,
            "",
        );
    }
    submit(&mut engine, &commands);
    frame(&mut engine, answers);
    let trades: Vec<Vec<u8>> = [last_close - 2.5, last_close + 2.5]
        .iter()
        .enumerate()
        .map(|(k, &price)| {
            let mut commands = Vec::new();
            encode_tick(&mut commands, last + 1_000 * (k as i64 + 1), price, 0.5);
            commands
        })
        .collect();
    for trade in &trades {
        submit(&mut engine, trade);
        frame(&mut engine, answers);
    }
    let mut turn = 0;
    bench("tick_with_100_alerts", 100_000, || {
        submit(&mut engine, &trades[turn % 2]);
        turn += 1;
        frame(&mut engine, answers);
    });

    // The pattern detector over the last 1,000 bars, every kind, default sensitivity:
    // the Detect command and the render that delivers the Detected event.
    let mut engine = chart(set_bars, answers);
    let mut detect = Vec::new();
    encode_detect(&mut detect, 1, DETECT_ALL, last - 999 * 60_000, last, 0.5);
    bench("detect_1000_bars", 500, || {
        submit(&mut engine, &detect);
        black_box(engine.render());
    });
}
