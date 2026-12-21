//! Text dumps of a display list and of an events buffer, for golden tests: a frame is
//! compared with a readable file, and a difference shows as changed lines.

use crate::draw::draw_op;
use crate::events::event;
use crate::wire::Messages;
use crate::{DecodeError, DrawOp, DrawingRecord, Event, OwnedValue};
use std::fmt::{Result, Write};

/// Writes `text` between double quotes. A quote and a backslash get a backslash in front,
/// and a control character is written as `\u{…}`, so a string never breaks its line and the
/// result does not depend on the Rust version.
fn quoted(out: &mut String, text: &str) -> Result {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => write!(out, "\\u{{{:x}}}", c as u32)?,
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(())
}

/// Writes ` [a,b,c,d]` for each item. `{}` prints an `f32` with the fewest digits that read
/// back as the same value.
fn quads(out: &mut String, quads: &[[f32; 4]]) -> Result {
    for [a, b, c, d] in quads {
        write!(out, " [{a},{b},{c},{d}]")?;
    }
    Ok(())
}

/// Writes ` [x,y]` for each point.
fn pairs(out: &mut String, points: &[[f32; 2]]) -> Result {
    for [x, y] in points {
        write!(out, " [{x},{y}]")?;
    }
    Ok(())
}

fn draw_line(out: &mut String, op: &DrawOp) -> Result {
    match op {
        DrawOp::RectBatch { rgba, rects } => {
            write!(out, "rects #{rgba:08x} n={}", rects.len())?;
            quads(out, rects)
        }
        DrawOp::Lines {
            rgba,
            width,
            dash,
            lines,
        } => {
            let dash = dash.name();
            write!(
                out,
                "lines #{rgba:08x} w={width} dash={dash} n={}",
                lines.len()
            )?;
            quads(out, lines)
        }
        DrawOp::Layer { layer, repaint } => {
            let what = if *repaint { "repaint" } else { "keep" };
            write!(out, "layer {layer} {what}")
        }
        DrawOp::Text { style, x, y, text } => {
            write!(
                out,
                "text #{:08x} font={} size={} align={} baseline={} at {x},{y} ",
                style.rgba,
                style.font,
                style.size,
                style.align.name(),
                style.baseline.name(),
            )?;
            quoted(out, text)
        }
        DrawOp::ClipSet {
            x,
            y,
            width,
            height,
        } => write!(out, "clip {x},{y},{width},{height}"),
        DrawOp::ClipClear => write!(out, "clip none"),
        DrawOp::Polyline {
            rgba,
            width,
            dash,
            points,
        } => {
            let dash = dash.name();
            write!(
                out,
                "polyline #{rgba:08x} w={width} dash={dash} n={}",
                points.len()
            )?;
            pairs(out, points)
        }
        DrawOp::Polygon { rgba, points } => {
            write!(out, "polygon #{rgba:08x} n={}", points.len())?;
            pairs(out, points)
        }
        DrawOp::Path {
            fill,
            stroke,
            width,
            dash,
            verbs,
            points,
        } => {
            write!(
                out,
                "path fill=#{fill:08x} stroke=#{stroke:08x} w={width} dash={}",
                dash.name()
            )?;
            let mut at = 0;
            for verb in verbs {
                write!(out, " {}", verb.name())?;
                for [x, y] in points.iter().skip(at).take(verb.points()) {
                    write!(out, " {x},{y}")?;
                }
                at += verb.points();
            }
            Ok(())
        }
    }
}

/// Writes a drawing record: its fixed fields, its anchors and its properties.
fn record_line(out: &mut String, name: &str, record: &DrawingRecord) -> Result {
    let header = &record.header;
    write!(
        out,
        "{name} id={} tool={} pane={} flags={} z={} anchors=",
        header.id, header.tool, header.pane, header.flags, header.z
    )?;
    for (k, anchor) in record.anchors.iter().enumerate() {
        let sep = if k == 0 { "" } else { ";" };
        write!(out, "{sep}{},{}", anchor.time_ms, anchor.price)?;
    }
    for (key, value) in &record.properties {
        write!(out, " {}=", key.name())?;
        match value {
            OwnedValue::Color(rgba) => write!(out, "#{rgba:08x}")?,
            OwnedValue::Number(number) => write!(out, "{number}")?,
            OwnedValue::Integer(integer) => write!(out, "{integer}")?,
            OwnedValue::Boolean(flag) => write!(out, "{flag}")?,
            OwnedValue::Text(text) => quoted(out, text)?,
            OwnedValue::Levels(levels) => {
                out.push('[');
                for (k, (ratio, rgba, visible, label)) in levels.iter().enumerate() {
                    let sep = if k == 0 { "" } else { " " };
                    let shown = if *visible { "" } else { "!" };
                    write!(out, "{sep}{shown}{ratio}#{rgba:08x}")?;
                    if let Some(label) = label {
                        quoted(out, label)?;
                    }
                }
                out.push(']');
            }
        }
    }
    Ok(())
}

