//! Lines, Layer, Text, ClipSet and ClipClear. RectBatch and the framing rules are in
//! `display_list.rs`.

mod common;

use common::{message, raw, with_flags, with_u32, with_u8};
use nxt_protocol::{
    decode_display_list, tag, Align, Baseline, Dash, DecodeError, DisplayList, DrawOp, TextStyle,
    LAYER_COUNT,
};

/// The bytes of a list built by `build`.
fn list(build: impl FnOnce(&mut DisplayList)) -> Vec<u8> {
    let mut list = DisplayList::new();
    build(&mut list);
    list.as_bytes().to_vec()
}

/// Every payload length a fixed-size operation must refuse, given the one it accepts.
fn wrong_lengths(right: usize) -> impl Iterator<Item = usize> {
    (0..=right + 16).step_by(8).filter(move |&len| len != right)
}

// ---------------------------------------------------------------------------------------
// Lines
// ---------------------------------------------------------------------------------------

fn two_lines() -> Vec<u8> {
    list(|l| {
        l.lines(
            0x3341_55FF,
            2.0,
            Dash::Dotted,
            &[[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]],
        )
    })
}

#[test]
fn lines_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 56] = [
        0x02, 0x01,             // tag
        0x00, 0x00,             // flags
        0x30, 0x00, 0x00, 0x00, // payload_len = 16 + 2 × 16 = 48
        0xFF, 0x55, 0x41, 0x33, // rgba 0x334155FF: AA, BB, GG, RR
        0x02, 0x00, 0x00, 0x00, // count = 2
        0x00, 0x00, 0x00, 0x40, // width = 2.0
        0x02, 0x00, 0x00, 0x00, // dash  = 2, dotted
        0x00, 0x00, 0x80, 0x3F, // x1 = 1.0
        0x00, 0x00, 0x00, 0x40, // y1 = 2.0
        0x00, 0x00, 0x40, 0x40, // x2 = 3.0
        0x00, 0x00, 0x80, 0x40, // y2 = 4.0
        0x00, 0x00, 0xA0, 0x40, // x1 = 5.0
        0x00, 0x00, 0xC0, 0x40, // y1 = 6.0
        0x00, 0x00, 0xE0, 0x40, // x2 = 7.0
        0x00, 0x00, 0x00, 0x41, // y2 = 8.0
    ];
    assert_eq!(two_lines(), expected);
}

#[test]
fn lines_round_trip() {
    assert_eq!(
        decode_display_list(&two_lines()),
        Ok(vec![DrawOp::Lines {
            rgba: 0x3341_55FF,
            width: 2.0,
            dash: Dash::Dotted,
            lines: vec![[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]],
        }])
    );
}

#[test]
fn no_lines_is_a_valid_lines() {
    let buf = list(|l| l.lines(0xAABB_CCDD, 1.0, Dash::Solid, &[]));
    #[rustfmt::skip]
    let expected: [u8; 24] = [
        0x02, 0x01, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00,
        0xDD, 0xCC, 0xBB, 0xAA, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x80, 0x3F, 0x00, 0x00, 0x00, 0x00,
    ];
    assert_eq!(buf, expected);
    assert_eq!(
        decode_display_list(&buf),
        Ok(vec![DrawOp::Lines {
            rgba: 0xAABB_CCDD,
            width: 1.0,
            dash: Dash::Solid,
            lines: vec![],
        }])
    );
}

#[test]
fn every_dash_has_its_number() {
    let dashes = [(0, Dash::Solid), (1, Dash::Dashed), (2, Dash::Dotted)];
    for (number, dash) in dashes {
        assert_eq!(dash as u32, number);
        assert_eq!(Dash::from_wire(number), Some(dash));
        let buf = list(|l| l.lines(1, 1.0, dash, &[[1.0, 2.0, 3.0, 4.0]]));
        assert_eq!(buf[20..24], number.to_le_bytes());
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::Lines {
                rgba: 1,
                width: 1.0,
                dash,
                lines: vec![[1.0, 2.0, 3.0, 4.0]],
            }])
        );
    }
}

