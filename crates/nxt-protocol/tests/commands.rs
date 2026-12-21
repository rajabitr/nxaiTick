mod common;

use common::raw;
use nxt_protocol::{
    decode_commands, encode_resize, tag, Command, DecodeError, Status, HEADER_LEN, MAX_INPUT_LEN,
    PROTOCOL_VERSION,
};

/// A tag in the command range that no version defines.
const UNKNOWN: u16 = 0x00FF;

/// Decodes into a `Vec` so results can be compared.
fn decode(buf: &[u8]) -> Result<Vec<Command<'_>>, DecodeError> {
    decode_commands(buf).map(Iterator::collect)
}

fn resize(width: f32, height: f32, dpr: f32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_resize(&mut out, width, height, dpr);
    out
}

// --- constants ---

#[test]
fn constants_match_the_spec() {
    assert_eq!(PROTOCOL_VERSION, 0);
    assert_eq!(HEADER_LEN, 8);
    assert_eq!(tag::CMD_RESIZE, 0x0001);
    assert_eq!(tag::CMD_SET_BARS, 0x0002);
    assert_eq!(tag::CMD_POINTER, 0x0004);
    assert_eq!(tag::CMD_WHEEL, 0x0005);
    assert_eq!(tag::CMD_SET_THEME, 0x0006);
    assert_eq!(tag::CMD_FIT, 0x0007);
    assert_eq!(tag::CMD_TEXT_METRICS, 0x0008);
    assert_eq!(tag::CMD_INVALIDATE, 0x0009);
    assert_eq!(tag::DRAW_RECT_BATCH, 0x0101);
    assert_eq!(tag::DRAW_LINES, 0x0102);
    assert_eq!(tag::DRAW_LAYER, 0x0103);
    assert_eq!(tag::DRAW_TEXT, 0x0104);
    assert_eq!(tag::DRAW_CLIP_SET, 0x0105);
    assert_eq!(tag::DRAW_CLIP_CLEAR, 0x0106);
    assert_eq!(tag::EVENT_MEASURE_TEXT, 0x0201);
    assert_eq!(tag::EVENT_CURSOR, 0x0202);
}

// --- Resize: layout and round trip ---

#[test]
fn resize_bytes_match_the_spec() {
    // The same example as in docs/reference/protocol.md.
    let buf = resize(800.0, 400.0, 2.0);
    #[rustfmt::skip]
    let expected: [u8; 24] = [
        0x01, 0x00,             // tag
        0x00, 0x00,             // flags
        0x10, 0x00, 0x00, 0x00, // payload_len = 16
        0x00, 0x00, 0x48, 0x44, // width  = 800.0
        0x00, 0x00, 0xC8, 0x43, // height = 400.0
        0x00, 0x00, 0x00, 0x40, // dpr    = 2.0
        0x00, 0x00, 0x00, 0x00, // reserved
    ];
    assert_eq!(buf, expected);
}

#[test]
fn resize_round_trips() {
    let buf = resize(800.0, 400.0, 2.0);
    assert_eq!(buf.len(), 24);
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::Resize {
            width: 800.0,
            height: 400.0,
            dpr: 2.0
        }])
    );
}

#[test]
fn encode_resize_appends_to_what_is_already_there() {
    let mut buf = vec![0xAA];
    encode_resize(&mut buf, 1.0, 2.0, 3.0);
    assert_eq!(buf.len(), 25);
    assert_eq!(buf[0], 0xAA);
    assert_eq!(&buf[1..], &resize(1.0, 2.0, 3.0)[..]);
}

#[test]
fn a_zero_sized_area_is_a_valid_resize() {
    assert_eq!(
        decode(&resize(0.0, 0.0, 1.0)),
        Ok(vec![Command::Resize {
            width: 0.0,
            height: 0.0,
            dpr: 1.0
        }])
    );
}

#[test]
fn empty_buffer_is_no_commands() {
    assert_eq!(decode(&[]), Ok(vec![]));
}

#[test]
fn two_commands_decode_in_order() {
    let mut buf = resize(800.0, 400.0, 2.0);
    encode_resize(&mut buf, 640.0, 480.0, 1.0);
    assert_eq!(buf.len(), 48);
    assert_eq!(
        decode(&buf),
        Ok(vec![
            Command::Resize {
                width: 800.0,
                height: 400.0,
                dpr: 2.0
            },
            Command::Resize {
                width: 640.0,
                height: 480.0,
                dpr: 1.0
            },
        ])
    );
}

// --- the Commands iterator ---

