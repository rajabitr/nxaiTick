//! The drawing commands, the Path operation and the drawing events: their bytes, and every
//! way a decoder refuses them.

mod common;

use common::{message, with_f64, with_u32, with_u8, NOT_FINITE_F64};
use nxt_protocol::{
    decode_commands, decode_display_list, decode_events, dump_display_list, dump_events,
    encode_add_drawing, encode_export_drawings, encode_import_drawings, encode_key, encode_redo,
    encode_remove_drawing, encode_reorder_drawing, encode_set_drawing_flags, encode_set_magnet,
    encode_set_tool, encode_set_tool_defaults, encode_undo, encode_update_drawing, tag, Anchor,
    Command, Dash, DecodeError, DisplayList, DrawOp, DrawingHeader, Event, EventList, Key, Level,
    Magnet, OwnedValue, PathVerb, PropKey, PropertyValue, RejectCode, Reorder, ValueKind,
    ALL_DRAWINGS, DEFAULT_PANE, MAX_ANCHORS,
};

const BAD: Result<(), DecodeError> = Err(DecodeError::BadPayload);

fn accepted(buf: &[u8]) -> Result<(), DecodeError> {
    decode_commands(buf).map(|_| ())
}

fn one(buf: &[u8]) -> Command<'_> {
    let mut commands = decode_commands(buf).expect("accepted");
    let command = commands.next().expect("one command");
    assert!(commands.next().is_none());
    command
}

const HEADER: DrawingHeader = DrawingHeader {
    id: 7,
    tool: 10,
    pane: 0,
    flags: 1,
    z: -2,
};

/// A trend line with one anchor, a color, a width, a text and a level table with one
/// labelled level and one without a label.
fn add_drawing() -> Vec<u8> {
    let levels = [
        Level {
            ratio: 0.5,
            rgba: 0x1122_33FF,
            visible: true,
            label: Some("half"),
        },
        Level {
            ratio: 1.0,
            rgba: 0x4455_66FF,
            visible: false,
            label: None,
        },
    ];
    let mut out = Vec::new();
    encode_add_drawing(
        &mut out,
        &HEADER,
        &[Anchor {
            time_ms: 1_700_000_000_000,
            price: 101.5,
        }],
        &[
            (PropKey::LineColor, PropertyValue::Color(0x3B82_F6FF)),
            (PropKey::LineWidth, PropertyValue::Number(2.0)),
            (PropKey::Text, PropertyValue::Text("Hi")),
            (PropKey::Levels, PropertyValue::Levels(&levels)),
        ],
    );
    out
}

#[test]
fn add_drawing_bytes() {
    let bytes = add_drawing();
    let mut expected = Vec::new();
    let put = |out: &mut Vec<u8>, words: &[u32]| {
        for word in words {
            out.extend_from_slice(&word.to_le_bytes());
        }
    };
    // Header: tag, flags, payload_len.
    expected.extend_from_slice(&tag::CMD_ADD_DRAWING.to_le_bytes());
    expected.extend_from_slice(&0u16.to_le_bytes());
    let payload_len = 24 + 16 + 8 + 4 * 16 + (8 + 8) + (8 + 8) + (8 + 48);
    put(&mut expected, &[payload_len]);
    // id, tool, pane, flags, z, anchor_count.
    put(&mut expected, &[7, 10, 0, 1, (-2i32) as u32, 1]);
    expected.extend_from_slice(&1_700_000_000_000i64.to_le_bytes());
    expected.extend_from_slice(&101.5f64.to_le_bytes());
    // Property list: 4 entries, 3 blocks.
    put(&mut expected, &[4, 3]);
    put(&mut expected, &[1, 1, 0x3B82_F6FF, 0]);
    put(&mut expected, &[2, 2]);
    expected.extend_from_slice(&2.0f64.to_le_bytes());
    put(&mut expected, &[11, 5, 0, 0]);
    // The level table is block 2: its label "half" is block 1.
    put(&mut expected, &[10, 6, 2, 0]);
    put(&mut expected, &[5, 2]);
    expected.extend_from_slice(b"Hi\0\0\0\0\0\0");
    put(&mut expected, &[5, 4]);
    expected.extend_from_slice(b"half\0\0\0\0");
    put(&mut expected, &[6, 48]);
    expected.extend_from_slice(&0.5f64.to_le_bytes());
    put(&mut expected, &[0x1122_33FF, 1, 1, 0]);
    expected.extend_from_slice(&1.0f64.to_le_bytes());
    put(&mut expected, &[0x4455_66FF, 0, 0xFFFF_FFFF, 0]);
    assert_eq!(bytes, expected);
}

