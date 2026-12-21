//! The messages of panes, chart types and indicators: commands 0x0010 to 0x001C, the draw
//! operations Polyline and Polygon and the event SourceError. Byte layouts, round trips and
//! every rule that makes a decoder refuse one.

mod common;

use common::{message, raw, with_f32, with_f64, with_i64, with_u32};
use nxt_protocol::{
    check_frame, decode_commands, decode_display_list, decode_events, dump_display_list,
    dump_events, encode_add_compare, encode_add_custom_source, encode_add_indicator,
    encode_add_pane, encode_remove_pane, encode_remove_source, encode_set_chart_type,
    encode_set_chart_type_params, encode_set_indicator_params, encode_set_pane_weights,
    encode_set_plot_data, encode_set_plot_style, encode_set_scale_mode, encode_set_style, tag, Bar,
    ChartType, Command, Dash, DecodeError, DisplayList, DrawOp, Event, EventList, PlotKind,
    PlotStyle, ScaleMode, Side, StyleKey, DEFAULT_PANE, MAX_CUSTOM_PLOTS, MAX_PLOT_WIDTH,
};
use nxt_protocol::{
    ChartParams, CHART_MODE_ATR, CHART_MODE_FIXED, CHART_MODE_PERCENT, MAX_CHART_ATR_LENGTH,
    MAX_CHART_COUNT, RENKO_WICKS,
};

fn decode(buf: &[u8]) -> Result<Vec<Command<'_>>, DecodeError> {
    decode_commands(buf).map(Iterator::collect)
}

fn one(buf: &[u8]) -> Command<'_> {
    let mut commands = decode(buf).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(commands.len(), 1);
    commands.remove(0)
}

fn bad(buf: &[u8]) {
    assert_eq!(decode(buf), Err(DecodeError::BadPayload));
}

