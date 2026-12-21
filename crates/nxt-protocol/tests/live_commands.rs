//! The commands and events of live data: UpdateBars, PrependBars, Tick, SetInterval,
//! SetTimeZone, SetFeedState, SetSymbol, NeedHistory and RangeChanged. Byte layouts, round
//! trips and every rule that makes the decoder refuse one.

mod common;

use common::{message, raw, with_f64, with_i64, with_u32};
use nxt_protocol::{
    decode_commands, decode_events, dump_events, encode_prepend_bars, encode_set_feed_state,
    encode_set_interval, encode_set_symbol, encode_set_time_zone, encode_tick, encode_update_bars,
    tag, Bar, Command, DecodeError, Event, EventList, FeedState, Interval, IntervalUnit, ZoneEntry,
    MAX_OFFSET_SECONDS, PRICE_PRECISION_AUTO,
};

fn decode(buf: &[u8]) -> Result<Vec<Command<'_>>, DecodeError> {
    decode_commands(buf).map(Iterator::collect)
}

fn bar(time_ms: i64, close: f64) -> Bar {
    Bar {
        time_ms,
        open: 100.0,
        high: 110.5,
        low: 99.5,
        close,
        volume: 1200.0,
    }
}

fn update(bars: &[Bar]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_update_bars(&mut out, bars);
    out
}

fn prepend(no_more: bool, bars: &[Bar]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_prepend_bars(&mut out, no_more, bars);
    out
}

fn tick(time_ms: i64, price: f64, size: f64) -> Vec<u8> {
    let mut out = Vec::new();
    encode_tick(&mut out, time_ms, price, size);
    out
}

fn interval(unit: IntervalUnit, count: u32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_interval(&mut out, Interval { unit, count });
    out
}

fn zone(entries: &[(i64, i32)]) -> Vec<u8> {
    let entries: Vec<ZoneEntry> = entries
        .iter()
        .map(|&(from_ms, offset_seconds)| ZoneEntry {
            from_ms,
            offset_seconds,
        })
        .collect();
    let mut out = Vec::new();
    encode_set_time_zone(&mut out, &entries);
    out
}

fn symbol(precision: u32, session: u32, name: &str, description: &str) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_symbol(&mut out, precision, session, name, description);
    out
}

#[test]
fn the_new_tags_are_those_of_the_specification() {
    assert_eq!(tag::CMD_UPDATE_BARS, 0x0003);
    assert_eq!(tag::CMD_PREPEND_BARS, 0x000A);
    assert_eq!(tag::CMD_TICK, 0x000B);
    assert_eq!(tag::CMD_SET_INTERVAL, 0x000C);
    assert_eq!(tag::CMD_SET_TIME_ZONE, 0x000D);
    assert_eq!(tag::CMD_SET_FEED_STATE, 0x000E);
    assert_eq!(tag::CMD_SET_SYMBOL, 0x000F);
    assert_eq!(tag::EVENT_NEED_HISTORY, 0x0203);
    assert_eq!(tag::EVENT_RANGE_CHANGED, 0x0204);
}

// --- UpdateBars and PrependBars ---