#[test]
fn a_dash_that_does_not_exist_is_rejected() {
    for dash in [3u32, 4, 0x0100, 0xFFFF_FFFF] {
        assert_eq!(Dash::from_wire(dash), None);
        assert_eq!(
            decode_display_list(&with_u32(&two_lines(), 20, dash)),
            Err(DecodeError::BadPayload),
            "dash {dash}"
        );
    }
}

/// The width and the coordinates are the core's business; the decoder returns them as they
/// are, as it does for rectangles.
#[test]
fn the_width_and_the_coordinates_of_lines_are_not_checked() {
    let buf = list(|l| {
        l.lines(
            1,
            f32::NEG_INFINITY,
            Dash::Solid,
            &[[f32::INFINITY, -1.0, 0.0, f32::MAX]],
        )
    });
    assert_eq!(
        decode_display_list(&buf),
        Ok(vec![DrawOp::Lines {
            rgba: 1,
            width: f32::NEG_INFINITY,
            dash: Dash::Solid,
            lines: vec![[f32::INFINITY, -1.0, 0.0, f32::MAX]],
        }])
    );
}

#[test]
fn a_lines_shorter_than_its_fixed_fields_is_rejected() {
    for len in [0usize, 8] {
        assert_eq!(
            decode_display_list(&message(tag::DRAW_LINES, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn a_line_count_that_disagrees_with_the_length_is_rejected() {
    let cases: [(u32, usize); 7] = [
        // (count as written, lines actually present)
        (1, 0),
        (0, 1),
        (2, 1),
        (1, 2),
        // 0x1000_0000 × 16 is 2^32: arithmetic that wraps at 32 bits would see 16 + 0.
        (0x1000_0000, 0),
        (0x1000_0001, 1),
        (0xFFFF_FFFF, 0),
    ];
    let lines = [[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]];
    for (count, present) in cases {
        let buf = list(|l| l.lines(1, 1.0, Dash::Solid, &lines[..present]));
        assert_eq!(
            decode_display_list(&with_u32(&buf, 12, count)),
            Err(DecodeError::BadPayload),
            "count {count:#x} with {present} lines"
        );
    }
}

#[test]
fn a_lines_payload_that_is_not_a_whole_number_of_lines_is_rejected() {
    // 24 bytes are the 16-byte head and half a line.
    for count in [0u32, 1] {
        let mut payload = Vec::new();
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&count.to_le_bytes());
        payload.extend_from_slice(&1.0f32.to_le_bytes());
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&[0; 8]);
        assert_eq!(
            decode_display_list(&message(tag::DRAW_LINES, &payload)),
            Err(DecodeError::BadPayload),
            "payload_len 24 with count {count}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Layer
// ---------------------------------------------------------------------------------------

#[test]
fn layer_bytes_match_the_spec() {
    #[rustfmt::skip]
    let repaint_layer_0: [u8; 16] = [
        0x03, 0x01,             // tag
        0x00, 0x00,             // flags of the header
        0x08, 0x00, 0x00, 0x00, // payload_len = 8
        0x00, 0x00, 0x00, 0x00, // layer = 0
        0x01, 0x00, 0x00, 0x00, // flags = 1: clear and repaint
    ];
    assert_eq!(list(|l| l.layer(0, true)), repaint_layer_0);

    #[rustfmt::skip]
    let keep_layer_1: [u8; 16] = [
        0x03, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
        0x01, 0x00, 0x00, 0x00, // layer = 1
        0x00, 0x00, 0x00, 0x00, // flags = 0: keep the previous picture
    ];
    assert_eq!(list(|l| l.layer(1, false)), keep_layer_1);
}

#[test]
fn layer_round_trips() {
    for layer in [0u32, 1, 2] {
        for repaint in [false, true] {
            assert_eq!(
                decode_display_list(&list(|l| l.layer(layer, repaint))),
                Ok(vec![DrawOp::Layer { layer, repaint }]),
                "layer {layer}, repaint {repaint}"
            );
        }
    }
}

#[test]
fn a_layer_that_this_version_does_not_have_is_rejected() {
    for layer in [LAYER_COUNT, 4, 5, 0x8000_0000, 0xFFFF_FFFF] {
        assert_eq!(
            decode_display_list(&list(|l| l.layer(layer, true))),
            Err(DecodeError::BadPayload),
            "layer {layer}"
        );
    }
}

#[test]
fn a_layer_with_an_unknown_flag_bit_is_rejected() {
    for flags in [2u32, 3, 0x0100, 0x8000_0000, 0xFFFF_FFFF, 0xFFFF_FFFE] {
        assert_eq!(
            decode_display_list(&with_u32(&list(|l| l.layer(0, true)), 12, flags)),
            Err(DecodeError::BadPayload),
            "flags {flags:#x}"
        );
    }
}

#[test]
fn a_layer_with_the_wrong_payload_size_is_rejected() {
    for len in wrong_lengths(8) {
        assert_eq!(
            decode_display_list(&message(tag::DRAW_LAYER, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

/// The reference decoder checks each message on its own. Whether the layers of a frame come
/// once each and in order is for the scene's tests.
#[test]
fn the_order_of_layers_is_not_checked() {
    let buf = list(|l| {
        l.rect_batch(1, &[]);
        l.layer(1, false);
        l.clip_clear();
        l.layer(0, true);
        l.layer(0, true);
    });
    assert_eq!(decode_display_list(&buf).map(|ops| ops.len()), Ok(5));
}

// ---------------------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------------------

/// A style whose fields all differ, so none can stand in for another.
fn a_style() -> TextStyle {
    TextStyle {
        rgba: 0xE2E8_F0FF,
        font: 7,
        size: 11.0,
        align: Align::Right,
        baseline: Baseline::Bottom,
    }
}

/// "09:30" at (792, 123.5): five bytes of string and three of padding.
fn a_text() -> Vec<u8> {
    list(|l| l.text(a_style(), 792.0, 123.5, "09:30"))
}

#[test]
fn text_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 40] = [
        0x04, 0x01,             // tag
        0x00, 0x00,             // flags
        0x20, 0x00, 0x00, 0x00, // payload_len = 24 + 8
        0xFF, 0xF0, 0xE8, 0xE2, // rgba 0xE2E8F0FF: AA, BB, GG, RR
        0x07,                   // font     = 7
        0x02,                   // align    = 2, right
        0x03,                   // baseline = 3, bottom
        0x00,                   // reserved
        0x00, 0x00, 0x46, 0x44, // x        = 792.0
        0x00, 0x00, 0xF7, 0x42, // y        = 123.5
        0x00, 0x00, 0x30, 0x41, // size     = 11.0
        0x05, 0x00, 0x00, 0x00, // byte_len = 5
        0x30, 0x39, 0x3A, 0x33, // "09:3
        0x30, 0x00, 0x00, 0x00, //  0", then three bytes of padding
    ];
    assert_eq!(a_text(), expected);
}

#[test]
fn text_round_trips() {
    assert_eq!(
        decode_display_list(&a_text()),
        Ok(vec![DrawOp::Text {
            style: a_style(),
            x: 792.0,
            y: 123.5,
            text: "09:30".to_owned(),
        }])
    );
}

#[test]
fn a_text_of_every_length_is_padded_to_a_multiple_of_eight() {
    let all = "abcdefghijklmnopq";
    for len in 0..=all.len() {
        let text = &all[..len];
        let buf = list(|l| l.text(a_style(), 1.0, 2.0, text));
        let padded = len.div_ceil(8) * 8;
        assert_eq!(buf.len(), 8 + 24 + padded, "length {len}");
        assert_eq!(buf[4..8], ((24 + padded) as u32).to_le_bytes());
        assert_eq!(buf[28..32], (len as u32).to_le_bytes());
        assert_eq!(&buf[32..32 + len], text.as_bytes());
        assert!(buf[32 + len..].iter().all(|&byte| byte == 0));
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::Text {
                style: a_style(),
                x: 1.0,
                y: 2.0,
                text: text.to_owned(),
            }]),
            "length {len}"
        );
    }
}

#[test]
fn a_text_is_utf_8_and_byte_len_counts_bytes() {
    let text = "é€日🙂";
    let buf = list(|l| l.text(a_style(), 1.0, 2.0, text));
    assert_eq!(buf[28..32], 12u32.to_le_bytes());
    assert_eq!(buf.len(), 8 + 24 + 16);
    assert_eq!(
        decode_display_list(&buf),
        Ok(vec![DrawOp::Text {
            style: a_style(),
            x: 1.0,
            y: 2.0,
            text: text.to_owned(),
        }])
    );
}

#[test]
fn every_align_has_its_number() {
    let aligns = [(0, Align::Left), (1, Align::Center), (2, Align::Right)];
    for (number, align) in aligns {
        assert_eq!(align as u32, number);
        assert_eq!(Align::from_wire(number), Some(align));
        let style = TextStyle { align, ..a_style() };
        let buf = list(|l| l.text(style, 1.0, 2.0, "x"));
        assert_eq!(u32::from(buf[13]), number);
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::Text {
                style,
                x: 1.0,
                y: 2.0,
                text: "x".to_owned(),
            }])
        );
    }
}

#[test]
fn every_baseline_has_its_number() {
    let baselines = [
        (0, Baseline::Alphabetic),
        (1, Baseline::Middle),
        (2, Baseline::Top),
        (3, Baseline::Bottom),
    ];
    for (number, baseline) in baselines {
        assert_eq!(baseline as u32, number);
        assert_eq!(Baseline::from_wire(number), Some(baseline));
        let style = TextStyle {
            baseline,
            ..a_style()
        };
        let buf = list(|l| l.text(style, 1.0, 2.0, "x"));
        assert_eq!(u32::from(buf[14]), number);
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::Text {
                style,
                x: 1.0,
                y: 2.0,
                text: "x".to_owned(),
            }])
        );
    }
}