#[test]
fn commands_can_be_cloned_and_walked_again() {
    let mut buf = resize(800.0, 400.0, 2.0);
    encode_resize(&mut buf, 640.0, 480.0, 1.0);

    let mut commands = decode_commands(&buf).unwrap();
    let copy = commands.clone();
    assert!(!format!("{commands:?}").is_empty());

    assert_eq!(
        commands.next(),
        Some(Command::Resize {
            width: 800.0,
            height: 400.0,
            dpr: 2.0
        })
    );
    assert_eq!(
        commands.next(),
        Some(Command::Resize {
            width: 640.0,
            height: 480.0,
            dpr: 1.0
        })
    );
    assert_eq!(commands.next(), None);
    assert_eq!(commands.next(), None);

    // The clone was taken before walking, so it still holds both commands.
    assert_eq!(copy.count(), 2);
}

// --- Resize: validation ---

#[test]
fn a_command_with_non_zero_flags_is_rejected() {
    for flags in [0x0001, 0x0100, 0xFFFF] {
        let mut buf = resize(800.0, 400.0, 2.0);
        buf[2..4].copy_from_slice(&u16::to_le_bytes(flags));
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "flags {flags:#06x}"
        );
    }
}

#[test]
fn a_resize_with_a_non_zero_reserved_field_is_rejected() {
    for reserved in [0x0000_0001u32, 0x0100_0000, 0xFFFF_FFFF] {
        let mut buf = resize(800.0, 400.0, 2.0);
        buf[20..24].copy_from_slice(&reserved.to_le_bytes());
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "reserved {reserved:#010x}"
        );
    }
}

#[test]
fn the_old_twelve_byte_resize_is_rejected() {
    let mut payload = Vec::new();
    payload.extend_from_slice(&800.0f32.to_le_bytes());
    payload.extend_from_slice(&400.0f32.to_le_bytes());
    payload.extend_from_slice(&2.0f32.to_le_bytes());
    let buf = raw(tag::CMD_RESIZE, 0, 12, &payload);
    assert_eq!(buf.len(), 20);
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));
}