#[test]
fn add_drawing_decodes_to_what_was_encoded() {
    let bytes = add_drawing();
    let Command::AddDrawing {
        header,
        anchors,
        properties,
    } = one(&bytes)
    else {
        panic!("not an AddDrawing");
    };
    assert_eq!(header, HEADER);
    assert_eq!(
        anchors.iter().collect::<Vec<_>>(),
        [Anchor {
            time_ms: 1_700_000_000_000,
            price: 101.5
        }]
    );
    let owned: Vec<(PropKey, OwnedValue)> = properties.iter().map(|(k, v)| (k, v.into())).collect();
    assert_eq!(
        owned,
        [
            (PropKey::LineColor, OwnedValue::Color(0x3B82_F6FF)),
            (PropKey::LineWidth, OwnedValue::Number(2.0)),
            (PropKey::Text, OwnedValue::Text("Hi".into())),
            (
                PropKey::Levels,
                OwnedValue::Levels(vec![
                    (0.5, 0x1122_33FF, true, Some("half".into())),
                    (1.0, 0x4455_66FF, false, None),
                ])
            ),
        ]
    );
    assert_eq!(
        properties.get(PropKey::LineWidth),
        Some(nxt_protocol::Value::Number(2.0))
    );
    assert_eq!(properties.get(PropKey::FillColor), None);
}

/// Offsets into the AddDrawing of [`add_drawing`].
const ANCHOR_PRICE: usize = 8 + 24 + 8;
const LIST: usize = 8 + 24 + 16;
const ENTRY: usize = LIST + 8;
const BLOCKS: usize = ENTRY + 64;

