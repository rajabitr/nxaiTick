//! The replay commands, QueryValues and their events: exact bytes, round trips and the
//! values the decoder refuses.

use nxt_protocol::{
    decode_commands, decode_events, encode_advance, encode_query_values, encode_replay_pause,
    encode_replay_pick, encode_replay_play, encode_replay_seek, encode_replay_start,
    encode_replay_step, encode_replay_stop, encode_set_sub_bars, replay_flag, tag, Bar, Command,
    DecodeError, Event, EventList, ReplayMode, MAX_QUERY_BARS, NO_BAR, NO_PANE,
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

fn one(buf: &[u8]) -> Command<'_> {
    let mut commands = decode_commands(buf).unwrap();
    let command = commands.next().unwrap();
    assert!(commands.next().is_none());
    command
}

fn header(tag: u16, len: u32) -> Vec<u8> {
    let mut out = tag.to_le_bytes().to_vec();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out
}

#[test]
fn the_tags_are_those_of_the_specification() {
    assert_eq!(tag::CMD_QUERY_VALUES, 0x001D);
    assert_eq!(
        [
            tag::CMD_REPLAY_START,
            tag::CMD_REPLAY_STOP,
            tag::CMD_REPLAY_PLAY,
            tag::CMD_REPLAY_PAUSE,
            tag::CMD_REPLAY_STEP,
            tag::CMD_REPLAY_SEEK,
            tag::CMD_ADVANCE,
            tag::CMD_SET_SUB_BARS,
            tag::CMD_REPLAY_PICK,
        ],
        [0x0040, 0x0041, 0x0042, 0x0043, 0x0044, 0x0045, 0x0046, 0x0047, 0x0048]
    );
    assert_eq!(
        [
            tag::EVENT_CROSSHAIR,
            tag::EVENT_VALUES,
            tag::EVENT_REPLAY_STATE,
            tag::EVENT_NEED_SUB_BARS,
        ],
        [0x0206, 0x0207, 0x0230, 0x0231]
    );
}

