//! Alerts on line-like drawings through the whole engine: drawings and alerts in, prices
//! in, AlertFired events out.

mod common;

use common::{bar, draw, set_bars, tick, update_bars, Host, MINUTE, START};
use nxt_protocol::{
    encode_remove_alert, encode_set_alert, AlertCondition, AlertFired, AlertRepeat, Anchor, Bar,
    Event, PropKey, PropertyValue, RejectCode, ALL_ALERTS,
};

const TREND_LINE: u32 = 10;
const RAY: u32 = 11;
const HORIZONTAL_LINE: u32 = 13;
const HORIZONTAL_RAY: u32 = 14;
const PARALLEL_CHANNEL: u32 = 20;
const RECTANGLE: u32 = 30;

/// Twenty one-minute bars, all at 100.
fn flat(count: i64) -> Vec<Bar> {
    (0..count)
        .map(|i| bar(i, MINUTE, [100.0, 100.5, 99.5, 100.0], 1.0))
        .collect()
}

fn at(i: i64, price: f64) -> Anchor {
    Anchor {
        time_ms: START + i * MINUTE,
        price,
    }
}

fn chart() -> Host {
    Host::with(800.0, 400.0, 1.0, &flat(20), MINUTE)
}

fn alert(
    id: u32,
    drawing: u32,
    edge: u32,
    condition: AlertCondition,
    repeat: AlertRepeat,
) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_alert(&mut out, id, drawing, edge, condition, repeat, "watch");
    out
}

