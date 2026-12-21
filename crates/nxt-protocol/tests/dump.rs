mod common;

use common::{message, raw, with_u32};
use nxt_protocol::{
    dump_display_list, dump_events, tag, Align, Baseline, Cursor, Dash, DisplayList, EventList,
    TextStyle,
};

/// The dump of a list built by `build`.
fn dump(build: impl FnOnce(&mut DisplayList)) -> String {
    let mut list = DisplayList::new();
    build(&mut list);
    dump_display_list(list.as_bytes())
}

fn style(align: Align, baseline: Baseline) -> TextStyle {
    TextStyle {
        rgba: 0xE2E8_F0FF,
        font: 0,
        size: 11.0,
        align,
        baseline,
    }
}

// --- one line per operation ---

#[test]
fn an_empty_list_dumps_as_nothing() {
    assert_eq!(dump_display_list(&[]), "");
    assert_eq!(dump_events(&[]), "");
}

#[test]
fn a_layer_line_says_repaint_or_keep() {
    assert_eq!(dump(|l| l.layer(0, true)), "layer 0 repaint\n");
    assert_eq!(dump(|l| l.layer(1, false)), "layer 1 keep\n");
    assert_eq!(dump(|l| l.layer(2, true)), "layer 2 repaint\n");
}

#[test]
fn a_rects_line_lists_the_color_the_count_and_each_rectangle() {
    assert_eq!(
        dump(|l| l.rect_batch(
            0x1E29_3BFF,
            &[[0.0, 0.0, 800.0, 400.0], [1.0, 2.0, 3.0, 4.0]]
        )),
        "rects #1e293bff n=2 [0,0,800,400] [1,2,3,4]\n"
    );
    assert_eq!(dump(|l| l.rect_batch(0, &[])), "rects #00000000 n=0\n");
}

#[test]
fn a_color_is_eight_hex_digits_red_first() {
    assert_eq!(
        dump(|l| l.rect_batch(0x0102_03A4, &[])),
        "rects #010203a4 n=0\n"
    );
    assert_eq!(
        dump(|l| l.rect_batch(0x0000_00FF, &[])),
        "rects #000000ff n=0\n"
    );
    assert_eq!(
        dump(|l| l.rect_batch(0xFF00_0000, &[])),
        "rects #ff000000 n=0\n"
    );
}

#[test]
fn a_lines_line_lists_the_width_the_dash_and_each_segment() {
    assert_eq!(
        dump(|l| l.lines(0x3341_55FF, 1.0, Dash::Dashed, &[[0.0, 10.5, 740.0, 10.5]])),
        "lines #334155ff w=1 dash=dashed n=1 [0,10.5,740,10.5]\n"
    );
    assert_eq!(
        dump(|l| l.lines(1, 1.5, Dash::Solid, &[])),
        "lines #00000001 w=1.5 dash=solid n=0\n"
    );
    assert_eq!(
        dump(|l| l.lines(
            1,
            2.0,
            Dash::Dotted,
            &[[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0]]
        )),
        "lines #00000001 w=2 dash=dotted n=2 [1,2,3,4] [5,6,7,8]\n"
    );
}

#[test]
fn a_text_line_lists_the_style_the_place_and_the_string() {
    assert_eq!(
        dump(|l| l.text(
            style(Align::Right, Baseline::Middle),
            792.0,
            123.0,
            "46925.65"
        )),
        "text #e2e8f0ff font=0 size=11 align=right baseline=middle at 792,123 \"46925.65\"\n"
    );
    let other = TextStyle {
        rgba: 0x0000_0080,
        font: 2,
        size: 12.5,
        align: Align::Center,
        baseline: Baseline::Top,
    };
    assert_eq!(
        dump(|l| l.text(other, 0.5, -3.25, "Jan")),
        "text #00000080 font=2 size=12.5 align=center baseline=top at 0.5,-3.25 \"Jan\"\n"
    );
    assert_eq!(
        dump(|l| l.text(style(Align::Left, Baseline::Alphabetic), 1.0, 2.0, "")),
        "text #e2e8f0ff font=0 size=11 align=left baseline=alphabetic at 1,2 \"\"\n"
    );
    assert_eq!(
        dump(|l| l.text(style(Align::Left, Baseline::Bottom), 1.0, 2.0, "x")),
        "text #e2e8f0ff font=0 size=11 align=left baseline=bottom at 1,2 \"x\"\n"
    );
}