#[test]
fn add_drawing_refusals() {
    let good = add_drawing();
    assert_eq!(accepted(&good), Ok(()));
    // The id can be neither 0 nor every drawing; the pane cannot be "the core decides".
    assert_eq!(accepted(&with_u32(&good, 8, 0)), BAD);
    assert_eq!(accepted(&with_u32(&good, 8, ALL_DRAWINGS)), BAD);
    assert_eq!(accepted(&with_u32(&good, 16, DEFAULT_PANE)), BAD);
    // A flag that does not exist; any header flag.
    assert_eq!(accepted(&with_u32(&good, 20, 64)), BAD);
    // The flags 8, 16 and 32 are unselectable, no export and no undo.
    for bits in [8, 16, 32, 8 | 16 | 32 | 1 | 2 | 4] {
        assert_eq!(accepted(&with_u32(&good, 20, bits)), Ok(()), "{bits}");
    }
    let mut flagged = good.clone();
    flagged[2] = 1;
    assert_eq!(accepted(&flagged), BAD);
    // An anchor price that is not finite; more anchors than are there.
    for value in NOT_FINITE_F64 {
        assert_eq!(accepted(&with_f64(&good, ANCHOR_PRICE, value)), BAD);
    }
    assert_eq!(accepted(&with_u32(&good, 28, 2)), BAD);
    assert_eq!(accepted(&with_u32(&good, 28, MAX_ANCHORS + 1)), BAD);
    // Property counts that disagree with the bytes, or are above the limits.
    assert_eq!(accepted(&with_u32(&good, LIST, 3)), BAD);
    assert_eq!(accepted(&with_u32(&good, LIST, 65)), BAD);
    assert_eq!(accepted(&with_u32(&good, LIST + 4, 2)), BAD);
    assert_eq!(accepted(&with_u32(&good, LIST + 4, 4)), BAD);
    // A key that does not exist, a kind that is not the key's, a key twice.
    assert_eq!(accepted(&with_u32(&good, ENTRY, 0)), BAD);
    assert_eq!(accepted(&with_u32(&good, ENTRY, 25)), BAD);
    assert_eq!(accepted(&with_u32(&good, ENTRY + 4, 2)), BAD);
    assert_eq!(accepted(&with_u32(&good, ENTRY + 16, 1)), BAD);
    // A color with bits in its high word.
    assert_eq!(accepted(&with_u32(&good, ENTRY + 12, 1)), BAD);
    // A line width of 0, above 16, or not a number.
    for width in [0.0, -1.0, 16.5, f64::NAN] {
        assert_eq!(accepted(&with_f64(&good, ENTRY + 16 + 8, width)), BAD);
    }
    assert_eq!(accepted(&with_f64(&good, ENTRY + 16 + 8, 16.0)), Ok(()));
    // A string that names a block that does not exist, or the level table.
    assert_eq!(accepted(&with_u32(&good, ENTRY + 32 + 8, 3)), BAD);
    assert_eq!(accepted(&with_u32(&good, ENTRY + 32 + 8, 2)), BAD);
    // A level table that names a string block.
    assert_eq!(accepted(&with_u32(&good, ENTRY + 48 + 8, 0)), BAD);
    // A block of a kind that does not exist; a string that is not UTF-8; padding that is
    // not zero.
    assert_eq!(accepted(&with_u32(&good, BLOCKS, 7)), BAD);
    assert_eq!(accepted(&with_u8(&good, BLOCKS + 8, 0xFF)), BAD);
    assert_eq!(accepted(&with_u8(&good, BLOCKS + 8 + 2, 1)), BAD);
    // A level whose flags or reserved field are not zero, whose ratio is not finite, or
    // whose label names the table itself.
    let level = BLOCKS + 16 + 16 + 8;
    assert_eq!(accepted(&with_u32(&good, level + 12, 3)), BAD);
    assert_eq!(accepted(&with_u32(&good, level + 20, 1)), BAD);
    assert_eq!(accepted(&with_f64(&good, level, f64::INFINITY)), BAD);
    assert_eq!(accepted(&with_u32(&good, level + 16, 2)), BAD);
    // A level table whose length is not a whole number of levels.
    assert_eq!(accepted(&with_u32(&good, BLOCKS + 32 + 4, 40)), BAD);
    // Bytes after the last block.
    let mut longer = good.clone();
    longer[4..8].copy_from_slice(&((good.len() - 8 + 8) as u32).to_le_bytes());
    longer.extend_from_slice(&[0; 8]);
    assert_eq!(accepted(&longer), BAD);
}

