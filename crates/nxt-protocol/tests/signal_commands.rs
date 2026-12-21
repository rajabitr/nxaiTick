//! The commands of signals, alerts and detection, and their events: what the decoder
//! refuses. The bytes of a valid message of each are checked against the specification in
//! `spec_examples.rs`.

use nxt_protocol::{
    decode_commands, decode_events, encode_clear_signals, encode_detect, encode_remove_alert,
    encode_set_alert, encode_set_signal_map, encode_set_signal_map_panes, encode_set_signals,
    AlertCondition, AlertFiredRef, AlertRepeat, Anchor, AnchorRef, CandidateSpec, Command,
    DecodeError, Direction, DirectionFilter, Event, EventList, PropKey, PropertyValue, SignalScope,
    SignalSpec, TemplateSpec, ALERT_REPLAYED, DETECT_ALL,
};

const BAD: Result<(), DecodeError> = Err(DecodeError::BadPayload);

fn accepted(buf: &[u8]) -> Result<(), DecodeError> {
    decode_commands(buf).map(|commands| commands.for_each(drop))
}

fn events_accepted(buf: &[u8]) -> Result<(), DecodeError> {
    decode_events(buf).map(drop)
}

fn with_u32(buf: &[u8], at: usize, value: u32) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
    out
}

fn with_f64(buf: &[u8], at: usize, value: f64) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
    out
}

/// The map of the specification's example: one trend line template from point 0 to 1.
fn map() -> Vec<u8> {
    let refs = [
        AnchorRef {
            time_point: 0,
            price_source: 0,
            offset: 0,
        },
        AnchorRef {
            time_point: 1,
            price_source: 1,
            offset: -3,
        },
    ];
    let mut out = Vec::new();
    encode_set_signal_map(
        &mut out,
        "breakout",
        &[TemplateSpec {
            tool: 10,
            flags: 0,
            direction: DirectionFilter::Any,
            anchors: &refs,
            properties: &[(PropKey::LineColor, PropertyValue::Color(0xF59E_0BFF))],
        }],
    );
    out
}

/// Offsets in the map above: the payload starts at 8, the template at 8 + 16.
const TEMPLATE: usize = 8 + 16;
const REF0: usize = TEMPLATE + 24;

#[test]
fn a_signal_map_decodes_to_what_was_encoded() {
    let buf = map();
    let commands: Vec<Command<'_>> = decode_commands(&buf).unwrap().collect();
    let Command::SetSignalMap { kind, templates } = &commands[0] else {
        panic!("{commands:?}");
    };
    assert_eq!(*kind, "breakout");
    let all: Vec<_> = templates.iter().collect();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].tool, 10);
    let refs: Vec<AnchorRef> = all[0].anchors().collect();
    assert_eq!(refs[1].offset, -3);
    assert_eq!(all[0].properties.iter().count(), 1);
}

#[test]
fn a_template_names_the_pane_of_its_drawing() {
    // The pane is at offset 20 of the template: 0 in the bytes of a main-pane map.
    let main = map();
    assert_eq!(&main[TEMPLATE + 20..TEMPLATE + 24], &[0, 0, 0, 0]);
    let spec = TemplateSpec {
        tool: 10,
        flags: 0,
        direction: DirectionFilter::Any,
        anchors: &[],
        properties: &[],
    };
    let mut out = Vec::new();
    encode_set_signal_map_panes(&mut out, "breakout", &[(spec, 0), (spec, 3)]);
    assert_eq!(accepted(&out), Ok(()));
    let commands: Vec<Command<'_>> = decode_commands(&out).unwrap().collect();
    let Command::SetSignalMap { templates, .. } = &commands[0] else {
        panic!("{commands:?}");
    };
    let panes: Vec<u32> = templates.iter().map(|t| t.pane).collect();
    assert_eq!(panes, [0, 3]);
    // The same bytes as the main-pane encoder for pane 0.
    let mut same = Vec::new();
    encode_set_signal_map_panes(&mut same, "breakout", &[(spec, 0)]);
    let mut plain = Vec::new();
    encode_set_signal_map(&mut plain, "breakout", &[spec]);
    assert_eq!(same, plain);
}

#[test]
fn a_signal_map_refuses_values_that_break_its_rules() {
    let buf = map();
    assert_eq!(accepted(&buf), Ok(()));
    // The header's flags.
    assert_eq!(accepted(&with_u32(&buf, 0, 0x0001_0030)), BAD);
    for (at, value) in [
        (8, 0),                       // type_len 0
        (8, 65),                      // type_len past 64
        (12, 2),                      // template_count past the templates
        (12, 33),                     // too many templates
        (TEMPLATE + 4, 17),           // anchor_count past 16
        (TEMPLATE + 8, 2),            // an unknown template flag
        (TEMPLATE + 12, 3),           // an unknown direction
        (TEMPLATE + 16, 20),          // properties_len not a multiple of 8
        (TEMPLATE + 16, 32),          // properties_len past the payload
        (TEMPLATE + 20, 0xFFFF_FFFF), // the pane "the core decides"
        (REF0, 16),                   // a time point past 15
        (REF0 + 4, 16),               // a price source between points and levels
        (REF0 + 4, 0x102),            // past the stop
        (REF0 + 4, 0x208),            // target 8
        (REF0 + 12, 1),               // reserved
    ] {
        assert_eq!(accepted(&with_u32(&buf, at, value)), BAD, "{value} at {at}");
    }
    // A type that is not UTF-8, and non-zero padding.
    let mut bad = buf.clone();
    bad[16] = 0xFF;
    assert_eq!(accepted(&bad), BAD);
    // Bytes after the last template.
    let mut longer = with_u32(&buf, 4, buf.len() as u32);
    longer.extend_from_slice(&[0; 8]);
    assert_eq!(accepted(&longer), BAD);
    // Zero templates remove a type.
    let mut none = Vec::new();
    encode_set_signal_map(&mut none, "breakout", &[]);
    assert_eq!(accepted(&none), Ok(()));
}