/// A close at bar `i`.
fn close(i: i64, price: f64) -> Vec<u8> {
    update_bars(&[bar(i, MINUTE, [price, price, price, price], 1.0)])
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

fn rejected(host: &Host) -> Vec<(u32, RejectCode)> {
    host.events
        .iter()
        .filter_map(|e| match e {
            Event::DrawingRejected { id, code } => Some((*id, *code)),
            _ => None,
        })
        .collect()
}

/// A chart with a horizontal line at 101 (drawing 1) and alert 7 on it.
fn with_level(condition: AlertCondition, repeat: AlertRepeat) -> Host {
    let mut host = chart();
    let mut commands = draw::add(1, HORIZONTAL_LINE, 0, 0, &[at(5, 101.0)], &[]);
    commands.extend(alert(7, 1, 0, condition, repeat));
    host.run(&commands);
    assert!(rejected(&host).is_empty());
    host
}

#[test]
fn a_tick_that_crosses_up_fires_once_with_the_line_and_the_price() {
    let mut host = with_level(AlertCondition::CrossingUp, AlertRepeat::Once);
    let t = START + 20 * MINUTE;
    host.run(&tick(t, 100.5, 1.0));
    assert!(
        fired(&host).is_empty(),
        "the first price only learns the side"
    );
    host.run(&tick(t + 1_000, 101.25, 1.0));
    let got = fired(&host);
    assert_eq!(got.len(), 1);
    let a = &got[0];
    assert_eq!((a.alert_id, a.drawing_id), (7, 1));
    assert_eq!(
        (a.time_ms, a.price, a.line_price),
        (t + 1_000, 101.25, 101.0)
    );
    assert_eq!(a.direction, AlertCondition::CrossingUp);
    assert_eq!(a.label, "watch");
    // Spent: later crossings say nothing.
    host.run(&tick(t + 2_000, 100.0, 1.0));
    host.run(&tick(t + 3_000, 102.0, 1.0));
    assert!(fired(&host).is_empty());
    // Setting it again arms it.
    host.run(&alert(
        7,
        1,
        0,
        AlertCondition::CrossingUp,
        AlertRepeat::Once,
    ));
    host.run(&tick(t + 4_000, 100.0, 1.0));
    host.run(&tick(t + 5_000, 101.0, 1.0));
    assert_eq!(fired(&host).len(), 1, "at the line counts as above");
}

#[test]
fn the_condition_picks_the_direction() {
    let t = START + 20 * MINUTE;
    for (condition, ups, downs) in [
        (AlertCondition::CrossingUp, 2, 0),
        (AlertCondition::CrossingDown, 0, 2),
        (AlertCondition::Crossing, 2, 2),
    ] {
        let mut host = with_level(condition, AlertRepeat::EveryTime);
        let mut all = Vec::new();
        for (k, price) in [100.0, 102.0, 100.0, 102.0, 100.0].into_iter().enumerate() {
            host.run(&tick(t + k as i64 * 1_000, price, 1.0));
            all.extend(fired(&host));
        }
        let count = |d| all.iter().filter(|a| a.direction == d).count();
        assert_eq!(
            (
                count(AlertCondition::CrossingUp),
                count(AlertCondition::CrossingDown)
            ),
            (ups, downs),
            "{condition:?}"
        );
    }
}

#[test]
fn once_per_bar_fires_once_in_a_bar_and_again_in_the_next() {
    let mut host = with_level(AlertCondition::Crossing, AlertRepeat::OncePerBar);
    let bar20 = START + 20 * MINUTE;
    let mut times = Vec::new();
    for (offset, price) in [
        (0, 100.0),
        (1_000, 102.0),
        (2_000, 100.0),
        (3_000, 102.0),
        (MINUTE, 100.0),
        (MINUTE + 1_000, 102.0),
    ] {
        host.run(&tick(bar20 + offset, price, 1.0));
        times.extend(fired(&host).iter().map(|a| a.time_ms));
    }
    assert_eq!(times, [bar20 + 1_000, bar20 + MINUTE]);
}

#[test]
fn bar_updates_watch_each_close_in_order_and_a_replaced_bar_counts() {
    let mut host = with_level(AlertCondition::Crossing, AlertRepeat::EveryTime);
    // Three closes in one UpdateBars: below, above, below.
    let mut commands = update_bars(&[
        bar(20, MINUTE, [100.0; 4], 1.0),
        bar(21, MINUTE, [102.0; 4], 1.0),
        bar(22, MINUTE, [100.0; 4], 1.0),
    ]);
    // The last bar replaced with a close above.
    commands.extend(close(22, 103.0));
    host.run(&commands);
    let got: Vec<(i64, AlertCondition)> = fired(&host)
        .iter()
        .map(|a| (a.time_ms, a.direction))
        .collect();
    assert_eq!(
        got,
        [
            (START + 21 * MINUTE, AlertCondition::CrossingUp),
            (START + 22 * MINUTE, AlertCondition::CrossingDown),
            (START + 22 * MINUTE, AlertCondition::CrossingUp),
        ]
    );
}

#[test]
fn a_rising_trend_line_is_read_at_the_time_of_each_price_across_a_gap() {
    let mut host = chart();
    // From 99 at bar 10 to 101 at bar 20: 0.2 a bar.
    let mut commands = draw::add(
        1,
        TREND_LINE,
        0,
        0,
        &[at(10, 99.0), at(20, 101.0)],
        &[(PropKey::ExtendRight, PropertyValue::Boolean(true))],
    );
    commands.extend(alert(
        7,
        1,
        0,
        AlertCondition::Crossing,
        AlertRepeat::EveryTime,
    ));
    host.run(&commands);
    // At bar 20 the line is at 101: a close of 101.5 is above.
    host.run(&close(20, 101.5));
    assert!(fired(&host).is_empty());
    // The bars of minutes 21 to 24 are missing. The line is straight in bar position, as
    // drawn: the bar of minute 25 is the next bar, where the extended line is at 101.2.
    host.run(&close(25, 101.1));
    let got = fired(&host);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].direction, AlertCondition::CrossingDown);
    assert_eq!(got[0].time_ms, START + 25 * MINUTE);
    assert!(
        (got[0].line_price - 101.2).abs() < 1e-9,
        "{}",
        got[0].line_price
    );
}