#[test]
fn update_bars_bytes() {
    let buf = update(&[bar(1_767_225_600_000, 105.25)]);
    assert_eq!(buf.len(), 8 + 8 + 48);
    assert_eq!(&buf[0..8], &[0x03, 0, 0, 0, 56, 0, 0, 0]);
    assert_eq!(&buf[8..16], &[1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(&buf[16..24], &1_767_225_600_000i64.to_le_bytes());
    assert_eq!(&buf[48..56], &105.25f64.to_le_bytes());
}

#[test]
fn update_and_prepend_bars_round_trip() {
    let bars = [bar(10, 1.0), bar(20, 2.0), bar(30, 3.0)];
    let buf = update(&bars);
    let decoded = decode(&buf).expect("valid");
    let [Command::UpdateBars { bars: got }] = decoded.as_slice() else {
        panic!("{decoded:?}");
    };
    assert_eq!(got.iter().collect::<Vec<_>>(), bars);
    assert_eq!(got.first(), Some(bars[0]));
    assert_eq!(got.last(), Some(bars[2]));

    for no_more in [false, true] {
        let buf = prepend(no_more, &bars);
        assert_eq!(&buf[12..16], &[u8::from(no_more), 0, 0, 0]);
        let decoded = decode(&buf).expect("valid");
        let [Command::PrependBars {
            no_more: flag,
            bars: got,
        }] = decoded.as_slice()
        else {
            panic!("{decoded:?}");
        };
        assert_eq!(*flag, no_more);
        assert_eq!(got.iter().collect::<Vec<_>>(), bars);
    }
}

#[test]
fn no_more_history_is_a_prepend_with_no_bars_and_bit_zero() {
    let buf = prepend(true, &[]);
    assert_eq!(buf, [0x0A, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
    let decoded = decode(&buf).expect("valid");
    assert!(matches!(
        decoded.as_slice(),
        [Command::PrependBars { no_more: true, bars }] if bars.is_empty()
    ));
    // An update with no bars is valid too, and does nothing.
    assert_eq!(decode(&update(&[])).map(|c| c.len()), Ok(1));
}

#[test]
fn update_and_prepend_bars_follow_the_rules_of_set_bars() {
    for build in [update as fn(&[Bar]) -> Vec<u8>, |b: &[Bar]| {
        prepend(false, b)
    }] {
        // Times that do not strictly increase.
        let same = build(&[bar(10, 1.0), bar(10, 2.0)]);
        assert_eq!(decode(&same), Err(DecodeError::BadPayload));
        let back = build(&[bar(20, 1.0), bar(10, 2.0)]);
        assert_eq!(decode(&back), Err(DecodeError::BadPayload));
        // A price or volume that is not finite, in each of the five fields.
        let good = build(&[bar(10, 1.0)]);
        for field in 0..5 {
            let at = 16 + 8 + 8 * field;
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                let broken = with_f64(&good, at, value);
                assert_eq!(
                    decode(&broken),
                    Err(DecodeError::BadPayload),
                    "field {field}"
                );
            }
        }
        // A count that disagrees with the payload.
        assert_eq!(decode(&with_u32(&good, 8, 2)), Err(DecodeError::BadPayload));
        assert_eq!(decode(&with_u32(&good, 8, 0)), Err(DecodeError::BadPayload));
        // A payload too short for its fixed fields.
        assert_eq!(
            decode(&raw(good[0].into(), 0, 0, &[])),
            Err(DecodeError::BadPayload)
        );
        // A flag in the header.
        let mut flagged = good.clone();
        flagged[2] = 1;
        assert_eq!(decode(&flagged), Err(DecodeError::BadPayload));
    }
}

#[test]
fn update_bars_has_a_reserved_field_and_prepend_bars_one_flag() {
    let good = update(&[bar(10, 1.0)]);
    assert_eq!(
        decode(&with_u32(&good, 12, 1)),
        Err(DecodeError::BadPayload)
    );
    let good = prepend(false, &[bar(10, 1.0)]);
    for bits in [2, 4, 0x8000_0000, 3] {
        assert_eq!(
            decode(&with_u32(&good, 12, bits)),
            Err(DecodeError::BadPayload),
            "{bits:#x}"
        );
    }
}

// --- Tick ---

#[test]
fn tick_bytes_and_round_trip() {
    let buf = tick(1_767_225_600_250, 105.5, 0.25);
    assert_eq!(buf.len(), 32);
    assert_eq!(&buf[0..8], &[0x0B, 0, 0, 0, 24, 0, 0, 0]);
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::Tick {
            time_ms: 1_767_225_600_250,
            price: 105.5,
            size: 0.25
        }])
    );
    // Any time, a size of zero, a negative price.
    assert!(decode(&tick(i64::MIN, -3.0, 0.0)).is_ok());
}