#[test]
fn a_resize_with_the_wrong_payload_size_is_rejected() {
    // Each is a well-framed message whose payload holds a valid size, so only the length is
    // wrong.
    let mut values = Vec::new();
    for _ in 0..3 {
        values.extend_from_slice(&1.0f32.to_le_bytes());
        values.extend_from_slice(&1.0f32.to_le_bytes());
        values.extend_from_slice(&1.0f32.to_le_bytes());
        values.extend_from_slice(&0u32.to_le_bytes());
    }
    for len in [0usize, 8, 24, 32] {
        let buf = raw(tag::CMD_RESIZE, 0, len as u32, &values[..len]);
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn resize_rejects_each_value_that_is_not_a_real_size() {
    let bad = [
        ("NaN width", f32::NAN, 400.0, 2.0),
        ("+inf width", f32::INFINITY, 400.0, 2.0),
        ("-inf width", f32::NEG_INFINITY, 400.0, 2.0),
        ("negative width", -1.0, 400.0, 2.0),
        ("NaN height", 800.0, f32::NAN, 2.0),
        ("+inf height", 800.0, f32::INFINITY, 2.0),
        ("negative height", 800.0, -1.0, 2.0),
        ("NaN dpr", 800.0, 400.0, f32::NAN),
        ("+inf dpr", 800.0, 400.0, f32::INFINITY),
        ("zero dpr", 800.0, 400.0, 0.0),
        ("negative dpr", 800.0, 400.0, -1.0),
    ];
    for (name, width, height, dpr) in bad {
        assert_eq!(
            decode(&resize(width, height, dpr)),
            Err(DecodeError::BadPayload),
            "{name}"
        );
    }
}

// --- tags ---

#[test]
fn an_unknown_command_tag_is_rejected() {
    let unknown = [
        UNKNOWN,
        0x001E,
        0x0049,
        0x7FFF,
        0xFFFF,
        tag::DRAW_RECT_BATCH,
        tag::DRAW_LAYER,
        tag::EVENT_MEASURE_TEXT,
        tag::EVENT_CURSOR,
    ];
    for tag in unknown {
        let buf = raw(tag, 0, 0, &[]);
        assert_eq!(decode(&buf), Err(DecodeError::UnknownTag), "tag {tag:#06x}");
    }
}

/// `0x0003` is UpdateBars now: a payload that is wrong for it is `BadPayload`, not
/// `UnknownTag`.
#[test]
fn tag_three_is_update_bars() {
    assert_eq!(
        decode(&raw(0x0003, 0, 0, &[])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(decode(&raw(0x0003, 0, 8, &[0; 8])).map(|c| c.len()), Ok(1));
}

#[test]
fn tag_zero_is_rejected() {
    assert_eq!(
        decode(&raw(0x0000, 0, 0, &[])),
        Err(DecodeError::UnknownTag)
    );
    assert_eq!(
        decode(&raw(0x0000, 0, 16, &[0; 16])),
        Err(DecodeError::UnknownTag)
    );
}

#[test]
fn an_all_zero_buffer_is_rejected() {
    assert_eq!(decode(&[0u8; 64]), Err(DecodeError::UnknownTag));
}

// --- framing ---

#[test]
fn a_truncated_header_is_rejected() {
    for len in 1..HEADER_LEN {
        let buf = &resize(800.0, 400.0, 2.0)[..len];
        assert_eq!(decode(buf), Err(DecodeError::Truncated), "{len} bytes");
    }
}

#[test]
fn a_truncated_payload_is_rejected() {
    let full = resize(800.0, 400.0, 2.0);
    for len in HEADER_LEN..full.len() {
        assert_eq!(
            decode(&full[..len]),
            Err(DecodeError::Truncated),
            "{len} bytes"
        );
    }
    // The tag is not looked at before the payload is known to be there.
    assert_eq!(
        decode(&raw(UNKNOWN, 0, 8, &[0; 4])),
        Err(DecodeError::Truncated)
    );
}

#[test]
fn a_huge_payload_len_with_no_payload_is_truncated() {
    assert_eq!(
        decode(&raw(tag::CMD_RESIZE, 0, 0xFFFF_FFF8, &[])),
        Err(DecodeError::Truncated)
    );
    assert_eq!(
        decode(&raw(tag::CMD_RESIZE, 0, 0xFFFF_FFF8, &[0; 16])),
        Err(DecodeError::Truncated)
    );
}

#[test]
fn payload_len_must_be_a_multiple_of_eight() {
    // The payload bytes are all present and the tag is unknown, so only the framing rule can
    // produce BadPayload here.
    for len in [4usize, 12, 20, 1, 3, 7, 9] {
        let buf = raw(UNKNOWN, 0, len as u32, &vec![0; len]);
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
    // The same rule under the Resize tag.
    for len in [4usize, 3] {
        let buf = raw(tag::CMD_RESIZE, 0, len as u32, &vec![0; len]);
        assert_eq!(
            decode(&buf),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn payload_len_is_checked_before_the_payload_is_looked_for() {
    assert_eq!(
        decode(&raw(UNKNOWN, 0, 4, &[])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&raw(UNKNOWN, 0, 0xFFFF_FFFC, &[])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&raw(UNKNOWN, 0, 0xFFFF_FFFF, &[])),
        Err(DecodeError::BadPayload)
    );
}

// --- order of checks ---

#[test]
fn the_tag_is_checked_before_the_flags() {
    assert_eq!(
        decode(&raw(UNKNOWN, 0xFFFF, 0, &[])),
        Err(DecodeError::UnknownTag)
    );
}

#[test]
fn the_first_invalid_message_decides_the_error() {
    // An unknown tag, then three stray bytes.
    let mut buf = raw(UNKNOWN, 0, 0, &[]);
    buf.extend_from_slice(&[1, 0, 0]);
    assert_eq!(decode(&buf), Err(DecodeError::UnknownTag));

    // A Resize with a NaN width, then a truncated message.
    let mut buf = resize(f32::NAN, 400.0, 2.0);
    buf.extend_from_slice(&[1, 0, 0]);
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));

    // A Resize with a NaN width, then an unknown tag.
    let mut buf = resize(f32::NAN, 400.0, 2.0);
    buf.extend_from_slice(&raw(UNKNOWN, 0, 0, &[]));
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));
}

#[test]
fn a_valid_command_followed_by_an_invalid_one_yields_nothing() {
    let valid = resize(800.0, 400.0, 2.0);

    let mut buf = valid.clone();
    buf.extend_from_slice(&resize(f32::NAN, 400.0, 2.0));
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));

    let mut buf = valid.clone();
    buf.extend_from_slice(&raw(UNKNOWN, 0, 0, &[]));
    assert_eq!(decode(&buf), Err(DecodeError::UnknownTag));

    let mut buf = valid.clone();
    buf.extend_from_slice(&[1, 0, 0]);
    assert_eq!(decode(&buf), Err(DecodeError::Truncated));

    let mut buf = valid;
    buf.extend_from_slice(&[0; 8]);
    assert_eq!(decode(&buf), Err(DecodeError::UnknownTag));
}

// --- status codes ---

#[test]
fn a_decode_error_converts_to_its_status() {
    assert_eq!(Status::from(DecodeError::Truncated), Status::Truncated);
    assert_eq!(Status::from(DecodeError::UnknownTag), Status::UnknownTag);
    assert_eq!(Status::from(DecodeError::BadPayload), Status::BadPayload);
}

#[test]
fn status_values_are_the_abi() {
    assert_eq!(Status::Ok as u32, 0);
    assert_eq!(Status::Truncated as u32, 1);
    assert_eq!(Status::UnknownTag as u32, 2);
    assert_eq!(Status::BadPayload as u32, 3);
    assert_eq!(Status::BadEngine as u32, 4);
    assert_eq!(Status::TooLarge as u32, 5);
}

// --- limits ---

#[test]
fn the_longest_input_buffer_is_16_mib() {
    assert_eq!(MAX_INPUT_LEN, 16 * 1024 * 1024);
}