#[test]
fn a_line_that_does_not_reach_the_time_watches_nothing() {
    let mut host = chart();
    // A segment from bar 2 to bar 8, without extensions, and a ray that starts at bar 30.
    let mut commands = draw::add(1, TREND_LINE, 0, 0, &[at(2, 101.0), at(8, 101.0)], &[]);
    commands.extend(draw::add(2, HORIZONTAL_RAY, 0, 0, &[at(30, 101.0)], &[]));
    commands.extend(alert(
        7,
        1,
        0,
        AlertCondition::Crossing,
        AlertRepeat::EveryTime,
    ));
    commands.extend(alert(
        8,
        2,
        0,
        AlertCondition::Crossing,
        AlertRepeat::EveryTime,
    ));
    host.run(&commands);
    let t = START + 20 * MINUTE;
    for (k, price) in [100.0, 102.0, 100.0].into_iter().enumerate() {
        host.run(&tick(t + k as i64 * 1_000, price, 1.0));
        assert!(fired(&host).is_empty());
    }
}

#[test]
fn a_ray_watches_from_its_start_on() {
    let mut host = chart();
    let mut commands = draw::add(1, RAY, 0, 0, &[at(10, 101.0), at(15, 101.0)], &[]);
    commands.extend(alert(
        7,
        1,
        0,
        AlertCondition::CrossingUp,
        AlertRepeat::EveryTime,
    ));
    host.run(&commands);
    host.run(&close(20, 100.0));
    host.run(&close(21, 102.0));
    assert_eq!(fired(&host).len(), 1);
}

#[test]
fn every_edge_of_a_channel_can_carry_an_alert() {
    // A flat channel: upper edge at 102, lower at 98 (anchor 2), middle at 100.
    for (edge, line) in [(0, 102.0), (1, 98.0), (2, 100.0)] {
        let mut host = chart();
        let mut commands = draw::add(
            1,
            PARALLEL_CHANNEL,
            0,
            0,
            &[at(0, 102.0), at(19, 102.0), at(5, 98.0)],
            &[(PropKey::ExtendRight, PropertyValue::Boolean(true))],
        );
        commands.extend(alert(
            7,
            1,
            edge,
            AlertCondition::CrossingUp,
            AlertRepeat::EveryTime,
        ));
        host.run(&commands);
        host.run(&close(20, line - 0.5));
        host.run(&close(21, line + 0.5));
        let got = fired(&host);
        assert_eq!(got.len(), 1, "edge {edge}");
        assert!((got[0].line_price - line).abs() < 1e-9, "edge {edge}");
    }
}

#[test]
fn replacing_the_data_or_moving_the_line_starts_over_without_firing() {
    let mut host = with_level(AlertCondition::Crossing, AlertRepeat::EveryTime);
    host.run(&close(20, 100.0));
    // New data entirely above the line: no crossing is reported.
    let above: Vec<Bar> = (0..20).map(|i| bar(i, MINUTE, [103.0; 4], 1.0)).collect();
    host.run(&set_bars(&above, 2, MINUTE));
    host.run(&close(20, 103.0));
    assert!(fired(&host).is_empty());
    // The line moved over the price: not a crossing of the price.
    host.run(&draw::update(1, &[at(5, 104.0)], &[]));
    host.run(&close(21, 103.0));
    assert!(fired(&host).is_empty());
    host.run(&close(22, 105.0));
    assert_eq!(fired(&host).len(), 1);
}

#[test]
fn bars_one_by_one_and_all_at_once_fire_the_same_alerts() {
    let closes = [100.0, 101.5, 100.2, 99.0, 101.0, 101.0, 100.9, 102.0];
    let run = |together: bool| {
        let mut host = with_level(AlertCondition::Crossing, AlertRepeat::OncePerBar);
        let bars: Vec<Bar> = closes
            .iter()
            .enumerate()
            .map(|(k, &c)| bar(20 + k as i64, MINUTE, [c; 4], 1.0))
            .collect();
        let mut all = Vec::new();
        if together {
            host.run(&update_bars(&bars));
            all.extend(fired(&host));
        } else {
            for b in &bars {
                host.run(&update_bars(std::slice::from_ref(b)));
                all.extend(fired(&host));
            }
        }
        all
    };
    let live = run(false);
    assert_eq!(live.len(), 5);
    assert_eq!(live, run(true));
}

