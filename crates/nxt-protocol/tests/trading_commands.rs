//! The trading overlay commands and events: exact bytes, round trips and the values the
//! decoder refuses.

use nxt_protocol::{
    decode_commands, decode_events, dump_events, encode_clear_trading, encode_remove_order_line,
    encode_remove_position_line, encode_set_order_line, encode_set_position_line,
    encode_set_trades, tag, Command, DecodeError, DragPhase, Event, EventList, OrderKind,
    OrderLine, OrderStyle, PositionLine, TradeMark, TradeSide, ORDER_FROM_SINCE,
};

const BAD: Result<(), DecodeError> = Err(DecodeError::BadPayload);

fn accepted(buf: &[u8]) -> Result<(), DecodeError> {
    decode_commands(buf).map(|commands| commands.for_each(drop))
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

fn order() -> OrderLine<'static> {
    OrderLine {
        id: 7,
        side: TradeSide::Buy,
        kind: OrderKind::Limit,
        flags: 3,
        price: 101.5,
        price2: None,
        since_ms: 1_000,
        qty: "0.5",
        label: "Buy limit",
        style: None,
    }
}

fn position() -> PositionLine<'static> {
    PositionLine {
        id: 1,
        side: TradeSide::Sell,
        flags: 4 | 8 | 16,
        pnl_sign: -1,
        price: 100.0,
        stop: Some(104.0),
        target: Some(90.0),
        since_ms: i64::MIN,
        qty: "2",
        pnl: "-3.10",
    }
}

#[test]
fn the_tags_are_those_of_the_specification() {
    assert_eq!(
        [
            tag::CMD_SET_ORDER_LINE,
            tag::CMD_REMOVE_ORDER_LINE,
            tag::CMD_SET_POSITION_LINE,
            tag::CMD_REMOVE_POSITION_LINE,
            tag::CMD_SET_TRADES,
            tag::CMD_CLEAR_TRADING,
        ],
        [0x0050, 0x0051, 0x0052, 0x0053, 0x0054, 0x0055]
    );
    assert_eq!(
        [
            tag::EVENT_ORDER_LINE_DRAGGED,
            tag::EVENT_ORDER_CANCEL_CLICKED,
            tag::EVENT_POSITION_CLOSE_CLICKED,
            tag::EVENT_POSITION_LEVEL_DRAGGED,
            tag::EVENT_TRADE_CLICKED,
        ],
        [0x0240, 0x0241, 0x0242, 0x0243, 0x0244]
    );
}

#[test]
fn an_order_line_has_its_bytes_and_round_trips() {
    let mut buf = Vec::new();
    encode_set_order_line(&mut buf, &order());
    // Header, 48 fixed bytes, "0.5" padded to 8, "Buy limit" padded to 16.
    assert_eq!(buf.len(), 8 + 48 + 8 + 16);
    assert_eq!(&buf[..8], &[0x50, 0, 0, 0, 72, 0, 0, 0]);
    assert_eq!(&buf[8 + 40..8 + 48], &[3, 0, 0, 0, 9, 0, 0, 0]);
    assert_eq!(one(&buf), Command::SetOrderLine(order()));

    // A second price sets its flag whatever `flags` says.
    let limit = OrderLine {
        kind: OrderKind::StopLimit,
        price2: Some(102.0),
        ..order()
    };
    buf.clear();
    encode_set_order_line(&mut buf, &limit);
    assert_eq!(buf[8 + 12], 7);
    assert_eq!(
        one(&buf),
        Command::SetOrderLine(OrderLine { flags: 7, ..limit })
    );
}

#[test]
fn an_order_line_refuses_what_is_out_of_range() {
    let mut buf = Vec::new();
    encode_set_order_line(&mut buf, &order());
    accepted(&buf).unwrap();
    for (at, value) in [
        (8, 0),        // id 0
        (8, u32::MAX), // id reserved for "all"
        (12, 2),       // side
        (16, 5),       // kind
        (20, 8),       // an unknown flag
        (20, 3 | 4),   // a second price flagged, but its bits are zero: still valid
        (48, 65),      // quantity too long
        (52, 17),      // label length disagrees with the bytes
    ] {
        let damaged = with_u32(&buf, at, value);
        if (at, value) == (20, 3 | 4) {
            accepted(&damaged).unwrap();
        } else {
            assert_eq!(accepted(&damaged), BAD, "u32 {value} at {at}");
        }
    }
    assert_eq!(accepted(&with_f64(&buf, 24, f64::NAN)), BAD);
    assert_eq!(accepted(&with_f64(&buf, 24, f64::INFINITY)), BAD);
    // Without the flag the second price must be zero bits.
    assert_eq!(accepted(&with_f64(&buf, 32, 1.0)), BAD);
    // Nonzero padding.
    let mut padded = buf.clone();
    padded[8 + 48 + 7] = 1;
    assert_eq!(accepted(&padded), BAD);
    // Flags in the header.
    let mut flagged = buf.clone();
    flagged[2] = 1;
    assert_eq!(accepted(&flagged), BAD);
}