/// Words and floats in a row, little-endian, as the tables of the specification list them.
fn words(fields: &[u32]) -> Vec<u8> {
    fields.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn bar(time_ms: i64) -> Bar {
    Bar {
        time_ms,
        open: 100.0,
        high: 110.5,
        low: 99.5,
        close: 105.25,
        volume: 1200.0,
    }
}

#[test]
fn the_tags_are_those_of_the_specification() {
    let tags = [
        tag::CMD_SET_CHART_TYPE,
        tag::CMD_ADD_PANE,
        tag::CMD_REMOVE_PANE,
        tag::CMD_SET_PANE_WEIGHTS,
        tag::CMD_SET_SCALE_MODE,
        tag::CMD_ADD_INDICATOR,
        tag::CMD_SET_INDICATOR_PARAMS,
        tag::CMD_REMOVE_SOURCE,
        tag::CMD_SET_PLOT_STYLE,
        tag::CMD_ADD_CUSTOM_SOURCE,
        tag::CMD_SET_PLOT_DATA,
        tag::CMD_ADD_COMPARE,
        tag::CMD_SET_STYLE,
    ];
    assert_eq!(tags, core::array::from_fn(|i| 0x0010 + i as u16));
    assert_eq!(tag::DRAW_POLYLINE, 0x0107);
    assert_eq!(tag::DRAW_POLYGON, 0x0108);
    assert_eq!(tag::EVENT_SOURCE_ERROR, 0x0205);
    assert_eq!(DEFAULT_PANE, 0xFFFF_FFFF);
}

#[test]
fn the_numbers_of_the_enums_are_those_of_the_specification() {
    let types = [
        (ChartType::Candles, 0),
        (ChartType::HollowCandles, 1),
        (ChartType::Bars, 2),
        (ChartType::Line, 3),
        (ChartType::StepLine, 4),
        (ChartType::Area, 5),
        (ChartType::Baseline, 6),
        (ChartType::HighLow, 7),
        (ChartType::Columns, 8),
        (ChartType::HeikinAshi, 9),
        (ChartType::Renko, 10),
        (ChartType::Kagi, 11),
        (ChartType::LineBreak, 12),
        (ChartType::PointFigure, 13),
    ];
    for (chart_type, number) in types {
        assert_eq!(chart_type as u32, number);
        assert_eq!(ChartType::from_wire(number), Some(chart_type));
        assert_eq!(chart_type.is_derived(), number >= 10);
    }
    assert_eq!(ChartType::from_wire(14), None);
    assert_eq!(
        (
            CHART_MODE_FIXED,
            CHART_MODE_ATR,
            CHART_MODE_PERCENT,
            RENKO_WICKS
        ),
        (0, 1, 2, 1)
    );
    assert_eq!((Side::Right as u32, Side::Left as u32), (0, 1));
    assert_eq!(
        [
            ScaleMode::Normal,
            ScaleMode::Log,
            ScaleMode::Percent,
            ScaleMode::Indexed
        ]
        .map(|mode| mode as u32),
        [0, 1, 2, 3]
    );
    assert_eq!(
        [
            PlotKind::Line,
            PlotKind::StepLine,
            PlotKind::Histogram,
            PlotKind::Columns,
            PlotKind::Dots,
            PlotKind::Level,
            PlotKind::Hidden
        ]
        .map(|kind| kind as u32),
        [0, 1, 2, 3, 4, 5, 6]
    );
    assert_eq!(StyleKey::Background as u32, 0);
    assert_eq!(StyleKey::Line as u32, 14);
    assert_eq!(StyleKey::Level as u32, 18);
    assert_eq!(StyleKey::Plot7 as u32, 26);
    assert_eq!(StyleKey::Buy as u32, 27);
    assert_eq!(StyleKey::Loss as u32, 30);
    assert_eq!(StyleKey::from_wire(31), None);
    for key in 0..=30 {
        assert!(StyleKey::from_wire(key).is_some(), "{key}");
    }
}

// --- SetChartType ---

#[test]
fn set_chart_type_bytes() {
    let mut out = Vec::new();
    encode_set_chart_type(&mut out, ChartType::Area);
    assert_eq!(out, message(tag::CMD_SET_CHART_TYPE, &words(&[5, 0])));
    assert_eq!(
        one(&out),
        Command::SetChartType {
            chart_type: ChartType::Area,
            params: ChartParams::NONE,
        }
    );
    // Parameters given to a type that takes none are not sent.
    let mut with = Vec::new();
    let params = ChartParams {
        value: 3.0,
        ..ChartParams::NONE
    };
    encode_set_chart_type_params(&mut with, ChartType::Area, params);
    assert_eq!(with, out);
}

#[test]
fn set_chart_type_refuses_an_unknown_type_a_reserved_word_and_a_wrong_length() {
    bad(&message(tag::CMD_SET_CHART_TYPE, &words(&[14, 0])));
    bad(&message(tag::CMD_SET_CHART_TYPE, &words(&[0, 1])));
    bad(&message(tag::CMD_SET_CHART_TYPE, &words(&[0, 0, 0, 0])));
    bad(&raw(tag::CMD_SET_CHART_TYPE, 1, 8, &words(&[0, 0])));
    // A type with parameters in the short form, and one without in the long form.
    bad(&message(tag::CMD_SET_CHART_TYPE, &words(&[10, 0])));
    bad(&message(
        tag::CMD_SET_CHART_TYPE,
        &words(&[3, 0, 0, 0, 0, 0]),
    ));
    bad(&message(tag::CMD_SET_CHART_TYPE, &[]));
}

/// The 32 bytes of a SetChartType with parameters.
fn chart_type_with(chart_type: u32, mode: u32, value: f64, count: u32, flags: u32) -> Vec<u8> {
    let mut payload = words(&[chart_type, mode]);
    payload.extend_from_slice(&value.to_le_bytes());
    payload.extend(words(&[count, flags]));
    message(tag::CMD_SET_CHART_TYPE, &payload)
}

#[test]
fn set_chart_type_with_parameters_bytes() {
    let renko = ChartParams {
        mode: CHART_MODE_FIXED,
        value: 2.5,
        count: 0,
        flags: RENKO_WICKS,
    };
    let mut out = Vec::new();
    encode_set_chart_type_params(&mut out, ChartType::Renko, renko);
    assert_eq!(out, chart_type_with(10, 0, 2.5, 0, 1));
    assert_eq!(out.len(), 32);
    assert_eq!(
        one(&out),
        Command::SetChartType {
            chart_type: ChartType::Renko,
            params: renko,
        }
    );
    // The defaults: ATR 14 for Renko and Kagi, three lines, a box of 1 with three boxes.
    for (chart_type, expected) in [
        (ChartType::Renko, chart_type_with(10, 1, 0.0, 14, 0)),
        (ChartType::Kagi, chart_type_with(11, 1, 0.0, 14, 0)),
        (ChartType::LineBreak, chart_type_with(12, 0, 0.0, 3, 0)),
        (ChartType::PointFigure, chart_type_with(13, 0, 1.0, 3, 0)),
    ] {
        let mut out = Vec::new();
        encode_set_chart_type(&mut out, chart_type);
        assert_eq!(out, expected, "{chart_type:?}");
        assert_eq!(
            one(&out),
            Command::SetChartType {
                chart_type,
                params: ChartParams::default_for(chart_type),
            }
        );
    }
}

#[test]
fn set_chart_type_accepts_every_documented_parameter_set() {
    let good = [
        chart_type_with(10, 0, 1e-9, 0, 0),
        chart_type_with(10, 0, 1e300, 0, 1),
        chart_type_with(10, 1, 0.0, 1, 1),
        chart_type_with(10, 1, 0.0, MAX_CHART_ATR_LENGTH, 0),
        chart_type_with(11, 0, 0.5, 0, 0),
        chart_type_with(11, 1, 0.0, 7, 0),
        chart_type_with(11, 2, 0.01, 0, 0),
        chart_type_with(11, 2, 100.0, 0, 0),
        chart_type_with(12, 0, 0.0, 1, 0),
        chart_type_with(12, 0, 0.0, MAX_CHART_COUNT, 0),
        chart_type_with(13, 0, 0.25, 1, 0),
        chart_type_with(13, 0, 50.0, MAX_CHART_COUNT, 0),
    ];
    for buf in good {
        let Command::SetChartType { chart_type, params } = one(&buf) else {
            panic!("not a SetChartType");
        };
        assert!(params.valid_for(chart_type));
    }
}

#[test]
fn set_chart_type_refuses_parameters_that_break_a_rule() {
    let wrong = [
        // Renko: a box that is not a positive number, a count in the fixed mode, a value
        // in the ATR mode, an ATR length out of range, an unknown mode or flag.
        chart_type_with(10, 0, 0.0, 0, 0),
        chart_type_with(10, 0, -1.0, 0, 0),
        chart_type_with(10, 0, f64::NAN, 0, 0),
        chart_type_with(10, 0, f64::INFINITY, 0, 0),
        chart_type_with(10, 0, 1.0, 3, 0),
        chart_type_with(10, 1, 1.0, 14, 0),
        chart_type_with(10, 1, 0.0, 0, 0),
        chart_type_with(10, 1, 0.0, MAX_CHART_ATR_LENGTH + 1, 0),
        chart_type_with(10, 2, 1.0, 0, 0),
        chart_type_with(10, 0, 1.0, 0, 2),
        // Kagi: no flags; a percentage above 100.
        chart_type_with(11, 0, 1.0, 0, 1),
        chart_type_with(11, 2, 100.5, 0, 0),
        chart_type_with(11, 2, 0.0, 0, 0),
        chart_type_with(11, 3, 1.0, 0, 0),
        // Line Break: lines from 1 to 10, nothing else.
        chart_type_with(12, 0, 0.0, 0, 0),
        chart_type_with(12, 0, 0.0, MAX_CHART_COUNT + 1, 0),
        chart_type_with(12, 0, 1.0, 3, 0),
        chart_type_with(12, 1, 0.0, 3, 0),
        chart_type_with(12, 0, 0.0, 3, 1),
        // Point & Figure: a box and a reversal from 1 to 10.
        chart_type_with(13, 0, 0.0, 3, 0),
        chart_type_with(13, 0, 1.0, 0, 0),
        chart_type_with(13, 0, 1.0, MAX_CHART_COUNT + 1, 0),
        chart_type_with(13, 1, 0.0, 3, 0),
        chart_type_with(13, 0, 1.0, 3, 1),
    ];
    for (k, buf) in wrong.iter().enumerate() {
        assert_eq!(decode(buf), Err(DecodeError::BadPayload), "case {k}");
    }
}

// --- panes ---

#[test]
fn add_pane_bytes() {
    let mut out = Vec::new();
    encode_add_pane(&mut out, 7, 1.5);
    assert_eq!(
        out,
        message(tag::CMD_ADD_PANE, &words(&[7, 1.5f32.to_bits()]))
    );
    assert_eq!(
        one(&out),
        Command::AddPane {
            pane_id: 7,
            weight: 1.5
        }
    );
}

#[test]
fn add_pane_refuses_the_reserved_ids_and_a_weight_that_is_not_positive() {
    for pane_id in [0, DEFAULT_PANE] {
        let mut out = Vec::new();
        encode_add_pane(&mut out, pane_id, 1.0);
        bad(&out);
    }
    for weight in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut out = Vec::new();
        encode_add_pane(&mut out, 3, weight);
        bad(&out);
    }
}

