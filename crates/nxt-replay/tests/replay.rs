//! The replay state machine against a plain model of what the chart shows.

use nxt_core::{Bar, Clock, Period, Resampler, Series, TimeZone};
use nxt_replay::{
    BarSink, Checkpoints, Mode, Replay, CHECKPOINT_EVERY, MAX_STEPS_PER_ADVANCE, SUB_BARS_AHEAD,
};

const HOUR: i64 = 3_600_000;
const QUARTER: i64 = 900_000;
const T0: i64 = 1_800_000_000_000 - 1_800_000_000_000 % HOUR;

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// What a chart shows, kept as a feed and a load would leave it.
#[derive(Default)]
struct Shown {
    bars: Vec<Bar>,
    feeds: usize,
    jumps: usize,
}

impl BarSink for Shown {
    fn feed<I: Iterator<Item = Bar>>(&mut self, bars: I) {
        for bar in bars {
            self.feeds += 1;
            match self.bars.last_mut() {
                Some(last) if last.time == bar.time => *last = bar,
                Some(last) => {
                    assert!(bar.time > last.time, "fed bars only go forward");
                    self.bars.push(bar);
                }
                None => self.bars.push(bar),
            }
        }
    }

    fn jump(&mut self, history: &Series, keep: usize, forming: Option<Bar>, trusted: usize) {
        self.jumps += 1;
        let trusted = trusted.min(keep).min(self.bars.len());
        let stored: Vec<Bar> = history.bars(0..trusted).collect();
        assert_eq!(
            &self.bars[..trusted],
            &stored[..],
            "the trusted bars are the history's"
        );
        self.bars = history.bars(0..keep).collect();
        self.bars.extend(forming);
    }
}

fn hours(rng: &mut Rng, count: usize) -> Series {
    let mut price = 100.0;
    let bars: Vec<Bar> = (0..count)
        .map(|k| {
            let open = price;
            price += rng.unit() * 2.0 - 1.0;
            Bar {
                time: T0 + k as i64 * HOUR,
                open,
                high: open.max(price) + rng.unit(),
                low: open.min(price) - rng.unit(),
                close: price,
                volume: rng.unit() * 100.0,
            }
        })
        .collect();
    let mut series = Series::new();
    series.set_bars(&bars, HOUR, None).expect("valid");
    series
}

/// Four quarter-hour bars per hour of `history`, whose aggregate is the hour bar: the
/// first opens at the open, the second holds the high, the third the low, the last closes
/// at the close; the volume is split in four, the last part taking what is left.
fn quarters(history: &Series) -> Vec<Bar> {
    let mut out = Vec::new();
    for h in history.bars(0..history.len()) {
        let mid = (h.open + h.close) / 2.0;
        let v = h.volume / 4.0;
        let volumes = [v, v, v, h.volume - 3.0 * v];
        let prices = [
            (h.open, h.open.max(mid), h.open.min(mid), mid),
            (mid, h.high, mid.min(h.close), mid),
            (mid, mid.max(h.close), h.low, h.close),
            (h.close, h.close, h.close, h.close),
        ];
        for (q, ((open, high, low, close), volume)) in prices.into_iter().zip(volumes).enumerate() {
            out.push(Bar {
                time: h.time + q as i64 * QUARTER,
                open,
                high,
                low,
                close,
                volume,
            });
        }
    }
    out
}

fn prefix(history: &Series, len: usize) -> Vec<Bar> {
    history.bars(0..len).collect()
}

