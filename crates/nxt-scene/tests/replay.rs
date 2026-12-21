//! Replay through the whole engine: a replayed chart against a chart that receives the
//! same bars live.

mod common;

use common::chart::{chart_type, compare, indicator, remove_source, scale_mode};
use common::{
    draw, mouse, mouse_move, set_bars, set_interval, update_bars, walk, Host, Rng, MINUTE, START,
};
use nxt_protocol::{
    encode_advance, encode_query_values, encode_replay_pause, encode_replay_pick,
    encode_replay_play, encode_replay_seek, encode_replay_start, encode_replay_step,
    encode_replay_stop, encode_set_alert, encode_set_signal_map, encode_set_signals,
    encode_set_sub_bars, replay_flag, AlertCondition, AlertFired, AlertRepeat, Anchor, AnchorRef,
    Bar, ChartType, Command, Direction, DirectionFilter, Event, IntervalUnit, PointerKind, PropKey,
    PropertyValue, ReplayMode, ScaleMode, Side, SignalSpec, Status, TemplateSpec, DEFAULT_PANE,
    MAIN_PANE, MAIN_SOURCE, NO_BAR, NO_PANE,
};

const SMA: u32 = 1;
const EMA: u32 = 2;
const BB: u32 = 5;
const PSAR: u32 = 8;
const RSI: u32 = 14;
const MACD: u32 = 15;
const TREND_LINE: u32 = 10;
const HORIZONTAL_LINE: u32 = 13;

/// The indicators every chart here carries, as `(id, kind, params)`.
const INDICATORS: [(u32, u32, &[f64]); 6] = [
    (1, SMA, &[10.0]),
    (2, EMA, &[20.0]),
    (3, RSI, &[]),
    (4, MACD, &[]),
    (5, BB, &[]),
    (6, PSAR, &[]),
];

fn buf(f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut out = Vec::new();
    f(&mut out);
    out
}

/// The indicators, a horizontal line at `level` and an alert on every crossing of it.
fn setup(level: f64) -> Vec<u8> {
    let mut out = Vec::new();
    for (id, kind, params) in INDICATORS {
        out.extend(indicator(id, kind, DEFAULT_PANE, params));
    }
    let anchor = Anchor {
        time_ms: START,
        price: level,
    };
    out.extend(draw::add(100, HORIZONTAL_LINE, 0, 0, &[anchor], &[]));
    encode_set_alert(
        &mut out,
        7,
        100,
        0,
        AlertCondition::Crossing,
        AlertRepeat::EveryTime,
        "level",
    );
    out
}

/// A chart of `bars` with the indicators and the alert, then `extra` commands.
fn chart_of(bars: &[Bar], interval_ms: i64, level: f64, extra: &[u8]) -> Host {
    let mut host = Host::with(800.0, 400.0, 1.0, bars, interval_ms);
    host.run(&setup(level));
    if !extra.is_empty() {
        host.run(extra);
    }
    host
}

fn fired(host: &Host) -> Vec<AlertFired> {
    host.events
        .iter()
        .filter_map(|e| match e {
            Event::AlertFired(a) => Some(a.clone()),
            _ => None,
        })
        .collect()
}

/// `alerts` as a replay fires them.
fn as_replayed(alerts: Vec<AlertFired>) -> Vec<AlertFired> {
    alerts
        .into_iter()
        .map(|a| AlertFired {
            replayed: true,
            ..a
        })
        .collect()
}

/// The values of every output of every indicator, as bits so that NaN equals NaN.
fn values(host: &Host) -> Vec<Vec<u64>> {
    let mut all = Vec::new();
    for (id, _, _) in INDICATORS {
        for k in 0.. {
            let Some(column) = host.engine.source_values(id, k) else {
                break;
            };
            all.push(column.iter().map(|v| v.to_bits()).collect());
        }
    }
    all
}

/// The bars drawn: the displayed bars, or their Heikin Ashi bars.
fn bars_of(host: &Host) -> Vec<Bar> {
    let series = host.engine.displayed();
    (0..series.len())
        .map(|i| {
            let b = series.bar(i).unwrap();
            Bar {
                time_ms: b.time,
                open: b.open,
                high: b.high,
                low: b.low,
                close: b.close,
                volume: b.volume,
            }
        })
        .collect()
}

type State = (ReplayMode, u32, i64, f64, i32);