#[test]
fn a_tick_needs_a_finite_price_and_a_finite_size_of_zero_or_more() {
    let good = tick(1, 2.0, 3.0);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            decode(&with_f64(&good, 16, value)),
            Err(DecodeError::BadPayload)
        );
        assert_eq!(
            decode(&with_f64(&good, 24, value)),
            Err(DecodeError::BadPayload)
        );
    }
    assert_eq!(
        decode(&with_f64(&good, 24, -0.5)),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&message(0x000B, &[0; 16])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&message(0x000B, &[0; 32])),
        Err(DecodeError::BadPayload)
    );
}

// --- SetInterval ---

#[test]
fn set_interval_bytes_and_round_trip() {
    let buf = interval(IntervalUnit::Minute, 15);
    assert_eq!(buf, [0x0C, 0, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 15, 0, 0, 0]);
    let units = [
        (IntervalUnit::Second, 1, "second"),
        (IntervalUnit::Minute, 2, "minute"),
        (IntervalUnit::Hour, 3, "hour"),
        (IntervalUnit::Day, 4, "day"),
        (IntervalUnit::Week, 5, "week"),
        (IntervalUnit::Month, 6, "month"),
    ];
    for (unit, number, name) in units {
        assert_eq!(unit as u32, number);
        assert_eq!(unit.name(), name);
        let buf = interval(unit, 3);
        assert_eq!(
            decode(&buf),
            Ok(vec![Command::SetInterval {
                interval: Interval { unit, count: 3 }
            }])
        );
    }
}

#[test]
fn an_interval_has_a_known_unit_a_count_of_one_or_more_and_fixed_units_at_most_a_day() {
    let good = interval(IntervalUnit::Hour, 4);
    for unit in [0, 7, u32::MAX] {
        assert_eq!(
            decode(&with_u32(&good, 8, unit)),
            Err(DecodeError::BadPayload)
        );
    }
    for unit in [IntervalUnit::Second, IntervalUnit::Day, IntervalUnit::Month] {
        assert_eq!(decode(&interval(unit, 0)), Err(DecodeError::BadPayload));
    }
    let longest = [
        (IntervalUnit::Second, 86_400),
        (IntervalUnit::Minute, 1_440),
        (IntervalUnit::Hour, 24),
    ];
    for (unit, count) in longest {
        assert!(decode(&interval(unit, count)).is_ok(), "{unit:?} {count}");
        assert_eq!(
            decode(&interval(unit, count + 1)),
            Err(DecodeError::BadPayload),
            "{unit:?}"
        );
    }
    for unit in [IntervalUnit::Day, IntervalUnit::Week, IntervalUnit::Month] {
        assert!(decode(&interval(unit, u32::MAX)).is_ok());
    }
    assert_eq!(
        decode(&message(0x000C, &[0; 16])),
        Err(DecodeError::BadPayload)
    );
}

// --- SetTimeZone ---