fn event_line(out: &mut String, event: &Event) -> Result {
    match event {
        Event::MeasureText { font, size, text } => {
            write!(out, "measure font={font} size={size} ")?;
            quoted(out, text)
        }
        Event::Cursor { cursor } => write!(out, "cursor {}", cursor.name()),
        Event::NeedHistory { before_ms, count } => {
            write!(out, "need-history before={before_ms} count={count}")
        }
        Event::RangeChanged {
            from_ms,
            to_ms,
            first_index,
            last_index,
        } => write!(
            out,
            "range from={from_ms} to={to_ms} first={first_index} last={last_index}"
        ),
        Event::SourceError { id, code, message } => {
            write!(out, "source-error id={id} code={code} ")?;
            quoted(out, message)
        }
        Event::DrawingCreated(record) => record_line(out, "drawing-created", record),
        Event::DrawingChanged(record) => record_line(out, "drawing-changed", record),
        Event::DrawingRemoved { id } => write!(out, "drawing-removed id={id}"),
        Event::SelectionChanged { id } => write!(out, "selection id={id}"),
        Event::ToolChanged { tool, stays } => write!(out, "tool {tool} stays={stays}"),
        Event::Exported { request_id, json } => {
            write!(out, "exported request={request_id} ")?;
            quoted(out, json)
        }
        Event::DrawingRejected { id, code } => {
            write!(out, "drawing-rejected id={id} code={}", code.name())
        }
        Event::AlertFired(a) => {
            write!(
                out,
                "alert-fired alert={} drawing={} time={} price={} line={} {} ",
                a.alert_id,
                a.drawing_id,
                a.time_ms,
                a.price,
                a.line_price,
                a.direction.name()
            )?;
            if a.replayed {
                out.push_str("replayed ");
            }
            quoted(out, &a.label)
        }
        Event::Detected {
            request_id,
            candidates,
        } => {
            write!(
                out,
                "detected request={request_id} count={}",
                candidates.len()
            )?;
            for c in candidates {
                write!(
                    out,
                    " [kind={} score={:.3} pivots={} tool={} ",
                    c.kind,
                    c.score,
                    c.pivots.len(),
                    u32::from_le_bytes([c.record[4], c.record[5], c.record[6], c.record[7]])
                )?;
                quoted(out, &c.label)?;
                out.push(']');
            }
            Ok(())
        }
        Event::SignalClicked { id } => write!(out, "signal-clicked id={id}"),
        Event::Crosshair {
            time_ms,
            index,
            pane,
        } => write!(out, "crosshair time={time_ms} index={index} pane={pane}"),
        Event::Values {
            request_id,
            source_id,
            from_index,
            plot_count,
            count,
            values,
        } => {
            write!(
                out,
                "values request={request_id} source={source_id} from={from_index} plots={plot_count} count={count}"
            )?;
            for value in values {
                write!(out, " {value}")?;
            }
            Ok(())
        }
        Event::ReplayState {
            mode,
            flags,
            cursor_ms,
            speed,
            index,
        } => write!(
            out,
            "replay {} flags={flags} cursor={cursor_ms} speed={speed} index={index}",
            mode.name()
        ),
        Event::NeedSubBars {
            from_ms,
            to_ms,
            interval_ms,
        } => write!(
            out,
            "need-sub-bars from={from_ms} to={to_ms} interval={interval_ms}"
        ),
        Event::OrderLineDragged {
            id,
            which,
            price,
            phase,
        } => write!(
            out,
            "order-line-dragged id={id} which={which} price={price} {}",
            phase.name()
        ),
        Event::OrderCancelClicked { id } => write!(out, "order-cancel-clicked id={id}"),
        Event::PositionCloseClicked { id } => write!(out, "position-close-clicked id={id}"),
        Event::PositionLevelDragged {
            id,
            which,
            price,
            phase,
        } => write!(
            out,
            "position-level-dragged id={id} which={which} price={price} {}",
            phase.name()
        ),
        Event::TradeClicked { index } => write!(out, "trade-clicked index={index}"),
        Event::PanesChanged { panes } => {
            write!(out, "panes-changed")?;
            for pane in panes {
                write!(out, " [pane={} weight={}", pane.pane_id, pane.weight)?;
                for (side, scale) in ["right", "left"].iter().zip(&pane.scales) {
                    write!(out, " {side}={}", scale.mode.name())?;
                    if scale.auto {
                        write!(out, ",auto")?;
                    } else {
                        write!(out, ",{}..{}", scale.from, scale.to)?;
                    }
                }
                write!(out, "]")?;
            }
            Ok(())
        }
    }
}

