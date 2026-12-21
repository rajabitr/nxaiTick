//! Live data in the engine: new bars and trades, history paging, the displayed interval,
//! the time zone, the symbol, the feed state and the two events about the view. Read back
//! from frames and events, as a host sees them.

mod common;

use common::{
    feed_state, mouse_move, prepend_bars, resize, set_bars, set_interval, set_symbol,
    set_time_zone, tick, update_bars, walk, wheel, Host, DAY, HOUR, MINUTE, START,
};
use nxt_protocol::{Bar, FeedState, IntervalUnit, Status, PRICE_PRECISION_AUTO};
use nxt_scene::theme::DARK;

/// Hourly bars around 500.00, so that the price axis keeps its width.
fn hourly(count: usize) -> Vec<Bar> {
    walk(count, 7, 50_000, 100, HOUR)
}

/// A bar at `time` with every price `price`.
fn flat(time: i64, price: f64) -> Bar {
    Bar {
        time_ms: time,
        open: price,
        high: price,
        low: price,
        close: price,
        volume: 10.0,
    }
}

/// `bars` with their times moved back by `count` intervals, to put in front of `bars`.
fn older(bars: &[Bar], count: usize, interval: i64) -> Vec<Bar> {
    let first = bars[0].time_ms;
    walk(count, 3, 50_000, 100, interval)
        .into_iter()
        .enumerate()
        .map(|(i, bar)| Bar {
            time_ms: first - (count - i) as i64 * interval,
            ..bar
        })
        .collect()
}

fn chart(count: usize) -> Host {
    Host::with(800.0, 400.0, 1.0, &hourly(count), HOUR)
}

/// The centers of the bars on screen, from the left.
fn centers(host: &Host) -> Vec<f32> {
    host.candles()
        .iter()
        .map(|candle| candle.center())
        .collect()
}

// --- new bars at the end ---

#[test]
fn a_new_bar_moves_the_view_along_while_the_last_bar_is_in_view() {
    let bars = hourly(400);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let before = centers(&host);
    let last = *before.last().unwrap();
    let next = flat(START + 400 * HOUR, 500.0);
    host.run(&update_bars(&[next]));
    let after = centers(&host);
    // The new bar takes the place of the old last bar, and everything moves one bar left.
    assert_eq!(*after.last().unwrap(), last);
    assert_eq!(host.engine.displayed().len(), 401);
    assert_eq!(host.engine.visible_bars().unwrap().1, 400);
    assert_eq!(host.ranges.last().unwrap().3, 400);
}

#[test]
fn a_new_bar_leaves_the_picture_alone_when_the_user_has_scrolled_back() {
    let mut host = chart(400);
    host.run(&wheel(400.0, 200.0, -600.0, 0.0, 0));
    let before = centers(&host);
    let visible = host.engine.visible_bars();
    host.run(&update_bars(&[flat(START + 400 * HOUR, 500.0)]));
    assert_eq!(centers(&host), before);
    assert_eq!(host.engine.visible_bars(), visible);
    // Scrolling to the end shows the new bar.
    host.run(&wheel(400.0, 200.0, 2_000.0, 0.0, 0));
    assert_eq!(host.engine.visible_bars().unwrap().1, 400);
}

#[test]
fn replacing_the_last_bar_never_moves_the_view() {
    let bars = hourly(400);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let view = host.engine.view_state();
    let last = bars[399];
    host.run(&update_bars(&[Bar {
        close: last.close + 1.0,
        high: last.high + 1.0,
        ..last
    }]));
    assert_eq!(host.engine.view_state(), view);
    assert_eq!(host.engine.displayed().len(), 400);
    assert_eq!(
        host.engine.displayed().last().map(|bar| bar.close),
        Some(last.close + 1.0)
    );
}