#[test]
fn every_font_role_is_accepted() {
    for font in [0u8, 1, 255] {
        let style = TextStyle { font, ..a_style() };
        let buf = list(|l| l.text(style, 1.0, 2.0, "x"));
        assert_eq!(buf[12], font);
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::Text {
                style,
                x: 1.0,
                y: 2.0,
                text: "x".to_owned(),
            }])
        );
    }
}

#[test]
fn an_align_that_does_not_exist_is_rejected() {
    for align in [3u8, 4, 0x80, 0xFF] {
        assert_eq!(
            decode_display_list(&with_u8(&a_text(), 13, align)),
            Err(DecodeError::BadPayload),
            "align {align}"
        );
    }
}

#[test]
fn a_baseline_that_does_not_exist_is_rejected() {
    for baseline in [4u8, 5, 0x80, 0xFF] {
        assert_eq!(
            decode_display_list(&with_u8(&a_text(), 14, baseline)),
            Err(DecodeError::BadPayload),
            "baseline {baseline}"
        );
    }
}

#[test]
fn a_text_with_a_non_zero_reserved_byte_is_rejected() {
    for reserved in [1u8, 0x80, 0xFF] {
        assert_eq!(
            decode_display_list(&with_u8(&a_text(), 15, reserved)),
            Err(DecodeError::BadPayload),
            "reserved {reserved}"
        );
    }
}