#[test]
fn every_key_has_its_number_name_and_kind() {
    let expected: [(u32, &str, ValueKind); 25] = [
        (1, "line_color", ValueKind::Color),
        (2, "line_width", ValueKind::Number),
        (3, "line_dash", ValueKind::Integer),
        (4, "fill_color", ValueKind::Color),
        (5, "text_color", ValueKind::Color),
        (6, "font_size", ValueKind::Number),
        (7, "extend_left", ValueKind::Boolean),
        (8, "extend_right", ValueKind::Boolean),
        (9, "show_labels", ValueKind::Boolean),
        (10, "levels", ValueKind::Levels),
        (11, "text", ValueKind::String),
        (12, "text_align", ValueKind::Integer),
        (13, "background_color", ValueKind::Color),
        (14, "border_color", ValueKind::Color),
        (15, "arrow_start", ValueKind::Boolean),
        (16, "arrow_end", ValueKind::Boolean),
        (17, "icon", ValueKind::Integer),
        (18, "target_color", ValueKind::Color),
        (19, "stop_color", ValueKind::Color),
        (20, "show_middle", ValueKind::Boolean),
        (21, "reverse", ValueKind::Boolean),
        (22, "show_price", ValueKind::Boolean),
        (23, "show_stats", ValueKind::Boolean),
        (24, "stop_ratio", ValueKind::Number),
        (25, "scale_ratio", ValueKind::Number),
    ];
    for ((number, name, kind), key) in expected.into_iter().zip(PropKey::ALL) {
        assert_eq!(key as u32, number);
        assert_eq!(key.name(), name);
        assert_eq!(key.kind(), kind, "{name}");
        assert_eq!(PropKey::from_wire(number), Some(key));
    }
    assert_eq!(PropKey::from_wire(0), None);
    assert_eq!(PropKey::from_wire(26), None);
}

/// A one-property AddDrawing with `value` for `key`.
fn with_property(key: PropKey, value: PropertyValue<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    encode_add_drawing(&mut out, &HEADER, &[], &[(key, value)]);
    out
}

#[test]
fn values_out_of_range_are_refused() {
    let value_at = 8 + 24 + 8 + 8;
    let cases: [(PropKey, PropertyValue<'_>, &[i64], &[i64]); 3] = [
        (
            PropKey::LineDash,
            PropertyValue::Integer(0),
            &[0, 1, 2],
            &[-1, 3],
        ),
        (
            PropKey::TextAlign,
            PropertyValue::Integer(0),
            &[0, 2],
            &[3, i64::MIN],
        ),
        (
            PropKey::Icon,
            PropertyValue::Integer(0),
            &[0, 255],
            &[256, -1],
        ),
    ];
    for (key, value, good, bad) in cases {
        let base = with_property(key, value);
        for &v in good {
            let mut bytes = base.clone();
            bytes[value_at..value_at + 8].copy_from_slice(&v.to_le_bytes());
            assert_eq!(accepted(&bytes), Ok(()), "{key:?} {v}");
        }
        for &v in bad {
            let mut bytes = base.clone();
            bytes[value_at..value_at + 8].copy_from_slice(&v.to_le_bytes());
            assert_eq!(accepted(&bytes), BAD, "{key:?} {v}");
        }
    }
    let base = with_property(PropKey::FontSize, PropertyValue::Number(12.0));
    for size in [4.0, 96.0] {
        assert_eq!(accepted(&with_f64(&base, value_at, size)), Ok(()));
    }
    for size in [3.9, 96.5, f64::INFINITY] {
        assert_eq!(accepted(&with_f64(&base, value_at, size)), BAD);
    }
    let base = with_property(PropKey::StopRatio, PropertyValue::Number(0.5));
    assert_eq!(accepted(&with_f64(&base, value_at, 100.0)), Ok(()));
    for ratio in [0.0, -0.5, 100.5] {
        assert_eq!(accepted(&with_f64(&base, value_at, ratio)), BAD);
    }
    let base = with_property(PropKey::ScaleRatio, PropertyValue::Number(1.0));
    for ratio in [1e-9, 0.25, 1e12] {
        assert_eq!(accepted(&with_f64(&base, value_at, ratio)), Ok(()));
    }
    for ratio in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert_eq!(accepted(&with_f64(&base, value_at, ratio)), BAD);
    }
    let base = with_property(PropKey::ShowLabels, PropertyValue::Boolean(true));
    assert_eq!(accepted(&with_u32(&base, value_at, 2)), BAD);
    assert_eq!(accepted(&with_u32(&base, value_at + 4, 1)), BAD);
    // A text of more than 4096 bytes.
    let long = "x".repeat(4097);
    assert_eq!(
        accepted(&with_property(PropKey::Text, PropertyValue::Text(&long))),
        BAD
    );
    let most = "x".repeat(4096);
    assert_eq!(
        accepted(&with_property(PropKey::Text, PropertyValue::Text(&most))),
        Ok(())
    );
    // A table of more than 32 levels.
    let level = Level {
        ratio: 0.5,
        rgba: 0,
        visible: true,
        label: None,
    };
    let levels = vec![level; 33];
    assert_eq!(
        accepted(&with_property(
            PropKey::Levels,
            PropertyValue::Levels(&levels)
        )),
        BAD
    );
    assert_eq!(
        accepted(&with_property(
            PropKey::Levels,
            PropertyValue::Levels(&levels[..32])
        )),
        Ok(())
    );
}

