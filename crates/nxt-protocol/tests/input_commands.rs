//! Pointer, Wheel, SetTheme, Fit, TextMetrics and Invalidate.

mod common;

use common::{message, raw, with_f32, with_flags, with_u32, with_u8, NOT_FINITE_F32};
use nxt_protocol::{
    decode_commands, encode_fit, encode_invalidate, encode_invalidate_text_metrics, encode_pointer,
    encode_set_theme, encode_text_metrics, encode_wheel, modifier, tag, Command, DecodeError,
    Pointer, PointerKind, PointerType, Theme, INVALIDATE_TEXT_METRICS,
};

/// Decodes into a `Vec` so results can be compared.
fn decode(buf: &[u8]) -> Result<Vec<Command<'_>>, DecodeError> {
    decode_commands(buf).map(Iterator::collect)
}

/// Every payload length a fixed-size command must refuse, given the one it accepts.
fn wrong_lengths(right: usize) -> impl Iterator<Item = usize> {
    (0..=right + 16).step_by(8).filter(move |&len| len != right)
}

// ---------------------------------------------------------------------------------------
// Pointer
// ---------------------------------------------------------------------------------------

/// A pointer whose seven fields all differ, so none can stand in for another.
fn a_pointer() -> Pointer {
    Pointer {
        kind: PointerKind::Up,
        pointer_id: 7,
        x: 120.5,
        y: 80.0,
        buttons: 4,
        modifiers: modifier::SHIFT | modifier::META,
        pointer_type: PointerType::Pen,
    }
}

fn pointer(pointer: &Pointer) -> Vec<u8> {
    let mut out = Vec::new();
    encode_pointer(&mut out, pointer);
    out
}

#[test]
fn pointer_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 40] = [
        0x04, 0x00,             // tag
        0x00, 0x00,             // flags
        0x20, 0x00, 0x00, 0x00, // payload_len = 32
        0x03, 0x00, 0x00, 0x00, // kind         = 3, up
        0x07, 0x00, 0x00, 0x00, // pointer_id   = 7
        0x00, 0x00, 0xF1, 0x42, // x            = 120.5
        0x00, 0x00, 0xA0, 0x42, // y            = 80.0
        0x04, 0x00, 0x00, 0x00, // buttons      = 4
        0x09, 0x00, 0x00, 0x00, // modifiers    = shift | meta
        0x02, 0x00, 0x00, 0x00, // pointer_type = 2, pen
        0x00, 0x00, 0x00, 0x00, // reserved
    ];
    assert_eq!(pointer(&a_pointer()), expected);
}

#[test]
fn pointer_round_trips() {
    assert_eq!(
        decode(&pointer(&a_pointer())),
        Ok(vec![Command::Pointer(a_pointer())])
    );
}

#[test]
fn encode_pointer_appends_to_what_is_already_there() {
    let mut buf = vec![0xAA];
    encode_pointer(&mut buf, &a_pointer());
    assert_eq!(buf[0], 0xAA);
    assert_eq!(&buf[1..], &pointer(&a_pointer())[..]);
}

#[test]
fn every_pointer_kind_has_its_number() {
    let kinds = [
        (1, PointerKind::Down),
        (2, PointerKind::Move),
        (3, PointerKind::Up),
        (4, PointerKind::Cancel),
        (5, PointerKind::Leave),
        (6, PointerKind::DoubleClick),
    ];
    for (number, kind) in kinds {
        assert_eq!(kind as u32, number);
        assert_eq!(PointerKind::from_wire(number), Some(kind));
        let buf = pointer(&Pointer {
            kind,
            ..a_pointer()
        });
        assert_eq!(buf[8..12], number.to_le_bytes());
        assert_eq!(
            decode(&buf),
            Ok(vec![Command::Pointer(Pointer {
                kind,
                ..a_pointer()
            })])
        );
    }
}

#[test]
fn a_pointer_kind_that_does_not_exist_is_rejected() {
    for kind in [0u32, 7, 8, 0x0100, 0xFFFF_FFFF] {
        assert_eq!(PointerKind::from_wire(kind), None);
        assert_eq!(
            decode(&with_u32(&pointer(&a_pointer()), 8, kind)),
            Err(DecodeError::BadPayload),
            "kind {kind}"
        );
    }
}

