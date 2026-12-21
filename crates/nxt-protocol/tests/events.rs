mod common;

use common::{message, raw, with_flags, with_u32, with_u8};
use nxt_protocol::{decode_events, tag, Cursor, DecodeError, Event, EventList};

/// A tag in the event range that no version defines.
const UNKNOWN: u16 = 0x02FF;

/// The bytes of a list built by `build`.
fn list(build: impl FnOnce(&mut EventList)) -> Vec<u8> {
    let mut list = EventList::new();
    build(&mut list);
    list.as_bytes().to_vec()
}

/// Font 3 at size 12, "09:30": five bytes of string and three of padding.
fn a_measure() -> Vec<u8> {
    list(|l| l.measure_text(3, 12.0, "09:30"))
}

// --- MeasureText: layout and round trip ---

#[test]
fn measure_text_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 32] = [
        0x01, 0x02,             // tag
        0x00, 0x00,             // flags
        0x18, 0x00, 0x00, 0x00, // payload_len = 16 + 8
        0x03, 0x00, 0x00, 0x00, // font     = 3
        0x00, 0x00, 0x40, 0x41, // size     = 12.0
        0x05, 0x00, 0x00, 0x00, // byte_len = 5
        0x00, 0x00, 0x00, 0x00, // reserved
        0x30, 0x39, 0x3A, 0x33, // "09:3
        0x30, 0x00, 0x00, 0x00, //  0", then three bytes of padding
    ];
    assert_eq!(a_measure(), expected);
}

#[test]
fn measure_text_round_trips() {
    assert_eq!(
        decode_events(&a_measure()),
        Ok(vec![Event::MeasureText {
            font: 3,
            size: 12.0,
            text: "09:30".to_owned(),
        }])
    );
}

#[test]
fn a_measured_string_of_every_length_is_padded_to_a_multiple_of_eight() {
    let all = "abcdefghijklmnopq";
    for len in 0..=all.len() {
        let text = &all[..len];
        let buf = list(|l| l.measure_text(0, 11.0, text));
        let padded = len.div_ceil(8) * 8;
        assert_eq!(buf.len(), 8 + 16 + padded, "length {len}");
        assert_eq!(buf[4..8], ((16 + padded) as u32).to_le_bytes());
        assert_eq!(buf[16..20], (len as u32).to_le_bytes());
        assert_eq!(&buf[24..24 + len], text.as_bytes());
        assert!(buf[24 + len..].iter().all(|&byte| byte == 0));
        assert_eq!(
            decode_events(&buf),
            Ok(vec![Event::MeasureText {
                font: 0,
                size: 11.0,
                text: text.to_owned(),
            }]),
            "length {len}"
        );
    }
}

#[test]
fn a_measured_string_is_utf_8_and_byte_len_counts_bytes() {
    let text = "é€日🙂";
    let buf = list(|l| l.measure_text(0xFFFF_FFFF, 11.0, text));
    assert_eq!(buf[16..20], 12u32.to_le_bytes());
    assert_eq!(
        decode_events(&buf),
        Ok(vec![Event::MeasureText {
            font: 0xFFFF_FFFF,
            size: 11.0,
            text: text.to_owned(),
        }])
    );
}

// --- MeasureText: validation ---

#[test]
fn a_measure_text_with_a_non_zero_reserved_field_is_rejected() {
    for reserved in [1u32, 0x0100_0000, 0xFFFF_FFFF] {
        assert_eq!(
            decode_events(&with_u32(&a_measure(), 20, reserved)),
            Err(DecodeError::BadPayload),
            "reserved {reserved:#x}"
        );
    }
}

#[test]
fn a_measure_text_byte_len_that_disagrees_with_the_padded_length_is_rejected() {
    for byte_len in [0u32, 9, 16, 17, 0xFFFF_FFF9, 0xFFFF_FFFF] {
        assert_eq!(
            decode_events(&with_u32(&a_measure(), 16, byte_len)),
            Err(DecodeError::BadPayload),
            "byte_len {byte_len:#x}"
        );
    }
    let empty = list(|l| l.measure_text(0, 11.0, ""));
    assert!(decode_events(&empty).is_ok());
    for byte_len in [0xFFFF_FFF9u32, 0xFFFF_FFFF] {
        assert_eq!(
            decode_events(&with_u32(&empty, 16, byte_len)),
            Err(DecodeError::BadPayload),
            "byte_len {byte_len:#x} with no string"
        );
    }
}