#[test]
fn remove_pane_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_remove_pane(&mut out, 9);
    assert_eq!(out, message(tag::CMD_REMOVE_PANE, &words(&[9, 0])));
    assert_eq!(one(&out), Command::RemovePane { pane_id: 9 });
    bad(&with_u32(&out, 12, 1));
    bad(&with_u32(&out, 8, 0));
    bad(&with_u32(&out, 8, DEFAULT_PANE));
}

#[test]
fn set_pane_weights_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_set_pane_weights(&mut out, &[(0, 3.0), (4, 1.0)]);
    let expected = words(&[2, 0, 0, 3.0f32.to_bits(), 4, 1.0f32.to_bits()]);
    assert_eq!(out, message(tag::CMD_SET_PANE_WEIGHTS, &expected));
    let Command::SetPaneWeights { weights } = one(&out) else {
        panic!("not SetPaneWeights");
    };
    assert_eq!(weights.iter().collect::<Vec<_>>(), [(0, 3.0), (4, 1.0)]);

    let mut empty = Vec::new();
    encode_set_pane_weights(&mut empty, &[]);
    assert_eq!(decode(&empty).map(|c| c.len()), Ok(1));

    bad(&with_u32(&out, 12, 1));
    bad(&with_u32(&out, 8, 3));
    bad(&with_f32(&out, 20, 0.0));
    bad(&with_f32(&out, 28, f32::NAN));
    bad(&with_u32(&out, 24, DEFAULT_PANE));
}