/// Walks `buf` and writes one line per message. `line` decodes a message and writes its
/// line, or returns `Ok(false)` for a tag it does not know.
fn dump(
    buf: &[u8],
    mut line: impl FnMut(&mut String, u16, &[u8]) -> std::result::Result<bool, DecodeError>,
) -> String {
    let mut out = String::new();
    let mut messages = Messages::new(buf);
    loop {
        let at = buf.len() - messages.remaining();
        let Some(message) = messages.next() else {
            break;
        };
        let written = message.and_then(|(tag, _flags, payload)| {
            let known = line(&mut out, tag, payload)?;
            if !known {
                let _ = write!(out, "skip 0x{tag:04x} len={}", payload.len());
            }
            Ok(())
        });
        if let Err(error) = written {
            let _ = write!(out, "error {error:?} at {at}");
        }
        out.push('\n');
        if written.is_err() {
            break;
        }
    }
    out
}

/// A display list as text, one line per message, each ended by a line feed:
///
/// ```text
/// layer 0 repaint
/// rects #1e293bff n=2 [0,0,800,400] [1,2,3,4]
/// lines #334155ff w=1 dash=dashed n=1 [0,10.5,740,10.5]
/// clip 0,0,740,372
/// clip none
/// text #e2e8f0ff font=0 size=11 align=right baseline=middle at 792,123.5 "46925.65"
/// polyline #f59e0bff w=1.5 dash=solid n=2 [0,10] [5,12.5]
/// polygon #3b82f633 n=3 [0,0] [5,0] [5,5]
/// path fill=#00000000 stroke=#3b82f6ff w=2 dash=solid M 0,0 C 1,2 3,4 5,6 Z
/// layer 1 keep
/// skip 0x01ff len=16
/// ```
///
/// A color is `#rrggbbaa`. A number is printed with the fewest digits that read back as the
/// same `f32` (`12.5`, not `12.500000`). A message with a tag that is not a known draw
/// operation is a `skip` line, since a host skips it.
///
/// The dump of a list that [`decode_display_list`](crate::decode_display_list) rejects holds
/// the lines of the messages before the invalid one and ends with `error <name> at
/// <offset>`: the error and the offset in bytes of the message that caused it.
pub fn dump_display_list(buf: &[u8]) -> String {
    dump(buf, |out, tag, payload| {
        let op = draw_op(tag, payload)?;
        if let Some(op) = &op {
            // Writing to a `String` cannot fail.
            let _ = draw_line(out, op);
        }
        Ok(op.is_some())
    })
}

/// An events buffer as text, in the manner of [`dump_display_list`]:
///
/// ```text
/// measure font=0 size=11 "46925.65"
/// cursor crosshair
/// need-history before=1767225600000 count=300
/// range from=1767225600000 to=1767229140000 first=0 last=59
/// source-error id=7 code=4 "rsi: parameter 0 (length) is 0, but it must be between 1 and 10000"
/// ```
pub fn dump_events(buf: &[u8]) -> String {
    dump(buf, |out, tag, payload| {
        let event = event(tag, payload)?;
        if let Some(event) = &event {
            // Writing to a `String` cannot fail.
            let _ = event_line(out, event);
        }
        Ok(event.is_some())
    })
}