fn replay_states(host: &Host) -> Vec<State> {
    host.events
        .iter()
        .filter_map(|e| match *e {
            Event::ReplayState {
                mode,
                flags,
                cursor_ms,
                speed,
                index,
            } => Some((mode, flags, cursor_ms, speed, index)),
            _ => None,
        })
        .collect()
}

/// One random move of a replay script, as commands.
fn random_move(rng: &mut Rng, bars: &[Bar]) -> Vec<u8> {
    match rng.below(6) {
        0 => buf(|o| encode_replay_step(o, 1 + rng.below(3) as i32)),
        1 => buf(|o| encode_replay_step(o, 1 + rng.below(600) as i32)),
        2 => buf(|o| encode_replay_step(o, -(1 + rng.below(400) as i32))),
        3 => {
            let k = rng.below(bars.len() as u64 + 20) as usize;
            let at = bars
                .get(k)
                .map_or(START + 100_000 * MINUTE, |b| b.time_ms + 1);
            buf(|o| encode_replay_seek(o, at))
        }
        4 => {
            let speed = 5.0 + rng.below(200) as f64;
            let (a, b) = (rng.below(1_500) as f64, rng.below(300) as f64);
            buf(|o| {
                encode_replay_play(o, speed);
                encode_advance(o, a);
                encode_advance(o, b);
                encode_replay_pause(o);
            })
        }
        _ => buf(|o| {
            encode_replay_play(o, 0.0);
            encode_advance(o, 16.0);
            encode_advance(o, 16.0);
        }),
    }
}

/// Whether a script moves by jumping: a step back or a seek.
fn jumps(commands: &[u8]) -> bool {
    nxt_protocol::decode_commands(commands)
        .unwrap()
        .any(|c| match c {
            Command::ReplayStep { steps } => steps < 0,
            Command::ReplaySeek { .. } => true,
            _ => false,
        })
}

/// Plays a random script on a replayed chart and checks, after every move, that the
/// indicators equal those of a chart that received the same bars live and of a fresh load
/// of the bars shown, and that the alerts of a forward move are those the same bars fire
/// live.
fn replay_equals_live(interval: Option<(IntervalUnit, u32)>, heikin: bool, seed: u64) {
    let bars = walk(1_400, seed, 10_000, 40, MINUTE);
    let level = bars[700].close;
    let mut extra = Vec::new();
    if let Some((unit, count)) = interval {
        extra.extend(set_interval(unit, count));
    }
    if heikin {
        extra.extend(chart_type(ChartType::HeikinAshi));
    }
    let mut replayed = chart_of(&bars, MINUTE, level, &extra);
    let mut rng = Rng::new(seed ^ 0x5EED);
    let start = 200 + rng.below(800) as usize;
    replayed.run(&buf(|o| encode_replay_start(o, bars[start].time_ms, 0)));
    assert!(fired(&replayed).is_empty());
    let mut shown = replayed.engine.base().len();
    let (mut total_fired, mut total_jumps) = (0, 0);
    assert_eq!(shown, start + 1);
    // The live twin: loaded with the bars shown, then fed what a forward move shows.
    let mut live = chart_of(&bars[..shown], MINUTE, level, &extra);
    for round in 0..60 {
        let commands = random_move(&mut rng, &bars);
        replayed.run(&commands);
        let now = replayed.engine.base().len();
        assert_eq!(
            replayed.engine.base().last().map(|b| b.time),
            Some(bars[now - 1].time_ms)
        );
        if now > shown && !jumps(&commands) {
            live.run(&update_bars(&bars[shown..now]));
            total_fired += fired(&live).len();
            let expected = as_replayed(fired(&live));
            assert_eq!(
                fired(&replayed),
                expected,
                "seed {seed} round {round}: alerts"
            );
        } else {
            assert!(fired(&replayed).is_empty(), "round {round}: a jump fired");
            live = chart_of(&bars[..now], MINUTE, level, &extra);
            total_jumps += 1;
        }
        shown = now;
        assert_eq!(bars_of(&replayed), bars_of(&live), "round {round}: bars");
        assert_eq!(
            values(&replayed),
            values(&live),
            "seed {seed} round {round}"
        );
        if round % 10 == 0 {
            let fresh = chart_of(&bars[..now], MINUTE, level, &extra);
            assert_eq!(values(&replayed), values(&fresh), "round {round}: fresh");
        }
    }
    // The script exercised both paths.
    assert!(
        total_fired > 0 && total_jumps > 0,
        "{total_fired} {total_jumps}"
    );
    replayed.run(&buf(encode_replay_stop));
    let full = chart_of(&bars, MINUTE, level, &extra);
    assert_eq!(bars_of(&replayed), bars_of(&full));
    assert_eq!(values(&replayed), values(&full));
}