#[test]
fn a_position_line_has_its_bytes_and_round_trips() {
    let mut buf = Vec::new();
    encode_set_position_line(&mut buf, &position());
    assert_eq!(buf.len(), 8 + 56 + 8 + 8);
    assert_eq!(&buf[..4], &[0x52, 0, 0, 0]);
    // Both levels present: the has-stop and has-target bits are set by the encoder.
    assert_eq!(buf[8 + 8], 31);
    assert_eq!(&buf[8 + 12..8 + 16], &[0xFF; 4]);
    assert_eq!(
        one(&buf),
        Command::SetPositionLine(PositionLine {
            flags: 31,
            ..position()
        })
    );

    let bare = PositionLine {
        flags: 0,
        stop: None,
        target: None,
        pnl_sign: 0,
        ..position()
    };
    buf.clear();
    encode_set_position_line(&mut buf, &bare);
    assert_eq!(one(&buf), Command::SetPositionLine(bare));
}

#[test]
fn a_position_line_refuses_what_is_out_of_range() {
    let bare = PositionLine {
        flags: 0,
        stop: None,
        target: None,
        ..position()
    };
    let mut buf = Vec::new();
    encode_set_position_line(&mut buf, &bare);
    accepted(&buf).unwrap();
    for (at, value) in [
        (8, 0),
        (12, 2),
        (16, 32), // an unknown flag
        (16, 4),  // a draggable stop that does not exist
        (16, 8),  // a draggable target that does not exist
        (16, 1),  // a stop flagged with zero bits is 0.0: valid
        (20, 2),  // pnl sign
        (56, 65),
    ] {
        let damaged = with_u32(&buf, at, value);
        if (at, value) == (16, 1) {
            accepted(&damaged).unwrap();
        } else {
            assert_eq!(accepted(&damaged), BAD, "u32 {value} at {at}");
        }
    }
    assert_eq!(accepted(&with_f64(&buf, 24, f64::NAN)), BAD);
    assert_eq!(
        accepted(&with_f64(&buf, 32, 5.0)),
        BAD,
        "a stop without its flag"
    );
    assert_eq!(
        accepted(&with_f64(&buf, 40, 5.0)),
        BAD,
        "a target without its flag"
    );
    let flagged = with_u32(&buf, 16, 1);
    assert_eq!(accepted(&with_f64(&flagged, 32, f64::NAN)), BAD);
}

#[test]
fn trades_have_their_bytes_and_round_trip() {
    let trades = [
        TradeMark {
            entry_ms: 1_000,
            entry_price: 100.0,
            exit: Some((5_000, 110.0)),
            side: TradeSide::Buy,
            result: 1,
            label: "#1",
        },
        TradeMark {
            entry_ms: 6_000,
            entry_price: 111.0,
            exit: None,
            side: TradeSide::Sell,
            result: 0,
            label: "",
        },
    ];
    let mut buf = Vec::new();
    encode_set_trades(&mut buf, true, &trades);
    assert_eq!(buf.len(), 8 + 8 + 56 + 48);
    assert_eq!(&buf[8..16], &[1, 0, 0, 0, 2, 0, 0, 0]);
    let Command::SetTrades {
        append,
        trades: got,
    } = one(&buf)
    else {
        panic!("not SetTrades");
    };
    assert!(append);
    assert_eq!(got.len(), 2);
    assert_eq!(got.iter().collect::<Vec<_>>(), trades);

    let first = 16;
    for (at, value) in [
        (first + 32, 2),  // side
        (first + 36, 2),  // an unknown flag
        (first + 40, 2),  // result
        (first + 44, 65), // label too long
        (8, 2),           // mode
        (12, 3),          // more trades than bytes
        (12, 1),          // fewer trades than bytes
    ] {
        assert_eq!(
            accepted(&with_u32(&buf, at, value)),
            BAD,
            "u32 {value} at {at}"
        );
    }
    // The exit before the entry.
    let mut early = buf.clone();
    early[first + 16..first + 24].copy_from_slice(&500i64.to_le_bytes());
    assert_eq!(accepted(&early), BAD);
    // An open trade with an exit time.
    let second = first + 56;
    let mut open = buf.clone();
    open[second + 16..second + 24].copy_from_slice(&7_000i64.to_le_bytes());
    assert_eq!(accepted(&open), BAD);
    assert_eq!(accepted(&with_f64(&buf, first + 8, f64::NAN)), BAD);
    assert_eq!(accepted(&with_f64(&buf, first + 24, f64::NAN)), BAD);
}