fn signal<'a>(points: &'a [Anchor], targets: &'a [f64]) -> SignalSpec<'a> {
    SignalSpec {
        id: 1,
        kind: "breakout",
        direction: Direction::Long,
        points,
        entry: Some(101.5),
        stop: None,
        targets,
        label: "B1",
    }
}

fn signals() -> Vec<u8> {
    let points = [Anchor {
        time_ms: 1,
        price: 100.0,
    }];
    let mut out = Vec::new();
    encode_set_signals(&mut out, true, &[signal(&points, &[105.0])]);
    out
}

/// The first signal starts at 8 + 8.
const SIGNAL: usize = 16;

#[test]
fn signals_decode_to_what_was_encoded() {
    let buf = signals();
    let commands: Vec<Command<'_>> = decode_commands(&buf).unwrap().collect();
    let Command::SetSignals { merge, signals } = &commands[0] else {
        panic!("{commands:?}");
    };
    assert!(*merge);
    let s = signals.iter().next().unwrap();
    assert_eq!((s.id, s.kind, s.label), (1, "breakout", "B1"));
    assert_eq!((s.entry, s.stop), (Some(101.5), None));
    assert_eq!(s.targets().collect::<Vec<_>>(), [105.0]);
    assert_eq!(s.points().count(), 1);
}

#[test]
fn signals_refuse_values_that_break_their_rules() {
    let buf = signals();
    assert_eq!(accepted(&buf), Ok(()));
    for (at, value) in [
        (8, 2),             // an unknown mode bit
        (12, 2),            // count past the signals
        (12, 10_001),       // too many
        (SIGNAL, 0),        // id 0
        (SIGNAL + 4, 3),    // an unknown direction
        (SIGNAL + 8, 17),   // too many points
        (SIGNAL + 12, 9),   // too many targets
        (SIGNAL + 16, 4),   // an unknown flag
        (SIGNAL + 16, 0),   // an entry that is not flagged but not zero
        (SIGNAL + 20, 0),   // type_len 0
        (SIGNAL + 24, 257), // label past 256
        (SIGNAL + 28, 1),   // reserved
    ] {
        assert_eq!(accepted(&with_u32(&buf, at, value)), BAD, "{value} at {at}");
    }
    // A stop flagged but not finite, a point price and a target that are not finite.
    let flagged = with_u32(&buf, SIGNAL + 16, 3);
    assert_eq!(accepted(&flagged), Ok(()));
    assert_eq!(accepted(&with_f64(&flagged, SIGNAL + 40, f64::NAN)), BAD);
    assert_eq!(
        accepted(&with_f64(&buf, SIGNAL + 48 + 8, f64::INFINITY)),
        BAD
    );
    assert_eq!(accepted(&with_f64(&buf, SIGNAL + 64, f64::NAN)), BAD);
}

#[test]
fn clear_signals_takes_each_scope_and_refuses_mixed_fields() {
    for scope in [
        SignalScope::All,
        SignalScope::Id(4),
        SignalScope::Kind("breakout"),
    ] {
        let mut buf = Vec::new();
        encode_clear_signals(&mut buf, scope);
        let commands: Vec<Command<'_>> = decode_commands(&buf).unwrap().collect();
        assert_eq!(commands, [Command::ClearSignals { scope }]);
    }
    let mut all = Vec::new();
    encode_clear_signals(&mut all, SignalScope::All);
    assert_eq!(accepted(&with_u32(&all, 8, 3)), BAD); // an unknown scope
    assert_eq!(accepted(&with_u32(&all, 12, 1)), BAD); // an id with scope 0
    assert_eq!(accepted(&with_u32(&all, 20, 1)), BAD); // reserved
    let mut by_id = Vec::new();
    encode_clear_signals(&mut by_id, SignalScope::Id(4));
    assert_eq!(accepted(&with_u32(&by_id, 12, 0)), BAD); // id 0
    let mut by_kind = Vec::new();
    encode_clear_signals(&mut by_kind, SignalScope::Kind("breakout"));
    assert_eq!(accepted(&with_u32(&by_kind, 16, 9)), BAD); // type past the payload
    assert_eq!(accepted(&with_u32(&by_kind, 12, 1)), BAD); // an id too
}

