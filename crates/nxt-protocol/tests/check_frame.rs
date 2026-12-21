//! `check_frame`: the rules of a frame as a whole (the Layer rule of the specification).

mod common;

use common::message;
use nxt_protocol::{
    check_frame, decode_display_list, tag, Align, Baseline, Dash, DecodeError, DisplayList,
    FrameError, PathVerb, TextStyle, LAYER_COUNT,
};

const STYLE: TextStyle = TextStyle {
    rgba: 0xE2E8_F0FF,
    font: 0,
    size: 11.0,
    align: Align::Left,
    baseline: Baseline::Middle,
};

/// A frame that repaints every layer with one operation of every kind.
fn full_frame() -> DisplayList {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.rect_batch(0x1122_33FF, &[[0.0, 0.0, 800.0, 400.0]]);
    list.clip_set(0.0, 0.0, 740.0, 372.0);
    list.lines(0x3341_55FF, 1.0, Dash::Solid, &[[0.0, 10.5, 740.0, 10.5]]);
    list.clip_clear();
    list.text(STYLE, 748.0, 10.0, "46925.65");
    list.layer(1, true);
    list.path(
        0x3B82_F633,
        0x3B82_F6FF,
        2.0,
        Dash::Solid,
        &[PathVerb::Move, PathVerb::Cubic, PathVerb::Close],
        &[[1.0, 1.0], [2.0, 5.0], [6.0, 5.0], [7.0, 1.0]],
    );
    list.layer(2, true);
    list.lines(0x3341_55FF, 1.0, Dash::Dashed, &[[5.5, 0.0, 5.5, 372.0]]);
    list
}

#[test]
fn this_version_has_three_layers() {
    assert_eq!(LAYER_COUNT, 3);
}

#[test]
fn a_frame_without_the_last_layer_is_an_error() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::MissingLayer { expected: 2 })
    );
}

#[test]
fn an_empty_buffer_is_a_valid_frame() {
    assert_eq!(check_frame(&[]), Ok(()));
}

#[test]
fn a_frame_that_repaints_every_layer_is_valid() {
    assert_eq!(check_frame(full_frame().as_bytes()), Ok(()));
}

#[test]
fn a_frame_that_keeps_every_layer_is_valid() {
    let mut list = DisplayList::new();
    list.layer(0, false);
    list.layer(1, false);
    list.layer(2, false);
    assert_eq!(check_frame(list.as_bytes()), Ok(()));
}

#[test]
fn a_frame_that_keeps_some_layers_and_repaints_others_is_valid() {
    let mut list = DisplayList::new();
    list.layer(0, false);
    list.layer(1, false);
    list.layer(2, true);
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    assert_eq!(check_frame(list.as_bytes()), Ok(()));

    let mut list = DisplayList::new();
    list.layer(0, true);
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    list.layer(1, false);
    list.layer(2, false);
    assert_eq!(check_frame(list.as_bytes()), Ok(()));

    let mut list = DisplayList::new();
    list.layer(0, false);
    list.layer(1, true);
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    list.layer(2, true);
    assert_eq!(check_frame(list.as_bytes()), Ok(()));
}

#[test]
fn a_repainted_layer_may_have_no_operation() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, true);
    list.layer(2, true);
    assert_eq!(check_frame(list.as_bytes()), Ok(()));
}

#[test]
fn an_operation_before_the_first_layer_is_an_error() {
    let mut list = DisplayList::new();
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    list.layer(0, true);
    list.layer(1, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationBeforeLayer)
    );

    // Also the operations that paint nothing.
    let mut list = DisplayList::new();
    list.clip_clear();
    list.layer(0, true);
    list.layer(1, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationBeforeLayer)
    );
}

#[test]
fn a_frame_with_operations_and_no_layer_is_an_error() {
    let mut list = DisplayList::new();
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationBeforeLayer)
    );
}

#[test]
fn a_missing_layer_is_an_error() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::MissingLayer { expected: 1 })
    );

    let mut list = DisplayList::new();
    list.layer(0, false);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::MissingLayer { expected: 1 })
    );
}

#[test]
fn a_frame_that_starts_with_the_overlay_is_an_error() {
    let mut list = DisplayList::new();
    list.layer(1, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::LayerOutOfOrder {
            expected: 0,
            found: 1
        })
    );
}

#[test]
fn layers_in_decreasing_order_are_an_error() {
    let mut list = DisplayList::new();
    list.layer(1, true);
    list.layer(0, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::LayerOutOfOrder {
            expected: 0,
            found: 1
        })
    );
}

#[test]
fn a_layer_listed_twice_is_an_error() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(0, true);
    list.layer(1, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::LayerOutOfOrder {
            expected: 1,
            found: 0
        })
    );

    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, true);
    list.layer(1, false);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::LayerOutOfOrder {
            expected: 2,
            found: 1
        })
    );
}

