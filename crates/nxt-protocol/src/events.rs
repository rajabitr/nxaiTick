//! Events: what the core tells a host besides what to paint.

use crate::drawing::{
    owned_record, put_record, record_len, Anchor, DrawingHeader, DrawingRecord, PropKey,
    PropertyValue, RejectCode, TOOL_STAYS,
};
use crate::signals::{
    alert_fired_at, detected_at, put_alert_fired, put_detected, AlertFired, AlertFiredRef,
    CandidateSpec, DetectedCandidate,
};
use crate::wire::{
    f32_at, i64_at, pad8, padded_str_at, put_f32, put_header, put_padded_str, put_u32, u32_at,
    wire_enum, Messages,
};
use crate::{tag, DecodeError};

/// Size of the fixed part of a `MeasureText` payload in bytes: `font`, `size`, `byte_len`
/// and a reserved `u32`.
const MEASURE_TEXT_HEAD_LEN: usize = 16;

/// Size of a `Cursor` payload in bytes.
const CURSOR_LEN: usize = 8;

/// Size of a `NeedHistory` payload in bytes.
const NEED_HISTORY_LEN: usize = 16;

/// Size of a `RangeChanged` payload in bytes.
const RANGE_CHANGED_LEN: usize = 24;

/// Size of the fixed part of a `SourceError` payload in bytes: `id`, `code`, `byte_len` and
/// a reserved `u32`.
const SOURCE_ERROR_HEAD_LEN: usize = 16;

wire_enum! {
    /// The mouse cursor the core wants over the chart. The names are those of CSS.
    Cursor {
        Default = 0 => "default",
        Crosshair = 1 => "crosshair",
        Grab = 2 => "grab",
        Grabbing = 3 => "grabbing",
        /// Resizing up and down, as over the price axis.
        ResizeVertical = 4 => "ns-resize",
        /// Resizing left and right, as over the time axis.
        ResizeHorizontal = 5 => "ew-resize",
        /// Over a drawing that a click selects, or that the eraser removes.
        Pointer = 6 => "pointer",
        /// The zoom tool is armed.
        ZoomIn = 7 => "zoom-in",
        /// No cursor: the dot cursor tool paints its own.
        None = 8 => "none",
    }
}

/// A decoded event. Hosts normally read events straight from the bytes; this type exists for
/// tests and for hosts written in Rust.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The core used an estimate for the width of `text` in font role `font` at `size` CSS
    /// pixels. The host measures it and answers with a `TextMetrics` command.
    MeasureText { font: u32, size: f32, text: String },
    /// The cursor the core wants changed.
    Cursor { cursor: Cursor },
    /// The core wants bars older than `before_ms`, about `count` of them. The host answers
    /// with a `PrependBars` command.
    NeedHistory { before_ms: i64, count: u32 },
    /// The bars in view changed: the times of the first and last visible bars and their
    /// indexes in the displayed series.
    RangeChanged {
        from_ms: i64,
        to_ms: i64,
        first_index: i32,
        last_index: i32,
    },
    /// The indicator `id` rejected its parameters. `code` says why (1 unknown kind, 2 too
    /// many parameters, 3 not finite, 4 out of range, 5 not a whole number, 6 an invalid
    /// combination); `message` says it in English.
    SourceError { id: u32, code: u32, message: String },
    /// A drawing was made: by the user, by an AddDrawing, an import, a clone or an undo.
    DrawingCreated(DrawingRecord),
    /// A drawing changed: its anchors, properties, flags, z or pane.
    DrawingChanged(DrawingRecord),
    /// A drawing was removed.
    DrawingRemoved { id: u32 },
    /// The selected drawing changed; [`NO_DRAWING`](crate::NO_DRAWING) is none.
    SelectionChanged { id: u32 },
    /// The armed tool changed: a tool disarms itself after one drawing unless it stays.
    ToolChanged { tool: u32, stays: bool },
    /// The answer to an ExportDrawings.
    Exported { request_id: u32, json: String },
    /// A drawing command was not applied. `id` is the drawing's, or
    /// [`NO_DRAWING`](crate::NO_DRAWING) for an import.
    DrawingRejected { id: u32, code: RejectCode },
    /// An alert fired.
    AlertFired(AlertFired),
    /// The answer to a Detect: the patterns found, best first.
    Detected {
        request_id: u32,
        candidates: Vec<DetectedCandidate>,
    },
    /// The user clicked a drawing of signal `id`.
    SignalClicked { id: u32 },
    /// The bar under the crosshair changed: its time, its index in the displayed series and
    /// the pane the pointer is in. [`NO_BAR`](crate::NO_BAR) when the pointer is over no bar.
    Crosshair { time_ms: i64, index: i32, pane: u32 },
    /// The answer to a QueryValues: `plot_count` columns of `count` values, one column
    /// after the other, for the bars from `from_index` on.
    Values {
        request_id: u32,
        source_id: u32,
        from_index: i32,
        plot_count: u32,
        count: u32,
        values: Vec<f64>,
    },
    /// The replay changed: its mode, flags, the time of the newest step shown, the speed and
    /// the index of the last visible bar.
    ReplayState {
        mode: crate::ReplayMode,
        flags: u32,
        cursor_ms: i64,
        speed: f64,
        index: i32,
    },
    /// Replay wants sub-bars of `interval_ms` with times from `from_ms` up to `to_ms`. The
    /// host answers with a SetSubBars.
    NeedSubBars {
        from_ms: i64,
        to_ms: i64,
        interval_ms: i64,
    },
    /// The user dragged an order line: price `which` (0 the price, 1 the second price) of
    /// order line `id` is at `price`.
    OrderLineDragged {
        id: u32,
        which: u32,
        price: f64,
        phase: crate::DragPhase,
    },
    /// The user pressed the cancel button of order line `id`.
    OrderCancelClicked { id: u32 },
    /// The user pressed the close button of position line `id`.
    PositionCloseClicked { id: u32 },
    /// The user dragged a level of position line `id`: `which` 0 the stop-loss, 1 the
    /// take-profit.
    PositionLevelDragged {
        id: u32,
        which: u32,
        price: f64,
        phase: crate::DragPhase,
    },
    /// The user pressed on the marker of trade `index`, counted in the order the trades
    /// were sent.
    TradeClicked { index: u32 },
    /// The panes or their price scales changed: every pane, top to bottom.
    PanesChanged { panes: Vec<crate::PaneState> },
}