#[test]
fn replay_gives_the_indicators_and_alerts_of_live_data() {
    for seed in 1..=4 {
        replay_equals_live(None, false, seed);
    }
}

#[test]
fn replay_on_a_resampled_interval_gives_those_of_live_data() {
    for seed in 5..=7 {
        replay_equals_live(Some((IntervalUnit::Minute, 5)), false, seed);
    }
}

/// On five-minute bars made of one-minute ones, a cursor inside the bar that ends at a
/// checkpoint (256 bars) shows that bar half made: the checkpoint is of the finished bar
/// and must not be used.
#[test]
fn a_bar_in_the_making_at_a_checkpoint_does_not_take_the_checkpoint() {
    let bars = walk(1_400, 11, 10_000, 40, MINUTE);
    let level = bars[700].close;
    let five = set_interval(IntervalUnit::Minute, 5);
    let mut replayed = chart_of(&bars, MINUTE, level, &five);
    replayed.run(&buf(|o| encode_replay_start(o, bars[1_300].time_ms, 0)));
    // Displayed bar 255 is made of the one-minute bars 1275 to 1279.
    for cursor in [1_277usize, 1_275, 1_279, 1_276, 1_290, 1_278] {
        replayed.run(&buf(|o| encode_replay_seek(o, bars[cursor].time_ms)));
        let fresh = chart_of(&bars[..=cursor], MINUTE, level, &five);
        assert_eq!(replayed.engine.displayed().len(), cursor / 5 + 1);
        assert_eq!(values(&replayed), values(&fresh), "cursor {cursor}");
        // And on from there, as live data.
        replayed.run(&buf(|o| encode_replay_step(o, 1)));
        let mut live = fresh;
        live.run(&update_bars(&bars[cursor + 1..cursor + 2]));
        assert_eq!(
            values(&replayed),
            values(&live),
            "cursor {cursor}, a step on"
        );
    }
}

#[test]
fn replay_of_heikin_ashi_bars_gives_those_of_live_data() {
    replay_equals_live(None, true, 8);
    replay_equals_live(Some((IntervalUnit::Minute, 15)), true, 9);
}

#[test]
fn the_state_follows_start_play_end_and_stop() {
    let bars = walk(300, 3, 10_000, 40, MINUTE);
    let mut host = chart_of(&bars, MINUTE, bars[0].close, &[]);
    host.run(&buf(|o| encode_replay_start(o, bars[100].time_ms, 0)));
    assert_eq!(
        replay_states(&host),
        [(ReplayMode::Paused, 0, bars[100].time_ms, 1.0, 100)]
    );
    // At 10 bars a second, 250 ms is two and a half steps.
    host.run(&buf(|o| {
        encode_replay_play(o, 10.0);
        encode_advance(o, 250.0);
    }));
    assert_eq!(
        replay_states(&host),
        [(ReplayMode::Playing, 0, bars[102].time_ms, 10.0, 102)]
    );
    host.run(&buf(|o| encode_advance(o, 250.0)));
    assert_eq!(host.engine.base().len(), 106);
    // A long sleep counts as one second at most.
    host.run(&buf(|o| encode_advance(o, 60_000.0)));
    assert_eq!(host.engine.base().len(), 116);
    // Nothing moves without an Advance, and nothing is reported.
    host.run(&[]);
    assert!(replay_states(&host).is_empty());
    assert_eq!(host.engine.base().len(), 116);
    // The end pauses.
    host.run(&buf(|o| encode_replay_seek(o, bars[297].time_ms)));
    host.run(&buf(|o| encode_advance(o, 1_000.0)));
    assert_eq!(
        replay_states(&host).last(),
        Some(&(ReplayMode::Ended, 0, bars[299].time_ms, 10.0, 299))
    );
    host.run(&buf(encode_replay_stop));
    assert_eq!(
        replay_states(&host),
        [(ReplayMode::Off, 0, 0, 10.0, NO_BAR)]
    );
    assert!(!host.engine.in_replay());
}