#[test]
fn a_clip_line_lists_the_rectangle_or_says_none() {
    assert_eq!(
        dump(|l| l.clip_set(0.0, 0.0, 740.0, 372.0)),
        "clip 0,0,740,372\n"
    );
    assert_eq!(dump(|l| l.clip_set(1.5, 2.0, 3.0, 4.0)), "clip 1.5,2,3,4\n");
    assert_eq!(dump(|l| l.clip_clear()), "clip none\n");
}

#[test]
fn a_whole_frame_dumps_one_line_per_operation_in_order() {
    let text = dump(|l| {
        l.layer(0, true);
        l.rect_batch(
            0x1E29_3BFF,
            &[[0.0, 0.0, 800.0, 400.0], [1.0, 2.0, 3.0, 4.0]],
        );
        l.lines(0x3341_55FF, 1.0, Dash::Dashed, &[[0.0, 10.5, 740.0, 10.5]]);
        l.clip_set(0.0, 0.0, 740.0, 372.0);
        l.clip_clear();
        l.text(
            style(Align::Right, Baseline::Middle),
            792.0,
            123.5,
            "46925.65",
        );
        l.layer(1, false);
    });
    assert_eq!(
        text,
        "layer 0 repaint\n\
         rects #1e293bff n=2 [0,0,800,400] [1,2,3,4]\n\
         lines #334155ff w=1 dash=dashed n=1 [0,10.5,740,10.5]\n\
         clip 0,0,740,372\n\
         clip none\n\
         text #e2e8f0ff font=0 size=11 align=right baseline=middle at 792,123.5 \"46925.65\"\n\
         layer 1 keep\n"
    );
}

// --- numbers ---

/// A number is printed with the fewest digits that read back as the same `f32`.
#[test]
fn numbers_print_without_noise_and_read_back_exactly() {
    let values = [
        (0.0f32, "0"),
        (-0.0, "-0"),
        (1.0, "1"),
        (-1.0, "-1"),
        (12.5, "12.5"),
        (0.1, "0.1"),
        (1.0 / 3.0, "0.33333334"),
        (46925.65, "46925.65"),
        (16_777_216.0, "16777216"),
        (1e-3, "0.001"),
        (f32::MAX, "340282350000000000000000000000000000000"),
        (f32::INFINITY, "inf"),
        (f32::NEG_INFINITY, "-inf"),
        (f32::NAN, "NaN"),
    ];
    for (value, printed) in values {
        let text = dump(|l| l.clip_set(value, 0.0, 0.0, 0.0));
        assert_eq!(text, format!("clip {printed},0,0,0\n"));
        if value.is_finite() {
            let back: f32 = printed.parse().unwrap();
            assert_eq!(back.to_bits(), value.to_bits(), "{printed}");
        }
    }
}

// --- strings ---