#[test]
fn every_pointer_type_has_its_number() {
    let types = [
        (0, PointerType::Mouse),
        (1, PointerType::Touch),
        (2, PointerType::Pen),
    ];
    for (number, pointer_type) in types {
        assert_eq!(pointer_type as u32, number);
        assert_eq!(PointerType::from_wire(number), Some(pointer_type));
        let value = Pointer {
            pointer_type,
            ..a_pointer()
        };
        let buf = pointer(&value);
        assert_eq!(buf[32..36], number.to_le_bytes());
        assert_eq!(decode(&buf), Ok(vec![Command::Pointer(value)]));
    }
}

#[test]
fn a_pointer_type_that_does_not_exist_is_rejected() {
    for pointer_type in [3u32, 4, 0x0100, 0xFFFF_FFFF] {
        assert_eq!(PointerType::from_wire(pointer_type), None);
        assert_eq!(
            decode(&with_u32(&pointer(&a_pointer()), 32, pointer_type)),
            Err(DecodeError::BadPayload),
            "pointer_type {pointer_type}"
        );
    }
}

#[test]
fn the_modifier_bits_are_shift_control_alt_meta() {
    assert_eq!(modifier::SHIFT, 1);
    assert_eq!(modifier::CONTROL, 2);
    assert_eq!(modifier::ALT, 4);
    assert_eq!(modifier::META, 8);
    assert_eq!(modifier::ALL, 15);
}

#[test]
fn every_combination_of_known_modifiers_is_accepted_on_a_pointer() {
    for modifiers in 0..=15 {
        let value = Pointer {
            modifiers,
            ..a_pointer()
        };
        assert_eq!(decode(&pointer(&value)), Ok(vec![Command::Pointer(value)]));
    }
}

#[test]
fn an_unknown_modifier_bit_on_a_pointer_is_rejected() {
    for modifiers in [16u32, 17, 0x100, 0x8000_0000, 0xFFFF_FFFF] {
        let value = Pointer {
            modifiers,
            ..a_pointer()
        };
        assert_eq!(
            decode(&pointer(&value)),
            Err(DecodeError::BadPayload),
            "modifiers {modifiers:#x}"
        );
    }
}

#[test]
fn any_buttons_value_is_accepted() {
    for buttons in [0u32, 1, 2, 31, 32, 0x8000_0000, 0xFFFF_FFFF] {
        let value = Pointer {
            buttons,
            ..a_pointer()
        };
        assert_eq!(decode(&pointer(&value)), Ok(vec![Command::Pointer(value)]));
    }
}

#[test]
fn any_pointer_id_is_accepted() {
    for pointer_id in [0u32, 1, 0xFFFF_FFFF] {
        let value = Pointer {
            pointer_id,
            ..a_pointer()
        };
        assert_eq!(decode(&pointer(&value)), Ok(vec![Command::Pointer(value)]));
    }
}

/// A captured pointer keeps reporting while it is dragged outside the chart.
#[test]
fn a_pointer_outside_the_chart_is_accepted() {
    let value = Pointer {
        x: -250.5,
        y: 1e9,
        ..a_pointer()
    };
    assert_eq!(decode(&pointer(&value)), Ok(vec![Command::Pointer(value)]));
}

#[test]
fn a_pointer_x_that_is_not_finite_is_rejected() {
    for x in NOT_FINITE_F32 {
        let value = Pointer { x, ..a_pointer() };
        assert_eq!(
            decode(&pointer(&value)),
            Err(DecodeError::BadPayload),
            "{x}"
        );
    }
}

#[test]
fn a_pointer_y_that_is_not_finite_is_rejected() {
    for y in NOT_FINITE_F32 {
        let value = Pointer { y, ..a_pointer() };
        assert_eq!(
            decode(&pointer(&value)),
            Err(DecodeError::BadPayload),
            "{y}"
        );
    }
}

#[test]
fn a_pointer_with_a_non_zero_reserved_field_is_rejected() {
    for reserved in [1u32, 0x0100_0000, 0xFFFF_FFFF] {
        assert_eq!(
            decode(&with_u32(&pointer(&a_pointer()), 36, reserved)),
            Err(DecodeError::BadPayload),
            "reserved {reserved:#x}"
        );
    }
}

#[test]
fn a_pointer_with_non_zero_flags_is_rejected() {
    for flags in [0x0001, 0xFFFF] {
        assert_eq!(
            decode(&with_flags(&pointer(&a_pointer()), flags)),
            Err(DecodeError::BadPayload)
        );
    }
}

