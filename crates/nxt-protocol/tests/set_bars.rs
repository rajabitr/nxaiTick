mod common;

use common::{message, raw, with_f64, with_flags, with_i64, with_u32, NOT_FINITE_F64};
use nxt_protocol::{
    decode_commands, encode_pointer, encode_resize, encode_set_bars, tag, Bar, Bars, Command,
    DecodeError, Pointer, PointerKind, PointerType, MAX_PRICE_PRECISION, PRICE_PRECISION_AUTO,
};

/// Offset of the first bar in a SetBars message: the header and the fixed fields.
const FIRST_BAR: usize = 8 + 16;

/// Size of one bar.
const BAR: usize = 48;

/// Decodes into a `Vec` so results can be compared.
fn decode(buf: &[u8]) -> Result<Vec<Command<'_>>, DecodeError> {
    decode_commands(buf).map(Iterator::collect)
}

fn bar(time_ms: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Bar {
    Bar {
        time_ms,
        open,
        high,
        low,
        close,
        volume,
    }
}

/// The two bars of the example in docs/reference/protocol.md.
fn two_bars() -> [Bar; 2] {
    [
        bar(1_767_225_600_000, 100.0, 110.5, 99.5, 105.25, 1200.0),
        bar(1_767_225_660_000, 105.25, 106.0, 104.0, 104.5, 800.0),
    ]
}

fn set_bars(price_precision: u32, interval_ms: i64, bars: &[Bar]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_bars(&mut out, price_precision, interval_ms, bars);
    out
}

/// A valid SetBars with the two example bars.
fn valid() -> Vec<u8> {
    set_bars(2, 60_000, &two_bars())
}

/// The bars of the single SetBars in `buf`.
fn bars_of(buf: &[u8]) -> Bars<'_> {
    let mut commands = decode_commands(buf).expect("a valid buffer");
    let Some(Command::SetBars { bars, .. }) = commands.next() else {
        panic!("not a SetBars");
    };
    assert_eq!(commands.next(), None);
    bars
}

// --- layout and round trip ---

#[test]
fn set_bars_bytes_match_the_spec() {
    // The same example as in docs/reference/protocol.md.
    #[rustfmt::skip]
    let expected: [u8; 120] = [
        0x02, 0x00,                                     // tag
        0x00, 0x00,                                     // flags
        0x70, 0x00, 0x00, 0x00,                         // payload_len = 16 + 2 × 48 = 112
        0x02, 0x00, 0x00, 0x00,                         // count = 2
        0x02, 0x00, 0x00, 0x00,                         // price_precision = 2
        0x60, 0xEA, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // interval_ms = 60000
        0x00, 0xA8, 0xDA, 0x76, 0x9B, 0x01, 0x00, 0x00, // time_ms = 1767225600000
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x59, 0x40, // open   = 100.0
        0x00, 0x00, 0x00, 0x00, 0x00, 0xA0, 0x5B, 0x40, // high   = 110.5
        0x00, 0x00, 0x00, 0x00, 0x00, 0xE0, 0x58, 0x40, // low    = 99.5
        0x00, 0x00, 0x00, 0x00, 0x00, 0x50, 0x5A, 0x40, // close  = 105.25
        0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x92, 0x40, // volume = 1200.0
        0x60, 0x92, 0xDB, 0x76, 0x9B, 0x01, 0x00, 0x00, // time_ms = 1767225660000
        0x00, 0x00, 0x00, 0x00, 0x00, 0x50, 0x5A, 0x40, // open   = 105.25
        0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x5A, 0x40, // high   = 106.0
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5A, 0x40, // low    = 104.0
        0x00, 0x00, 0x00, 0x00, 0x00, 0x20, 0x5A, 0x40, // close  = 104.5
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x89, 0x40, // volume = 800.0
    ];
    assert_eq!(valid(), expected);
}