#[test]
fn steps_seeks_and_jumps_show_exactly_a_prefix_of_the_history() {
    let mut rng = Rng(5);
    let history = hours(&mut rng, 900);
    let mut shown = Shown {
        bars: prefix(&history, 900),
        ..Shown::default()
    };
    let mut replay = Replay::new();
    replay.start(history.clone(), T0 + 400 * HOUR + 5, 0, &mut shown);
    assert_eq!(replay.mode(), Mode::Paused);
    assert_eq!(replay.shown(), 401);
    assert_eq!(shown.bars, prefix(&history, 401));
    assert_eq!(replay.cursor_ms(), Some(T0 + 400 * HOUR));
    for _ in 0..300 {
        match rng.below(4) {
            0 => {
                let steps = rng.below(40) as i64 - 20;
                replay.step(steps, &mut shown);
            }
            1 => {
                let at = T0 + (rng.below(1_000) as i64 - 50) * HOUR + rng.below(HOUR as u64) as i64;
                replay.seek(at, &mut shown);
            }
            2 => {
                replay.play(rng.below(8) as f64 + 0.5);
                replay.advance(rng.unit() * 2_000.0, &mut shown);
            }
            _ => {
                replay.step(1, &mut shown);
            }
        }
        let len = replay.shown();
        assert!((1..=900).contains(&len));
        assert_eq!(shown.bars, prefix(&history, len));
        assert_eq!(replay.cursor_ms(), history.time(len - 1));
    }
    let back = replay.stop(&mut shown);
    assert_eq!(replay.mode(), Mode::Off);
    assert_eq!(back.len(), 900);
    assert_eq!(shown.bars, prefix(&history, 900));
}

#[test]
fn the_ends_hold_the_cursor() {
    let mut rng = Rng(6);
    let history = hours(&mut rng, 10);
    let mut shown = Shown {
        bars: prefix(&history, 10),
        ..Shown::default()
    };
    let mut replay = Replay::new();
    // Before the first bar: the first bar.
    replay.start(history.clone(), T0 - 5 * HOUR, 0, &mut shown);
    assert_eq!(replay.shown(), 1);
    assert_eq!(replay.step(-3, &mut shown), 0);
    assert_eq!(replay.shown(), 1);
    assert_eq!(replay.step(100, &mut shown), 9);
    assert!(replay.at_end());
    assert_eq!(replay.step(1, &mut shown), 0);
    replay.play(10.0);
    assert_eq!(
        replay.mode(),
        Mode::Paused,
        "playing at the end does nothing"
    );
    // After the last bar: the last bar.
    replay.seek(T0 + 50 * HOUR, &mut shown);
    assert_eq!(replay.shown(), 10);
}

#[test]
fn advance_turns_the_hosts_time_into_steps() {
    let mut rng = Rng(7);
    let history = hours(&mut rng, 3_000);
    let mut shown = Shown {
        bars: prefix(&history, 3_000),
        ..Shown::default()
    };
    let mut replay = Replay::new();
    replay.start(history.clone(), T0, 0, &mut shown);
    // Paused: time passes, nothing moves.
    assert_eq!(replay.advance(500.0, &mut shown), 0);
    replay.play(4.0);
    assert_eq!(replay.advance(250.0, &mut shown), 1);
    // Ten frames of 100 ms at 4 steps per second: 4 steps, the rest carried.
    let taken: usize = (0..10).map(|_| replay.advance(100.0, &mut shown)).sum();
    assert_eq!(taken, 4);
    // A long pause of the host counts as one second.
    assert_eq!(replay.advance(60_000.0, &mut shown), 4);
    // The fastest speed for a second: capped steps.
    replay.play(1_000.0);
    assert_eq!(replay.advance(5_000.0, &mut shown), MAX_STEPS_PER_ADVANCE);
    // One step per frame.
    replay.play(0.0);
    let before = replay.shown();
    replay.advance(0.0, &mut shown);
    replay.advance(16.0, &mut shown);
    assert_eq!(replay.shown(), before + 2);
    // Reaching the end pauses.
    replay.play(1_000.0);
    while replay.advance(1_000.0, &mut shown) > 0 {}
    assert!(replay.at_end());
    assert_eq!(replay.mode(), Mode::Paused);
    assert_eq!(shown.bars, prefix(&history, 3_000));
}

#[test]
fn the_same_calls_give_the_same_bars() {
    let run = || {
        let mut rng = Rng(8);
        let history = hours(&mut rng, 500);
        let mut shown = Shown {
            bars: prefix(&history, 500),
            ..Shown::default()
        };
        let mut replay = Replay::new();
        replay.start(history, T0 + 20 * HOUR, 0, &mut shown);
        replay.play(7.5);
        let mut trace = Vec::new();
        for k in 0..200 {
            replay.advance(16.0 + (k % 7) as f64, &mut shown);
            trace.push((replay.shown(), shown.feeds));
        }
        trace
    };
    assert_eq!(run(), run());
}