#[test]
fn set_time_zone_bytes_and_round_trip() {
    let buf = zone(&[(i64::MIN, 3600), (1_774_746_000_000, 7200)]);
    assert_eq!(buf.len(), 8 + 8 + 2 * 16);
    assert_eq!(
        &buf[0..16],
        &[0x0D, 0, 0, 0, 40, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(&buf[16..24], &i64::MIN.to_le_bytes());
    assert_eq!(&buf[24..32], &[0x10, 0x0E, 0, 0, 0, 0, 0, 0]);
    let decoded = decode(&buf).expect("valid");
    let [Command::SetTimeZone { entries }] = decoded.as_slice() else {
        panic!("{decoded:?}");
    };
    let got: Vec<(i64, i32)> = entries
        .iter()
        .map(|entry| (entry.from_ms, entry.offset_seconds))
        .collect();
    assert_eq!(got, [(i64::MIN, 3600), (1_774_746_000_000, 7200)]);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries.get(2), None);
    // No entries is UTC.
    assert!(matches!(
        decode(&zone(&[])).expect("valid").as_slice(),
        [Command::SetTimeZone { entries }] if entries.is_empty()
    ));
}

#[test]
fn a_time_zone_has_increasing_entries_offsets_within_eighteen_hours_and_zero_reserved() {
    assert_eq!(
        decode(&zone(&[(5, 0), (5, 3600)])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&zone(&[(6, 0), (5, 3600)])),
        Err(DecodeError::BadPayload)
    );
    for offset in [MAX_OFFSET_SECONDS, -MAX_OFFSET_SECONDS, 19_800, -12_600] {
        assert!(decode(&zone(&[(0, offset)])).is_ok(), "{offset}");
    }
    for offset in [MAX_OFFSET_SECONDS + 1, -MAX_OFFSET_SECONDS - 1, i32::MIN] {
        assert_eq!(decode(&zone(&[(0, offset)])), Err(DecodeError::BadPayload));
    }
    let good = zone(&[(0, 3600)]);
    assert_eq!(
        decode(&with_u32(&good, 12, 1)),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&with_u32(&good, 28, 1)),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(decode(&with_u32(&good, 8, 2)), Err(DecodeError::BadPayload));
    assert_eq!(decode(&with_i64(&good, 16, 7)), decode(&zone(&[(7, 3600)])));
    assert_eq!(decode(&message(0x000D, &[])), Err(DecodeError::BadPayload));
}

// --- SetFeedState ---

#[test]
fn set_feed_state_bytes_and_every_state() {
    let mut buf = Vec::new();
    encode_set_feed_state(&mut buf, FeedState::Reconnecting);
    assert_eq!(buf, [0x0E, 0, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
    for (state, number, name) in [
        (FeedState::Live, 0, "live"),
        (FeedState::Stale, 1, "stale"),
        (FeedState::Reconnecting, 2, "reconnecting"),
        (FeedState::Ended, 3, "ended"),
    ] {
        assert_eq!(state as u32, number);
        assert_eq!(state.name(), name);
        let mut buf = Vec::new();
        encode_set_feed_state(&mut buf, state);
        assert_eq!(decode(&buf), Ok(vec![Command::SetFeedState { state }]));
    }
    assert_eq!(decode(&with_u32(&buf, 8, 4)), Err(DecodeError::BadPayload));
    assert_eq!(decode(&with_u32(&buf, 12, 1)), Err(DecodeError::BadPayload));
    assert_eq!(decode(&message(0x000E, &[])), Err(DecodeError::BadPayload));
}

// --- SetSymbol ---

#[test]
fn set_symbol_bytes_and_round_trip() {
    let buf = symbol(2, 0, "BTCUSDT", "Bitcoin / TetherUS");
    // 16 fixed bytes, 8 for the name (7 and one of padding), 24 for the description (18 and
    // six of padding).
    assert_eq!(buf.len(), 8 + 16 + 8 + 24);
    assert_eq!(&buf[0..8], &[0x0F, 0, 0, 0, 48, 0, 0, 0]);
    assert_eq!(&buf[16..24], &[7, 0, 0, 0, 18, 0, 0, 0]);
    assert_eq!(&buf[24..32], b"BTCUSDT\0");
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::SetSymbol {
            price_precision: 2,
            session_start_seconds: 0,
            name: "BTCUSDT",
            description: "Bitcoin / TetherUS",
        }])
    );
    for (name, description) in [("", ""), ("12345678", ""), ("", "x"), ("ÉÅ", "€")] {
        let buf = symbol(PRICE_PRECISION_AUTO, 86_399, name, description);
        assert_eq!(
            decode(&buf),
            Ok(vec![Command::SetSymbol {
                price_precision: PRICE_PRECISION_AUTO,
                session_start_seconds: 86_399,
                name,
                description,
            }])
        );
    }
}