#[test]
fn update_drawing_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_update_drawing(
        &mut out,
        9,
        DEFAULT_PANE,
        &[],
        &[(PropKey::ExtendRight, PropertyValue::Boolean(true))],
    );
    let mut expected = message(tag::CMD_UPDATE_DRAWING, &[]);
    expected.truncate(4);
    expected.extend_from_slice(&(16u32 + 8 + 16).to_le_bytes());
    for word in [9, DEFAULT_PANE, 0, 0, 1, 0, 8, 4, 1, 0] {
        expected.extend_from_slice(&word.to_le_bytes());
    }
    assert_eq!(out, expected);
    assert_eq!(
        one(&out),
        Command::UpdateDrawing {
            id: 9,
            pane: DEFAULT_PANE,
            anchors: match one(&out) {
                Command::UpdateDrawing { anchors, .. } => anchors,
                _ => unreachable!(),
            },
            properties: match one(&out) {
                Command::UpdateDrawing { properties, .. } => properties,
                _ => unreachable!(),
            },
        }
    );
    assert_eq!(accepted(&with_u32(&out, 8, 0)), BAD);
    assert_eq!(accepted(&with_u32(&out, 8, ALL_DRAWINGS)), BAD);
    assert_eq!(accepted(&with_u32(&out, 20, 1)), BAD);
}

#[test]
fn the_small_drawing_commands_have_their_bytes() {
    let cases: Vec<(Vec<u8>, u16, [u32; 2])> = vec![
        (
            {
                let mut b = Vec::new();
                encode_set_tool(&mut b, 10, true);
                b
            },
            tag::CMD_SET_TOOL,
            [10, 1],
        ),
        (
            {
                let mut b = Vec::new();
                encode_remove_drawing(&mut b, ALL_DRAWINGS);
                b
            },
            tag::CMD_REMOVE_DRAWING,
            [ALL_DRAWINGS, 0],
        ),
        (
            {
                let mut b = Vec::new();
                encode_reorder_drawing(&mut b, 3, Reorder::Backward);
                b
            },
            tag::CMD_REORDER_DRAWING,
            [3, 3],
        ),
        (
            {
                let mut b = Vec::new();
                encode_key(&mut b, Key::Delete, nxt_protocol::modifier::SHIFT);
                b
            },
            tag::CMD_KEY,
            [1, 1],
        ),
        (
            {
                let mut b = Vec::new();
                encode_set_magnet(&mut b, Magnet::Strong);
                b
            },
            tag::CMD_SET_MAGNET,
            [2, 0],
        ),
        (
            {
                let mut b = Vec::new();
                encode_export_drawings(&mut b, 42);
                b
            },
            tag::CMD_EXPORT_DRAWINGS,
            [42, 0],
        ),
    ];
    for (bytes, tag, words) in cases {
        let mut expected = Vec::new();
        expected.extend_from_slice(&tag.to_le_bytes());
        expected.extend_from_slice(&[0, 0, 8, 0, 0, 0]);
        for word in words {
            expected.extend_from_slice(&word.to_le_bytes());
        }
        assert_eq!(bytes, expected, "tag {tag:#06x}");
        assert_eq!(accepted(&bytes), Ok(()));
        // A payload of another length is refused.
        let mut short = message(tag, &bytes[8..12]);
        short.extend_from_slice(&[0; 4]);
        short[4..8].copy_from_slice(&4u32.to_le_bytes());
        assert!(accepted(&short).is_err(), "tag {tag:#06x}");
        assert_eq!(accepted(&message(tag, &[0; 16])), BAD, "tag {tag:#06x}");
    }
    let mut b = Vec::new();
    encode_undo(&mut b);
    encode_redo(&mut b);
    assert_eq!(b, [0x28, 0, 0, 0, 0, 0, 0, 0, 0x29, 0, 0, 0, 0, 0, 0, 0]);
    let commands: Vec<Command<'_>> = decode_commands(&b).unwrap().collect();
    assert_eq!(commands, [Command::Undo, Command::Redo]);
    assert_eq!(accepted(&message(tag::CMD_UNDO, &[0; 8])), BAD);
}