#[test]
fn live_data_during_a_replay_waits_in_the_history() {
    let bars = walk(300, 4, 10_000, 40, MINUTE);
    let mut host = chart_of(&bars[..200], MINUTE, bars[0].close, &[]);
    host.run(&buf(|o| encode_replay_start(o, bars[50].time_ms, 0)));
    host.run(&update_bars(&bars[200..250]));
    assert_eq!(host.engine.base().len(), 51);
    assert_eq!(host.engine.history().len(), 250);
    // An UpdateBars older than the history's last bar is refused, as live.
    assert_eq!(
        host.engine.submit(&update_bars(&bars[100..101])),
        Status::BadPayload
    );
    host.run(&buf(encode_replay_stop));
    let full = chart_of(&bars[..250], MINUTE, bars[0].close, &[]);
    assert_eq!(bars_of(&host), bars_of(&full));
    assert_eq!(values(&host), values(&full));
    // A SetBars leaves a replay.
    host.run(&buf(|o| encode_replay_start(o, bars[50].time_ms, 0)));
    host.run(&set_bars(&bars[..120], 2, MINUTE));
    assert!(!host.engine.in_replay());
    assert_eq!(host.engine.base().len(), 120);
}

#[test]
fn a_start_needs_bars_and_sub_bars_shorter_than_the_bars() {
    let mut host = Host::with(800.0, 400.0, 1.0, &[], MINUTE);
    assert_eq!(
        host.engine
            .submit(&buf(|o| encode_replay_start(o, START, 0))),
        Status::BadPayload
    );
    let bars = walk(30, 5, 10_000, 40, 5 * MINUTE);
    host.run(&set_bars(&bars, 2, 5 * MINUTE));
    assert_eq!(
        host.engine
            .submit(&buf(|o| encode_replay_start(o, START, 5 * MINUTE))),
        Status::BadPayload
    );
    host.run(&buf(|o| encode_replay_start(o, START, MINUTE)));
    assert!(host.engine.in_replay());
}

/// Five-minute bars made of the one-minute bars in `sub`, as the resampler makes them.
fn five_minute(sub: &[Bar]) -> Vec<Bar> {
    sub.chunks(5)
        .map(|c| {
            let mut agg = Bar {
                time_ms: c[0].time_ms,
                ..c[0]
            };
            for b in &c[1..] {
                agg.high = agg.high.max(b.high);
                agg.low = agg.low.min(b.low);
                agg.close = b.close;
                agg.volume += b.volume;
            }
            agg
        })
        .collect()
}