#[test]
fn refused_alerts_say_why_and_change_nothing() {
    let mut host = chart();
    let mut commands = draw::add(1, TREND_LINE, 0, 0, &[at(2, 101.0), at(8, 101.0)], &[]);
    commands.extend(draw::add(
        2,
        RECTANGLE,
        0,
        0,
        &[at(2, 99.0), at(8, 101.0)],
        &[],
    ));
    commands.extend(alert(7, 99, 0, AlertCondition::Crossing, AlertRepeat::Once));
    commands.extend(alert(8, 2, 0, AlertCondition::Crossing, AlertRepeat::Once));
    commands.extend(alert(9, 1, 1, AlertCondition::Crossing, AlertRepeat::Once));
    let mut remove = Vec::new();
    encode_remove_alert(&mut remove, 10);
    commands.extend(remove);
    host.run(&commands);
    assert_eq!(
        rejected(&host),
        [
            (7, RejectCode::UnknownDrawing),
            (8, RejectCode::NoAlert),
            (9, RejectCode::NoAlert),
            (10, RejectCode::UnknownAlert),
        ]
    );
    // At most 1000 alerts.
    let mut commands = Vec::new();
    for id in 1..=1001 {
        commands.extend(alert(id, 1, 0, AlertCondition::Crossing, AlertRepeat::Once));
    }
    host.run(&commands);
    assert_eq!(rejected(&host), [(1001, RejectCode::TooMany)]);
    let mut all = Vec::new();
    encode_remove_alert(&mut all, ALL_ALERTS);
    host.run(&all);
    assert!(rejected(&host).is_empty());
    let mut one = Vec::new();
    encode_remove_alert(&mut one, 1);
    host.run(&one);
    assert_eq!(rejected(&host), [(1, RejectCode::UnknownAlert)]);
}

#[test]
fn a_ray_that_points_back_watches_up_to_its_start_only() {
    let mut host = chart();
    // From bar 15 back towards bar 10: it exists at bars up to 15, not after.
    let mut commands = draw::add(1, RAY, 0, 0, &[at(15, 101.0), at(10, 101.0)], &[]);
    commands.extend(alert(
        7,
        1,
        0,
        AlertCondition::Crossing,
        AlertRepeat::EveryTime,
    ));
    host.run(&commands);
    let t = START + 20 * MINUTE;
    for (k, price) in [100.0, 102.0, 100.0].into_iter().enumerate() {
        host.run(&tick(t + k as i64 * 1_000, price, 1.0));
        assert!(fired(&host).is_empty());
    }
}

#[test]
fn on_a_log_scale_the_line_is_straight_in_log_price() {
    use common::chart::scale_mode;
    use nxt_protocol::{ScaleMode, Side};
    let mut host = chart();
    // From 100 at bar 10 to 400 at bar 30: at bar 20 the line is at 200 in log price, at
    // 250 in linear price.
    let mut commands = draw::add(1, TREND_LINE, 0, 0, &[at(10, 100.0), at(30, 400.0)], &[]);
    commands.extend(alert(
        7,
        1,
        0,
        AlertCondition::CrossingUp,
        AlertRepeat::EveryTime,
    ));
    commands.extend(scale_mode(0, Side::Right, ScaleMode::Log));
    host.run(&commands);
    let t = START + 20 * MINUTE;
    host.run(&tick(t, 180.0, 1.0));
    host.run(&tick(t + 1_000, 220.0, 1.0));
    let got = fired(&host);
    assert_eq!(got.len(), 1);
    // The tick is one second into bar 20.
    let want = 100.0 * 4f64.powf((10.0 + 1.0 / 60.0) / 20.0);
    assert!(
        (got[0].line_price - want).abs() < 1e-9,
        "{}",
        got[0].line_price
    );
}