#[test]
fn each_padding_byte_of_a_measure_text_must_be_zero() {
    // The string ends at byte 29 of the message; bytes 29, 30 and 31 are padding.
    for at in [29usize, 30, 31] {
        assert_eq!(
            decode_events(&with_u8(&a_measure(), at, 1)),
            Err(DecodeError::BadPayload),
            "byte {at}"
        );
    }
    // A byte_len one short of the string turns its last character into padding.
    assert_eq!(
        decode_events(&with_u32(&a_measure(), 16, 4)),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn a_measured_string_that_is_not_utf_8_is_rejected() {
    let invalid: [&[u8]; 4] = [&[0xFF], &[0xC3], &[0x80], &[0xED, 0xA0, 0x80]];
    for bytes in invalid {
        let mut buf = list(|l| l.measure_text(0, 11.0, "12345678"));
        buf[16..20].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        buf[24..].fill(0);
        buf[24..24 + bytes.len()].copy_from_slice(bytes);
        assert_eq!(
            decode_events(&buf),
            Err(DecodeError::BadPayload),
            "{bytes:02x?}"
        );
    }
}

#[test]
fn a_measure_text_shorter_than_its_fixed_fields_is_rejected() {
    for len in [0usize, 8] {
        assert_eq!(
            decode_events(&message(tag::EVENT_MEASURE_TEXT, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

/// The size is the core's own value; the decoder returns it as it is.
#[test]
fn the_size_of_a_measure_text_is_not_checked() {
    let buf = list(|l| l.measure_text(0, -1.0, "x"));
    assert_eq!(
        decode_events(&buf),
        Ok(vec![Event::MeasureText {
            font: 0,
            size: -1.0,
            text: "x".to_owned(),
        }])
    );
}

// --- Cursor ---

#[test]
fn cursor_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 16] = [
        0x02, 0x02,             // tag
        0x00, 0x00,             // flags
        0x08, 0x00, 0x00, 0x00, // payload_len = 8
        0x03, 0x00, 0x00, 0x00, // cursor = 3, grabbing
        0x00, 0x00, 0x00, 0x00, // reserved
    ];
    assert_eq!(list(|l| l.cursor(Cursor::Grabbing)), expected);
}

#[test]
fn every_cursor_has_its_number_and_its_css_name() {
    let cursors = [
        (0, Cursor::Default, "default"),
        (1, Cursor::Crosshair, "crosshair"),
        (2, Cursor::Grab, "grab"),
        (3, Cursor::Grabbing, "grabbing"),
        (4, Cursor::ResizeVertical, "ns-resize"),
        (5, Cursor::ResizeHorizontal, "ew-resize"),
        (6, Cursor::Pointer, "pointer"),
        (7, Cursor::ZoomIn, "zoom-in"),
        (8, Cursor::None, "none"),
    ];
    for (number, cursor, name) in cursors {
        assert_eq!(cursor as u32, number);
        assert_eq!(Cursor::from_wire(number), Some(cursor));
        assert_eq!(cursor.name(), name);
        let buf = list(|l| l.cursor(cursor));
        assert_eq!(buf[8..12], number.to_le_bytes());
        assert_eq!(decode_events(&buf), Ok(vec![Event::Cursor { cursor }]));
    }
}

#[test]
fn a_cursor_that_does_not_exist_is_rejected() {
    for cursor in [9u32, 10, 0x0100, 0xFFFF_FFFF] {
        assert_eq!(Cursor::from_wire(cursor), None);
        assert_eq!(
            decode_events(&with_u32(&list(|l| l.cursor(Cursor::Default)), 8, cursor)),
            Err(DecodeError::BadPayload),
            "cursor {cursor}"
        );
    }
}

#[test]
fn a_cursor_with_a_non_zero_reserved_field_is_rejected() {
    for reserved in [1u32, 0x0100_0000, 0xFFFF_FFFF] {
        assert_eq!(
            decode_events(&with_u32(&list(|l| l.cursor(Cursor::Grab)), 12, reserved)),
            Err(DecodeError::BadPayload),
            "reserved {reserved:#x}"
        );
    }
}

#[test]
fn a_cursor_with_the_wrong_payload_size_is_rejected() {
    for len in [0usize, 16, 24] {
        assert_eq!(
            decode_events(&message(tag::EVENT_CURSOR, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

// --- the list ---

#[test]
fn an_empty_buffer_is_no_events() {
    assert_eq!(decode_events(&[]), Ok(vec![]));
    assert!(EventList::new().as_bytes().is_empty());
    assert!(EventList::default().as_bytes().is_empty());
}

#[test]
fn events_decode_in_buffer_order() {
    let buf = list(|l| {
        l.cursor(Cursor::Crosshair);
        l.measure_text(0, 11.0, "46925.65");
        l.measure_text(0, 11.0, "09:30");
        l.cursor(Cursor::Grab);
    });
    assert_eq!(buf.len(), 16 + 32 + 32 + 16);
    assert_eq!(
        decode_events(&buf),
        Ok(vec![
            Event::Cursor {
                cursor: Cursor::Crosshair
            },
            Event::MeasureText {
                font: 0,
                size: 11.0,
                text: "46925.65".to_owned(),
            },
            Event::MeasureText {
                font: 0,
                size: 11.0,
                text: "09:30".to_owned(),
            },
            Event::Cursor {
                cursor: Cursor::Grab
            },
        ])
    );
}

#[test]
fn clear_empties_the_list() {
    let mut list = EventList::new();
    list.measure_text(0, 11.0, "x");
    list.cursor(Cursor::Grab);
    list.clear();
    assert!(list.as_bytes().is_empty());

    list.cursor(Cursor::Default);
    assert_eq!(
        decode_events(list.as_bytes()),
        Ok(vec![Event::Cursor {
            cursor: Cursor::Default
        }])
    );
}

// --- unknown tags and flags ---

#[test]
fn an_unknown_event_tag_is_skipped() {
    let mut buf = list(|l| l.cursor(Cursor::Grab));
    buf.extend_from_slice(&raw(UNKNOWN, 0, 16, &[0xEE; 16]));
    buf.extend_from_slice(&raw(0x02FF, 0, 0, &[]));
    buf.extend_from_slice(&a_measure());
    assert_eq!(
        decode_events(&buf),
        Ok(vec![
            Event::Cursor {
                cursor: Cursor::Grab
            },
            Event::MeasureText {
                font: 3,
                size: 12.0,
                text: "09:30".to_owned(),
            },
        ])
    );
}

/// The decoder skips every tag it does not know, whatever its range, and never reports
/// `UnknownTag`.
#[test]
fn tags_outside_the_event_range_are_skipped_too() {
    for tag in [0x0000, tag::CMD_RESIZE, tag::DRAW_RECT_BATCH, 0xFFFF] {
        let mut buf = raw(tag, 0, 16, &[0; 16]);
        buf.extend_from_slice(&list(|l| l.cursor(Cursor::Grab)));
        assert_eq!(
            decode_events(&buf),
            Ok(vec![Event::Cursor {
                cursor: Cursor::Grab
            }]),
            "tag {tag:#06x}"
        );
    }
    assert_eq!(decode_events(&[0u8; 64]), Ok(vec![]));
}

#[test]
fn flags_on_an_event_are_ignored() {
    for event in [a_measure(), list(|l| l.cursor(Cursor::Grab))] {
        let expected = decode_events(&event);
        assert!(expected.is_ok());
        for flags in [0x0001u16, 0x0100, 0xFFFF] {
            assert_eq!(decode_events(&with_flags(&event, flags)), expected);
        }
    }
}

// --- framing ---

#[test]
fn a_truncated_header_is_rejected() {
    let full = a_measure();
    for len in 1..8 {
        assert_eq!(
            decode_events(&full[..len]),
            Err(DecodeError::Truncated),
            "{len} bytes"
        );
    }
}

#[test]
fn a_truncated_payload_is_rejected() {
    let full = a_measure();
    for len in 8..full.len() {
        assert_eq!(
            decode_events(&full[..len]),
            Err(DecodeError::Truncated),
            "{len} bytes"
        );
    }
    assert_eq!(
        decode_events(&raw(UNKNOWN, 0, 0xFFFF_FFF8, &[])),
        Err(DecodeError::Truncated)
    );
}

#[test]
fn payload_len_must_be_a_multiple_of_eight() {
    for len in [4usize, 12, 1, 7] {
        assert_eq!(
            decode_events(&raw(UNKNOWN, 0, len as u32, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
    assert_eq!(
        decode_events(&raw(UNKNOWN, 0, 4, &[])),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn an_invalid_event_after_valid_ones_yields_nothing() {
    let mut buf = list(|l| l.cursor(Cursor::Grab));
    buf.extend_from_slice(&message(tag::EVENT_CURSOR, &[]));
    assert_eq!(decode_events(&buf), Err(DecodeError::BadPayload));
}