#[test]
fn trades_build_candles_of_the_base_interval() {
    let bars = walk(60, 7, 50_000, 100, MINUTE);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    let last = bars[59].time_ms;
    // Into the last candle, into a new one 2 minutes on, and one too old.
    let mut commands = tick(last + 10_000, 600.0, 2.0);
    commands.extend(tick(last + 2 * MINUTE + 5_000, 610.0, 1.0));
    commands.extend(tick(last + 2 * MINUTE + 9_000, 605.0, 1.5));
    commands.extend(tick(last - 1, 1.0, 1.0));
    host.run(&commands);
    let series = host.engine.base();
    assert_eq!(series.len(), 61);
    let updated = series.bar(59).unwrap();
    assert_eq!(updated.close, 600.0);
    assert_eq!(updated.high, bars[59].high.max(600.0));
    assert_eq!(updated.volume, bars[59].volume + 2.0);
    let opened = series.bar(60).unwrap();
    assert_eq!(opened.time, last + 2 * MINUTE);
    assert_eq!(
        (
            opened.open,
            opened.high,
            opened.low,
            opened.close,
            opened.volume
        ),
        (610.0, 610.0, 605.0, 605.0, 2.5)
    );
    assert_eq!(series.ignored_ticks(), 1);
    // The readout shows the new last bar.
    assert!(
        host.readout_line().contains("605.00"),
        "{}",
        host.readout_line()
    );
}

#[test]
fn a_trade_on_an_empty_chart_starts_the_series() {
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(tick(START + 30_500, 100.0, 1.0));
    host.run(&commands);
    let series = host.engine.base();
    assert_eq!(series.len(), 1);
    // The default interval is one minute.
    assert_eq!(series.first().unwrap().time, START);
    assert_eq!(host.candles().len(), 1);
}

// --- checks against the data ---

#[test]
fn an_update_older_than_the_last_bar_rejects_the_whole_buffer() {
    let bars = hourly(100);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut commands = update_bars(&[flat(START + 100 * HOUR, 1.0)]);
    commands.extend(update_bars(&[flat(START + 50 * HOUR, 1.0)]));
    assert_eq!(host.engine.submit(&commands), Status::BadPayload);
    // Not even the first, valid command was applied; nothing was counted as rejected.
    assert_eq!(host.engine.base().len(), 100);
    assert_eq!(host.engine.base().rejected_updates(), 0);
}

#[test]
fn a_prepend_that_is_not_older_rejects_the_whole_buffer() {
    let mut host = chart(100);
    for time in [START, START + HOUR] {
        let commands = prepend_bars(false, &[flat(time, 1.0)]);
        assert_eq!(host.engine.submit(&commands), Status::BadPayload);
    }
    host.send(&prepend_bars(false, &[flat(START - HOUR, 1.0)]));
    assert_eq!(host.engine.base().len(), 101);
}

#[test]
fn an_interval_the_base_cannot_build_is_rejected() {
    let mut host = Host::with(
        800.0,
        400.0,
        1.0,
        &walk(100, 1, 50_000, 100, 5 * MINUTE),
        5 * MINUTE,
    );
    for (unit, count) in [
        (IntervalUnit::Minute, 7),
        (IntervalUnit::Minute, 1),
        (IntervalUnit::Second, 30),
    ] {
        assert_eq!(
            host.engine.submit(&set_interval(unit, count)),
            Status::BadPayload,
            "{unit:?} {count}"
        );
    }
    for (unit, count) in [
        (IntervalUnit::Minute, 15),
        (IntervalUnit::Hour, 4),
        (IntervalUnit::Day, 1),
        (IntervalUnit::Week, 1),
        (IntervalUnit::Month, 1),
        (IntervalUnit::Minute, 5),
    ] {
        assert_eq!(
            host.engine.submit(&set_interval(unit, count)),
            Status::Ok,
            "{unit:?} {count}"
        );
    }
}

#[test]
fn a_buffer_is_checked_against_the_data_its_earlier_commands_leave() {
    let mut host = chart(100);
    // A SetBars that moves the series back in time makes an older update valid...
    let mut commands = set_bars(&hourly(10), 2, HOUR);
    commands.extend(update_bars(&[flat(START + 20 * HOUR, 1.0)]));
    assert_eq!(host.engine.submit(&commands), Status::Ok);
    // ...and a trade that opens a candle makes an update before it too old.
    let mut commands = tick(START + 25 * HOUR + 1, 1.0, 1.0);
    commands.extend(update_bars(&[flat(START + 24 * HOUR, 1.0)]));
    assert_eq!(host.engine.submit(&commands), Status::BadPayload);
    // A SetBars with a 1-minute base makes 15 minutes buildable.
    let mut commands = set_bars(&walk(30, 2, 50_000, 100, MINUTE), 2, MINUTE);
    commands.extend(set_interval(IntervalUnit::Minute, 15));
    assert_eq!(host.engine.submit(&commands), Status::Ok);
}

