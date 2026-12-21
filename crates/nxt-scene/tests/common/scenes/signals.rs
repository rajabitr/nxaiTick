//! The signal overlay scene: a mapping table and two signals over the sixty bars.

use nxt_protocol::{
    encode_set_signal_map, encode_set_signals, Anchor, AnchorRef, Bar, Direction, DirectionFilter,
    PropKey, PropertyValue, SignalSpec, TemplateSpec, PRESET_LEVELS, TEMPLATE_LABEL_TEXT,
};

use super::{sixty_bars, Host, HOUR};

fn r(time_point: u32, price_source: u32, offset: i32) -> AnchorRef {
    AnchorRef {
        time_point,
        price_source,
        offset,
    }
}

fn point(bars: &[Bar], index: usize, price: f64) -> Anchor {
    Anchor {
        time_ms: bars[index].time_ms,
        price,
    }
}

/// A long and a short signal of one type. The table draws a line between the first two
/// points, a Fibonacci over the last leg of the long ones only, the label at the last point,
/// and the levels preset from the last point on.
pub fn signals_levels() -> String {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);

    let line = [r(0, 0, 0), r(1, 1, 0)];
    let fib = [r(1, 1, 0), r(2, 2, 0)];
    let label = [r(1, 1, 0)];
    let levels = [r(2, 2, 0), r(2, 2, 8)];
    let line_color = [(PropKey::LineColor, PropertyValue::Color(0xF5A6_23FF))];
    let level_colors = [
        (PropKey::LineColor, PropertyValue::Color(0xB2B5_BEFF)),
        (PropKey::StopColor, PropertyValue::Color(0xF236_45FF)),
        (PropKey::TargetColor, PropertyValue::Color(0x0898_81FF)),
    ];
    let text = TemplateSpec {
        tool: 50,
        flags: TEMPLATE_LABEL_TEXT,
        direction: DirectionFilter::Any,
        anchors: &label,
        properties: &[],
    };
    let mut commands = Vec::new();
    encode_set_signal_map(
        &mut commands,
        "swing",
        &[
            TemplateSpec {
                tool: 10,
                flags: 0,
                direction: DirectionFilter::Any,
                anchors: &line,
                properties: &line_color,
            },
            TemplateSpec {
                tool: 70,
                flags: 0,
                direction: DirectionFilter::Long,
                anchors: &fib,
                properties: &[],
            },
            TemplateSpec {
                tool: PRESET_LEVELS,
                flags: 0,
                direction: DirectionFilter::Any,
                anchors: &levels,
                properties: &level_colors,
            },
            text,
        ],
    );

    // Short, in the fall: a high, a low, a bounce; the levels hang off the bounce.
    let (top, bottom, bounce) = (bars[3].high, bars[12].low, bars[18].high);
    let drop = bounce - bottom;
    let short_points = [
        point(&bars, 3, top),
        point(&bars, 12, bottom),
        point(&bars, 18, bounce),
    ];
    let short_targets = [bottom, bottom - 0.5 * drop];
    // Long, in the rise: a low, a high, a pullback.
    let (low, high, back) = (bars[25].low, bars[44].high, bars[49].low);
    let range = high - back;
    let long_points = [
        point(&bars, 25, low),
        point(&bars, 44, high),
        point(&bars, 49, back),
    ];
    let long_targets = [high, high + 0.5 * range];
    encode_set_signals(
        &mut commands,
        false,
        &[
            SignalSpec {
                id: 1,
                kind: "swing",
                direction: Direction::Long,
                points: &long_points,
                entry: Some(back + 0.4 * range),
                stop: Some(back - 0.15 * range),
                targets: &long_targets,
                label: "Long",
            },
            SignalSpec {
                id: 2,
                kind: "swing",
                direction: Direction::Short,
                points: &short_points,
                entry: Some(bounce - 0.4 * drop),
                stop: Some(bounce + 0.15 * drop),
                targets: &short_targets,
                label: "Short",
            },
        ],
    );
    host.run(&commands);
    host.transcript.clone()
}