#[test]
fn set_scale_mode_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_set_scale_mode(&mut out, 2, Side::Left, ScaleMode::Log);
    assert_eq!(out, message(tag::CMD_SET_SCALE_MODE, &words(&[2, 1, 1, 0])));
    assert_eq!(
        one(&out),
        Command::SetScaleMode {
            pane_id: 2,
            side: Side::Left,
            mode: ScaleMode::Log
        }
    );
    // The main pane is a pane like any other here.
    let mut main = Vec::new();
    encode_set_scale_mode(&mut main, 0, Side::Right, ScaleMode::Percent);
    assert_eq!(decode(&main).map(|c| c.len()), Ok(1));

    bad(&with_u32(&out, 8, DEFAULT_PANE));
    bad(&with_u32(&out, 12, 2));
    bad(&with_u32(&out, 16, 4));
    bad(&with_u32(&out, 20, 1));
}

// --- indicators ---

#[test]
fn add_indicator_bytes() {
    let mut out = Vec::new();
    encode_add_indicator(&mut out, 5, 14, DEFAULT_PANE, Side::Right, &[14.0, 0.0]);
    let mut expected = words(&[5, 14, DEFAULT_PANE, 0, 2, 0]);
    expected.extend_from_slice(&14.0f64.to_le_bytes());
    expected.extend_from_slice(&0.0f64.to_le_bytes());
    assert_eq!(out, message(tag::CMD_ADD_INDICATOR, &expected));
    let Command::AddIndicator {
        id,
        kind,
        pane_id,
        side,
        params,
    } = one(&out)
    else {
        panic!("not AddIndicator");
    };
    assert_eq!(
        (id, kind, pane_id, side),
        (5, 14, DEFAULT_PANE, Side::Right)
    );
    assert_eq!(params.iter().collect::<Vec<_>>(), [14.0, 0.0]);
}

