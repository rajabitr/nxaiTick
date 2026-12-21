mod common;

use common::raw;
use nxt_protocol::{decode_display_list, tag, DecodeError, DisplayList, DrawOp};

/// A tag in the draw range that no version defines.
const UNKNOWN: u16 = 0x01FF;

/// A RectBatch payload with `count` written as given and `rects` zeroed rectangles after it.
fn batch_payload(rgba: u32, count: u32, rects: usize) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&rgba.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.resize(8 + 16 * rects, 0);
    out
}

fn batch(rgba: u32, rects: &[[f32; 4]]) -> Vec<u8> {
    let mut list = DisplayList::new();
    list.rect_batch(rgba, rects);
    list.as_bytes().to_vec()
}

// --- RectBatch: layout and round trip ---

#[test]
fn rect_batch_bytes_match_the_spec() {
    // The same example as in docs/reference/protocol.md.
    let mut list = DisplayList::new();
    list.rect_batch(0x1122_3344, &[[1.0, 2.0, 3.0, 4.0]]);
    #[rustfmt::skip]
    let expected: [u8; 32] = [
        0x01, 0x01,             // tag
        0x00, 0x00,             // flags
        0x18, 0x00, 0x00, 0x00, // payload_len = 24
        0x44, 0x33, 0x22, 0x11, // rgba 0x11223344: AA, BB, GG, RR
        0x01, 0x00, 0x00, 0x00, // count = 1
        0x00, 0x00, 0x80, 0x3F, // x      = 1.0
        0x00, 0x00, 0x00, 0x40, // y      = 2.0
        0x00, 0x00, 0x40, 0x40, // width  = 3.0
        0x00, 0x00, 0x80, 0x40, // height = 4.0
    ];
    assert_eq!(list.as_bytes(), expected);
}

#[test]
fn rect_batch_round_trips() {
    let mut list = DisplayList::new();
    list.rect_batch(0x3B82_F6FF, &[[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]]);
    assert_eq!(list.as_bytes().len(), 8 + 8 + 32);
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::RectBatch {
            rgba: 0x3B82_F6FF,
            rects: vec![[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]],
        }])
    );
}

#[test]
fn two_batches_follow_each_other() {
    let mut list = DisplayList::new();
    list.rect_batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    list.rect_batch(2, &[[5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0]]);
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![
            DrawOp::RectBatch {
                rgba: 1,
                rects: vec![[1.0, 2.0, 3.0, 4.0]],
            },
            DrawOp::RectBatch {
                rgba: 2,
                rects: vec![[5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0]],
            },
        ])
    );
}

#[test]
fn an_empty_batch_round_trips() {
    let mut list = DisplayList::new();
    list.rect_batch(0xAABB_CCDD, &[]);
    #[rustfmt::skip]
    let expected: [u8; 16] = [
        0x01, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00,
        0xDD, 0xCC, 0xBB, 0xAA, 0x00, 0x00, 0x00, 0x00,
    ];
    assert_eq!(list.as_bytes(), expected);
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::RectBatch {
            rgba: 0xAABB_CCDD,
            rects: vec![]
        }])
    );
}

#[test]
fn an_empty_buffer_is_an_empty_frame() {
    assert_eq!(decode_display_list(&[]), Ok(vec![]));
    assert!(DisplayList::new().as_bytes().is_empty());
}

#[test]
fn clear_empties_the_list() {
    let mut list = DisplayList::new();
    list.rect_batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    list.clear();
    assert!(list.as_bytes().is_empty());

    // The list is usable again and holds only what was added after the clear.
    list.rect_batch(2, &[]);
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::RectBatch {
            rgba: 2,
            rects: vec![]
        }])
    );
}

// --- unknown tags and flags ---

#[test]
fn an_unknown_draw_tag_is_skipped() {
    let first = batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    let second = batch(2, &[[5.0, 6.0, 7.0, 8.0]]);

    let mut buf = first;
    buf.extend_from_slice(&raw(UNKNOWN, 0, 16, &[0xEE; 16]));
    buf.extend_from_slice(&second);

    assert_eq!(
        decode_display_list(&buf),
        Ok(vec![
            DrawOp::RectBatch {
                rgba: 1,
                rects: vec![[1.0, 2.0, 3.0, 4.0]],
            },
            DrawOp::RectBatch {
                rgba: 2,
                rects: vec![[5.0, 6.0, 7.0, 8.0]],
            },
        ])
    );
}

#[test]
fn a_buffer_of_only_unknown_tags_is_an_empty_frame() {
    let mut buf = raw(UNKNOWN, 0, 0, &[]);
    buf.extend_from_slice(&raw(0x010A, 0, 8, &[0xEE; 8]));
    assert_eq!(decode_display_list(&buf), Ok(vec![]));
}