#[test]
fn set_bars_decodes_from_bytes_written_by_hand() {
    // count 1, precision 5, interval 1000, one bar with six different values.
    let mut payload = Vec::new();
    payload.extend_from_slice(&1u32.to_le_bytes());
    payload.extend_from_slice(&5u32.to_le_bytes());
    payload.extend_from_slice(&1000i64.to_le_bytes());
    payload.extend_from_slice(&(-7i64).to_le_bytes());
    for value in [1.5f64, 4.5, 0.5, 2.5, 3.5] {
        payload.extend_from_slice(&value.to_le_bytes());
    }
    let buf = message(0x0002, &payload);

    let commands = decode(&buf).unwrap();
    let [Command::SetBars {
        price_precision,
        interval_ms,
        bars,
    }] = commands[..]
    else {
        panic!("not one SetBars: {commands:?}");
    };
    assert_eq!(price_precision, 5);
    assert_eq!(interval_ms, 1000);
    assert_eq!(
        bars.iter().collect::<Vec<_>>(),
        [bar(-7, 1.5, 4.5, 0.5, 2.5, 3.5)]
    );
}

#[test]
fn set_bars_round_trips() {
    let buf = valid();
    assert_eq!(buf.len(), 8 + 16 + 2 * 48);
    let commands = decode(&buf).unwrap();
    let [Command::SetBars {
        price_precision,
        interval_ms,
        bars,
    }] = commands[..]
    else {
        panic!("not one SetBars: {commands:?}");
    };
    assert_eq!(price_precision, 2);
    assert_eq!(interval_ms, 60_000);
    assert_eq!(bars.iter().collect::<Vec<_>>(), two_bars());
}

#[test]
fn encode_set_bars_appends_to_what_is_already_there() {
    let mut buf = vec![0xAA];
    encode_set_bars(&mut buf, 2, 60_000, &two_bars());
    assert_eq!(buf[0], 0xAA);
    assert_eq!(&buf[1..], &valid()[..]);
}

#[test]
fn no_bars_is_a_valid_set_bars() {
    let buf = set_bars(PRICE_PRECISION_AUTO, 1, &[]);
    #[rustfmt::skip]
    let expected: [u8; 24] = [
        0x02, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, // tag, flags, payload_len = 16
        0x00, 0x00, 0x00, 0x00,                         // count = 0
        0xFF, 0xFF, 0xFF, 0xFF,                         // price_precision = automatic
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // interval_ms = 1
    ];
    assert_eq!(buf, expected);
    let bars = bars_of(&buf);
    assert!(bars.is_empty());
    assert_eq!(bars.len(), 0);
    assert_eq!(bars.iter().next(), None);
}

#[test]
fn one_bar_is_a_valid_set_bars() {
    let one = [bar(0, 1.0, 2.0, 0.5, 1.5, 0.0)];
    assert_eq!(
        bars_of(&set_bars(0, 1, &one)).iter().collect::<Vec<_>>(),
        one
    );
}

// --- the Bars view ---

#[test]
fn bars_can_be_read_by_index() {
    let buf = valid();
    let bars = bars_of(&buf);
    let [first, second] = two_bars();
    assert_eq!(bars.len(), 2);
    assert!(!bars.is_empty());
    assert_eq!(bars.get(0), Some(first));
    assert_eq!(bars.get(1), Some(second));
    assert_eq!(bars.get(2), None);
    assert_eq!(bars.get(usize::MAX), None);
}

#[test]
fn bars_can_be_walked_more_than_once_and_from_both_ends() {
    let buf = valid();
    let bars = bars_of(&buf);
    let [first, second] = two_bars();

    let mut iter = bars.iter();
    assert_eq!(iter.len(), 2);
    assert_eq!(iter.next(), Some(first));
    // A clone continues from where the original is, and does not move it.
    let mut clone = iter.clone();
    assert_eq!(clone.len(), 1);
    assert_eq!(clone.next(), Some(second));
    assert_eq!(clone.next(), None);
    assert_eq!(iter.next(), Some(second));
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None);

    assert_eq!(bars.iter().rev().collect::<Vec<_>>(), [second, first]);
    assert_eq!(bars.iter().nth(1), Some(second));
    assert_eq!(bars.iter().nth(2), None);
    assert_eq!(bars.iter().size_hint(), (2, Some(2)));

    // The view is `Copy`, and both it and a reference to it work in a `for` loop.
    let copy = bars;
    let mut times = Vec::new();
    for bar in &bars {
        times.push(bar.time_ms);
    }
    for bar in copy {
        times.push(bar.time_ms);
    }
    assert_eq!(
        times,
        [first.time_ms, second.time_ms, first.time_ms, second.time_ms]
    );
}