#[test]
fn a_symbol_is_refused_for_a_bad_precision_session_length_padding_or_utf8() {
    let good = symbol(2, 0, "ETH", "Ether");
    assert_eq!(
        decode(&with_u32(&good, 8, 13)),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&with_u32(&good, 12, 86_400)),
        Err(DecodeError::BadPayload)
    );
    // Lengths that do not match the payload.
    for (at, value) in [
        (16, 9),
        (16, 0),
        (20, 9),
        (20, 0),
        (16, u32::MAX),
        (20, u32::MAX),
    ] {
        assert_eq!(
            decode(&with_u32(&good, at, value)),
            Err(DecodeError::BadPayload),
            "{at} {value}"
        );
    }
    // Padding that is not zero, after the name and after the description.
    let mut dirty = good.clone();
    dirty[24 + 5] = 1;
    assert_eq!(decode(&dirty), Err(DecodeError::BadPayload));
    let mut dirty = good.clone();
    dirty[32 + 6] = 1;
    assert_eq!(decode(&dirty), Err(DecodeError::BadPayload));
    // Not UTF-8.
    let mut broken = good.clone();
    broken[24] = 0xFF;
    assert_eq!(decode(&broken), Err(DecodeError::BadPayload));
    let mut broken = good;
    broken[32] = 0xC3;
    assert_eq!(decode(&broken), Err(DecodeError::BadPayload));
    assert_eq!(
        decode(&message(0x000F, &[0; 8])),
        Err(DecodeError::BadPayload)
    );
}

// --- events ---

#[test]
fn need_history_bytes_round_trip_and_dump() {
    let mut list = EventList::new();
    list.need_history(1_767_225_600_000, 300);
    let buf = list.as_bytes();
    assert_eq!(&buf[0..8], &[0x03, 0x02, 0, 0, 16, 0, 0, 0]);
    assert_eq!(&buf[16..24], &[0x2C, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        decode_events(buf),
        Ok(vec![Event::NeedHistory {
            before_ms: 1_767_225_600_000,
            count: 300
        }])
    );
    assert_eq!(
        dump_events(buf),
        "need-history before=1767225600000 count=300\n"
    );
    assert_eq!(
        decode_events(&with_u32(buf, 20, 1)),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode_events(&message(0x0203, &[0; 8])),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn range_changed_bytes_round_trip_and_dump() {
    let mut list = EventList::new();
    list.range_changed(1_767_225_600_000, 1_767_229_140_000, 0, 59);
    let buf = list.as_bytes();
    assert_eq!(buf.len(), 32);
    assert_eq!(&buf[0..8], &[0x04, 0x02, 0, 0, 24, 0, 0, 0]);
    assert_eq!(&buf[24..32], &[0, 0, 0, 0, 59, 0, 0, 0]);
    assert_eq!(
        decode_events(buf),
        Ok(vec![Event::RangeChanged {
            from_ms: 1_767_225_600_000,
            to_ms: 1_767_229_140_000,
            first_index: 0,
            last_index: 59,
        }])
    );
    assert_eq!(
        dump_events(buf),
        "range from=1767225600000 to=1767229140000 first=0 last=59\n"
    );
    // A range of one bar is fine; ends out of order or a negative index are not.
    let mut one = EventList::new();
    one.range_changed(5, 5, 3, 3);
    assert!(decode_events(one.as_bytes()).is_ok());
    for (from, to, first, last) in [(6, 5, 0, 1), (5, 6, 2, 1), (5, 6, -1, 1)] {
        let mut bad = EventList::new();
        bad.range_changed(from, to, first, last);
        assert_eq!(
            decode_events(bad.as_bytes()),
            Err(DecodeError::BadPayload),
            "{from} {to} {first} {last}"
        );
    }
    assert_eq!(
        decode_events(&message(0x0204, &[0; 16])),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn every_new_command_can_share_a_buffer_with_the_others() {
    let mut buf = update(&[bar(10, 1.0)]);
    buf.extend(prepend(true, &[]));
    buf.extend(tick(11, 1.5, 2.0));
    buf.extend(interval(IntervalUnit::Week, 1));
    buf.extend(zone(&[(0, -18_000)]));
    let mut state = Vec::new();
    encode_set_feed_state(&mut state, FeedState::Live);
    buf.extend(state);
    buf.extend(symbol(4, 3600, "A", "B"));
    assert_eq!(decode(&buf).map(|c| c.len()), Ok(7));
    // One bad message refuses the whole buffer.
    buf.extend(tick(12, f64::NAN, 1.0));
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));
}
