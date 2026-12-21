//! The saved document and the history: random drawings survive a round trip, undo then
//! redo is the identity, and documents that are not right are refused whole.

mod common;

use common::{Rig, MINUTE, T0};
use nxt_drawings::history::HISTORY_STEPS;
use nxt_drawings::json::{self, read_document, write_document};
use nxt_drawings::tools::{self, Count, Tool};
use nxt_protocol::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn number(&mut self) -> f64 {
        match self.below(4) {
            0 => self.below(1_000_000) as f64 / 1024.0,
            1 => -(self.below(1_000_000) as f64) / 3.0,
            2 => (self.next() >> 11) as f64 * 1e-300,
            _ => f64::from_bits(self.next() >> 2 | 0x3000_0000_0000_0000),
        }
    }
    fn text(&mut self) -> String {
        const CHARS: [char; 12] = [
            'a', 'Z', ' ', '"', '\\', '\n', '\t', '\u{1}', 'é', '€', '🙂', '/',
        ];
        (0..self.below(12))
            .map(|_| CHARS[self.below(12) as usize])
            .collect()
    }
}

fn random_tool(rng: &mut Rng) -> &'static Tool {
    let all: Vec<&Tool> = tools::all().collect();
    all[rng.below(all.len() as u64) as usize]
}

fn random_anchors(rng: &mut Rng, tool: &Tool) -> Vec<Anchor> {
    let n = match tool.count {
        Count::Exactly(n) => n,
        Count::AtLeast(n) => n + rng.below(4) as usize,
        Count::Stroke => 2 + rng.below(20) as usize,
    };
    (0..n)
        .map(|_| {
            if tool.screen {
                Anchor {
                    time_ms: rng.below(1_000_001) as i64,
                    price: rng.below(1001) as f64 / 1000.0,
                }
            } else {
                Anchor {
                    time_ms: T0 + (rng.next() as i64 % (1 << 40)),
                    price: rng.number(),
                }
            }
        })
        .collect()
}

fn random_value(rng: &mut Rng, key: PropKey) -> OwnedValue {
    match key.kind() {
        ValueKind::Color => OwnedValue::Color(rng.next() as u32),
        ValueKind::Number => OwnedValue::Number(match key {
            PropKey::LineWidth => 0.25 + rng.below(63) as f64 / 4.0,
            PropKey::FontSize => 4.0 + rng.below(92) as f64 + 0.5,
            PropKey::StopRatio => 0.01 + rng.below(9_000) as f64 / 91.0,
            PropKey::ScaleRatio => 0.001 + rng.below(9_000) as f64 / 7.0,
            _ => rng.number(),
        }),
        ValueKind::Integer => OwnedValue::Integer(match key {
            PropKey::Icon => rng.below(256) as i64,
            _ => rng.below(3) as i64,
        }),
        ValueKind::Boolean => OwnedValue::Boolean(rng.below(2) == 0),
        ValueKind::String => OwnedValue::Text(rng.text()),
        ValueKind::Levels => OwnedValue::Levels(
            (0..rng.below(8))
                .map(|_| {
                    let label = (rng.below(2) == 0).then(|| rng.text());
                    (rng.number(), rng.next() as u32, rng.below(2) == 0, label)
                })
                .collect(),
        ),
    }
}

/// An AddDrawing of a random tool with random anchors and some random properties.
fn random_add(rng: &mut Rng, id: u32) -> Vec<u8> {
    let tool = random_tool(rng);
    let anchors = random_anchors(rng, tool);
    let mut properties: Vec<(PropKey, OwnedValue)> = Vec::new();
    for key in tool.props {
        if rng.below(2) == 0 {
            properties.push((*key, random_value(rng, *key)));
        }
    }
    let flags = rng.below(4) as u32;
    let mut out = Vec::new();
    nxt_drawings::style::with_wire(&properties, |wire| {
        encode_add_drawing(
            &mut out,
            &DrawingHeader {
                id,
                tool: tool.id,
                pane: rng.below(2) as u32,
                flags,
                z: rng.below(7) as i32 - 3,
            },
            &anchors,
            wire,
        )
    });
    out
}