#[test]
fn add_indicator_leaves_the_parameters_and_the_kind_to_the_core() {
    // An unknown kind and parameters that are not numbers are the core's to report, with a
    // SourceError: the message itself is valid.
    let mut out = Vec::new();
    encode_add_indicator(
        &mut out,
        5,
        999_999,
        3,
        Side::Left,
        &[f64::NAN, f64::INFINITY],
    );
    assert_eq!(decode(&out).map(|c| c.len()), Ok(1));
}

#[test]
fn add_indicator_refuses_the_reserved_ids_a_bad_side_and_a_wrong_count() {
    let mut out = Vec::new();
    encode_add_indicator(&mut out, 5, 14, 0, Side::Right, &[14.0]);
    bad(&with_u32(&out, 8, 0));
    bad(&with_u32(&out, 8, DEFAULT_PANE));
    bad(&with_u32(&out, 20, 2));
    bad(&with_u32(&out, 24, 2));
    bad(&with_u32(&out, 24, 0));
    bad(&with_u32(&out, 28, 1));
}

#[test]
fn set_indicator_params_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_set_indicator_params(&mut out, 5, &[21.0]);
    let mut expected = words(&[5, 1]);
    expected.extend_from_slice(&21.0f64.to_le_bytes());
    assert_eq!(out, message(tag::CMD_SET_INDICATOR_PARAMS, &expected));
    let Command::SetIndicatorParams { id, params } = one(&out) else {
        panic!("not SetIndicatorParams");
    };
    assert_eq!((id, params.get(0), params.get(1)), (5, Some(21.0), None));
    bad(&with_u32(&out, 8, 0));
    bad(&with_u32(&out, 12, 2));
}

#[test]
fn remove_source_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_remove_source(&mut out, 5);
    assert_eq!(out, message(tag::CMD_REMOVE_SOURCE, &words(&[5, 0])));
    assert_eq!(one(&out), Command::RemoveSource { id: 5 });
    bad(&with_u32(&out, 8, 0));
    bad(&with_u32(&out, 8, DEFAULT_PANE));
    bad(&with_u32(&out, 12, 7));
}

#[test]
fn set_plot_style_bytes() {
    let style = PlotStyle {
        rgba: 0xF59E_0BFF,
        width: 2.0,
        dash: Dash::Dashed,
        hidden: true,
    };
    let mut out = Vec::new();
    encode_set_plot_style(&mut out, 5, 1, &style);
    let expected = words(&[5, 1, 0xF59E_0BFF, 2.0f32.to_bits(), 1, 1]);
    assert_eq!(out, message(tag::CMD_SET_PLOT_STYLE, &expected));
    assert_eq!(
        one(&out),
        Command::SetPlotStyle {
            id: 5,
            plot: 1,
            style
        }
    );
}

#[test]
fn set_plot_style_refuses_a_width_out_of_range_a_dash_and_flags_it_does_not_know() {
    let style = PlotStyle {
        rgba: 1,
        width: 1.0,
        dash: Dash::Solid,
        hidden: false,
    };
    let mut out = Vec::new();
    encode_set_plot_style(&mut out, 5, 0, &style);
    assert_eq!(decode(&out).map(|c| c.len()), Ok(1));
    for width in [0.0, -1.0, MAX_PLOT_WIDTH * 1.01, f32::NAN, f32::INFINITY] {
        bad(&with_f32(&out, 20, width));
    }
    assert_eq!(
        decode(&with_f32(&out, 20, MAX_PLOT_WIDTH)).map(|c| c.len()),
        Ok(1)
    );
    bad(&with_u32(&out, 24, 3));
    bad(&with_u32(&out, 28, 2));
    bad(&with_u32(&out, 8, 0));
}

// --- host-computed sources ---

#[test]
fn add_custom_source_bytes() {
    let mut out = Vec::new();
    encode_add_custom_source(
        &mut out,
        8,
        DEFAULT_PANE,
        Side::Right,
        &[
            (PlotKind::Line, 0x3B82_F6FF),
            (PlotKind::Histogram, 0x22C5_5EFF),
        ],
        "my-ma",
    );
    let mut expected = words(&[8, DEFAULT_PANE, 0, 2, 5, 0, 0, 0x3B82_F6FF, 2, 0x22C5_5EFF]);
    expected.extend_from_slice(b"my-ma\0\0\0");
    assert_eq!(out, message(tag::CMD_ADD_CUSTOM_SOURCE, &expected));
    let Command::AddCustomSource {
        id,
        pane_id,
        side,
        plots,
        name,
    } = one(&out)
    else {
        panic!("not AddCustomSource");
    };
    assert_eq!(
        (id, pane_id, side, name),
        (8, DEFAULT_PANE, Side::Right, "my-ma")
    );
    assert_eq!(
        plots.iter().collect::<Vec<_>>(),
        [
            (PlotKind::Line, 0x3B82_F6FF),
            (PlotKind::Histogram, 0x22C5_5EFF)
        ]
    );
}