#[test]
fn the_commands_have_the_bytes_of_the_specification() {
    let mut buf = Vec::new();
    encode_query_values(&mut buf, 7, 3, -2, 100);
    let mut want = header(0x001D, 16);
    for v in [7u32, 3, (-2i32) as u32, 100] {
        want.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(buf, want);

    buf.clear();
    encode_replay_start(&mut buf, 1_000, 60_000);
    let mut want = header(0x0040, 16);
    want.extend_from_slice(&1_000i64.to_le_bytes());
    want.extend_from_slice(&60_000i64.to_le_bytes());
    assert_eq!(buf, want);

    buf.clear();
    encode_replay_stop(&mut buf);
    encode_replay_pause(&mut buf);
    let mut want = header(0x0041, 0);
    want.extend(header(0x0043, 0));
    assert_eq!(buf, want);

    buf.clear();
    encode_replay_play(&mut buf, 4.0);
    let mut want = header(0x0042, 8);
    want.extend_from_slice(&4.0f64.to_le_bytes());
    assert_eq!(buf, want);

    buf.clear();
    encode_replay_step(&mut buf, -3);
    let mut want = header(0x0044, 8);
    want.extend_from_slice(&(-3i32).to_le_bytes());
    want.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(buf, want);

    buf.clear();
    encode_replay_seek(&mut buf, -5);
    let mut want = header(0x0045, 8);
    want.extend_from_slice(&(-5i64).to_le_bytes());
    assert_eq!(buf, want);

    buf.clear();
    encode_advance(&mut buf, 16.5);
    let mut want = header(0x0046, 8);
    want.extend_from_slice(&16.5f64.to_le_bytes());
    assert_eq!(buf, want);

    buf.clear();
    let bar = Bar {
        time_ms: 60_000,
        open: 1.0,
        high: 2.0,
        low: 0.5,
        close: 1.5,
        volume: 10.0,
    };
    encode_set_sub_bars(&mut buf, 60_000, &[bar]);
    let mut want = header(0x0047, 16 + 48);
    want.extend_from_slice(&1u32.to_le_bytes());
    want.extend_from_slice(&0u32.to_le_bytes());
    want.extend_from_slice(&60_000i64.to_le_bytes());
    want.extend_from_slice(&60_000i64.to_le_bytes());
    for v in [1.0f64, 2.0, 0.5, 1.5, 10.0] {
        want.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(buf, want);

    buf.clear();
    encode_replay_pick(&mut buf, true);
    let mut want = header(0x0048, 8);
    want.extend_from_slice(&1u32.to_le_bytes());
    want.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(buf, want);
}

#[test]
fn the_commands_round_trip() {
    let mut buf = Vec::new();
    encode_query_values(&mut buf, 7, 3, -2, 100);
    assert_eq!(
        one(&buf),
        Command::QueryValues {
            request_id: 7,
            source_id: 3,
            from_index: -2,
            count: 100
        }
    );
    buf.clear();
    encode_replay_start(&mut buf, 9, 0);
    assert_eq!(
        one(&buf),
        Command::ReplayStart {
            at_ms: 9,
            sub_interval_ms: 0
        }
    );
    buf.clear();
    encode_replay_step(&mut buf, -7);
    assert_eq!(one(&buf), Command::ReplayStep { steps: -7 });
    buf.clear();
    encode_replay_play(&mut buf, 0.0);
    assert_eq!(one(&buf), Command::ReplayPlay { speed: 0.0 });
    buf.clear();
    encode_replay_pick(&mut buf, false);
    assert_eq!(one(&buf), Command::ReplayPick { on: false });
}

#[test]
fn the_decoder_refuses_values_that_do_not_exist() {
    let mut query = Vec::new();
    encode_query_values(&mut query, 1, 1, 0, MAX_QUERY_BARS);
    assert_eq!(accepted(&query), Ok(()));
    assert_eq!(accepted(&with_u32(&query, 20, MAX_QUERY_BARS + 1)), BAD);

    let mut start = Vec::new();
    encode_replay_start(&mut start, 0, 0);
    assert_eq!(
        accepted(&with_f64(&start, 16, f64::from_bits((-1i64) as u64))),
        BAD
    );

    let mut play = Vec::new();
    encode_replay_play(&mut play, 1.0);
    for speed in [0.05, 1000.5, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(accepted(&with_f64(&play, 8, speed)), BAD, "{speed}");
    }
    for speed in [0.0, 0.1, 1000.0] {
        assert_eq!(accepted(&with_f64(&play, 8, speed)), Ok(()), "{speed}");
    }

    let mut step = Vec::new();
    encode_replay_step(&mut step, 1);
    assert_eq!(accepted(&with_u32(&step, 12, 1)), BAD);

    let mut advance = Vec::new();
    encode_advance(&mut advance, 1.0);
    for elapsed in [-0.5, f64::NAN, f64::INFINITY] {
        assert_eq!(accepted(&with_f64(&advance, 8, elapsed)), BAD);
    }

    let mut sub = Vec::new();
    let bars = [
        Bar {
            time_ms: 0,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 0.0,
        },
        Bar {
            time_ms: 60_000,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 0.0,
        },
    ];
    encode_set_sub_bars(&mut sub, 60_000, &bars);
    assert_eq!(accepted(&sub), Ok(()));
    // A reserved word, an interval of 0, a count past the bars, bars out of order, a price
    // that is not finite.
    assert_eq!(accepted(&with_u32(&sub, 12, 1)), BAD);
    assert_eq!(accepted(&with_f64(&sub, 16, 0.0)), BAD);
    assert_eq!(accepted(&with_u32(&sub, 8, 3)), BAD);
    assert_eq!(accepted(&with_f64(&sub, 24 + 48, f64::from_bits(0))), BAD);
    assert_eq!(accepted(&with_f64(&sub, 24 + 16, f64::NAN)), BAD);

    let mut pick = Vec::new();
    encode_replay_pick(&mut pick, true);
    assert_eq!(accepted(&with_u32(&pick, 8, 2)), BAD);
    assert_eq!(accepted(&with_u32(&pick, 12, 1)), BAD);

    // Flags in the header are refused, and so is a payload of the wrong length.
    let mut stop = Vec::new();
    encode_replay_stop(&mut stop);
    let mut flagged = stop.clone();
    flagged[2] = 1;
    assert_eq!(accepted(&flagged), BAD);
    let mut long = header(0x0041, 8);
    long.extend_from_slice(&[0; 8]);
    assert_eq!(accepted(&long), BAD);
}

#[test]
fn the_events_have_the_bytes_of_the_specification_and_round_trip() {
    let mut list = EventList::new();
    list.crosshair(5, 3, 0);
    list.values(9, 0, 4, 2, 2, [1.0, 2.0, 3.0, 4.0].into_iter());
    list.replay_state(ReplayMode::Playing, replay_flag::SUB_BARS, 77, 4.0, 12);
    list.need_sub_bars(10, 20, 1);
    let bytes = list.as_bytes().to_vec();
    let mut want = header(0x0206, 16);
    want.extend_from_slice(&5i64.to_le_bytes());
    want.extend_from_slice(&3u32.to_le_bytes());
    want.extend_from_slice(&0u32.to_le_bytes());
    want.extend(header(0x0207, 24 + 32));
    for v in [9u32, 0, 4, 2, 2, 0] {
        want.extend_from_slice(&v.to_le_bytes());
    }
    for v in [1.0f64, 2.0, 3.0, 4.0] {
        want.extend_from_slice(&v.to_le_bytes());
    }
    want.extend(header(0x0230, 32));
    want.extend_from_slice(&2u32.to_le_bytes());
    want.extend_from_slice(&1u32.to_le_bytes());
    want.extend_from_slice(&77i64.to_le_bytes());
    want.extend_from_slice(&4.0f64.to_le_bytes());
    want.extend_from_slice(&12u32.to_le_bytes());
    want.extend_from_slice(&0u32.to_le_bytes());
    want.extend(header(0x0231, 24));
    for v in [10i64, 20, 1] {
        want.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(bytes, want);
    assert_eq!(
        decode_events(&bytes).unwrap(),
        [
            Event::Crosshair {
                time_ms: 5,
                index: 3,
                pane: 0
            },
            Event::Values {
                request_id: 9,
                source_id: 0,
                from_index: 4,
                plot_count: 2,
                count: 2,
                values: vec![1.0, 2.0, 3.0, 4.0]
            },
            Event::ReplayState {
                mode: ReplayMode::Playing,
                flags: 1,
                cursor_ms: 77,
                speed: 4.0,
                index: 12
            },
            Event::NeedSubBars {
                from_ms: 10,
                to_ms: 20,
                interval_ms: 1
            },
        ]
    );
}

#[test]
fn the_event_decoder_refuses_values_that_do_not_exist() {
    let mut list = EventList::new();
    list.crosshair(5, NO_BAR, NO_PANE);
    let crosshair = list.as_bytes().to_vec();
    assert_eq!(events_accepted(&crosshair), Ok(()));
    assert_eq!(
        events_accepted(&with_u32(&crosshair, 16, (-2i32) as u32)),
        BAD
    );

    list.clear();
    list.values(1, 1, 0, 1, 1, [1.0].into_iter());
    let values = list.as_bytes().to_vec();
    // A reserved word; counts that disagree with the length.
    assert_eq!(events_accepted(&with_u32(&values, 28, 1)), BAD);
    assert_eq!(events_accepted(&with_u32(&values, 24, 2)), BAD);
    assert_eq!(events_accepted(&with_u32(&values, 20, 65)), BAD);

    list.clear();
    list.replay_state(ReplayMode::Ended, replay_flag::PICKING, 0, 1.0, NO_BAR);
    let state = list.as_bytes().to_vec();
    assert_eq!(events_accepted(&state), Ok(()));
    assert_eq!(events_accepted(&with_u32(&state, 8, 4)), BAD);
    assert_eq!(events_accepted(&with_u32(&state, 12, 4)), BAD);
    assert_eq!(events_accepted(&with_u32(&state, 32, (-2i32) as u32)), BAD);
    assert_eq!(events_accepted(&with_u32(&state, 36, 1)), BAD);

    list.clear();
    list.need_sub_bars(10, 20, 1);
    let need = list.as_bytes().to_vec();
    assert_eq!(
        events_accepted(&with_f64(&need, 16, f64::from_bits(10))),
        BAD
    );
    assert_eq!(
        events_accepted(&with_f64(&need, 24, f64::from_bits(0))),
        BAD
    );
}