/// Sub-bar simulation: every step forms the hour from one more quarter, exactly as the
/// resampler aggregates those quarters, and the last quarter shows the stored hour bar.
#[test]
fn a_bar_forms_from_its_sub_bars_as_the_resampler_builds_it() {
    let mut rng = Rng(9);
    let history = hours(&mut rng, 40);
    let subs = quarters(&history);
    let mut shown = Shown {
        bars: prefix(&history, 40),
        ..Shown::default()
    };
    let mut replay = Replay::new();
    replay.start(history.clone(), T0 + 9 * HOUR, QUARTER, &mut shown);
    // No sub-bars are held yet, so bar 9 is shown complete and they are asked for from the
    // next bar on.
    let (from, to, interval) = replay.take_request().expect("asks for sub-bars");
    assert_eq!(interval, QUARTER);
    assert_eq!(from, T0 + 10 * HOUR);
    assert_eq!(
        to,
        T0 + 40 * HOUR,
        "up to the end of the history, within the window"
    );
    assert!(replay.take_request().is_none(), "asked once");
    assert_eq!(shown.bars, prefix(&history, 10));
    let wanted: Vec<Bar> = subs
        .iter()
        .copied()
        .filter(|b| b.time >= from && b.time < to)
        .collect();
    assert!(replay.set_sub_bars(QUARTER, wanted.into_iter()));
    assert!(
        !replay.set_sub_bars(HOUR, std::iter::empty()),
        "another interval is ignored"
    );

    let zone = TimeZone::utc();
    let clock = Clock {
        zone: &zone,
        session_ms: 0,
    };
    let mut fed = Series::new();
    let mut resampler = Resampler::new(Period::Millis(HOUR));
    let before: Vec<Bar> = subs
        .iter()
        .copied()
        .filter(|b| b.time < T0 + 10 * HOUR)
        .collect();
    fed.set_bars(&before, QUARTER, None).expect("valid");
    resampler.rebuild(&fed, clock);
    for q in subs.iter().filter(|b| b.time >= T0 + 10 * HOUR) {
        assert_eq!(replay.step(1, &mut shown), 1);
        fed.append(*q).expect("newer");
        resampler.last_changed(&fed, clock);
        let formed = resampler.bars().last().expect("a bar");
        let last = *shown.bars.last().expect("a bar");
        let k = ((q.time - T0) / HOUR) as usize;
        if q.time + QUARTER == T0 + (k as i64 + 1) * HOUR {
            assert_eq!(
                last,
                history.bar(k).expect("stored"),
                "a completed bar is the stored bar"
            );
            assert!(!replay.is_forming());
        } else {
            assert_eq!(last, formed, "bar {k} formed up to {}", q.time);
            assert_eq!(last.volume.to_bits(), formed.volume.to_bits());
            assert_eq!(replay.cursor_ms(), Some(q.time));
        }
        assert_eq!(shown.bars.len(), k + 1);
        assert_eq!(&shown.bars[..k], &prefix(&history, k)[..]);
    }
    assert!(replay.at_end());

    // Going back walks the same positions in reverse; a seek lands inside a bar.
    replay.seek(T0 + 20 * HOUR + 2 * QUARTER + 1, &mut shown);
    assert_eq!(shown.bars.len(), 21);
    assert_eq!(replay.cursor_ms(), Some(T0 + 20 * HOUR + 2 * QUARTER));
    let at_seek = shown.bars.clone();
    replay.step(-1, &mut shown);
    replay.step(1, &mut shown);
    assert_eq!(shown.bars, at_seek);
    replay.step(-3, &mut shown);
    assert_eq!(
        shown.bars,
        prefix(&history, 20),
        "three quarters back: the previous hour"
    );
    replay.step(-1, &mut shown);
    assert_eq!(shown.bars.len(), 20);
    assert_eq!(replay.cursor_ms(), Some(T0 + 19 * HOUR + 2 * QUARTER));
}