#[test]
fn add_custom_source_refuses_bad_counts_kinds_names_and_reserved_words() {
    let mut out = Vec::new();
    encode_add_custom_source(&mut out, 8, 0, Side::Left, &[(PlotKind::Dots, 1)], "abc");
    assert_eq!(decode(&out).map(|c| c.len()), Ok(1));
    // Reserved id, side, plot count 0 and too many, reserved word, kind, padding, name length.
    bad(&with_u32(&out, 8, 0));
    bad(&with_u32(&out, 16, 2));
    bad(&with_u32(&out, 20, 0));
    bad(&with_u32(&out, 20, 2));
    bad(&with_u32(&out, 28, 1));
    bad(&with_u32(&out, 32, 7));
    bad(&with_u32(&out, 44, 1));
    bad(&with_u32(&out, 24, 9));
    bad(&with_u32(&out, 24, 2));

    let plots = vec![(PlotKind::Line, 0); MAX_CUSTOM_PLOTS as usize];
    let mut most = Vec::new();
    encode_add_custom_source(&mut most, 8, 0, Side::Right, &plots, "");
    assert_eq!(decode(&most).map(|c| c.len()), Ok(1));
    let mut too_many = Vec::new();
    let plots = vec![(PlotKind::Line, 0); MAX_CUSTOM_PLOTS as usize + 1];
    encode_add_custom_source(&mut too_many, 8, 0, Side::Right, &plots, "");
    bad(&too_many);
}

#[test]
fn set_plot_data_bytes() {
    let mut out = Vec::new();
    encode_set_plot_data(&mut out, 8, 0, -2, &[1.5, f64::NAN]);
    let mut expected = words(&[8, 0, (-2i32) as u32, 2]);
    expected.extend_from_slice(&1.5f64.to_le_bytes());
    expected.extend_from_slice(&f64::NAN.to_le_bytes());
    assert_eq!(out, message(tag::CMD_SET_PLOT_DATA, &expected));
    let Command::SetPlotData {
        id,
        plot,
        start_index,
        values,
    } = one(&out)
    else {
        panic!("not SetPlotData");
    };
    assert_eq!((id, plot, start_index), (8, 0, -2));
    assert_eq!(values.get(0), Some(1.5));
    assert!(values.get(1).is_some_and(f64::is_nan));
}

#[test]
fn set_plot_data_accepts_nan_but_refuses_an_infinity() {
    let mut out = Vec::new();
    encode_set_plot_data(&mut out, 8, 0, 0, &[1.0, 2.0]);
    for value in [f64::INFINITY, f64::NEG_INFINITY] {
        bad(&with_f64(&out, 24, value));
        bad(&with_f64(&out, 32, value));
    }
    bad(&with_u32(&out, 8, 0));
    bad(&with_u32(&out, 20, 3));
}

#[test]
fn add_compare_bytes() {
    let mut out = Vec::new();
    encode_add_compare(&mut out, 9, 0xA855_F7FF, 60_000, &[bar(1_000)], "ETHUSDT");
    let mut expected = words(&[9, 0xA855_F7FF]);
    expected.extend_from_slice(&60_000i64.to_le_bytes());
    expected.extend(words(&[1, 7]));
    expected.extend_from_slice(&1_000i64.to_le_bytes());
    for value in [100.0f64, 110.5, 99.5, 105.25, 1200.0] {
        expected.extend_from_slice(&value.to_le_bytes());
    }
    expected.extend_from_slice(b"ETHUSDT\0");
    assert_eq!(out, message(tag::CMD_ADD_COMPARE, &expected));
    let Command::AddCompare {
        id,
        rgba,
        interval_ms,
        bars,
        name,
    } = one(&out)
    else {
        panic!("not AddCompare");
    };
    assert_eq!(
        (id, rgba, interval_ms, name),
        (9, 0xA855_F7FF, 60_000, "ETHUSDT")
    );
    assert_eq!(bars.iter().collect::<Vec<_>>(), [bar(1_000)]);
}