#[test]
fn random_drawings_survive_a_json_round_trip() {
    let mut rng = Rng(0xD0C0_0001);
    for _ in 0..200 {
        let mut rig = Rig::new();
        for id in 1..=1 + rng.below(10) as u32 {
            let bytes = random_add(&mut rng, id);
            rig.send(&bytes);
        }
        let text = rig.engine.export();
        let mut other = Rig::new();
        other.with(|b| encode_import_drawings(b, true, &text));
        let strip = |rig: &Rig| {
            rig.engine
                .drawings()
                .iter()
                .map(|d| nxt_drawings::Drawing {
                    seq: 0,
                    ..d.clone()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(strip(&other), strip(&rig), "{text}");
        assert_eq!(other.engine.export(), text);
    }
}

#[test]
fn undo_then_redo_is_the_identity() {
    let mut rng = Rng(0xD0C0_0002);
    for _ in 0..100 {
        let mut rig = Rig::new();
        let mut states = vec![rig.engine.drawings().to_vec()];
        let mut next_id = 1;
        for _ in 0..1 + rng.below(25) {
            let ids: Vec<u32> = rig.engine.drawings().iter().map(|d| d.id).collect();
            let pick = |rng: &mut Rng| {
                ids.get(rng.below(ids.len().max(1) as u64) as usize)
                    .copied()
            };
            let mut b = Vec::new();
            match (rng.below(6), pick(&mut rng)) {
                (0 | 1, _) | (_, None) => {
                    b = random_add(&mut rng, next_id);
                    next_id += 1;
                }
                (2, Some(id)) => encode_remove_drawing(&mut b, id),
                (3, Some(id)) => encode_update_drawing(&mut b, id, DEFAULT_PANE, &[], &[]),
                (4, Some(id)) => encode_reorder_drawing(
                    &mut b,
                    id,
                    [
                        Reorder::Front,
                        Reorder::Back,
                        Reorder::Forward,
                        Reorder::Backward,
                    ][rng.below(4) as usize],
                ),
                (_, Some(id)) => encode_set_drawing_flags(&mut b, id, 3, rng.below(4) as u32),
            }
            let before = rig.engine.history().len();
            rig.send(&b);
            if rig.engine.history().len() != before {
                states.push(rig.engine.drawings().to_vec());
            }
        }
        let steps = rig.engine.history().len();
        for _ in 0..steps {
            rig.with(encode_undo);
        }
        assert_eq!(rig.engine.drawings(), states[0].as_slice());
        for _ in 0..steps {
            rig.with(encode_redo);
        }
        assert_eq!(rig.engine.drawings(), states.last().unwrap().as_slice());
    }
}

#[test]
fn history_keeps_200_steps() {
    let mut rig = Rig::new();
    for id in 1..=250 {
        rig.with(|b| {
            encode_add_drawing(
                b,
                &DrawingHeader {
                    id,
                    tool: 13,
                    pane: 0,
                    flags: 0,
                    z: 0,
                },
                &[Anchor {
                    time_ms: T0 + i64::from(id) * MINUTE,
                    price: 100.0,
                }],
                &[],
            )
        });
    }
    assert_eq!(rig.engine.history().len(), HISTORY_STEPS);
    for _ in 0..300 {
        rig.with(encode_undo);
    }
    assert_eq!(rig.engine.drawings().len(), 50);
}

#[test]
fn unknown_tools_and_style_keys_are_kept() {
    let text = concat!(
        "{\"version\":1,\"drawings\":[",
        "{\"id\":3,\"tool\":\"future_tool\",\"anchors\":[],\"future\":[1,{\"a\":null}]},",
        "{\"id\":4,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":5,\"price\":1.5}],",
        "\"style\":{\"glow\":{\"radius\":3},\"line_color\":\"#ff0000\"}}]}"
    );
    let mut rig = Rig::new();
    rig.with(|b| encode_import_drawings(b, false, text));
    let d = rig.engine.get(4).unwrap();
    assert_eq!(d.style.line_color, 0xFF00_00FF);
    assert_eq!(d.extra, [("glow".to_owned(), "{\"radius\":3}".to_owned())]);
    let out = rig.engine.export();
    assert!(out.contains("\"glow\":{\"radius\":3}"));
    assert!(out.ends_with(
        ",{\"id\":3,\"tool\":\"future_tool\",\"anchors\":[],\"future\":[1,{\"a\":null}]}]}"
    ));
}

#[test]
fn documents_that_are_not_right_are_refused_whole() {
    let bad = [
        "",
        "[]",
        "{\"version\":2,\"drawings\":[]}",
        "{\"drawings\":[]}",
        "{\"version\":1}",
        "{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"trend_line\",\"anchors\":[]}]}",
        "{\"version\":1,\"drawings\":[{\"id\":0,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":1,\"price\":1}]}]}",
        "{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":1.5,\"price\":1}]}]}",
        "{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":1,\"price\":1e999}]}]}",
        "{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":1,\"price\":1}],\"style\":{\"line_width\":40}}]}",
        "{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":1,\"price\":1}],\"style\":{\"line_color\":\"red\"}}]}",
        "{\"version\":1,\"drawings\":[]} x",
        "{\"version\":1,\"drawings\":[\"\\ud800\"]}",
        "{\"version\":1,\"drawings\":[01]}",
    ];
    for text in bad {
        assert!(read_document(text).is_err(), "{text}");
    }
    let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
    assert!(json::parse(&deep).is_err());
    let mut rig = Rig::new();
    rig.with(|b| encode_import_drawings(b, false, bad[5]));
    assert!(rig.engine.drawings().is_empty());
}

#[test]
fn an_import_that_reuses_an_id_gets_a_new_one() {
    let one = "{\"version\":1,\"drawings\":[{\"id\":1,\"tool\":\"horizontal_line\",\"anchors\":[{\"time\":1,\"price\":1}]}]}";
    let mut rig = Rig::new();
    rig.with(|b| encode_import_drawings(b, false, one));
    rig.with(|b| encode_import_drawings(b, false, one));
    let ids: Vec<u32> = rig.engine.drawings().iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], 1);
    assert!(ids[1] >= nxt_drawings::engine::FIRST_CORE_ID);
    // Replacing leaves only the document's drawings, and is one step.
    rig.with(|b| encode_import_drawings(b, true, one));
    assert_eq!(rig.engine.drawings().len(), 1);
    rig.with(encode_undo);
    assert_eq!(rig.engine.drawings().len(), 2);
}

#[test]
fn strings_are_escaped_so_they_read_back() {
    let mut out = String::new();
    json::write_string(&mut out, "a\"b\\c\nd\u{1}\u{7f}🙂");
    assert_eq!(out, "\"a\\\"b\\\\c\\nd\\u0001\\u007f🙂\"");
    assert_eq!(
        json::parse(&out).unwrap().value,
        json::Json::String("a\"b\\c\nd\u{1}\u{7f}🙂".into())
    );
    assert_eq!(
        json::parse("\"\\ud83d\\ude42\\/\"").unwrap().value,
        json::Json::String("🙂/".into())
    );
    let empty = {
        let mut s = String::new();
        write_document(&mut s, &[], &[]);
        s
    };
    assert_eq!(empty, "{\"version\":1,\"drawings\":[]}");
}