#[test]
fn the_small_drawing_commands_refuse_values_that_do_not_exist() {
    let pair = |tag: u16, a: u32, b: u32| {
        let mut payload = a.to_le_bytes().to_vec();
        payload.extend_from_slice(&b.to_le_bytes());
        message(tag, &payload)
    };
    assert_eq!(accepted(&pair(tag::CMD_SET_TOOL, 10, 2)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_REMOVE_DRAWING, 0, 0)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_REMOVE_DRAWING, 5, 1)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_REORDER_DRAWING, 5, 4)), BAD);
    assert_eq!(
        accepted(&pair(tag::CMD_REORDER_DRAWING, ALL_DRAWINGS, 0)),
        BAD
    );
    assert_eq!(accepted(&pair(tag::CMD_KEY, 7, 0)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_KEY, 1, 16)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_SET_MAGNET, 3, 0)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_SET_MAGNET, 1, 1)), BAD);
    assert_eq!(accepted(&pair(tag::CMD_EXPORT_DRAWINGS, 1, 1)), BAD);
    // The tag after the last drawing command is not a command.
    assert_eq!(
        accepted(&message(0x002D, &[])),
        Err(DecodeError::UnknownTag)
    );
}

#[test]
fn set_drawing_flags_bytes_and_refusals() {
    let mut b = Vec::new();
    encode_set_drawing_flags(&mut b, 4, 3, 1);
    let mut expected = vec![0x24, 0, 0, 0, 16, 0, 0, 0];
    for word in [4u32, 3, 1, 0] {
        expected.extend_from_slice(&word.to_le_bytes());
    }
    assert_eq!(b, expected);
    assert_eq!(
        one(&b),
        Command::SetDrawingFlags {
            id: 4,
            mask: 3,
            values: 1
        }
    );
    // A value outside the mask, a flag that does not exist, a reserved field, no drawing.
    assert_eq!(accepted(&with_u32(&b, 16, 4)), BAD);
    assert_eq!(accepted(&with_u32(&b, 12, 64)), BAD);
    assert_eq!(accepted(&with_u32(&b, 20, 1)), BAD);
    // The three newer flags are in a mask.
    assert_eq!(accepted(&with_u32(&with_u32(&b, 12, 56), 16, 40)), Ok(()));
    assert_eq!(accepted(&with_u32(&b, 8, 0)), BAD);
    // Every drawing can be locked or shown, not selected.
    let mut all = Vec::new();
    encode_set_drawing_flags(&mut all, ALL_DRAWINGS, 7, 3);
    assert_eq!(accepted(&all), Ok(()));
    let mut all = Vec::new();
    encode_set_drawing_flags(&mut all, ALL_DRAWINGS, 4, 4);
    assert_eq!(accepted(&all), BAD);
}