/// The decoder skips every tag it does not know, not only those in the draw range, and never
/// reports `UnknownTag`. That includes the reserved tag 0, which the core never writes.
#[test]
fn tags_outside_the_draw_range_are_skipped_too() {
    for tag in [0x0000, tag::CMD_RESIZE, tag::EVENT_MEASURE_TEXT, 0xFFFF] {
        let mut buf = raw(tag, 0, 16, &[0; 16]);
        buf.extend_from_slice(&batch(7, &[]));
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::RectBatch {
                rgba: 7,
                rects: vec![]
            }]),
            "tag {tag:#06x}"
        );
    }
    assert_eq!(decode_display_list(&[0u8; 64]), Ok(vec![]));
}

#[test]
fn flags_on_a_draw_operation_are_ignored() {
    for flags in [0x0001u16, 0x0100, 0xFFFF] {
        let mut buf = batch(0x3B82_F6FF, &[[1.0, 2.0, 3.0, 4.0]]);
        buf[2..4].copy_from_slice(&flags.to_le_bytes());
        assert_eq!(
            decode_display_list(&buf),
            Ok(vec![DrawOp::RectBatch {
                rgba: 0x3B82_F6FF,
                rects: vec![[1.0, 2.0, 3.0, 4.0]],
            }]),
            "flags {flags:#06x}"
        );
    }
}

// --- RectBatch: validation ---

#[test]
fn a_rect_batch_with_no_payload_is_rejected() {
    let buf = raw(tag::DRAW_RECT_BATCH, 0, 0, &[]);
    assert_eq!(decode_display_list(&buf), Err(DecodeError::BadPayload));
}

#[test]
fn a_count_that_disagrees_with_the_length_is_rejected() {
    let cases: [(u32, usize); 7] = [
        // (count as written, rectangles actually present)
        (1, 0),
        (0, 1),
        (2, 1),
        (1, 2),
        // 0x1000_0000 × 16 is 2^32: arithmetic that wraps at 32 bits would see 8 + 0.
        (0x1000_0000, 0),
        (0x1000_0001, 1),
        (0xFFFF_FFFF, 0),
    ];
    for (count, rects) in cases {
        let payload = batch_payload(0, count, rects);
        let buf = raw(tag::DRAW_RECT_BATCH, 0, payload.len() as u32, &payload);
        assert_eq!(
            decode_display_list(&buf),
            Err(DecodeError::BadPayload),
            "count {count:#x} with {rects} rectangles"
        );
    }
}

#[test]
fn a_payload_that_is_not_a_whole_number_of_rectangles_is_rejected() {
    // 16 bytes are the 8-byte head and half a rectangle. A count worked out by dividing and
    // rounding down would be 0, so both 0 and 1 have to be refused.
    for count in [0u32, 1] {
        let mut payload = Vec::new();
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&count.to_le_bytes());
        payload.extend_from_slice(&[0; 8]);
        let buf = raw(tag::DRAW_RECT_BATCH, 0, 16, &payload);
        assert_eq!(
            decode_display_list(&buf),
            Err(DecodeError::BadPayload),
            "payload_len 16 with count {count}"
        );
    }
}

#[test]
fn an_invalid_batch_after_a_valid_one_yields_nothing() {
    let mut buf = batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    buf.extend_from_slice(&raw(tag::DRAW_RECT_BATCH, 0, 0, &[]));
    assert_eq!(decode_display_list(&buf), Err(DecodeError::BadPayload));
}

// --- framing ---

#[test]
fn a_truncated_header_is_rejected() {
    let full = batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    for len in 1..8 {
        assert_eq!(
            decode_display_list(&full[..len]),
            Err(DecodeError::Truncated),
            "{len} bytes"
        );
    }
}

#[test]
fn a_truncated_payload_is_rejected() {
    let full = batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    for len in 8..full.len() {
        assert_eq!(
            decode_display_list(&full[..len]),
            Err(DecodeError::Truncated),
            "{len} bytes"
        );
    }
    // Skipping an unknown tag never runs past the end of the buffer.
    assert_eq!(
        decode_display_list(&raw(UNKNOWN, 0, 16, &[0; 8])),
        Err(DecodeError::Truncated)
    );
    assert_eq!(
        decode_display_list(&raw(UNKNOWN, 0, 0xFFFF_FFF8, &[])),
        Err(DecodeError::Truncated)
    );
}

#[test]
fn payload_len_must_be_a_multiple_of_eight() {
    // The payload bytes are all present and the tag is unknown, so without the framing rule
    // these messages would simply be skipped.
    for len in [4usize, 12, 1, 3, 7] {
        let buf = raw(UNKNOWN, 0, len as u32, &vec![0; len]);
        assert_eq!(
            decode_display_list(&buf),
            Err(DecodeError::BadPayload),
            "payload_len {len}"
        );
    }
    // Checked before the payload is looked for.
    assert_eq!(
        decode_display_list(&raw(UNKNOWN, 0, 4, &[])),
        Err(DecodeError::BadPayload)
    );
}