#[test]
fn bars_compare_by_value_and_print_as_a_list() {
    let buf = valid();
    let same = valid();
    let other = set_bars(2, 60_000, &two_bars()[..1]);
    let changed = with_f64(&buf, FIRST_BAR + BAR + 40, 801.0);
    assert_eq!(bars_of(&buf), bars_of(&same));
    assert_ne!(bars_of(&buf), bars_of(&other));
    assert_ne!(bars_of(&buf), bars_of(&changed));

    // 0.0 and -0.0 are the same price, though not the same bytes.
    let zero = set_bars(2, 1, &[bar(0, 0.0, 0.0, 0.0, 0.0, 0.0)]);
    let negative_zero = set_bars(2, 1, &[bar(0, -0.0, 0.0, 0.0, 0.0, 0.0)]);
    assert_ne!(zero, negative_zero);
    assert_eq!(bars_of(&zero), bars_of(&negative_zero));

    let text = format!("{:?}", bars_of(&other));
    assert!(text.starts_with("[Bar {"), "{text}");
    assert!(text.contains("time_ms: 1767225600000"), "{text}");
    assert!(text.contains("close: 105.25"), "{text}");
}

// --- values that are accepted ---

#[test]
fn every_price_precision_from_0_to_12_and_automatic_is_accepted() {
    assert_eq!(MAX_PRICE_PRECISION, 12);
    assert_eq!(PRICE_PRECISION_AUTO, 0xFFFF_FFFF);
    for precision in (0..=12).chain([PRICE_PRECISION_AUTO]) {
        let buf = set_bars(precision, 60_000, &two_bars());
        let commands = decode(&buf).unwrap_or_else(|error| panic!("{precision}: {error:?}"));
        let [Command::SetBars {
            price_precision, ..
        }] = commands[..]
        else {
            panic!("not one SetBars");
        };
        assert_eq!(price_precision, precision);
    }
}

#[test]
fn the_shortest_and_the_longest_interval_are_accepted() {
    for interval in [1, i64::MAX] {
        let buf = set_bars(2, interval, &two_bars());
        let commands = decode(&buf).unwrap();
        let [Command::SetBars { interval_ms, .. }] = commands[..] else {
            panic!("not one SetBars");
        };
        assert_eq!(interval_ms, interval);
    }
}

#[test]
fn times_may_be_negative_and_far_apart_as_long_as_they_increase() {
    let bars = [
        bar(i64::MIN, 1.0, 1.0, 1.0, 1.0, 1.0),
        bar(-1, 1.0, 1.0, 1.0, 1.0, 1.0),
        bar(0, 1.0, 1.0, 1.0, 1.0, 1.0),
        bar(1, 1.0, 1.0, 1.0, 1.0, 1.0),
        bar(i64::MAX, 1.0, 1.0, 1.0, 1.0, 1.0),
    ];
    assert_eq!(
        bars_of(&set_bars(2, 1, &bars)).iter().collect::<Vec<_>>(),
        bars
    );
}

/// The decoder checks that the numbers are numbers, not that they make a sensible candle.
#[test]
fn a_high_below_the_low_and_a_negative_volume_are_accepted() {
    let bars = [bar(0, 5.0, 1.0, 9.0, -3.0, -100.0)];
    assert_eq!(
        bars_of(&set_bars(2, 1, &bars)).iter().collect::<Vec<_>>(),
        bars
    );
}

#[test]
fn the_extreme_finite_prices_are_accepted() {
    let bars = [bar(0, f64::MAX, f64::MIN, f64::MIN_POSITIVE, -0.0, 0.0)];
    assert_eq!(bars_of(&set_bars(2, 1, &bars)).len(), 1);
}

// --- validation ---

#[test]
fn a_set_bars_with_non_zero_flags_is_rejected() {
    for flags in [0x0001, 0x8000, 0xFFFF] {
        assert_eq!(
            decode(&with_flags(&valid(), flags)),
            Err(DecodeError::BadPayload),
            "flags {flags:#06x}"
        );
    }
}