#[test]
fn add_compare_refuses_what_set_bars_refuses() {
    let mut out = Vec::new();
    encode_add_compare(&mut out, 9, 0, 60_000, &[bar(1_000), bar(2_000)], "");
    assert_eq!(decode(&out).map(|c| c.len()), Ok(1));
    bad(&with_u32(&out, 8, 0));
    bad(&with_i64(&out, 16, 0));
    bad(&with_i64(&out, 16, -60_000));
    // Times that do not increase, a value that is not finite.
    bad(&with_i64(&out, 32 + 48, 1_000));
    bad(&with_f64(&out, 32 + 8, f64::NAN));
    // A count that does not match the bars, a name longer than the payload.
    bad(&with_u32(&out, 24, 3));
    bad(&with_u32(&out, 24, 1));
    bad(&with_u32(&out, 28, 1));
    bad(&with_u32(&out, 24, u32::MAX));
}

#[test]
fn set_style_bytes_and_refusals() {
    let mut out = Vec::new();
    encode_set_style(&mut out, StyleKey::Up, 0x22C5_5EFF);
    assert_eq!(out, message(tag::CMD_SET_STYLE, &words(&[4, 0x22C5_5EFF])));
    assert_eq!(
        one(&out),
        Command::SetStyle {
            key: StyleKey::Up,
            rgba: 0x22C5_5EFF
        }
    );
    bad(&with_u32(&out, 8, 31));
    bad(&message(tag::CMD_SET_STYLE, &words(&[4, 0, 0, 0])));
}

#[test]
fn no_chart_command_takes_a_flag() {
    let mut buffers = Vec::new();
    let mut out = Vec::new();
    encode_set_chart_type(&mut out, ChartType::Line);
    buffers.push(out);
    let mut out = Vec::new();
    encode_remove_source(&mut out, 1);
    buffers.push(out);
    let mut out = Vec::new();
    encode_set_style(&mut out, StyleKey::Grid, 0);
    buffers.push(out);
    for buf in buffers {
        for flags in [1u16, 2, 0x8000] {
            let mut flagged = buf.clone();
            flagged[2..4].copy_from_slice(&flags.to_le_bytes());
            bad(&flagged);
        }
    }
}

#[test]
fn every_short_payload_of_a_chart_command_is_refused() {
    for tag in 0x0010..=0x001C_u16 {
        assert_eq!(
            decode(&raw(tag, 0, 0, &[])),
            Err(DecodeError::BadPayload),
            "{tag:#06x}"
        );
    }
}

// --- draw operations ---

#[test]
fn polyline_bytes() {
    let mut list = DisplayList::new();
    list.polyline(0xF59E_0BFF, 1.5, Dash::Dotted, &[[0.0, 10.0], [5.0, 12.5]]);
    let expected = words(&[
        0xF59E_0BFF,
        2,
        1.5f32.to_bits(),
        2,
        0,
        10.0f32.to_bits(),
        5.0f32.to_bits(),
        12.5f32.to_bits(),
    ]);
    assert_eq!(list.as_bytes(), message(tag::DRAW_POLYLINE, &expected));
    assert_eq!(
        decode_display_list(list.as_bytes()),
        Ok(vec![DrawOp::Polyline {
            rgba: 0xF59E_0BFF,
            width: 1.5,
            dash: Dash::Dotted,
            points: vec![[0.0, 10.0], [5.0, 12.5]],
        }])
    );
    assert_eq!(
        dump_display_list(list.as_bytes()),
        "polyline #f59e0bff w=1.5 dash=dotted n=2 [0,10] [5,12.5]\n"
    );
}

#[test]
fn polygon_bytes() {
    let mut list = DisplayList::new();
    list.polygon(0x3B82_F633, &[[0.0, 0.0], [5.0, 0.0], [5.0, 5.0]]);
    let expected = words(&[
        0x3B82_F633,
        3,
        0,
        0,
        5.0f32.to_bits(),
        0,
        5.0f32.to_bits(),
        5.0f32.to_bits(),
    ]);
    assert_eq!(list.as_bytes(), message(tag::DRAW_POLYGON, &expected));
    assert_eq!(
        dump_display_list(list.as_bytes()),
        "polygon #3b82f633 n=3 [0,0] [5,0] [5,5]\n"
    );
}