// --- history ---

#[test]
fn history_is_asked_for_once_until_it_comes() {
    let mut host = chart(100);
    // A hundred bars do not fill two screens: the first frame asks.
    assert_eq!(host.history_requests, [(START, 300)]);
    host.run(&wheel(400.0, 200.0, -300.0, 0.0, 0));
    host.run(&wheel(400.0, 200.0, -300.0, 0.0, 0));
    assert_eq!(
        host.history_requests.len(),
        1,
        "not asked again before an answer"
    );
    let older = older(&hourly(100), 300, HOUR);
    host.run(&prepend_bars(false, &older));
    assert_eq!(host.engine.base().len(), 400);
    // Still within a screen of the first bar? Then it asks again, from the new first bar.
    let asked = host.history_requests.clone();
    if asked.len() == 2 {
        assert_eq!(asked[1].0, older[0].time_ms);
    }
}

#[test]
fn no_more_history_ends_the_asking_until_new_data() {
    let mut host = chart(100);
    assert_eq!(host.history_requests.len(), 1);
    host.run(&prepend_bars(true, &[]));
    host.run(&wheel(400.0, 200.0, -300.0, 0.0, 0));
    host.run(&wheel(400.0, 200.0, 300.0, 0.0, 0));
    assert_eq!(host.history_requests.len(), 1);
    host.run(&set_bars(&hourly(50), 2, HOUR));
    assert_eq!(host.history_requests.len(), 2);
}

#[test]
fn bars_sent_after_no_more_history_do_not_restart_the_asking() {
    let mut host = chart(100);
    host.run(&prepend_bars(true, &[]));
    // The feed found a few more after all.
    host.run(&prepend_bars(false, &older(&hourly(100), 20, HOUR)));
    host.run(&wheel(400.0, 200.0, -300.0, 0.0, 0));
    assert_eq!(host.history_requests.len(), 1);
}

#[test]
fn an_empty_answer_without_the_flag_lets_the_engine_ask_again() {
    let mut host = chart(100);
    host.run(&prepend_bars(false, &[]));
    assert_eq!(host.history_requests.len(), 2);
}

#[test]
fn history_is_not_asked_for_while_the_view_is_far_from_the_first_bar() {
    let host = chart(2_000);
    assert!(host.history_requests.is_empty());
}

#[test]
fn panning_back_asks_for_history_within_a_screen_of_the_first_bar() {
    let mut host = chart(600);
    assert!(host.history_requests.is_empty());
    for _ in 0..40 {
        host.run(&wheel(400.0, 200.0, -100.0, 0.0, 0));
        if !host.history_requests.is_empty() {
            break;
        }
    }
    assert_eq!(host.history_requests.len(), 1);
    let (first, _) = host.engine.visible_bars().unwrap();
    let screen = host.engine.visible_bars().map(|(a, b)| b - a + 1).unwrap();
    assert!(first <= screen + 1, "{first} {screen}");
    // Two screens at the current zoom.
    let (_, count) = host.history_requests[0];
    assert!((300..=5_000).contains(&count));
}

#[test]
fn prepending_keeps_every_bar_on_screen_where_it_is() {
    let mut host = chart(100);
    host.run(&wheel(400.0, 200.0, -150.0, 0.0, 0));
    let before = centers(&host);
    let (_, last) = host.engine.visible_bars().unwrap();
    host.run(&prepend_bars(false, &older(&hourly(100), 500, HOUR)));
    let after = centers(&host);
    // The bars that were on screen are where they were, under their new indexes; older
    // bars now fill the space on the left. (The automatic price scale may refit to them,
    // so only the horizontal places are compared.)
    let kept: Vec<f32> = after
        .iter()
        .copied()
        .filter(|x| before.contains(x))
        .collect();
    assert_eq!(kept, before);
    assert!(after.len() > before.len());
    assert_eq!(host.engine.visible_bars().unwrap().1, last + 500);
}

// --- the visible range ---