#[test]
fn a_set_bars_shorter_than_its_fixed_fields_is_rejected() {
    for len in [0usize, 8] {
        let buf = raw(tag::CMD_SET_BARS, 0, len as u32, &vec![0; len]);
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn a_count_that_disagrees_with_the_length_is_rejected() {
    let cases: [(u32, usize); 8] = [
        // (count as written, bars actually present)
        (1, 0),
        (0, 1),
        (2, 1),
        (1, 2),
        (3, 2),
        // 0x1000_0000 × 48 is a multiple of 2^32: arithmetic that wraps at 32 bits would see
        // 16 + 0.
        (0x1000_0000, 0),
        (0x1000_0001, 1),
        (0xFFFF_FFFF, 0),
    ];
    let bars = [
        bar(0, 1.0, 1.0, 1.0, 1.0, 1.0),
        bar(1, 1.0, 1.0, 1.0, 1.0, 1.0),
    ];
    for (count, present) in cases {
        let buf = with_u32(&set_bars(2, 60_000, &bars[..present]), 8, count);
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "count {count:#x} with {present} bars"
        );
    }
}

#[test]
fn a_payload_that_is_not_a_whole_number_of_bars_is_rejected() {
    // 8 and 40 bytes after the fixed fields are a part of one bar. A count worked out by
    // dividing and rounding down would be 0, so both 0 and 1 have to be refused.
    for extra in [8usize, 40, 56] {
        for count in [0u32, 1] {
            let mut payload = Vec::new();
            payload.extend_from_slice(&count.to_le_bytes());
            payload.extend_from_slice(&2u32.to_le_bytes());
            payload.extend_from_slice(&60_000i64.to_le_bytes());
            payload.resize(16 + extra, 0);
            assert_eq!(
                decode(&message(tag::CMD_SET_BARS, &payload)),
                Err(DecodeError::BadPayload),
                "{extra} bytes of bars with count {count}"
            );
        }
    }
}

#[test]
fn a_price_precision_above_12_that_is_not_automatic_is_rejected() {
    for precision in [13u32, 14, 100, 0x8000_0000, 0xFFFF_FFFE] {
        assert_eq!(
            decode(&set_bars(precision, 60_000, &two_bars())),
            Err(DecodeError::BadPayload),
            "precision {precision}"
        );
        // Also with no bars at all.
        assert_eq!(
            decode(&set_bars(precision, 60_000, &[])),
            Err(DecodeError::BadPayload),
            "precision {precision}, no bars"
        );
    }
}

#[test]
fn an_interval_that_is_not_positive_is_rejected() {
    for interval in [0i64, -1, -60_000, i64::MIN] {
        assert_eq!(
            decode(&set_bars(2, interval, &two_bars())),
            Err(DecodeError::BadPayload),
            "interval {interval}"
        );
        assert_eq!(
            decode(&set_bars(2, interval, &[])),
            Err(DecodeError::BadPayload),
            "interval {interval}, no bars"
        );
    }
}

#[test]
fn two_bars_with_the_same_time_are_rejected() {
    let buf = with_i64(&valid(), FIRST_BAR + BAR, 1_767_225_600_000);
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));
}

#[test]
fn a_bar_earlier_than_the_one_before_it_is_rejected() {
    let buf = with_i64(&valid(), FIRST_BAR + BAR, 1_767_225_599_999);
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));

    // The first two are in order; the fault is between the last two of four.
    let mut bars: Vec<Bar> = (0..4)
        .map(|i| bar(i * 10, 1.0, 1.0, 1.0, 1.0, 1.0))
        .collect();
    assert!(decode(&set_bars(2, 10, &bars)).is_ok());
    bars[3].time_ms = 20;
    assert_eq!(
        decode(&set_bars(2, 10, &bars)),
        Err(DecodeError::BadPayload)
    );
    bars[3].time_ms = 19;
    assert_eq!(
        decode(&set_bars(2, 10, &bars)),
        Err(DecodeError::BadPayload)
    );
    // Later than the first two but not than the third.
    bars[3].time_ms = 15;
    assert_eq!(
        decode(&set_bars(2, 10, &bars)),
        Err(DecodeError::BadPayload)
    );
    bars[3].time_ms = 21;
    assert!(decode(&set_bars(2, 10, &bars)).is_ok());
}