/// The events the core hands to a host after a render. Same shape as
/// [`DisplayList`](crate::DisplayList): cleared and refilled, with the allocation kept.
#[derive(Debug, Default)]
pub struct EventList {
    bytes: Vec<u8>,
}

impl EventList {
    pub fn new() -> Self {
        Self::default()
    }

    /// The bytes, for the encoders of other modules.
    pub(crate) fn bytes_mut(&mut self) -> &mut Vec<u8> {
        &mut self.bytes
    }

    /// Removes every event and keeps the allocation.
    pub fn clear(&mut self) {
        self.bytes.clear();
    }

    /// The encoded events: zero or more messages, back to back.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Appends one `MeasureText`: 24 bytes, then `text` padded with zero bytes to a multiple
    /// of 8.
    pub fn measure_text(&mut self, font: u32, size: f32, text: &str) {
        debug_assert!(
            u32::try_from(text.len()).is_ok(),
            "text length must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::EVENT_MEASURE_TEXT,
            MEASURE_TEXT_HEAD_LEN + pad8(text.len()),
        );
        put_u32(&mut self.bytes, font);
        put_f32(&mut self.bytes, size);
        put_u32(&mut self.bytes, text.len() as u32);
        put_u32(&mut self.bytes, 0);
        put_padded_str(&mut self.bytes, text);
    }

    /// Appends one `Cursor`: 16 bytes.
    pub fn cursor(&mut self, cursor: Cursor) {
        put_header(&mut self.bytes, tag::EVENT_CURSOR, CURSOR_LEN);
        put_u32(&mut self.bytes, cursor as u32);
        put_u32(&mut self.bytes, 0);
    }

    /// Appends one `NeedHistory`: 24 bytes.
    pub fn need_history(&mut self, before_ms: i64, count: u32) {
        put_header(&mut self.bytes, tag::EVENT_NEED_HISTORY, NEED_HISTORY_LEN);
        self.bytes.extend_from_slice(&before_ms.to_le_bytes());
        put_u32(&mut self.bytes, count);
        put_u32(&mut self.bytes, 0);
    }

    /// Appends one `SourceError`: 24 bytes, then `message` padded with zero bytes to a
    /// multiple of 8.
    pub fn source_error(&mut self, id: u32, code: u32, message: &str) {
        debug_assert!(
            u32::try_from(message.len()).is_ok(),
            "message length must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::EVENT_SOURCE_ERROR,
            SOURCE_ERROR_HEAD_LEN + pad8(message.len()),
        );
        put_u32(&mut self.bytes, id);
        put_u32(&mut self.bytes, code);
        put_u32(&mut self.bytes, message.len() as u32);
        put_u32(&mut self.bytes, 0);
        put_padded_str(&mut self.bytes, message);
    }