#[test]
fn import_and_tool_defaults_bytes_and_refusals() {
    let mut b = Vec::new();
    encode_import_drawings(&mut b, true, "{}");
    assert_eq!(
        b,
        [0x2A, 0, 0, 0, 16, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}', 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        one(&b),
        Command::ImportDrawings {
            replace: true,
            json: "{}"
        }
    );
    assert_eq!(accepted(&with_u32(&b, 8, 2)), BAD);
    assert_eq!(accepted(&with_u8(&b, 18, 1)), BAD);
    assert_eq!(accepted(&with_u8(&b, 16, 0xFF)), BAD);

    let mut b = Vec::new();
    encode_set_tool_defaults(
        &mut b,
        10,
        &[(PropKey::LineColor, PropertyValue::Color(0xFF00_00FF))],
    );
    let mut expected = vec![0x2C, 0, 0, 0, 32, 0, 0, 0];
    for word in [10u32, 0, 1, 0, 1, 1, 0xFF00_00FF, 0] {
        expected.extend_from_slice(&word.to_le_bytes());
    }
    assert_eq!(b, expected);
    assert_eq!(accepted(&with_u32(&b, 12, 1)), BAD);
}

// --- Path ---

fn a_path() -> DisplayList {
    let mut list = DisplayList::new();
    list.path(
        0x3B82_F633,
        0x3B82_F6FF,
        1.5,
        Dash::Dashed,
        &[PathVerb::Move, PathVerb::Quad, PathVerb::Close],
        &[[0.0, 0.0], [5.0, 10.0], [10.0, 0.0]],
    );
    list
}

#[test]
fn path_bytes() {
    let list = a_path();
    let mut expected = vec![0x09, 0x01, 0, 0, 56, 0, 0, 0];
    for word in [0x3B82_F633u32, 0x3B82_F6FF, 1.5f32.to_bits(), 1, 3, 3] {
        expected.extend_from_slice(&word.to_le_bytes());
    }
    expected.extend_from_slice(&[0, 2, 4, 0, 0, 0, 0, 0]);
    for value in [0.0f32, 0.0, 5.0, 10.0, 10.0, 0.0] {
        expected.extend_from_slice(&value.to_le_bytes());
    }
    assert_eq!(list.as_bytes(), expected);
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::Path {
            fill: 0x3B82_F633,
            stroke: 0x3B82_F6FF,
            width: 1.5,
            dash: Dash::Dashed,
            verbs: vec![PathVerb::Move, PathVerb::Quad, PathVerb::Close],
            points: vec![[0.0, 0.0], [5.0, 10.0], [10.0, 0.0]],
        }])
    );
    assert_eq!(
        dump_display_list(list.as_bytes()),
        "path fill=#3b82f633 stroke=#3b82f6ff w=1.5 dash=dashed M 0,0 Q 5,10 10,0 Z\n"
    );
}

#[test]
fn path_refusals() {
    let good = a_path().as_bytes().to_vec();
    let bad = Err(DecodeError::BadPayload);
    let decode = |bytes: &[u8]| decode_display_list(bytes).map(|_| ());
    // A dash that does not exist; counts that disagree with the bytes.
    assert_eq!(decode(&with_u32(&good, 8 + 12, 3)), bad);
    assert_eq!(decode(&with_u32(&good, 8 + 16, 4)), bad);
    assert_eq!(decode(&with_u32(&good, 8 + 20, 2)), bad);
    // A first verb that is not a move; a verb that does not exist; verbs that take more
    // points than there are; padding that is not zero.
    assert_eq!(decode(&with_u8(&good, 8 + 24, 1)), bad);
    assert_eq!(decode(&with_u8(&good, 8 + 25, 5)), bad);
    assert_eq!(decode(&with_u8(&good, 8 + 25, 3)), bad);
    assert_eq!(decode(&with_u8(&good, 8 + 27, 1)), bad);
    // No verbs and no points is an empty path, which paints nothing.
    let mut empty = DisplayList::new();
    empty.path(0, 0, 1.0, Dash::Solid, &[], &[]);
    assert_eq!(empty.as_bytes().len(), 32);
    assert_eq!(decode(empty.as_bytes()), Ok(()));
}