#[test]
fn the_range_is_reported_when_it_changes_and_only_then() {
    let mut host = chart(400);
    let first = *host.ranges.last().unwrap();
    assert_eq!(first.1, START + 399 * HOUR);
    assert_eq!(first.3, 399);
    let reported = host.ranges.len();
    host.run(&mouse_move(300.0, 100.0));
    assert_eq!(host.ranges.len(), reported, "a crosshair moves no bar");
    host.run(&wheel(400.0, 200.0, -120.0, 0.0, 0));
    let now = *host.ranges.last().unwrap();
    assert_eq!(host.ranges.len(), reported + 1);
    assert!(now.2 < first.2 && now.3 < first.3);
    let (a, b) = host.engine.visible_bars().unwrap();
    assert_eq!((now.2 as usize, now.3 as usize), (a, b));
    assert_eq!(now.0, START + a as i64 * HOUR);
}

// --- the displayed interval ---

#[test]
fn the_displayed_interval_resamples_the_base_series() {
    let bars = walk(600, 5, 50_000, 100, MINUTE);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    host.run(&set_interval(IntervalUnit::Minute, 15));
    let shown = host.engine.displayed();
    assert_eq!(shown.len(), 40);
    let first = shown.first().unwrap();
    assert_eq!(first.open, bars[0].open);
    assert_eq!(first.close, bars[14].close);
    let volume: f64 = bars[..15].iter().map(|bar| bar.volume).sum();
    assert_eq!(first.volume, volume);
    assert_eq!(host.candles().len(), 40);
    // Back to the base interval: no second copy.
    host.run(&set_interval(IntervalUnit::Minute, 1));
    assert!(std::ptr::eq(host.engine.displayed(), host.engine.base()));
}

#[test]
fn a_trade_updates_the_resampled_bar() {
    let bars = walk(600, 5, 50_000, 100, MINUTE);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    host.run(&set_interval(IntervalUnit::Hour, 1));
    assert_eq!(host.engine.displayed().len(), 10);
    host.run(&tick(START + 600 * MINUTE + 1, 9_999.0, 1.0));
    let shown = host.engine.displayed();
    assert_eq!(shown.len(), 11);
    assert_eq!(shown.last().unwrap().time, START + 10 * HOUR);
    host.run(&tick(START + 600 * MINUTE + 2 * MINUTE, 1.0, 1.0));
    let last = host.engine.displayed().last().unwrap();
    assert_eq!((last.high, last.low, last.close), (9_999.0, 1.0, 1.0));
}

#[test]
fn new_bars_with_another_base_interval_fall_back_to_showing_the_base() {
    let mut host = Host::with(
        800.0,
        400.0,
        1.0,
        &walk(100, 1, 50_000, 100, MINUTE),
        MINUTE,
    );
    host.run(&set_interval(IntervalUnit::Minute, 5));
    assert_eq!(host.engine.displayed().len(), 20);
    host.run(&set_bars(&hourly(50), 2, HOUR));
    assert!(std::ptr::eq(host.engine.displayed(), host.engine.base()));
}

// --- time zone ---

#[test]
fn daily_bars_follow_the_time_zone() {
    let bars = walk(72, 5, 50_000, 100, HOUR);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&set_interval(IntervalUnit::Day, 1));
    assert_eq!(host.engine.displayed().len(), 3);
    // At +5:30 the local days start at 18:30 UTC: four buckets, the first one short.
    host.run(&set_time_zone(&[(i64::MIN, 5 * 3600 + 1800)]));
    let shown = host.engine.displayed();
    assert_eq!(shown.len(), 4);
    assert_eq!(shown.time(1), Some(START + 18 * HOUR + 30 * MINUTE));
    // The same table again changes nothing, and paints nothing again.
    let range = host.ranges.len();
    host.run(&set_time_zone(&[(i64::MIN, 5 * 3600 + 1800)]));
    assert_eq!(host.ranges.len(), range);
    assert_eq!(host.repainted, [false, false, false]);
}

#[test]
fn the_crosshair_shows_local_time() {
    let mut host = chart(100);
    let utc = host.hover(400.0, 100.0).unwrap().time;
    host.run(&set_time_zone(&[(i64::MIN, -5 * 3600)]));
    let local = host.hover(400.0, 100.0).unwrap().time;
    assert_ne!(utc, local);
    let hour = |label: &str| label[11..13].parse::<i64>().unwrap();
    assert_eq!((hour(&utc) - 5).rem_euclid(24), hour(&local));
}