#[test]
fn removes_and_clear_have_their_bytes() {
    let mut buf = Vec::new();
    encode_remove_order_line(&mut buf, 7);
    encode_remove_position_line(&mut buf, 8);
    encode_clear_trading(&mut buf, 5);
    assert_eq!(
        buf,
        [
            [0x51, 0, 0, 0, 8, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0],
            [0x53, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0],
            [0x55, 0, 0, 0, 8, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0],
        ]
        .concat()
    );
    let commands: Vec<_> = decode_commands(&buf).unwrap().collect();
    assert_eq!(
        commands,
        [
            Command::RemoveOrderLine { id: 7 },
            Command::RemovePositionLine { id: 8 },
            Command::ClearTrading { scope: 5 },
        ]
    );
    let clear = &buf[32..];
    for scope in [0, 8] {
        assert_eq!(accepted(&with_u32(clear, 8, scope)), BAD);
    }
    assert_eq!(accepted(&with_u32(clear, 12, 1)), BAD);
    assert_eq!(accepted(&with_u32(&buf[..16], 8, 0)), BAD);
}

#[test]
fn the_events_have_their_bytes_and_dump() {
    let mut list = EventList::new();
    list.order_line_dragged(7, 1, 102.25, DragPhase::Moving);
    list.order_cancel_clicked(7);
    list.position_close_clicked(1);
    list.position_level_dragged(1, 0, 104.5, DragPhase::Done);
    list.trade_clicked(0);
    let bytes = list.as_bytes();
    assert_eq!(bytes.len(), 32 + 16 + 16 + 32 + 16);
    let mut want = vec![0x40, 0x02, 0, 0, 24, 0, 0, 0, 7, 0, 0, 0, 1, 0, 0, 0];
    want.extend_from_slice(&102.25f64.to_le_bytes());
    want.extend_from_slice(&[0; 8]);
    assert_eq!(&bytes[..32], &want[..]);
    assert_eq!(
        decode_events(bytes).unwrap(),
        [
            Event::OrderLineDragged {
                id: 7,
                which: 1,
                price: 102.25,
                phase: DragPhase::Moving
            },
            Event::OrderCancelClicked { id: 7 },
            Event::PositionCloseClicked { id: 1 },
            Event::PositionLevelDragged {
                id: 1,
                which: 0,
                price: 104.5,
                phase: DragPhase::Done
            },
            Event::TradeClicked { index: 0 },
        ]
    );
    assert_eq!(
        dump_events(bytes),
        "order-line-dragged id=7 which=1 price=102.25 moving\n\
         order-cancel-clicked id=7\n\
         position-close-clicked id=1\n\
         position-level-dragged id=1 which=0 price=104.5 done\n\
         trade-clicked index=0\n"
    );

    let dragged = &bytes[..32];
    for (at, value) in [(8, 0), (12, 2), (24, 3), (28, 1)] {
        assert!(
            decode_events(&with_u32(dragged, at, value)).is_err(),
            "u32 {value} at {at}"
        );
    }
    assert!(decode_events(&with_f64(dragged, 16, f64::NAN)).is_err());
    assert!(decode_events(&with_u32(&bytes[32..48], 8, 0)).is_err());
    assert!(decode_events(&with_u32(&bytes[32..48], 12, 1)).is_err());
}

#[test]
fn a_styled_order_line_has_its_style_block_and_round_trips() {
    let style = OrderStyle {
        line_rgba: 0x26a6_9aff,
        body_rgba: 0x1e22_2dff,
        text_rgba: 0xffff_ffff,
        dash: 2,
        line_width: 1.5,
        flags: ORDER_FROM_SINCE,
    };
    let line = OrderLine {
        kind: OrderKind::TakeProfit,
        style: Some(style),
        ..order()
    };
    let mut plain = Vec::new();
    encode_set_order_line(&mut plain, &order());
    let mut buf = Vec::new();
    encode_set_order_line(&mut buf, &line);
    // The same line and 32 bytes of style, with the flag set.
    assert_eq!(buf.len(), plain.len() + 32);
    assert_eq!(buf[8 + 12] & 8, 8);
    assert_eq!(one(&buf), Command::SetOrderLine(line));
    let style_at = plain.len();
    for (at, value) in [
        (12, 4), // dash
        (20, 2), // an unknown style flag
        (24, 1), // reserved
    ] {
        let damaged = with_u32(&buf, style_at + at, value);
        assert_eq!(accepted(&damaged), BAD, "u32 {value} at {at} of the style");
    }
    for width in [-1.0f32, 17.0, f32::NAN] {
        let damaged = with_u32(&buf, style_at + 16, width.to_bits());
        assert_eq!(accepted(&damaged), BAD, "width {width}");
    }
    // The flag without the block, and the block without the flag.
    assert_eq!(accepted(&with_u32(&plain, 8 + 12, 3 | 8)), BAD);
}