#[test]
fn sub_bars_are_asked_for_ahead_of_the_cursor() {
    let mut rng = Rng(10);
    let history = hours(&mut rng, 2_000);
    let mut shown = Shown {
        bars: prefix(&history, 2_000),
        ..Shown::default()
    };
    let mut replay = Replay::new();
    replay.start(history.clone(), T0 + 100 * HOUR, QUARTER, &mut shown);
    let (from, to, _) = replay.take_request().expect("first request");
    assert_eq!(
        from,
        T0 + 101 * HOUR,
        "from the next bar: bar 100 shows complete"
    );
    assert_eq!(to, T0 + (101 + SUB_BARS_AHEAD as i64 + 1) * HOUR);
    replay.step(100, &mut shown);
    assert!(replay.take_request().is_none(), "still well covered");
    replay.step(200, &mut shown);
    let (from2, to2, _) = replay
        .take_request()
        .expect("more, from where the first ended");
    assert_eq!(from2, to);
    assert!(to2 > from2);
    // A seek far back asks for its own window.
    replay.seek(T0 + 10 * HOUR, &mut shown);
    let (from3, _, _) = replay.take_request().expect("a new window");
    assert_eq!(from3, T0 + 11 * HOUR);
}

#[test]
fn live_bars_during_a_replay_are_kept_and_not_shown() {
    let mut rng = Rng(11);
    let history = hours(&mut rng, 50);
    let mut shown = Shown {
        bars: prefix(&history, 50),
        ..Shown::default()
    };
    let mut replay = Replay::new();
    replay.start(history.clone(), T0 + 49 * HOUR, 0, &mut shown);
    assert!(replay.at_end());
    // The feed replaces the last bar and adds one.
    let mut changed = history.bar(49).expect("bar");
    changed.close += 1.0;
    let added = Bar {
        time: T0 + 50 * HOUR,
        ..changed
    };
    replay.live(|h| {
        h.update(changed).expect("replace");
        h.update(added).expect("append");
    });
    assert_eq!(shown.bars, prefix(&history, 50), "nothing shown changes");
    assert!(!replay.at_end());
    // The next step shows the stored version of the last bar, then the new bar.
    replay.step(1, &mut shown);
    assert_eq!(shown.bars.len(), 51);
    assert_eq!(shown.bars[49], changed);
    assert_eq!(shown.bars[50], added);
    let back = replay.stop(&mut shown);
    assert_eq!(back.len(), 51);
}

#[test]
fn checkpoints_find_the_nearest_one_below() {
    let mut cp: Checkpoints<usize> = Checkpoints::new();
    assert_eq!(cp.nearest(10_000), (0, None));
    assert!(!cp.wants(0) && !cp.wants(100));
    assert!(cp.wants(CHECKPOINT_EVERY));
    cp.save(CHECKPOINT_EVERY, 1);
    cp.save(3 * CHECKPOINT_EVERY, 3);
    cp.save(3 * CHECKPOINT_EVERY + 1, 99);
    assert!(!cp.wants(CHECKPOINT_EVERY));
    assert!(cp.wants(2 * CHECKPOINT_EVERY));
    assert_eq!(cp.len(), 2);
    assert_eq!(cp.nearest(CHECKPOINT_EVERY - 1), (0, None));
    assert_eq!(
        cp.nearest(3 * CHECKPOINT_EVERY - 1),
        (CHECKPOINT_EVERY, Some(&1))
    );
    assert_eq!(
        cp.nearest(100 * CHECKPOINT_EVERY),
        (3 * CHECKPOINT_EVERY, Some(&3))
    );
    cp.forget_after(3 * CHECKPOINT_EVERY - 1);
    assert_eq!(
        cp.nearest(100 * CHECKPOINT_EVERY),
        (CHECKPOINT_EVERY, Some(&1))
    );
    cp.clear();
    assert!(cp.is_empty());
}