#[test]
fn a_quote_a_backslash_and_control_characters_in_a_string_are_escaped() {
    let plain = style(Align::Left, Baseline::Alphabetic);
    let head = "text #e2e8f0ff font=0 size=11 align=left baseline=alphabetic at 0,0 ";
    let cases = [
        ("say \"hi\"", r#""say \"hi\"""#),
        (r"a\b", r#""a\\b""#),
        ("a\nb", r#""a\u{a}b""#),
        ("a\r\tb", r#""a\u{d}\u{9}b""#),
        ("a\0b", r#""a\u{0}b""#),
        ("\u{7f}\u{85}", r#""\u{7f}\u{85}""#),
        ("é€日🙂 ok", "\"é€日🙂 ok\""),
    ];
    for (text, quoted) in cases {
        let line = dump(|l| l.text(plain, 0.0, 0.0, text));
        assert_eq!(line, format!("{head}{quoted}\n"));
        assert_eq!(line.lines().count(), 1, "{text:?} stays on one line");
    }
}

// --- unknown tags ---

#[test]
fn an_unknown_tag_dumps_as_a_skip_line() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&raw(0x01FF, 0, 16, &[0xEE; 16]));
    buf.extend_from_slice(&raw(tag::EVENT_CURSOR, 0, 0, &[]));
    let mut list = DisplayList::new();
    list.clip_clear();
    buf.extend_from_slice(list.as_bytes());
    assert_eq!(
        dump_display_list(&buf),
        "skip 0x01ff len=16\nskip 0x0202 len=0\nclip none\n"
    );
}

// --- malformed lists ---

#[test]
fn a_malformed_list_ends_with_the_error_and_the_offset_of_its_message() {
    let mut list = DisplayList::new();
    list.layer(0, true);
    list.rect_batch(1, &[[1.0, 2.0, 3.0, 4.0]]);
    let good = list.as_bytes().to_vec();
    assert_eq!(good.len(), 16 + 32);

    // A ClipClear with a payload, at offset 48.
    let mut buf = good.clone();
    buf.extend_from_slice(&message(tag::DRAW_CLIP_CLEAR, &[0; 8]));
    // What follows the invalid message is not looked at.
    buf.extend_from_slice(&good);
    assert_eq!(
        dump_display_list(&buf),
        "layer 0 repaint\nrects #00000001 n=1 [1,2,3,4]\nerror BadPayload at 48\n"
    );

    // A header cut short, at offset 48.
    let mut buf = good.clone();
    buf.extend_from_slice(&[0x06, 0x01, 0x00]);
    assert_eq!(
        dump_display_list(&buf),
        "layer 0 repaint\nrects #00000001 n=1 [1,2,3,4]\nerror Truncated at 48\n"
    );

    // A payload cut short, at offset 16: the second message of the list.
    assert_eq!(
        dump_display_list(&good[..good.len() - 4]),
        "layer 0 repaint\nerror Truncated at 16\n"
    );

    // A payload_len that is not a multiple of 8, in the first message.
    assert_eq!(
        dump_display_list(&raw(0x01FF, 0, 4, &[0; 4])),
        "error BadPayload at 0\n"
    );
}

#[test]
fn a_malformed_operation_writes_no_line_of_its_own() {
    // A Lines whose dash does not exist.
    let mut list = DisplayList::new();
    list.lines(1, 1.0, Dash::Solid, &[[1.0, 2.0, 3.0, 4.0]]);
    let bad = with_u32(list.as_bytes(), 20, 9);
    assert_eq!(dump_display_list(&bad), "error BadPayload at 0\n");
}

// --- events ---

#[test]
fn events_dump_one_line_each() {
    let mut list = EventList::new();
    list.measure_text(0, 11.0, "46925.65");
    list.cursor(Cursor::Crosshair);
    list.measure_text(2, 12.5, "a \"b\"\n");
    list.cursor(Cursor::ResizeVertical);
    assert_eq!(
        dump_events(list.as_bytes()),
        "measure font=0 size=11 \"46925.65\"\n\
         cursor crosshair\n\
         measure font=2 size=12.5 \"a \\\"b\\\"\\u{a}\"\n\
         cursor ns-resize\n"
    );
}

#[test]
fn every_cursor_dumps_by_its_name() {
    let cursors = [
        (Cursor::Default, "cursor default\n"),
        (Cursor::Crosshair, "cursor crosshair\n"),
        (Cursor::Grab, "cursor grab\n"),
        (Cursor::Grabbing, "cursor grabbing\n"),
        (Cursor::ResizeVertical, "cursor ns-resize\n"),
        (Cursor::ResizeHorizontal, "cursor ew-resize\n"),
    ];
    for (cursor, line) in cursors {
        let mut list = EventList::new();
        list.cursor(cursor);
        assert_eq!(dump_events(list.as_bytes()), line);
    }
}

#[test]
fn a_malformed_events_buffer_ends_with_the_error_and_its_offset() {
    let mut list = EventList::new();
    list.cursor(Cursor::Grab);
    let mut buf = list.as_bytes().to_vec();
    buf.extend_from_slice(&raw(0x02FF, 0, 8, &[0; 8]));
    buf.extend_from_slice(&message(tag::EVENT_CURSOR, &[]));
    buf.extend_from_slice(list.as_bytes());
    assert_eq!(
        dump_events(&buf),
        "cursor grab\nskip 0x02ff len=8\nerror BadPayload at 32\n"
    );
    assert_eq!(dump_events(&[1, 2, 3]), "error Truncated at 0\n");
}

/// A dump reads the tags of its own kind of buffer only.
#[test]
fn a_draw_operation_in_an_events_buffer_is_skipped_and_the_reverse() {
    let mut events = EventList::new();
    events.cursor(Cursor::Grab);
    assert_eq!(dump_display_list(events.as_bytes()), "skip 0x0202 len=8\n");

    let mut list = DisplayList::new();
    list.clip_clear();
    assert_eq!(dump_events(list.as_bytes()), "skip 0x0106 len=0\n");
}