#[test]
fn a_layer_that_does_not_exist_is_an_error() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, true);
    list.layer(2, true);
    list.layer(3, true);
    // The decoder refuses a layer of 3 or more on its own.
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::Decode(DecodeError::BadPayload))
    );

    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(2, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::LayerOutOfOrder {
            expected: 1,
            found: 2
        })
    );
}

#[test]
fn an_operation_after_a_kept_layer_is_an_error() {
    let mut list = DisplayList::new();
    list.layer(0, false);
    list.rect_batch(1, &[[0.0, 0.0, 1.0, 1.0]]);
    list.layer(1, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationAfterKeep { layer: 0 })
    );

    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, false);
    list.text(STYLE, 1.0, 2.0, "x");
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationAfterKeep { layer: 1 })
    );

    // A clip paints nothing, and is an operation all the same.
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, false);
    list.clip_clear();
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationAfterKeep { layer: 1 })
    );
}

#[test]
fn a_message_with_an_unknown_tag_is_skipped_anywhere() {
    let unknown = message(0x01FF, &[0; 8]);

    // After the last operation, before the first layer and after a kept layer: a host
    // skips it wherever it is, so it is not an operation for the rules of a frame.
    let mut bytes = full_frame().as_bytes().to_vec();
    bytes.extend_from_slice(&unknown);
    assert_eq!(check_frame(&bytes), Ok(()));

    let mut bytes = unknown.clone();
    bytes.extend_from_slice(full_frame().as_bytes());
    assert_eq!(check_frame(&bytes), Ok(()));

    let mut list = DisplayList::new();
    list.layer(0, true);
    list.layer(1, true);
    list.layer(2, false);
    let mut bytes = list.as_bytes().to_vec();
    bytes.extend_from_slice(&unknown);
    assert_eq!(check_frame(&bytes), Ok(()));

    // An event tag or a command tag in a display list is unknown there too.
    for tag in [0x0201u16, 0x0001, 0x7FFF] {
        let mut bytes = message(tag, &[]);
        bytes.extend_from_slice(full_frame().as_bytes());
        assert_eq!(check_frame(&bytes), Ok(()), "tag {tag:#06x}");
    }

    // It does not stand in for a layer.
    assert_eq!(
        check_frame(&unknown),
        Err(FrameError::MissingLayer { expected: 0 })
    );
    // And a known operation is still refused where it may not be.
    let mut bytes = unknown.clone();
    let mut list = DisplayList::new();
    list.clip_clear();
    bytes.extend_from_slice(list.as_bytes());
    bytes.extend_from_slice(full_frame().as_bytes());
    assert_eq!(check_frame(&bytes), Err(FrameError::OperationBeforeLayer));
}

#[test]
fn an_invalid_message_is_reported_as_the_decoder_reports_it() {
    // Cut in the middle of a message.
    let bytes = full_frame().as_bytes().to_vec();
    let cut = &bytes[..bytes.len() - 4];
    assert_eq!(decode_display_list(cut), Err(DecodeError::Truncated));
    assert_eq!(
        check_frame(cut),
        Err(FrameError::Decode(DecodeError::Truncated))
    );

    // A Layer with a flag bit that does not exist.
    let mut bad_layer = Vec::new();
    bad_layer.extend_from_slice(&0u32.to_le_bytes());
    bad_layer.extend_from_slice(&2u32.to_le_bytes());
    let bytes = message(tag::DRAW_LAYER, &bad_layer);
    assert_eq!(
        check_frame(&bytes),
        Err(FrameError::Decode(DecodeError::BadPayload))
    );

    // A bad operation inside a layer that is otherwise in order.
    let mut list = DisplayList::new();
    list.layer(0, true);
    let mut bytes = list.as_bytes().to_vec();
    bytes.extend_from_slice(&message(tag::DRAW_CLIP_SET, &[0; 8]));
    assert_eq!(
        check_frame(&bytes),
        Err(FrameError::Decode(DecodeError::BadPayload))
    );
}

#[test]
fn the_first_broken_rule_decides_the_error() {
    // An operation before the first layer, and the frame also lacks layer 1.
    let mut list = DisplayList::new();
    list.clip_clear();
    list.layer(0, true);
    assert_eq!(
        check_frame(list.as_bytes()),
        Err(FrameError::OperationBeforeLayer)
    );
}

#[test]
fn the_examples_of_the_specification_pass() {
    // "A frame in which only the overlay changed."
    let bytes = [
        0x03, 0x01, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
        0x03, 0x01, 0, 0, 8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, //
        0x03, 0x01, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0,
    ];
    assert_eq!(check_frame(&bytes), Ok(()));
}