#[test]
fn a_text_byte_len_that_disagrees_with_the_padded_length_is_rejected() {
    for byte_len in [0u32, 9, 16, 17, 0xFFFF_FFF9, 0xFFFF_FFFF] {
        assert_eq!(
            decode_display_list(&with_u32(&a_text(), 28, byte_len)),
            Err(DecodeError::BadPayload),
            "byte_len {byte_len:#x}"
        );
    }
    // Rounding a byte_len close to 2^32 up in 32 bits would give 0, which is what an empty
    // string takes.
    let empty = list(|l| l.text(a_style(), 1.0, 2.0, ""));
    assert!(decode_display_list(&empty).is_ok());
    for byte_len in [0xFFFF_FFF9u32, 0xFFFF_FFFF] {
        assert_eq!(
            decode_display_list(&with_u32(&empty, 28, byte_len)),
            Err(DecodeError::BadPayload),
            "byte_len {byte_len:#x} with no string"
        );
    }
}

#[test]
fn each_padding_byte_of_a_text_must_be_zero() {
    // The string ends at byte 37 of the message; bytes 37, 38 and 39 are padding.
    for at in [37usize, 38, 39] {
        for value in [1u8, 0x20, 0xFF] {
            assert_eq!(
                decode_display_list(&with_u8(&a_text(), at, value)),
                Err(DecodeError::BadPayload),
                "byte {at} = {value:#x}"
            );
        }
    }
    // A byte_len one short of the string turns its last character into padding.
    assert_eq!(
        decode_display_list(&with_u32(&a_text(), 28, 4)),
        Err(DecodeError::BadPayload)
    );
}