    /// Appends one `DrawingCreated` or `DrawingChanged` (by `changed`): the record of a
    /// drawing, as an AddDrawing payload.
    pub fn drawing(
        &mut self,
        changed: bool,
        header: &DrawingHeader,
        anchors: &[Anchor],
        properties: &[(PropKey, PropertyValue<'_>)],
    ) {
        let tag = if changed {
            tag::EVENT_DRAWING_CHANGED
        } else {
            tag::EVENT_DRAWING_CREATED
        };
        put_header(&mut self.bytes, tag, record_len(anchors.len(), properties));
        put_record(&mut self.bytes, header, anchors, properties);
    }

    fn pair(&mut self, tag: u16, a: u32, b: u32) {
        put_header(&mut self.bytes, tag, 8);
        put_u32(&mut self.bytes, a);
        put_u32(&mut self.bytes, b);
    }

    /// Appends one `DrawingRemoved`: 16 bytes.
    pub fn drawing_removed(&mut self, id: u32) {
        self.pair(tag::EVENT_DRAWING_REMOVED, id, 0);
    }

    /// Appends one `SelectionChanged`: 16 bytes.
    pub fn selection_changed(&mut self, id: u32) {
        self.pair(tag::EVENT_SELECTION_CHANGED, id, 0);
    }

    /// Appends one `ToolChanged`: 16 bytes.
    pub fn tool_changed(&mut self, tool: u32, stays: bool) {
        let flags = if stays { TOOL_STAYS } else { 0 };
        self.pair(tag::EVENT_TOOL_CHANGED, tool, flags);
    }

    /// Appends one `DrawingRejected`: 16 bytes.
    pub fn drawing_rejected(&mut self, id: u32, code: RejectCode) {
        self.pair(tag::EVENT_DRAWING_REJECTED, id, code as u32);
    }

    /// Appends one `Exported`: 16 bytes, then `json` padded with zero bytes to a multiple
    /// of 8.
    pub fn exported(&mut self, request_id: u32, json: &str) {
        put_header(&mut self.bytes, tag::EVENT_EXPORTED, 8 + pad8(json.len()));
        put_u32(&mut self.bytes, request_id);
        put_u32(&mut self.bytes, json.len() as u32);
        put_padded_str(&mut self.bytes, json);
    }

    /// Appends one `AlertFired`: 40 bytes, then the label padded with zero bytes to a
    /// multiple of 8.
    pub fn alert_fired(&mut self, fired: &AlertFiredRef<'_>) {
        put_alert_fired(&mut self.bytes, fired);
    }

    /// Appends one `Detected`.
    pub fn detected(&mut self, request_id: u32, candidates: &[CandidateSpec<'_>]) {
        put_detected(&mut self.bytes, request_id, candidates);
    }

    /// Appends one `SignalClicked`: 16 bytes.
    pub fn signal_clicked(&mut self, id: u32) {
        self.pair(tag::EVENT_SIGNAL_CLICKED, id, 0);
    }

    /// Appends one `PanesChanged`: 16 bytes and 56 per pane.
    pub fn panes_changed(&mut self, panes: &[crate::PaneState]) {
        crate::view::put_panes_changed(&mut self.bytes, panes);
    }

    /// Appends one `RangeChanged`: 32 bytes.
    pub fn range_changed(&mut self, from_ms: i64, to_ms: i64, first_index: i32, last_index: i32) {
        put_header(&mut self.bytes, tag::EVENT_RANGE_CHANGED, RANGE_CHANGED_LEN);
        self.bytes.extend_from_slice(&from_ms.to_le_bytes());
        self.bytes.extend_from_slice(&to_ms.to_le_bytes());
        self.bytes.extend_from_slice(&first_index.to_le_bytes());
        self.bytes.extend_from_slice(&last_index.to_le_bytes());
    }
}

/// Checks and decodes one message of an events buffer whose framing is already known to be
/// valid. `None` is a message whose tag is not an event this crate knows.
pub(crate) fn event(tag: u16, payload: &[u8]) -> Result<Option<Event>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let event = match tag {
        tag::EVENT_MEASURE_TEXT => {
            if payload.len() < MEASURE_TEXT_HEAD_LEN {
                return bad;
            }
            let font = u32_at(payload, 0);
            let size = f32_at(payload, 4);
            let byte_len = u32_at(payload, 8);
            let reserved = u32_at(payload, 12);
            if reserved != 0 {
                return bad;
            }
            let text = padded_str_at(payload, MEASURE_TEXT_HEAD_LEN, byte_len)?;
            Event::MeasureText {
                font,
                size,
                text: text.to_owned(),
            }
        }
        tag::EVENT_CURSOR => {
            if payload.len() != CURSOR_LEN {
                return bad;
            }
            let cursor = Cursor::from_wire(u32_at(payload, 0));
            let reserved = u32_at(payload, 4);
            match cursor {
                Some(cursor) if reserved == 0 => Event::Cursor { cursor },
                _ => return bad,
            }
        }
        tag::EVENT_NEED_HISTORY => {
            if payload.len() != NEED_HISTORY_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            Event::NeedHistory {
                before_ms: i64_at(payload, 0),
                count: u32_at(payload, 8),
            }
        }
        tag::EVENT_RANGE_CHANGED => {
            if payload.len() != RANGE_CHANGED_LEN {
                return bad;
            }
            let from_ms = i64_at(payload, 0);
            let to_ms = i64_at(payload, 8);
            let first_index = u32_at(payload, 16) as i32;
            let last_index = u32_at(payload, 20) as i32;
            if from_ms > to_ms || first_index < 0 || first_index > last_index {
                return bad;
            }
            Event::RangeChanged {
                from_ms,
                to_ms,
                first_index,
                last_index,
            }
        }
        tag::EVENT_SOURCE_ERROR => {
            if payload.len() < SOURCE_ERROR_HEAD_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            let code = u32_at(payload, 4);
            let byte_len = u32_at(payload, 8);
            let message = padded_str_at(payload, SOURCE_ERROR_HEAD_LEN, byte_len)?;
            Event::SourceError {
                id,
                code,
                message: message.to_owned(),
            }
        }
        tag::EVENT_DRAWING_CREATED => Event::DrawingCreated(owned_record(payload)?),
        tag::EVENT_DRAWING_CHANGED => Event::DrawingChanged(owned_record(payload)?),
        tag::EVENT_DRAWING_REMOVED
        | tag::EVENT_SELECTION_CHANGED
        | tag::EVENT_TOOL_CHANGED
        | tag::EVENT_DRAWING_REJECTED => {
            if payload.len() != 8 {
                return bad;
            }
            let (a, b) = (u32_at(payload, 0), u32_at(payload, 4));
            match tag {
                tag::EVENT_DRAWING_REMOVED if b == 0 && a != crate::NO_DRAWING => {
                    Event::DrawingRemoved { id: a }
                }
                tag::EVENT_SELECTION_CHANGED if b == 0 => Event::SelectionChanged { id: a },
                tag::EVENT_TOOL_CHANGED if b & !TOOL_STAYS == 0 => Event::ToolChanged {
                    tool: a,
                    stays: b & TOOL_STAYS != 0,
                },
                tag::EVENT_DRAWING_REJECTED => match RejectCode::from_wire(b) {
                    Some(code) => Event::DrawingRejected { id: a, code },
                    None => return bad,
                },
                _ => return bad,
            }
        }
        tag::EVENT_EXPORTED => {
            if payload.len() < 8 {
                return bad;
            }
            let json = padded_str_at(payload, 8, u32_at(payload, 4))?;
            Event::Exported {
                request_id: u32_at(payload, 0),
                json: json.to_owned(),
            }
        }
        tag::EVENT_ALERT_FIRED => Event::AlertFired(alert_fired_at(payload)?),
        tag::EVENT_DETECTED => {
            let (request_id, candidates) = detected_at(payload)?;
            Event::Detected {
                request_id,
                candidates,
            }
        }
        tag::EVENT_SIGNAL_CLICKED => {
            if payload.len() != 8 || u32_at(payload, 4) != 0 || u32_at(payload, 0) == 0 {
                return bad;
            }
            Event::SignalClicked {
                id: u32_at(payload, 0),
            }
        }
        tag::EVENT_PANES_CHANGED => Event::PanesChanged {
            panes: crate::view::panes_changed_at(payload)?,
        },
        _ => return crate::replay::replay_event(tag, payload),
    };
    Ok(Some(event))
}

/// Decodes an events buffer into owned values, for tests and for hosts written in Rust.
///
/// The framing rules are those of every buffer. A message whose tag this function does not
/// know is skipped once its framing has been checked, so the result is never
/// [`DecodeError::UnknownTag`]. The `flags` of a header are ignored. A known event with a
/// wrong `payload_len`, a non-zero reserved field, non-zero padding, a string that is not
/// UTF-8, a cursor that does not exist or a `RangeChanged` whose ends are out of order is
/// `BadPayload`. On an error no event is returned.
pub fn decode_events(buf: &[u8]) -> Result<Vec<Event>, DecodeError> {
    let mut out = Vec::new();
    for message in Messages::new(buf) {
        let (tag, _flags, payload) = message?;
        if let Some(event) = event(tag, payload)? {
            out.push(event);
        }
    }
    Ok(out)
}