#[test]
fn empty_polylines_and_polygons_are_valid() {
    let mut list = DisplayList::new();
    list.polyline(1, 1.0, Dash::Solid, &[]);
    list.polygon(2, &[]);
    assert_eq!(list.as_bytes().len(), 24 + 16);
    assert_eq!(
        decode_display_list(list.as_bytes()).map(|ops| ops.len()),
        Ok(2)
    );
}

#[test]
fn a_polyline_or_polygon_whose_count_disagrees_with_its_length_is_refused() {
    let mut list = DisplayList::new();
    list.polyline(1, 1.0, Dash::Solid, &[[1.0, 2.0]]);
    let polyline = list.as_bytes().to_vec();
    let refused = |buf: &[u8]| {
        assert_eq!(decode_display_list(buf), Err(DecodeError::BadPayload));
    };
    refused(&with_u32(&polyline, 12, 2));
    refused(&with_u32(&polyline, 12, 0));
    refused(&with_u32(&polyline, 12, u32::MAX));
    refused(&with_u32(&polyline, 20, 3));
    refused(&message(tag::DRAW_POLYLINE, &[0; 8]));

    let mut list = DisplayList::new();
    list.polygon(1, &[[1.0, 2.0]]);
    let polygon = list.as_bytes().to_vec();
    refused(&with_u32(&polygon, 12, 2));
    refused(&message(tag::DRAW_POLYGON, &[]));
}

#[test]
fn polylines_and_polygons_are_operations_for_the_frame_rules() {
    let mut list = DisplayList::new();
    list.polygon(1, &[[0.0, 0.0]]);
    list.layer(0, true);
    list.layer(1, true);
    assert!(check_frame(list.as_bytes()).is_err());

    let mut list = DisplayList::new();
    list.layer(0, false);
    list.polyline(1, 1.0, Dash::Solid, &[]);
    list.layer(1, true);
    assert!(check_frame(list.as_bytes()).is_err());

    let mut list = DisplayList::new();
    list.layer(0, true);
    list.polyline(1, 1.0, Dash::Solid, &[[1.0, 1.0], [2.0, 2.0]]);
    list.polygon(1, &[[1.0, 1.0], [2.0, 2.0], [3.0, 1.0]]);
    list.layer(1, true);
    list.layer(2, true);
    assert_eq!(check_frame(list.as_bytes()), Ok(()));
}

// --- events ---

#[test]
fn source_error_bytes() {
    let mut events = EventList::new();
    events.source_error(7, 4, "length out of range");
    let mut expected = words(&[7, 4, 19, 0]);
    expected.extend_from_slice(b"length out of range\0\0\0\0\0");
    assert_eq!(
        events.as_bytes(),
        message(tag::EVENT_SOURCE_ERROR, &expected)
    );
    assert_eq!(
        decode_events(events.as_bytes()),
        Ok(vec![Event::SourceError {
            id: 7,
            code: 4,
            message: "length out of range".to_owned()
        }])
    );
    assert_eq!(
        dump_events(events.as_bytes()),
        "source-error id=7 code=4 \"length out of range\"\n"
    );
}

#[test]
fn a_source_error_with_bad_framing_of_its_message_is_refused() {
    let mut events = EventList::new();
    events.source_error(7, 4, "abc");
    let buf = events.as_bytes().to_vec();
    let refused = |buf: &[u8]| {
        assert_eq!(decode_events(buf), Err(DecodeError::BadPayload));
    };
    refused(&with_u32(&buf, 20, 1));
    refused(&with_u32(&buf, 16, 2));
    refused(&with_u32(&buf, 16, 9));
    refused(&with_u32(&buf, 24, u32::from_le_bytes([0xFF, 0xFE, 0, 0])));
    refused(&with_u32(
        &buf,
        24,
        u32::from_le_bytes([b'a', b'b', b'c', 1]),
    ));
    refused(&message(tag::EVENT_SOURCE_ERROR, &[0; 8]));
}