// --- events ---

#[test]
fn drawing_events_round_trip_and_dump() {
    let mut list = EventList::new();
    list.drawing(
        false,
        &HEADER,
        &[Anchor {
            time_ms: 5,
            price: 1.25,
        }],
        &[
            (PropKey::LineColor, PropertyValue::Color(0xFF00_00FF)),
            (PropKey::Text, PropertyValue::Text("a \"b\"")),
        ],
    );
    list.drawing(true, &HEADER, &[], &[]);
    list.drawing_removed(7);
    list.selection_changed(0);
    list.tool_changed(10, false);
    list.exported(3, "{\"version\":1}");
    list.drawing_rejected(7, RejectCode::AnchorCount);
    // The record of a DrawingCreated is an AddDrawing payload.
    let bytes = list.as_bytes();
    assert_eq!(&bytes[0..2], &tag::EVENT_DRAWING_CREATED.to_le_bytes());
    let mut add = Vec::new();
    encode_add_drawing(
        &mut add,
        &HEADER,
        &[Anchor {
            time_ms: 5,
            price: 1.25,
        }],
        &[
            (PropKey::LineColor, PropertyValue::Color(0xFF00_00FF)),
            (PropKey::Text, PropertyValue::Text("a \"b\"")),
        ],
    );
    assert_eq!(&bytes[2..add.len()], &add[2..]);

    let events = decode_events(bytes).expect("decodes");
    assert_eq!(events.len(), 7);
    assert_eq!(events[2], Event::DrawingRemoved { id: 7 });
    assert_eq!(events[3], Event::SelectionChanged { id: 0 });
    assert_eq!(
        events[4],
        Event::ToolChanged {
            tool: 10,
            stays: false
        }
    );
    assert_eq!(
        events[6],
        Event::DrawingRejected {
            id: 7,
            code: RejectCode::AnchorCount
        }
    );
    assert_eq!(
        dump_events(bytes),
        "drawing-created id=7 tool=10 pane=0 flags=1 z=-2 anchors=5,1.25 line_color=#ff0000ff text=\"a \\\"b\\\"\"\n\
         drawing-changed id=7 tool=10 pane=0 flags=1 z=-2 anchors=\n\
         drawing-removed id=7\n\
         selection id=0\n\
         tool 10 stays=false\n\
         exported request=3 \"{\\\"version\\\":1}\"\n\
         drawing-rejected id=7 code=anchor-count\n"
    );
}

#[test]
fn drawing_events_refuse_values_that_do_not_exist() {
    let event = |build: fn(&mut EventList)| {
        let mut list = EventList::new();
        build(&mut list);
        list.as_bytes().to_vec()
    };
    let bad = Err(DecodeError::BadPayload);
    let removed = event(|l| l.drawing_removed(7));
    assert_eq!(decode_events(&with_u32(&removed, 8, 0)).map(|_| ()), bad);
    assert_eq!(decode_events(&with_u32(&removed, 12, 1)).map(|_| ()), bad);
    let tool = event(|l| l.tool_changed(1, true));
    assert_eq!(decode_events(&with_u32(&tool, 12, 2)).map(|_| ()), bad);
    let rejected = event(|l| l.drawing_rejected(1, RejectCode::TooMany));
    assert_eq!(decode_events(&with_u32(&rejected, 12, 11)).map(|_| ()), bad);
    assert_eq!(decode_events(&with_u32(&rejected, 12, 0)).map(|_| ()), bad);
    let exported = event(|l| l.exported(1, "abc"));
    assert_eq!(decode_events(&with_u8(&exported, 19, 1)).map(|_| ()), bad);
}