// --- symbol and feed state ---

#[test]
fn the_symbol_and_the_interval_start_the_readout() {
    let mut host = chart(100);
    assert!(!host.readout_line().contains("BTC"));
    host.run(&set_symbol(PRICE_PRECISION_AUTO, 0, "BTCUSDT"));
    assert!(
        host.readout_line().starts_with("BTCUSDT · 1h O "),
        "{}",
        host.readout_line()
    );
    let title = host
        .texts(2)
        .into_iter()
        .find(|text| text.text.starts_with("BTCUSDT"))
        .unwrap();
    assert_eq!(title.rgba, DARK.title_text);
}

#[test]
fn the_precision_of_set_bars_wins_over_the_symbols() {
    let bars = hourly(100);
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_symbol(4, 0, "X"));
    commands.extend(set_bars(&bars, PRICE_PRECISION_AUTO, HOUR));
    host.run(&commands);
    let close = format!("{:.4}", bars[99].close);
    assert!(
        host.readout_line().contains(&close),
        "{}",
        host.readout_line()
    );
    host.run(&set_bars(&bars, 1, HOUR));
    let close = format!("{:.1}", bars[99].close);
    let parts: Vec<String> = host.readout().into_iter().map(|text| text.text).collect();
    assert!(parts.contains(&close), "{parts:?}");
    // And the symbol's applies again once SetBars leaves it to the core.
    host.run(&set_bars(&bars, PRICE_PRECISION_AUTO, HOUR));
    let close = format!("{:.4}", bars[99].close);
    assert!(
        host.readout_line().contains(&close),
        "{}",
        host.readout_line()
    );
}

#[test]
fn the_feed_state_is_a_word_at_the_top_right() {
    let mut host = chart(100);
    let words = |host: &Host| -> Vec<(String, u32)> {
        host.texts(2)
            .into_iter()
            .filter(|text| ["Stale", "Reconnecting", "Ended"].contains(&text.text.as_str()))
            .map(|text| (text.text, text.rgba))
            .collect()
    };
    assert!(words(&host).is_empty());
    for (state, word, rgba) in [
        (FeedState::Stale, "Stale", DARK.feed_notice),
        (FeedState::Reconnecting, "Reconnecting", DARK.feed_notice),
        (FeedState::Ended, "Ended", DARK.axis_text),
    ] {
        host.run(&feed_state(state));
        assert_eq!(host.repainted, [false, false, true]);
        assert_eq!(words(&host), [(word.to_owned(), rgba)]);
    }
    host.run(&feed_state(FeedState::Live));
    assert!(words(&host).is_empty());
    // Also with no data yet.
    let mut empty = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(feed_state(FeedState::Reconnecting));
    empty.run(&commands);
    assert_eq!(words(&empty).len(), 1);
}

// --- labels while panning ---

#[test]
fn panning_never_moves_a_time_label_to_another_bar() {
    // Minute bars with gaps, the kind of data whose labels crowd.
    let mut bars = walk(3_000, 9, 50_000, 100, MINUTE);
    let mut shift = 0;
    for (i, bar) in bars.iter_mut().enumerate() {
        if i % 37 == 0 {
            shift += 23 * MINUTE;
        }
        if i % 211 == 0 {
            shift += 7 * HOUR;
        }
        bar.time_ms += shift;
    }
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, MINUTE);
    let plot_width = host.plot().unwrap()[2];
    let mut previous = host.time_labels();
    for step in 0..300 {
        let dx = 3.0 + (step % 7) as f32;
        host.run(&wheel(400.0, 200.0, -dx, 0.0, 0));
        let now = host.time_labels();
        // A label at x before the pan is at x + dx after it, with the same text, as long
        // as it stays clear of the edges where labels are cut.
        for (x, text) in &previous {
            let moved = x + dx;
            if moved < 60.0 || moved > plot_width - 60.0 {
                continue;
            }
            assert!(
                now.iter()
                    .any(|(x, t)| (x - moved).abs() < 0.51 && t == text),
                "step {step}: {text} at {x} is gone after a pan of {dx}"
            );
        }
        previous = now;
    }
    let _ = DAY;
}