#[test]
fn a_text_that_is_not_utf_8_is_rejected() {
    let invalid: [&[u8]; 4] = [&[0xFF], &[0xC3], &[0x80], &[0xED, 0xA0, 0x80]];
    for bytes in invalid {
        let mut buf = list(|l| l.text(a_style(), 1.0, 2.0, "12345678"));
        buf[28..32].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        buf[32..].fill(0);
        buf[32..32 + bytes.len()].copy_from_slice(bytes);
        assert_eq!(
            decode_display_list(&buf),
            Err(DecodeError::BadPayload),
            "{bytes:02x?}"
        );
    }
}

#[test]
fn a_text_shorter_than_its_fixed_fields_is_rejected() {
    for len in [0usize, 8, 16] {
        assert_eq!(
            decode_display_list(&message(tag::DRAW_TEXT, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn the_place_the_size_and_the_color_of_a_text_are_not_checked() {
    let style = TextStyle {
        rgba: 0,
        size: f32::NAN,
        ..a_style()
    };
    let buf = list(|l| l.text(style, f32::INFINITY, -1.0, "x"));
    let ops = decode_display_list(&buf).unwrap();
    let [DrawOp::Text { style, x, y, text }] = &ops[..] else {
        panic!("not one Text: {ops:?}");
    };
    assert!(style.size.is_nan());
    assert_eq!((*x, *y, text.as_str()), (f32::INFINITY, -1.0, "x"));
}

// ---------------------------------------------------------------------------------------
// ClipSet and ClipClear
// ---------------------------------------------------------------------------------------

#[test]
fn clip_set_bytes_match_the_spec() {
    #[rustfmt::skip]
    let expected: [u8; 24] = [
        0x05, 0x01,             // tag
        0x00, 0x00,             // flags
        0x10, 0x00, 0x00, 0x00, // payload_len = 16
        0x00, 0x00, 0x80, 0x3F, // x      = 1.0
        0x00, 0x00, 0x00, 0x40, // y      = 2.0
        0x00, 0x00, 0x39, 0x44, // width  = 740.0
        0x00, 0x00, 0xBA, 0x43, // height = 372.0
    ];
    assert_eq!(list(|l| l.clip_set(1.0, 2.0, 740.0, 372.0)), expected);
}

#[test]
fn clip_set_round_trips() {
    assert_eq!(
        decode_display_list(&list(|l| l.clip_set(1.0, 2.0, 740.0, 372.0))),
        Ok(vec![DrawOp::ClipSet {
            x: 1.0,
            y: 2.0,
            width: 740.0,
            height: 372.0,
        }])
    );
}

#[test]
fn a_clip_set_with_the_wrong_payload_size_is_rejected() {
    for len in wrong_lengths(16) {
        assert_eq!(
            decode_display_list(&message(tag::DRAW_CLIP_SET, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

#[test]
fn clip_clear_is_a_header_and_nothing_else() {
    let buf = list(|l| l.clip_clear());
    assert_eq!(buf, [0x06, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(decode_display_list(&buf), Ok(vec![DrawOp::ClipClear]));
}

#[test]
fn a_clip_clear_with_a_payload_is_rejected() {
    for len in [8usize, 16] {
        assert_eq!(
            decode_display_list(&message(tag::DRAW_CLIP_CLEAR, &vec![0; len])),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// a whole frame
// ---------------------------------------------------------------------------------------

/// A frame with every operation, as the scene will build one.
fn a_frame() -> Vec<u8> {
    list(|l| {
        l.layer(0, true);
        l.rect_batch(0x0F17_2AFF, &[[0.0, 0.0, 800.0, 400.0]]);
        l.clip_set(0.0, 0.0, 740.0, 372.0);
        l.lines(0x3341_5580, 1.0, Dash::Dashed, &[[0.0, 10.5, 740.0, 10.5]]);
        l.clip_clear();
        l.text(a_style(), 792.0, 123.5, "46925.65");
        l.layer(1, false);
    })
}

#[test]
fn every_operation_decodes_in_buffer_order() {
    assert_eq!(
        decode_display_list(&a_frame()),
        Ok(vec![
            DrawOp::Layer {
                layer: 0,
                repaint: true
            },
            DrawOp::RectBatch {
                rgba: 0x0F17_2AFF,
                rects: vec![[0.0, 0.0, 800.0, 400.0]],
            },
            DrawOp::ClipSet {
                x: 0.0,
                y: 0.0,
                width: 740.0,
                height: 372.0,
            },
            DrawOp::Lines {
                rgba: 0x3341_5580,
                width: 1.0,
                dash: Dash::Dashed,
                lines: vec![[0.0, 10.5, 740.0, 10.5]],
            },
            DrawOp::ClipClear,
            DrawOp::Text {
                style: a_style(),
                x: 792.0,
                y: 123.5,
                text: "46925.65".to_owned(),
            },
            DrawOp::Layer {
                layer: 1,
                repaint: false
            },
        ])
    );
}

#[test]
fn every_message_of_a_frame_starts_at_a_multiple_of_eight() {
    let buf = a_frame();
    let mut at = 0;
    let mut messages = 0;
    while at < buf.len() {
        assert_eq!(at % 8, 0);
        let payload_len = u32::from_le_bytes([buf[at + 4], buf[at + 5], buf[at + 6], buf[at + 7]]);
        assert_eq!(payload_len % 8, 0);
        at += 8 + payload_len as usize;
        messages += 1;
    }
    assert_eq!(at, buf.len());
    assert_eq!(messages, 7);
}

#[test]
fn clear_empties_a_list_of_any_operations() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.text(a_style(), 1.0, 2.0, "x");
    list.lines(1, 1.0, Dash::Solid, &[[1.0, 2.0, 3.0, 4.0]]);
    list.clip_set(1.0, 2.0, 3.0, 4.0);
    list.clip_clear();
    list.clear();
    assert!(list.as_bytes().is_empty());
    list.clip_clear();
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::ClipClear])
    );
}

#[test]
fn flags_on_any_draw_operation_are_ignored() {
    let ops: [Vec<u8>; 5] = [
        two_lines(),
        list(|l| l.layer(1, true)),
        a_text(),
        list(|l| l.clip_set(1.0, 2.0, 3.0, 4.0)),
        list(|l| l.clip_clear()),
    ];
    for op in ops {
        let expected = decode_display_list(&op);
        assert!(expected.is_ok());
        for flags in [0x0001u16, 0x0100, 0xFFFF] {
            assert_eq!(decode_display_list(&with_flags(&op, flags)), expected);
        }
    }
}

#[test]
fn an_invalid_operation_after_valid_ones_yields_nothing() {
    let mut buf = a_frame();
    buf.extend_from_slice(&message(tag::DRAW_CLIP_CLEAR, &[0; 8]));
    assert_eq!(decode_display_list(&buf), Err(DecodeError::BadPayload));

    let mut buf = a_frame();
    buf.extend_from_slice(&raw(tag::DRAW_LAYER, 0, 8, &[0; 4]));
    assert_eq!(decode_display_list(&buf), Err(DecodeError::Truncated));
}

#[test]
fn names_are_lower_case_words() {
    assert_eq!(Dash::Solid.name(), "solid");
    assert_eq!(Dash::Dashed.name(), "dashed");
    assert_eq!(Dash::Dotted.name(), "dotted");
    assert_eq!(Align::Left.name(), "left");
    assert_eq!(Align::Center.name(), "center");
    assert_eq!(Align::Right.name(), "right");
    assert_eq!(Baseline::Alphabetic.name(), "alphabetic");
    assert_eq!(Baseline::Middle.name(), "middle");
    assert_eq!(Baseline::Top.name(), "top");
    assert_eq!(Baseline::Bottom.name(), "bottom");
}