#[test]
fn with_sub_bars_a_bar_forms_from_them_and_alerts_see_it_form() {
    let sub = walk(1_000, 6, 10_000, 40, MINUTE);
    let bars = five_minute(&sub);
    let level = bars[100].close;
    let mut host = chart_of(&bars, 5 * MINUTE, level, &[]);
    host.run(&buf(|o| encode_replay_start(o, bars[99].time_ms, MINUTE)));
    // The replay asks for the sub-bars ahead of the cursor.
    let asked: Vec<(i64, i64, i64)> = host
        .events
        .iter()
        .filter_map(|e| match *e {
            Event::NeedSubBars {
                from_ms,
                to_ms,
                interval_ms,
            } => Some((from_ms, to_ms, interval_ms)),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1);
    let (from, to, interval) = asked[0];
    assert_eq!((from, interval), (bars[100].time_ms, MINUTE));
    let given: Vec<Bar> = sub
        .iter()
        .filter(|b| b.time_ms >= from && b.time_ms < to)
        .copied()
        .collect();
    host.run(&buf(|o| encode_set_sub_bars(o, MINUTE, &given)));
    let mut live = chart_of(&bars[..100], 5 * MINUTE, level, &[]);
    for step in 0..40 {
        host.run(&buf(|o| encode_replay_step(o, 1)));
        assert!(replay_states(&host)
            .iter()
            .all(|s| s.1 & replay_flag::SUB_BARS != 0));
        let k = 100 + step / 5;
        let part = step % 5 + 1;
        let shown = bars_of(&host);
        assert_eq!(shown.len(), k + 1);
        if part == 5 {
            assert_eq!(shown[k], bars[k], "a completed bar is the stored bar");
        } else {
            let formed = five_minute(&sub[k * 5..k * 5 + part])[0];
            assert_eq!(shown[k], formed, "step {step}");
        }
        live.run(&update_bars(&[shown[k]]));
        assert_eq!(fired(&host), as_replayed(fired(&live)), "step {step}");
        assert_eq!(values(&host), values(&live), "step {step}");
    }
    // Back into a bar in the making: it is shown formed, as a load.
    host.run(&buf(|o| encode_replay_step(o, -3)));
    let shown = bars_of(&host);
    assert_eq!(shown.len(), 108);
    assert_eq!(shown[107], five_minute(&sub[535..537])[0]);
    let fresh = chart_of(&shown, 5 * MINUTE, level, &[]);
    assert_eq!(values(&host), values(&fresh));
}

/// The answer to a QueryValues: `(from, plot_count, count, values)`.
fn query(host: &mut Host, source: u32, from: i32, count: u32) -> (i32, u32, u32, Vec<f64>) {
    host.run(&buf(|o| encode_query_values(o, 42, source, from, count)));
    host.events
        .iter()
        .find_map(|e| match e {
            Event::Values {
                request_id: 42,
                source_id,
                from_index,
                plot_count,
                count,
                values,
            } if *source_id == source => Some((*from_index, *plot_count, *count, values.clone())),
            _ => None,
        })
        .expect("a Values")
}

#[test]
fn query_values_reads_up_to_the_cursor_only() {
    let bars = walk(300, 7, 10_000, 40, MINUTE);
    let mut host = chart_of(&bars, MINUTE, bars[0].close, &[]);
    // The main series: open, high, low, close and volume, one plot after the other.
    let (from, plots, count, values) = query(&mut host, MAIN_SOURCE, 298, 10);
    assert_eq!((from, plots, count), (298, 5, 2));
    let (a, b) = (bars[298], bars[299]);
    assert_eq!(
        values,
        [a.open, b.open, a.high, b.high, a.low, b.low, a.close, b.close, a.volume, b.volume]
    );
    // MACD: three plots.
    let (_, plots, count, values) = query(&mut host, 4, 280, 3);
    assert_eq!((plots, count), (3, 3));
    let macd = host.engine.source_values(4, 0).unwrap();
    assert_eq!(values[..3], macd[280..283]);
    // In a replay nothing after the cursor is read.
    host.run(&buf(|o| encode_replay_start(o, bars[150].time_ms, 0)));
    let (from, plots, count, _) = query(&mut host, 1, 140, 100);
    assert_eq!((from, plots, count), (140, 1, 11));
    let (from, _, count, _) = query(&mut host, 1, 400, 5);
    assert_eq!((from, count), (151, 0));
    // A negative start reads from the first bar; an unknown source has no plots.
    let (from, _, count, _) = query(&mut host, 1, -5, 3);
    assert_eq!((from, count), (0, 3));
    let (_, plots, count, values) = query(&mut host, 999, 0, 3);
    assert_eq!((plots, count, values.len()), (0, 0, 0));
}

fn crosshairs(host: &Host) -> Vec<(i64, i32, u32)> {
    host.events
        .iter()
        .filter_map(|e| match *e {
            Event::Crosshair {
                time_ms,
                index,
                pane,
            } => Some((time_ms, index, pane)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_crosshair_event_follows_the_bar_under_the_pointer() {
    let bars = walk(300, 8, 10_000, 40, MINUTE);
    let mut host = chart_of(&bars, MINUTE, bars[0].close, &[]);
    host.run(&mouse_move(400.0, 100.0));
    let first = crosshairs(&host);
    assert_eq!(first.len(), 1);
    let (time, index, pane) = first[0];
    assert_eq!(pane, MAIN_PANE);
    assert_eq!(bars[index as usize].time_ms, time);
    // Within the same bar: nothing new.
    host.run(&mouse_move(400.5, 120.0));
    assert!(crosshairs(&host).is_empty());
    host.run(&mouse_move(300.0, 100.0));
    let moved = crosshairs(&host);
    assert_eq!(moved.len(), 1);
    assert!(moved[0].1 < index);
    host.run(&mouse(PointerKind::Leave, 300.0, 100.0));
    assert_eq!(crosshairs(&host), [(0, NO_BAR, NO_PANE)]);
}

#[test]
fn pick_mode_starts_the_replay_at_the_bar_clicked() {
    let bars = walk(300, 9, 10_000, 40, MINUTE);
    let mut host = chart_of(&bars, MINUTE, bars[0].close, &[]);
    host.run(&buf(|o| encode_replay_pick(o, true)));
    assert_eq!(
        replay_states(&host),
        [(ReplayMode::Off, replay_flag::PICKING, 0, 1.0, NO_BAR)]
    );
    host.run(&mouse_move(400.0, 100.0));
    let (time, index, _) = crosshairs(&host)[0];
    let view = host.engine.visible_bars();
    host.run(&mouse(PointerKind::Down, 400.0, 100.0));
    assert!(host.engine.in_replay());
    assert_eq!(host.engine.base().len(), index as usize + 1);
    assert_eq!(
        replay_states(&host),
        [(ReplayMode::Paused, 0, time, 1.0, index)]
    );
    // The press neither panned the chart nor started a drawing: the cursor bar is where it
    // was, and only the alert's line is drawn.
    host.run(&mouse_move(300.0, 100.0));
    host.run(&mouse(PointerKind::Up, 300.0, 100.0));
    assert_eq!(
        host.engine.visible_bars().map(|v| v.1),
        Some(index as usize)
    );
    assert!(view.is_some());
    assert!(!host
        .events
        .iter()
        .any(|e| matches!(e, Event::DrawingCreated(_))));
}

/// A signal map that draws a red trend line from each signal's point, and one signal at
/// `time` with the price `price`.
fn one_signal(time: i64, price: f64) -> Vec<u8> {
    let r = |offset| AnchorRef {
        time_point: 0,
        price_source: 0,
        offset,
    };
    let anchors = [r(0), r(6)];
    let red = [(PropKey::LineColor, PropertyValue::Color(0xFF00_00FF))];
    let mut out = Vec::new();
    encode_set_signal_map(
        &mut out,
        "mark",
        &[TemplateSpec {
            tool: TREND_LINE,
            flags: 0,
            direction: DirectionFilter::Any,
            anchors: &anchors,
            properties: &red,
        }],
    );
    let points = [Anchor {
        time_ms: time,
        price,
    }];
    let spec = SignalSpec {
        id: 1,
        kind: "mark",
        direction: Direction::Long,
        points: &points,
        entry: None,
        stop: None,
        targets: &[],
        label: "",
    };
    encode_set_signals(&mut out, false, &[spec]);
    out
}

#[test]
fn signals_after_the_cursor_are_hidden() {
    let bars = walk(300, 10, 10_000, 40, MINUTE);
    let mut host = chart_of(&bars, MINUTE, bars[0].close, &[]);
    host.run(&one_signal(bars[280].time_ms, bars[280].close));
    let red = |host: &Host| {
        host.paths(1)
            .into_iter()
            .any(|(_, stroke, _)| stroke == 0xFF00_00FF)
    };
    assert!(red(&host));
    host.run(&buf(|o| encode_replay_start(o, bars[250].time_ms, 0)));
    assert!(!red(&host));
    host.run(&buf(|o| encode_replay_step(o, 40)));
    assert!(red(&host));
}

#[test]
fn removing_the_last_compare_series_brings_the_scale_mode_back() {
    let bars = walk(100, 11, 10_000, 40, MINUTE);
    let other = walk(100, 12, 5_000, 20, MINUTE);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    host.run(&scale_mode(MAIN_PANE, Side::Right, ScaleMode::Log));
    host.run(&compare(20, 0xFF00_00FF, MINUTE, &other, "B"));
    host.run(&compare(21, 0x00FF_00FF, MINUTE, &other, "C"));
    let mode = |host: &Host| host.engine.scale_mode(MAIN_PANE, Side::Right);
    assert_eq!(mode(&host), Some(ScaleMode::Percent));
    host.run(&remove_source(20));
    assert_eq!(mode(&host), Some(ScaleMode::Percent));
    host.run(&remove_source(21));
    assert_eq!(mode(&host), Some(ScaleMode::Log));
    // A mode chosen while comparing stays.
    host.run(&compare(22, 0xFF00_00FF, MINUTE, &other, "B"));
    host.run(&scale_mode(MAIN_PANE, Side::Right, ScaleMode::Indexed));
    host.run(&remove_source(22));
    assert_eq!(mode(&host), Some(ScaleMode::Indexed));
}