#[test]
fn the_order_of_times_is_judged_as_signed_numbers() {
    // As unsigned numbers -1 would come after 0.
    let bars = [
        bar(0, 1.0, 1.0, 1.0, 1.0, 1.0),
        bar(-1, 1.0, 1.0, 1.0, 1.0, 1.0),
    ];
    assert_eq!(decode(&set_bars(2, 1, &bars)), Err(DecodeError::BadPayload));
}

/// One test per field: each of the five numbers of a bar must be finite, in the first bar
/// and in the last.
fn assert_field_must_be_finite(name: &str, offset_in_bar: usize) {
    for bar_index in [0, 1] {
        for value in NOT_FINITE_F64 {
            let at = FIRST_BAR + bar_index * BAR + offset_in_bar;
            assert_eq!(
                decode(&with_f64(&valid(), at, value)),
                Err(DecodeError::BadPayload),
                "{name} of bar {bar_index} = {value}"
            );
        }
    }
}

#[test]
fn an_open_that_is_not_finite_is_rejected() {
    assert_field_must_be_finite("open", 8);
}

#[test]
fn a_high_that_is_not_finite_is_rejected() {
    assert_field_must_be_finite("high", 16);
}

#[test]
fn a_low_that_is_not_finite_is_rejected() {
    assert_field_must_be_finite("low", 24);
}

#[test]
fn a_close_that_is_not_finite_is_rejected() {
    assert_field_must_be_finite("close", 32);
}

#[test]
fn a_volume_that_is_not_finite_is_rejected() {
    assert_field_must_be_finite("volume", 40);
}

// --- all or nothing ---

#[test]
fn a_valid_set_bars_followed_by_a_malformed_pointer_rejects_everything() {
    let pointer = Pointer {
        kind: PointerKind::Move,
        pointer_id: 1,
        x: 10.0,
        y: 20.0,
        buttons: 0,
        modifiers: 0,
        pointer_type: PointerType::Mouse,
    };

    let mut good = valid();
    encode_pointer(&mut good, &pointer);
    assert_eq!(decode(&good).map(|commands| commands.len()), Ok(2));

    // The same buffer with the kind of the pointer set to a value that does not exist.
    let bad = with_u32(&good, valid().len() + 8, 7);
    assert_eq!(decode(&bad), Err(DecodeError::BadPayload));
    assert!(decode_commands(&bad).is_err());
}

#[test]
fn a_malformed_set_bars_decides_the_error_before_what_follows_it() {
    // A SetBars with a NaN close, then an unknown tag, then a truncated header.
    let mut buf = with_f64(&valid(), FIRST_BAR + 32, f64::NAN);
    buf.extend_from_slice(&raw(0x00FF, 0, 0, &[]));
    buf.extend_from_slice(&[1, 0, 0]);
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));

    // A valid Resize, a valid SetBars, then an unknown tag: the tag decides.
    let mut buf = Vec::new();
    encode_resize(&mut buf, 800.0, 400.0, 2.0);
    buf.extend_from_slice(&valid());
    buf.extend_from_slice(&raw(0x00FF, 0, 0, &[]));
    assert_eq!(decode(&buf), Err(DecodeError::UnknownTag));

    // A valid SetBars cut short: the framing decides.
    let buf = valid();
    assert_eq!(decode(&buf[..buf.len() - 8]), Err(DecodeError::Truncated));
}

#[test]
fn commands_around_a_set_bars_decode_in_order() {
    let mut buf = Vec::new();
    encode_resize(&mut buf, 800.0, 400.0, 2.0);
    buf.extend_from_slice(&valid());
    encode_resize(&mut buf, 640.0, 480.0, 1.0);
    let commands = decode(&buf).unwrap();
    assert_eq!(commands.len(), 3);
    assert_eq!(
        commands[0],
        Command::Resize {
            width: 800.0,
            height: 400.0,
            dpr: 2.0
        }
    );
    assert!(matches!(commands[1], Command::SetBars { bars, .. } if bars.len() == 2));
    assert_eq!(
        commands[2],
        Command::Resize {
            width: 640.0,
            height: 480.0,
            dpr: 1.0
        }
    );
}