#[test]
fn alert_commands_refuse_values_that_break_their_rules() {
    let mut set = Vec::new();
    encode_set_alert(
        &mut set,
        3,
        9,
        2,
        AlertCondition::Crossing,
        AlertRepeat::OncePerBar,
        "hi",
    );
    assert_eq!(accepted(&set), Ok(()));
    for (at, value) in [
        (8, 0),           // alert id 0
        (8, 0xFFFF_FFFF), // alert id "all"
        (12, 0),          // drawing 0
        (16, 3),          // edge 3
        (20, 0),          // condition 0
        (20, 4),          // condition 4
        (24, 3),          // repeat 3
        (28, 9),          // label past the payload
    ] {
        assert_eq!(accepted(&with_u32(&set, at, value)), BAD, "{value} at {at}");
    }
    let mut remove = Vec::new();
    encode_remove_alert(&mut remove, 0xFFFF_FFFF);
    assert_eq!(accepted(&remove), Ok(()));
    assert_eq!(accepted(&with_u32(&remove, 8, 0)), BAD);
    assert_eq!(accepted(&with_u32(&remove, 12, 1)), BAD);
}

#[test]
fn detect_refuses_values_that_break_its_rules() {
    let mut buf = Vec::new();
    encode_detect(&mut buf, 5, DETECT_ALL, 10, 20, 0.5);
    assert_eq!(accepted(&buf), Ok(()));
    assert_eq!(accepted(&with_u32(&buf, 12, 0)), BAD);
    assert_eq!(accepted(&with_u32(&buf, 12, 0x20)), BAD);
    let mut backwards = Vec::new();
    encode_detect(&mut backwards, 5, 1, 20, 10, 0.5);
    assert_eq!(accepted(&backwards), BAD);
    for sensitivity in [-0.1, 1.5, f64::NAN] {
        assert_eq!(accepted(&with_f64(&buf, 32, sensitivity)), BAD);
    }
    for sensitivity in [0.0, 1.0] {
        assert_eq!(accepted(&with_f64(&buf, 32, sensitivity)), Ok(()));
    }
}

#[test]
fn the_events_round_trip_and_refuse_values_that_do_not_exist() {
    let mut list = EventList::new();
    list.alert_fired(&AlertFiredRef {
        alert_id: 3,
        drawing_id: 9,
        time_ms: 7,
        price: 1.5,
        line_price: 1.25,
        direction: AlertCondition::CrossingDown,
        label: "x",
        replayed: false,
    });
    let fired = list.as_bytes().to_vec();
    let Event::AlertFired(a) = &decode_events(&fired).unwrap()[0] else {
        panic!();
    };
    assert_eq!(
        (a.alert_id, a.direction, a.label.as_str(), a.replayed),
        (3, AlertCondition::CrossingDown, "x", false)
    );
    assert_eq!(events_accepted(&with_u32(&fired, 40, 3)), BAD);
    // Byte 33 of the payload holds the flags: bit 0 is "replayed", the others are 0.
    let replayed = with_u32(&fired, 40, 2 | (ALERT_REPLAYED << 8));
    let Event::AlertFired(a) = &decode_events(&replayed).unwrap()[0] else {
        panic!();
    };
    assert_eq!(
        (a.direction, a.replayed),
        (AlertCondition::CrossingDown, true)
    );
    assert_eq!(events_accepted(&with_u32(&fired, 40, 2 | (2 << 8))), BAD);
    assert_eq!(events_accepted(&with_u32(&fired, 40, 2 | (1 << 16))), BAD);
    assert_eq!(events_accepted(&with_u32(&fired, 44, 9)), BAD);

    list.clear();
    list.detected(
        5,
        &[CandidateSpec {
            score: 0.5,
            kind: 1,
            pivots: &[1, 2],
            label: "support",
            tool: 10,
            pane: 0,
            anchors: &[
                Anchor {
                    time_ms: 1,
                    price: 1.0,
                },
                Anchor {
                    time_ms: 2,
                    price: 2.0,
                },
            ],
            properties: &[],
        }],
    );
    let found = list.as_bytes().to_vec();
    let Event::Detected {
        request_id,
        candidates,
    } = &decode_events(&found).unwrap()[0]
    else {
        panic!();
    };
    assert_eq!((*request_id, candidates.len()), (5, 1));
    assert_eq!(candidates[0].pivots, [1, 2]);
    assert_eq!(candidates[0].record[4], 10);
    // A count past the candidates, a record whose pane is "default".
    assert_eq!(events_accepted(&with_u32(&found, 12, 2)), BAD);
    let record = 16 + 24 + 16 + 8;
    assert_eq!(
        events_accepted(&with_u32(&found, record + 8, 0xFFFF_FFFF)),
        BAD
    );

    list.clear();
    list.signal_clicked(4);
    let clicked = list.as_bytes().to_vec();
    assert_eq!(
        decode_events(&clicked),
        Ok(vec![Event::SignalClicked { id: 4 }])
    );
    assert_eq!(events_accepted(&with_u32(&clicked, 8, 0)), BAD);
    assert_eq!(events_accepted(&with_u32(&clicked, 12, 1)), BAD);
}