#[test]
fn a_pointer_with_the_wrong_payload_size_is_rejected() {
    // Three valid payloads in a row, so a prefix of any length holds sensible values.
    let payload = pointer(&a_pointer())[8..].repeat(3);
    for len in wrong_lengths(32) {
        assert_eq!(
            decode(&message(tag::CMD_POINTER, &payload[..len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Wheel
// ---------------------------------------------------------------------------------------

fn wheel(x: f32, y: f32, dx: f32, dy: f32, modifiers: u32) -> Vec<u8> {
    let mut out = Vec::new();
    encode_wheel(&mut out, x, y, dx, dy, modifiers);
    out
}

fn a_wheel() -> Vec<u8> {
    wheel(120.5, 80.0, 0.5, -120.0, modifier::CONTROL)
}

#[test]
fn wheel_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 32] = [
        0x05, 0x00,             // tag
        0x00, 0x00,             // flags
        0x18, 0x00, 0x00, 0x00, // payload_len = 24
        0x00, 0x00, 0xF1, 0x42, // x         = 120.5
        0x00, 0x00, 0xA0, 0x42, // y         = 80.0
        0x00, 0x00, 0x00, 0x3F, // dx        = 0.5
        0x00, 0x00, 0xF0, 0xC2, // dy        = -120.0
        0x02, 0x00, 0x00, 0x00, // modifiers = control
        0x00, 0x00, 0x00, 0x00, // reserved
    ];
    assert_eq!(a_wheel(), expected);
}

#[test]
fn wheel_round_trips() {
    assert_eq!(
        decode(&a_wheel()),
        Ok(vec![Command::Wheel {
            x: 120.5,
            y: 80.0,
            dx: 0.5,
            dy: -120.0,
            modifiers: modifier::CONTROL,
        }])
    );
}

#[test]
fn encode_wheel_appends_to_what_is_already_there() {
    let mut buf = vec![0xAA];
    encode_wheel(&mut buf, 120.5, 80.0, 0.5, -120.0, modifier::CONTROL);
    assert_eq!(buf[0], 0xAA);
    assert_eq!(&buf[1..], &a_wheel()[..]);
}

#[test]
fn a_wheel_with_no_movement_and_no_modifier_is_accepted() {
    assert_eq!(
        decode(&wheel(0.0, 0.0, 0.0, 0.0, 0)),
        Ok(vec![Command::Wheel {
            x: 0.0,
            y: 0.0,
            dx: 0.0,
            dy: 0.0,
            modifiers: 0,
        }])
    );
}

/// One test per field: offsets 8, 12, 16 and 20 of the message.
fn assert_wheel_field_must_be_finite(name: &str, at: usize) {
    for value in NOT_FINITE_F32 {
        assert_eq!(
            decode(&with_f32(&a_wheel(), at, value)),
            Err(DecodeError::BadPayload),
            "{name} = {value}"
        );
    }
}

#[test]
fn a_wheel_x_that_is_not_finite_is_rejected() {
    assert_wheel_field_must_be_finite("x", 8);
}

#[test]
fn a_wheel_y_that_is_not_finite_is_rejected() {
    assert_wheel_field_must_be_finite("y", 12);
}

#[test]
fn a_wheel_dx_that_is_not_finite_is_rejected() {
    assert_wheel_field_must_be_finite("dx", 16);
}

#[test]
fn a_wheel_dy_that_is_not_finite_is_rejected() {
    assert_wheel_field_must_be_finite("dy", 20);
}

#[test]
fn every_combination_of_known_modifiers_is_accepted_on_a_wheel() {
    for modifiers in 0..=15 {
        assert!(
            decode(&wheel(1.0, 2.0, 3.0, 4.0, modifiers)).is_ok(),
            "modifiers {modifiers}"
        );
    }
}

#[test]
fn an_unknown_modifier_bit_on_a_wheel_is_rejected() {
    for modifiers in [16u32, 18, 0x100, 0x8000_0000, 0xFFFF_FFFF] {
        assert_eq!(
            decode(&wheel(1.0, 2.0, 3.0, 4.0, modifiers)),
            Err(DecodeError::BadPayload),
            "modifiers {modifiers:#x}"
        );
    }
}

#[test]
fn a_wheel_with_a_non_zero_reserved_field_is_rejected() {
    for reserved in [1u32, 0x0100_0000, 0xFFFF_FFFF] {
        assert_eq!(
            decode(&with_u32(&a_wheel(), 28, reserved)),
            Err(DecodeError::BadPayload),
            "reserved {reserved:#x}"
        );
    }
}

#[test]
fn a_wheel_with_non_zero_flags_is_rejected() {
    assert_eq!(
        decode(&with_flags(&a_wheel(), 1)),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn a_wheel_with_the_wrong_payload_size_is_rejected() {
    let payload = a_wheel()[8..].repeat(3);
    for len in wrong_lengths(24) {
        assert_eq!(
            decode(&message(tag::CMD_WHEEL, &payload[..len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// SetTheme
// ---------------------------------------------------------------------------------------

fn set_theme(theme: Theme) -> Vec<u8> {
    let mut out = Vec::new();
    encode_set_theme(&mut out, theme);
    out
}

#[test]
fn set_theme_bytes_match_the_spec() {
    #[rustfmt::skip]
    let light: [u8; 16] = [
        0x06, 0x00,             // tag
        0x00, 0x00,             // flags
        0x08, 0x00, 0x00, 0x00, // payload_len = 8
        0x01, 0x00, 0x00, 0x00, // theme = 1, light
        0x00, 0x00, 0x00, 0x00, // reserved
    ];
    assert_eq!(set_theme(Theme::Light), light);

    let mut dark = light;
    dark[8] = 0;
    assert_eq!(set_theme(Theme::Dark), dark);
}

#[test]
fn set_theme_round_trips() {
    for (number, theme) in [(0, Theme::Dark), (1, Theme::Light)] {
        assert_eq!(theme as u32, number);
        assert_eq!(Theme::from_wire(number), Some(theme));
        assert_eq!(
            decode(&set_theme(theme)),
            Ok(vec![Command::SetTheme { theme }])
        );
    }
}

#[test]
fn encode_set_theme_appends_to_what_is_already_there() {
    let mut buf = vec![0xAA];
    encode_set_theme(&mut buf, Theme::Light);
    assert_eq!(buf[0], 0xAA);
    assert_eq!(&buf[1..], &set_theme(Theme::Light)[..]);
}

#[test]
fn a_theme_that_does_not_exist_is_rejected() {
    for theme in [2u32, 3, 0x0100, 0xFFFF_FFFF] {
        assert_eq!(Theme::from_wire(theme), None);
        assert_eq!(
            decode(&with_u32(&set_theme(Theme::Dark), 8, theme)),
            Err(DecodeError::BadPayload),
            "theme {theme}"
        );
    }
}

#[test]
fn a_set_theme_with_a_non_zero_reserved_field_is_rejected() {
    for theme in [Theme::Dark, Theme::Light] {
        for reserved in [1u32, 0x0100_0000, 0xFFFF_FFFF] {
            assert_eq!(
                decode(&with_u32(&set_theme(theme), 12, reserved)),
                Err(DecodeError::BadPayload),
                "reserved {reserved:#x}"
            );
        }
    }
}

#[test]
fn a_set_theme_with_non_zero_flags_is_rejected() {
    assert_eq!(
        decode(&with_flags(&set_theme(Theme::Light), 1)),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn a_set_theme_with_the_wrong_payload_size_is_rejected() {
    for len in wrong_lengths(8) {
        assert_eq!(
            decode(&message(tag::CMD_SET_THEME, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Fit and Invalidate
// ---------------------------------------------------------------------------------------

#[test]
fn fit_is_a_header_and_nothing_else() {
    let mut buf = Vec::new();
    encode_fit(&mut buf);
    assert_eq!(buf, [0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(decode(&buf), Ok(vec![Command::Fit]));

    let mut buf = vec![0xAA];
    encode_fit(&mut buf);
    assert_eq!(buf, [0xAA, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
}

#[test]
fn invalidate_is_a_header_and_nothing_else() {
    let mut buf = Vec::new();
    encode_invalidate(&mut buf);
    assert_eq!(buf, [0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::Invalidate {
            text_metrics_changed: false
        }])
    );

    let mut buf = vec![0xAA];
    encode_invalidate(&mut buf);
    assert_eq!(buf, [0xAA, 0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
}

#[test]
fn an_invalidate_with_flag_bit_0_says_the_text_metrics_changed() {
    assert_eq!(INVALIDATE_TEXT_METRICS, 1);
    let mut buf = Vec::new();
    encode_invalidate_text_metrics(&mut buf);
    assert_eq!(buf, [0x09, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::Invalidate {
            text_metrics_changed: true
        }])
    );
    assert_eq!(buf, raw(tag::CMD_INVALIDATE, 1, 0, &[]));

    let mut buf = vec![0xAA];
    encode_invalidate_text_metrics(&mut buf);
    assert_eq!(buf, [0xAA, 0x09, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00]);
}

#[test]
fn an_invalidate_with_any_other_flag_bit_is_rejected() {
    for flags in [2u16, 3, 4, 0x0100, 0x8000, 0x8001, 0xFFFF] {
        assert_eq!(
            decode(&raw(tag::CMD_INVALIDATE, flags, 0, &[])),
            Err(DecodeError::BadPayload),
            "flags {flags:#06x}"
        );
    }
    // The flag does not make a payload acceptable.
    assert_eq!(
        decode(&raw(tag::CMD_INVALIDATE, 1, 8, &[0; 8])),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn flag_bit_0_is_rejected_on_every_other_command() {
    assert_eq!(
        decode(&raw(tag::CMD_FIT, INVALIDATE_TEXT_METRICS, 0, &[])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&with_flags(&pointer(&a_pointer()), INVALIDATE_TEXT_METRICS)),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn a_fit_with_a_payload_is_rejected() {
    for len in [8usize, 16] {
        assert_eq!(
            decode(&message(tag::CMD_FIT, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn an_invalidate_with_a_payload_is_rejected() {
    for len in [8usize, 16] {
        assert_eq!(
            decode(&message(tag::CMD_INVALIDATE, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn a_fit_or_an_invalidate_with_non_zero_flags_is_rejected() {
    assert_eq!(
        decode(&raw(tag::CMD_FIT, 1, 0, &[])),
        Err(DecodeError::BadPayload)
    );
    assert_eq!(
        decode(&raw(tag::CMD_INVALIDATE, 0x8000, 0, &[])),
        Err(DecodeError::BadPayload)
    );
}

// ---------------------------------------------------------------------------------------
// TextMetrics
// ---------------------------------------------------------------------------------------

fn text_metrics(font: u32, size: f32, width: f32, text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    encode_text_metrics(&mut out, font, size, width, text);
    out
}

/// Font 3, size 12, width 29.25, "09:30": five bytes of string and three of padding.
fn some_metrics() -> Vec<u8> {
    text_metrics(3, 12.0, 29.25, "09:30")
}

#[test]
fn text_metrics_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 32] = [
        0x08, 0x00,             // tag
        0x00, 0x00,             // flags
        0x18, 0x00, 0x00, 0x00, // payload_len = 16 + 8
        0x03, 0x00, 0x00, 0x00, // font     = 3
        0x00, 0x00, 0x40, 0x41, // size     = 12.0
        0x00, 0x00, 0xEA, 0x41, // width    = 29.25
        0x05, 0x00, 0x00, 0x00, // byte_len = 5
        0x30, 0x39, 0x3A, 0x33, // "09:3
        0x30, 0x00, 0x00, 0x00, //  0", then three bytes of padding
    ];
    assert_eq!(some_metrics(), expected);
}

#[test]
fn text_metrics_round_trips() {
    assert_eq!(
        decode(&some_metrics()),
        Ok(vec![Command::TextMetrics {
            font: 3,
            size: 12.0,
            width: 29.25,
            text: "09:30",
        }])
    );
}

#[test]
fn encode_text_metrics_appends_to_what_is_already_there() {
    let mut buf = vec![0xAA];
    encode_text_metrics(&mut buf, 3, 12.0, 29.25, "09:30");
    assert_eq!(buf[0], 0xAA);
    assert_eq!(&buf[1..], &some_metrics()[..]);
}

#[test]
fn a_string_of_every_length_is_padded_to_a_multiple_of_eight() {
    let text = "abcdefghijklmnopq";
    for len in 0..=text.len() {
        let text = &text[..len];
        let buf = text_metrics(0, 11.0, 1.0, text);
        let padded = len.div_ceil(8) * 8;
        assert_eq!(buf.len(), 8 + 16 + padded, "length {len}");
        assert_eq!(buf[4..8], ((16 + padded) as u32).to_le_bytes());
        assert_eq!(buf[20..24], (len as u32).to_le_bytes());
        assert_eq!(&buf[24..24 + len], text.as_bytes());
        assert!(buf[24 + len..].iter().all(|&byte| byte == 0));
        assert_eq!(
            decode(&buf),
            Ok(vec![Command::TextMetrics {
                font: 0,
                size: 11.0,
                width: 1.0,
                text,
            }]),
            "length {len}"
        );
    }
}

#[test]
fn a_string_whose_length_is_a_multiple_of_eight_has_no_padding_and_no_terminator() {
    #[rustfmt::skip]
    let expected: [u8; 32] = [
        0x08, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, // tag, flags, payload_len = 16 + 8
        0x00, 0x00, 0x00, 0x00,                         // font     = 0
        0x00, 0x00, 0x30, 0x41,                         // size     = 11.0
        0x00, 0x00, 0x52, 0x42,                         // width    = 52.5
        0x08, 0x00, 0x00, 0x00,                         // byte_len = 8
        0x34, 0x36, 0x39, 0x32, 0x35, 0x2E, 0x36, 0x35, // "46925.65"
    ];
    assert_eq!(text_metrics(0, 11.0, 52.5, "46925.65"), expected);
}

#[test]
fn text_is_utf_8_and_byte_len_counts_bytes() {
    let text = "é€日🙂";
    assert_eq!(text.len(), 2 + 3 + 3 + 4);
    let buf = text_metrics(0, 11.0, 40.0, text);
    assert_eq!(buf[20..24], 12u32.to_le_bytes());
    assert_eq!(buf.len(), 8 + 16 + 16);
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::TextMetrics {
            font: 0,
            size: 11.0,
            width: 40.0,
            text,
        }])
    );
}

#[test]
fn an_empty_string_a_zero_size_and_a_zero_width_are_accepted() {
    let buf = text_metrics(0xFFFF_FFFF, 0.0, 0.0, "");
    assert_eq!(buf.len(), 24);
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::TextMetrics {
            font: 0xFFFF_FFFF,
            size: 0.0,
            width: 0.0,
            text: "",
        }])
    );
}

/// A zero byte is a character like any other; only the bytes after `byte_len` are padding.
#[test]
fn a_string_may_contain_a_zero_byte() {
    let buf = text_metrics(0, 11.0, 1.0, "a\0b");
    assert_eq!(
        decode(&buf),
        Ok(vec![Command::TextMetrics {
            font: 0,
            size: 11.0,
            width: 1.0,
            text: "a\0b",
        }])
    );
}

#[test]
fn a_text_metrics_size_that_is_negative_or_not_finite_is_rejected() {
    for size in [-1.0, -0.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            decode(&text_metrics(3, size, 29.25, "09:30")),
            Err(DecodeError::BadPayload),
            "size {size}"
        );
    }
}

#[test]
fn a_text_metrics_width_that_is_negative_or_not_finite_is_rejected() {
    for width in [-1.0, -0.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            decode(&text_metrics(3, 12.0, width, "09:30")),
            Err(DecodeError::BadPayload),
            "width {width}"
        );
    }
}

#[test]
fn a_byte_len_that_disagrees_with_the_padded_length_is_rejected() {
    // "09:30" is 5 bytes in a padded field of 8. Any byte_len from 1 to 8 would fit that
    // field, but then the padding or the string is not what was sent; only those that need
    // another field size are refused here, the others by the padding and UTF-8 rules.
    for byte_len in [0u32, 9, 16, 17, 0xFFFF_FFF9, 0xFFFF_FFFF] {
        assert_eq!(
            decode(&with_u32(&some_metrics(), 20, byte_len)),
            Err(DecodeError::BadPayload),
            "byte_len {byte_len:#x}"
        );
    }
    // An empty string with a field of 8 bytes after it.
    let mut buf = text_metrics(0, 11.0, 1.0, "");
    buf.extend_from_slice(&[0; 8]);
    buf[4] = 24;
    assert_eq!(decode(&buf), Err(DecodeError::BadPayload));
}

#[test]
fn a_byte_len_shorter_than_the_string_leaves_non_zero_padding_and_is_rejected() {
    // byte_len 4 of "09:30": the fifth byte, '0', would be padding.
    assert_eq!(
        decode(&with_u32(&some_metrics(), 20, 4)),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn a_byte_len_longer_than_the_string_is_accepted_as_a_string_with_zero_bytes() {
    // byte_len 6 of "09:30" and its padding: the string is "09:30\0". The bytes say so, and
    // nothing in them is inconsistent.
    assert_eq!(
        decode(&with_u32(&some_metrics(), 20, 6)),
        Ok(vec![Command::TextMetrics {
            font: 3,
            size: 12.0,
            width: 29.25,
            text: "09:30\0",
        }])
    );
}

#[test]
fn each_padding_byte_must_be_zero() {
    // The string ends at byte 29 of the message; bytes 29, 30 and 31 are padding.
    for at in [29usize, 30, 31] {
        for value in [1u8, 0x20, 0xFF] {
            assert_eq!(
                decode(&with_u8(&some_metrics(), at, value)),
                Err(DecodeError::BadPayload),
                "byte {at} = {value:#x}"
            );
        }
    }
}

#[test]
fn a_string_that_is_not_utf_8_is_rejected() {
    let invalid: [&[u8]; 6] = [
        &[0xFF],                   // never valid
        &[0xC3],                   // a first byte with nothing after it
        &[0x80],                   // a continuation byte on its own
        &[0xC0, 0xAF],             // an overlong '/'
        &[0xED, 0xA0, 0x80],       // a surrogate
        &[0xF4, 0x90, 0x80, 0x80], // beyond U+10FFFF
    ];
    for bytes in invalid {
        let mut payload = Vec::new();
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&11.0f32.to_le_bytes());
        payload.extend_from_slice(&1.0f32.to_le_bytes());
        payload.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        payload.extend_from_slice(bytes);
        payload.resize(24, 0);
        assert_eq!(
            decode(&message(tag::CMD_TEXT_METRICS, &payload)),
            Err(DecodeError::BadPayload),
            "{bytes:02x?}"
        );
    }
}

#[test]
fn a_text_metrics_shorter_than_its_fixed_fields_is_rejected() {
    for len in [0usize, 8] {
        assert_eq!(
            decode(&message(tag::CMD_TEXT_METRICS, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn a_text_metrics_with_non_zero_flags_is_rejected() {
    assert_eq!(
        decode(&with_flags(&some_metrics(), 1)),
        Err(DecodeError::BadPayload)
    );
}

// ---------------------------------------------------------------------------------------
// several commands
// ---------------------------------------------------------------------------------------

#[test]
fn every_command_decodes_in_buffer_order() {
    let mut buf = Vec::new();
    encode_set_theme(&mut buf, Theme::Light);
    encode_pointer(&mut buf, &a_pointer());
    encode_wheel(&mut buf, 1.0, 2.0, 3.0, 4.0, 0);
    encode_text_metrics(&mut buf, 0, 11.0, 29.25, "09:30");
    encode_fit(&mut buf);
    encode_invalidate(&mut buf);
    encode_invalidate_text_metrics(&mut buf);
    encode_text_metrics(&mut buf, 1, 12.0, 52.5, "46925.65");
    assert_eq!(
        decode(&buf),
        Ok(vec![
            Command::SetTheme {
                theme: Theme::Light
            },
            Command::Pointer(a_pointer()),
            Command::Wheel {
                x: 1.0,
                y: 2.0,
                dx: 3.0,
                dy: 4.0,
                modifiers: 0,
            },
            Command::TextMetrics {
                font: 0,
                size: 11.0,
                width: 29.25,
                text: "09:30",
            },
            Command::Fit,
            Command::Invalidate {
                text_metrics_changed: false
            },
            Command::Invalidate {
                text_metrics_changed: true
            },
            Command::TextMetrics {
                font: 1,
                size: 12.0,
                width: 52.5,
                text: "46925.65",
            },
        ])
    );
}

#[test]
fn one_malformed_command_among_valid_ones_rejects_the_buffer() {
    let mut buf = Vec::new();
    encode_set_theme(&mut buf, Theme::Light);
    encode_fit(&mut buf);
    let wheel_at = buf.len();
    encode_wheel(&mut buf, 1.0, 2.0, 3.0, 4.0, 0);
    encode_invalidate(&mut buf);
    assert_eq!(decode(&buf).map(|commands| commands.len()), Ok(4));

    let bad = with_f32(&buf, wheel_at + 16, f32::NAN);
    assert_eq!(decode(&bad), Err(DecodeError::BadPayload));
}

#[test]
fn names_are_lower_case_words() {
    assert_eq!(PointerKind::DoubleClick.name(), "double-click");
    assert_eq!(PointerKind::Down.name(), "down");
    assert_eq!(PointerType::Touch.name(), "touch");
    assert_eq!(Theme::Dark.name(), "dark");
    assert_eq!(Theme::Light.name(), "light");
}
