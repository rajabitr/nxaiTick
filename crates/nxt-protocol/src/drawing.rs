//! Drawings on the wire: anchors, property lists, the commands that create and edit
//! drawings and the record their events carry.
//!
//! The protocol knows the shape of a drawing and the table of property keys. Which tools
//! exist, how many anchors each takes and which properties it has is the engine's business:
//! it answers a drawing it cannot make with a `DrawingRejected` event.

use crate::commands::Command;
use crate::wire::{
    f64_at, i64_at, items_at, pad8, padded_str_at, put_header, put_padded_str, put_u32, u32_at,
    wire_enum,
};
use crate::{tag, DecodeError};

/// No drawing. Never the id of a drawing; a `SelectionChanged` with it selects nothing.
pub const NO_DRAWING: u32 = 0;

/// The id that RemoveDrawing and SetDrawingFlags take for every drawing. Never the id of a
/// drawing.
pub const ALL_DRAWINGS: u32 = 0xFFFF_FFFF;

/// The most anchors one drawing may have.
pub const MAX_ANCHORS: u32 = 4096;

/// The most entries one property list may have.
pub const MAX_PROPERTIES: u32 = 64;

/// The most blocks (strings and level tables) one property list may have.
pub const MAX_BLOCKS: u32 = 64;

/// The most levels one level table may have.
pub const MAX_LEVELS: u32 = 32;

/// The longest string a property may hold, in bytes.
pub const MAX_TEXT_LEN: u32 = 4096;

/// The widest line a drawing may have, in CSS pixels.
pub const MAX_LINE_WIDTH: f64 = 16.0;

/// The smallest and the largest font size of a drawing's text, in CSS pixels.
pub const MIN_FONT_SIZE: f64 = 4.0;
pub const MAX_FONT_SIZE: f64 = 96.0;

/// The `label` of a level that has no label of its own: the host and the core write the
/// ratio instead.
pub const NO_LABEL: u32 = 0xFFFF_FFFF;

/// Size of one anchor in bytes: an `i64` and an `f64`.
const ANCHOR_LEN: usize = 16;
/// Size of the fixed part of an AddDrawing payload and of a drawing record.
const ADD_DRAWING_HEAD_LEN: usize = 24;
/// Size of the fixed part of an UpdateDrawing payload.
const UPDATE_DRAWING_HEAD_LEN: usize = 16;
/// Size of the head of a property list: `count` and `block_count`.
const PROPERTIES_HEAD_LEN: usize = 8;
/// Size of one property entry.
const PROPERTY_LEN: usize = 16;
/// Size of the head of a block: `kind` and `byte_len`.
const BLOCK_HEAD_LEN: usize = 8;
/// Size of one level of a level table.
const LEVEL_LEN: usize = 24;

/// Bits of the `flags` of a drawing.
pub mod drawing_flag {
    /// The drawing cannot be moved, edited by pointer or deleted by key. Commands still
    /// change it.
    pub const LOCKED: u32 = 1;
    /// The drawing is not painted and cannot be hit.
    pub const HIDDEN: u32 = 2;
    /// The drawing is the selected one. At most one drawing is selected.
    pub const SELECTED: u32 = 4;
    /// The user cannot hover, select, move, edit or delete the drawing by pointer, key or
    /// eraser, and a press on it goes on to what is under it. Commands still change it.
    pub const UNSELECTABLE: u32 = 8;
    /// The drawing is left out of the JSON of ExportDrawings.
    pub const NO_EXPORT: u32 = 16;
    /// The drawing's creation, changes by command and removal are not steps of the undo
    /// history, and undo and redo never add, remove or change it.
    pub const NO_UNDO: u32 = 32;
    /// Every defined bit.
    pub const ALL: u32 = LOCKED | HIDDEN | SELECTED | UNSELECTABLE | NO_EXPORT | NO_UNDO;
}

/// Bit 0 of the `flags` of SetTool and ToolChanged: the tool stays armed after it has made a
/// drawing.
pub const TOOL_STAYS: u32 = 1;

/// Bit 0 of the `flags` of ImportDrawings: replace every drawing. Without it the imported
/// drawings are added to those there are.
pub const IMPORT_REPLACE: u32 = 1;

wire_enum! {
    /// What a property value is.
    ValueKind {
        /// `0xRRGGBBAA` in the low 4 bytes; the high 4 bytes are 0.
        Color = 1 => "color",
        /// An `f64`, finite.
        Number = 2 => "number",
        /// An `i64`.
        Integer = 3 => "integer",
        /// 0 or 1, as a `u64`.
        Boolean = 4 => "boolean",
        /// The index of a string block in the low 4 bytes; the high 4 bytes are 0.
        String = 5 => "string",
        /// The index of a level-table block in the low 4 bytes; the high 4 bytes are 0.
        Levels = 6 => "levels",
    }
}

wire_enum! {
    /// The shared table of drawing properties. A key means the same thing on every tool.
    PropKey {
        LineColor = 1 => "line_color",
        /// CSS pixels, greater than 0 and at most [`MAX_LINE_WIDTH`].
        LineWidth = 2 => "line_width",
        /// 0 solid, 1 dashed, 2 dotted.
        LineDash = 3 => "line_dash",
        /// The inside of a shape; an alpha of 0 is no fill.
        FillColor = 4 => "fill_color",
        TextColor = 5 => "text_color",
        /// CSS pixels, [`MIN_FONT_SIZE`] to [`MAX_FONT_SIZE`].
        FontSize = 6 => "font_size",
        ExtendLeft = 7 => "extend_left",
        ExtendRight = 8 => "extend_right",
        ShowLabels = 9 => "show_labels",
        Levels = 10 => "levels",
        /// At most [`MAX_TEXT_LEN`] bytes. A line feed starts a new line.
        Text = 11 => "text",
        /// 0 left, 1 center, 2 right.
        TextAlign = 12 => "text_align",
        BackgroundColor = 13 => "background_color",
        BorderColor = 14 => "border_color",
        ArrowStart = 15 => "arrow_start",
        ArrowEnd = 16 => "arrow_end",
        /// The number of a built-in icon, 0 to 255.
        Icon = 17 => "icon",
        TargetColor = 18 => "target_color",
        StopColor = 19 => "stop_color",
        ShowMiddle = 20 => "show_middle",
        Reverse = 21 => "reverse",
        ShowPrice = 22 => "show_price",
        ShowStats = 23 => "show_stats",
        /// The stop of a position tool as a share of the distance from the entry to the
        /// target: 0.5 is a reward twice the risk. Greater than 0, at most 100.
        StopRatio = 24 => "stop_ratio",
        /// Price units per bar of a Gann tool with a fixed scale: the slope of its 1×1
        /// line. Greater than 0 and finite.
        ScaleRatio = 25 => "scale_ratio",
    }
}

impl PropKey {
    /// Every key, in the order of their numbers.
    pub const ALL: [PropKey; 25] = [
        PropKey::LineColor,
        PropKey::LineWidth,
        PropKey::LineDash,
        PropKey::FillColor,
        PropKey::TextColor,
        PropKey::FontSize,
        PropKey::ExtendLeft,
        PropKey::ExtendRight,
        PropKey::ShowLabels,
        PropKey::Levels,
        PropKey::Text,
        PropKey::TextAlign,
        PropKey::BackgroundColor,
        PropKey::BorderColor,
        PropKey::ArrowStart,
        PropKey::ArrowEnd,
        PropKey::Icon,
        PropKey::TargetColor,
        PropKey::StopColor,
        PropKey::ShowMiddle,
        PropKey::Reverse,
        PropKey::ShowPrice,
        PropKey::ShowStats,
        PropKey::StopRatio,
        PropKey::ScaleRatio,
    ];

    /// The kind of value this key takes.
    pub fn kind(self) -> ValueKind {
        use PropKey::*;
        match self {
            LineColor | FillColor | TextColor | BackgroundColor | BorderColor | TargetColor
            | StopColor => ValueKind::Color,
            LineWidth | FontSize | StopRatio | ScaleRatio => ValueKind::Number,
            LineDash | TextAlign | Icon => ValueKind::Integer,
            ExtendLeft | ExtendRight | ShowLabels | ArrowStart | ArrowEnd | ShowMiddle
            | Reverse | ShowPrice | ShowStats => ValueKind::Boolean,
            Text => ValueKind::String,
            Levels => ValueKind::Levels,
        }
    }

    /// Whether `value` is in range for a key of kind number.
    pub fn number_valid(self, value: f64) -> bool {
        match self {
            PropKey::LineWidth => value > 0.0 && value <= MAX_LINE_WIDTH,
            PropKey::FontSize => (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&value),
            PropKey::StopRatio => value > 0.0 && value <= 100.0,
            PropKey::ScaleRatio => value > 0.0 && value.is_finite(),
            _ => value.is_finite(),
        }
    }

    /// Whether `value` is in range for a key of kind integer.
    pub fn integer_valid(self, value: i64) -> bool {
        match self {
            PropKey::LineDash | PropKey::TextAlign => (0..=2).contains(&value),
            PropKey::Icon => (0..=255).contains(&value),
            _ => true,
        }
    }
}

wire_enum! {
    /// A key the host forwards to the drawing engine.
    Key {
        /// No key: only the modifier state changed.
        None = 0 => "none",
        /// Removes the selected drawing.
        Delete = 1 => "delete",
        /// Cancels the drawing being made, or disarms the tool, or clears the selection.
        Escape = 2 => "escape",
        /// Finishes a drawing that takes any number of anchors.
        Enter = 3 => "enter",
        Undo = 4 => "undo",
        Redo = 5 => "redo",
        /// Copies the selected drawing, a little to the right and down.
        Clone = 6 => "clone",
    }
}

wire_enum! {
    /// How the pointer snaps to the bars while a drawing is made or edited.
    Magnet {
        Off = 0 => "off",
        /// Snaps to a bar's open, high, low or close within a few pixels.
        Weak = 1 => "weak",
        /// Always snaps to the nearest of the four.
        Strong = 2 => "strong",
    }
}

wire_enum! {
    /// How ReorderDrawing moves a drawing among the others.
    Reorder {
        /// Above every other drawing.
        Front = 0 => "front",
        /// Below every other drawing.
        Back = 1 => "back",
        /// One step up.
        Forward = 2 => "forward",
        /// One step down.
        Backward = 3 => "backward",
    }
}

wire_enum! {
    /// Why the engine did not make or change a drawing.
    RejectCode {
        /// No tool has that number.
        UnknownTool = 1 => "unknown-tool",
        /// The tool takes another number of anchors.
        AnchorCount = 2 => "anchor-count",
        /// A property that the tool does not have, or an icon that does not exist.
        BadProperty = 3 => "bad-property",
        /// No pane has that id.
        UnknownPane = 4 => "unknown-pane",
        /// No drawing has that id.
        UnknownDrawing = 5 => "unknown-drawing",
        /// A drawing has that id already.
        IdInUse = 6 => "id-in-use",
        /// The JSON of an ImportDrawings cannot be read.
        BadJson = 7 => "bad-json",
        /// The engine holds the most drawings it can, or the most signals, signal types or
        /// alerts.
        TooMany = 8 => "too-many",
        /// A SetAlert names a drawing that cannot carry an alert: not a line-like tool, not
        /// on the main pane, or an edge the tool does not have.
        NoAlert = 9 => "no-alert",
        /// A RemoveAlert names no alert.
        UnknownAlert = 10 => "unknown-alert",
    }
}

wire_enum! {
    /// One step of a Path draw operation.
    PathVerb {
        /// Starts a new figure at one point.
        Move = 0 => "M",
        /// A straight line to one point.
        Line = 1 => "L",
        /// A quadratic curve: a control point and an end point.
        Quad = 2 => "Q",
        /// A cubic curve: two control points and an end point.
        Cubic = 3 => "C",
        /// A straight line back to the start of the figure. Takes no point.
        Close = 4 => "Z",
    }
}

impl PathVerb {
    /// How many points the verb takes.
    pub fn points(self) -> usize {
        match self {
            PathVerb::Move | PathVerb::Line => 1,
            PathVerb::Quad => 2,
            PathVerb::Cubic => 3,
            PathVerb::Close => 0,
        }
    }
}

/// One anchor of a drawing: a time and a price.
///
/// A screen-anchored tool stores a place on the plot instead: `time_ms` is the distance
/// from the left edge in millionths of the plot's width (0 to 1,000,000) and `price` the
/// distance from the top as a fraction of the pane's height (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Milliseconds since the Unix epoch.
    pub time_ms: i64,
    pub price: f64,
}

fn anchor_at(bytes: &[u8; ANCHOR_LEN]) -> Anchor {
    Anchor {
        time_ms: i64_at(bytes, 0),
        price: f64_at(bytes, 8),
    }
}

/// The anchors of a command or a record, still in the buffer they arrived in.
#[derive(Clone, Copy)]
pub struct Anchors<'a> {
    items: &'a [[u8; ANCHOR_LEN]],
}

impl<'a> Anchors<'a> {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<Anchor> {
        self.items.get(index).map(anchor_at)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = Anchor> + DoubleEndedIterator + 'a {
        self.items.iter().map(anchor_at)
    }
}

impl PartialEq for Anchors<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for Anchors<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// One level of a level table, as the encoders take it and the decoders give it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level<'a> {
    pub ratio: f64,
    pub rgba: u32,
    pub visible: bool,
    /// `None` shows the ratio.
    pub label: Option<&'a str>,
}

/// A property value as the encoders take it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropertyValue<'a> {
    Color(u32),
    Number(f64),
    Integer(i64),
    Boolean(bool),
    Text(&'a str),
    Levels(&'a [Level<'a>]),
}

/// The blocks of a property list: strings and level tables, one after the other.
#[derive(Clone, Copy)]
struct Blocks<'a> {
    bytes: &'a [u8],
}

impl<'a> Blocks<'a> {
    /// Block `index` as `(kind, bytes)`. Walks from the first block; a list holds few.
    fn get(&self, index: u32) -> Option<(u32, &'a [u8])> {
        let mut rest = self.bytes;
        let mut at = 0;
        loop {
            if rest.len() < BLOCK_HEAD_LEN {
                return None;
            }
            let kind = u32_at(rest, 0);
            let len = u32_at(rest, 4) as usize;
            let body = rest.get(BLOCK_HEAD_LEN..BLOCK_HEAD_LEN + len)?;
            if at == index {
                return Some((kind, body));
            }
            rest = rest.get(BLOCK_HEAD_LEN + pad8(len)..)?;
            at += 1;
        }
    }

    fn text(&self, index: u32) -> &'a str {
        match self.get(index) {
            Some((kind, bytes)) if kind == ValueKind::String as u32 => {
                std::str::from_utf8(bytes).unwrap_or("")
            }
            _ => "",
        }
    }
}

/// A level table still in the buffer it arrived in.
#[derive(Clone, Copy)]
pub struct Levels<'a> {
    items: &'a [[u8; LEVEL_LEN]],
    blocks: Blocks<'a>,
}

impl<'a> Levels<'a> {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = Level<'a>> + 'a {
        let blocks = self.blocks;
        self.items.iter().map(move |bytes| {
            let label = u32_at(bytes, 16);
            Level {
                ratio: f64_at(bytes, 0),
                rgba: u32_at(bytes, 8),
                visible: u32_at(bytes, 12) & 1 != 0,
                label: (label != NO_LABEL).then(|| blocks.text(label)),
            }
        })
    }
}

impl PartialEq for Levels<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for Levels<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// A property value as the decoders give it, borrowing from the buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    Color(u32),
    Number(f64),
    Integer(i64),
    Boolean(bool),
    Text(&'a str),
    Levels(Levels<'a>),
}

/// A property list still in the buffer it arrived in.
#[derive(Clone, Copy)]
pub struct Properties<'a> {
    entries: &'a [[u8; PROPERTY_LEN]],
    blocks: Blocks<'a>,
}

impl<'a> Properties<'a> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The properties in buffer order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (PropKey, Value<'a>)> + 'a {
        let blocks = self.blocks;
        self.entries
            .iter()
            .map(move |bytes| entry_value(bytes, blocks))
    }

    /// The value of `key`, if the list has it.
    pub fn get(&self, key: PropKey) -> Option<Value<'a>> {
        self.iter().find(|(k, _)| *k == key).map(|(_, value)| value)
    }
}

impl PartialEq for Properties<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for Properties<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The value of an entry that the decoder has checked.
fn entry_value<'a>(bytes: &[u8; PROPERTY_LEN], blocks: Blocks<'a>) -> (PropKey, Value<'a>) {
    let key = PropKey::from_wire(u32_at(bytes, 0)).unwrap_or(PropKey::LineColor);
    let value = match key.kind() {
        ValueKind::Color => Value::Color(u32_at(bytes, 8)),
        ValueKind::Number => Value::Number(f64_at(bytes, 8)),
        ValueKind::Integer => Value::Integer(i64_at(bytes, 8)),
        ValueKind::Boolean => Value::Boolean(u32_at(bytes, 8) != 0),
        ValueKind::String => Value::Text(blocks.text(u32_at(bytes, 8))),
        ValueKind::Levels => {
            let items = match blocks.get(u32_at(bytes, 8)) {
                Some((_, body)) => body.as_chunks::<LEVEL_LEN>().0,
                None => &[],
            };
            Value::Levels(Levels { items, blocks })
        }
    };
    (key, value)
}

/// The fixed fields of a drawing: of an AddDrawing and of the record of its events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawingHeader {
    /// Not [`NO_DRAWING`], not [`ALL_DRAWINGS`].
    pub id: u32,
    /// The tool's number.
    pub tool: u32,
    /// The pane the drawing is in.
    pub pane: u32,
    /// Bits of [`drawing_flag`].
    pub flags: u32,
    /// Higher is painted later, on top. Ties go by creation order.
    pub z: i32,
}

/// Checks a property list that starts at `at` and runs to the end of `payload`.
pub(crate) fn properties_at(payload: &[u8], at: usize) -> Result<Properties<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let Some(rest) = payload.get(at..) else {
        return bad;
    };
    if rest.len() < PROPERTIES_HEAD_LEN {
        return bad;
    }
    let count = u32_at(rest, 0);
    let block_count = u32_at(rest, 4);
    if count > MAX_PROPERTIES || block_count > MAX_BLOCKS {
        return bad;
    }
    // At most 64 entries, so this cannot overflow.
    let entries_end = PROPERTIES_HEAD_LEN + count as usize * PROPERTY_LEN;
    if rest.len() < entries_end {
        return bad;
    }
    let (head, block_bytes) = rest.split_at(entries_end);
    let entries = items_at::<PROPERTY_LEN>(head, PROPERTIES_HEAD_LEN, count)?;
    // Walk the blocks: each is a kind, a length, the bytes and zero padding.
    let mut kinds = [0u32; MAX_BLOCKS as usize];
    let mut walk = block_bytes;
    for kind_slot in kinds.iter_mut().take(block_count as usize) {
        if walk.len() < BLOCK_HEAD_LEN {
            return bad;
        }
        let kind = u32_at(walk, 0);
        let len = u32_at(walk, 4);
        let padded = (u64::from(len) + 7) & !7;
        if padded > (walk.len() - BLOCK_HEAD_LEN) as u64 {
            return bad;
        }
        let padded = padded as usize;
        let len = len as usize;
        let body = &walk[BLOCK_HEAD_LEN..BLOCK_HEAD_LEN + len];
        let padding = &walk[BLOCK_HEAD_LEN + len..BLOCK_HEAD_LEN + padded];
        if padding.iter().any(|&byte| byte != 0) {
            return bad;
        }
        let valid = if kind == ValueKind::String as u32 {
            len as u32 <= MAX_TEXT_LEN && std::str::from_utf8(body).is_ok()
        } else if kind == ValueKind::Levels as u32 {
            len.is_multiple_of(LEVEL_LEN) && (len / LEVEL_LEN) as u32 <= MAX_LEVELS
        } else {
            false
        };
        if !valid {
            return bad;
        }
        *kind_slot = kind;
        walk = &walk[BLOCK_HEAD_LEN + padded..];
    }
    if !walk.is_empty() {
        return bad;
    }
    let blocks = Blocks { bytes: block_bytes };
    let kinds = &kinds[..block_count as usize];
    let block_is = |index: u32, kind: ValueKind| kinds.get(index as usize) == Some(&(kind as u32));
    // The labels of the level tables name string blocks.
    for (index, &kind) in kinds.iter().enumerate() {
        if kind != ValueKind::Levels as u32 {
            continue;
        }
        let Some((_, body)) = blocks.get(index as u32) else {
            return bad;
        };
        for level in body.as_chunks::<LEVEL_LEN>().0 {
            let label = u32_at(level, 16);
            let valid = f64_at(level, 0).is_finite()
                && u32_at(level, 12) & !1 == 0
                && u32_at(level, 20) == 0
                && (label == NO_LABEL || block_is(label, ValueKind::String));
            if !valid {
                return bad;
            }
        }
    }
    let mut seen = 0u64;
    for entry in entries {
        let Some(key) = PropKey::from_wire(u32_at(entry, 0)) else {
            return bad;
        };
        let bit = 1u64 << (key as u32);
        if seen & bit != 0 || u32_at(entry, 4) != key.kind() as u32 {
            return bad;
        }
        seen |= bit;
        let low = u32_at(entry, 8);
        let high = u32_at(entry, 12);
        let valid = match key.kind() {
            ValueKind::Color => high == 0,
            ValueKind::Number => key.number_valid(f64_at(entry, 8)),
            ValueKind::Integer => key.integer_valid(i64_at(entry, 8)),
            ValueKind::Boolean => high == 0 && low <= 1,
            ValueKind::String => high == 0 && block_is(low, ValueKind::String),
            ValueKind::Levels => high == 0 && block_is(low, ValueKind::Levels),
        };
        if !valid {
            return bad;
        }
    }
    Ok(Properties { entries, blocks })
}

/// The anchors that follow `head` bytes, then where the next part starts.
fn anchors_at(
    payload: &[u8],
    head: usize,
    count: u32,
) -> Result<(Anchors<'_>, usize), DecodeError> {
    if count > MAX_ANCHORS {
        return Err(DecodeError::BadPayload);
    }
    // At most 4096 anchors, so this cannot overflow.
    let end = head + count as usize * ANCHOR_LEN;
    if payload.len() < end {
        return Err(DecodeError::BadPayload);
    }
    let items = items_at::<ANCHOR_LEN>(&payload[..end], head, count)?;
    if items.iter().any(|bytes| !f64_at(bytes, 8).is_finite()) {
        return Err(DecodeError::BadPayload);
    }
    Ok((Anchors { items }, end))
}

fn is_drawing_id(id: u32) -> bool {
    id != NO_DRAWING && id != ALL_DRAWINGS
}

/// A drawing record: an AddDrawing payload, also the payload of DrawingCreated and
/// DrawingChanged.
pub(crate) fn record_at(
    payload: &[u8],
) -> Result<(DrawingHeader, Anchors<'_>, Properties<'_>), DecodeError> {
    record_at_with_id(payload, false)
}

/// As [`record_at`]; `id_zero` also takes the id 0 that the records of a Detected event
/// carry.
pub(crate) fn record_at_with_id(
    payload: &[u8],
    id_zero: bool,
) -> Result<(DrawingHeader, Anchors<'_>, Properties<'_>), DecodeError> {
    if payload.len() < ADD_DRAWING_HEAD_LEN {
        return Err(DecodeError::BadPayload);
    }
    let header = DrawingHeader {
        id: u32_at(payload, 0),
        tool: u32_at(payload, 4),
        pane: u32_at(payload, 8),
        flags: u32_at(payload, 12),
        z: u32_at(payload, 16) as i32,
    };
    let count = u32_at(payload, 20);
    let (anchors, end) = anchors_at(payload, ADD_DRAWING_HEAD_LEN, count)?;
    let properties = properties_at(payload, end)?;
    let valid = (is_drawing_id(header.id) || (id_zero && header.id == NO_DRAWING))
        && header.pane != crate::DEFAULT_PANE
        && header.flags & !drawing_flag::ALL == 0;
    if !valid {
        return Err(DecodeError::BadPayload);
    }
    Ok((header, anchors, properties))
}

/// Checks and decodes one drawing command. `tag` is one of them; the header's flags were
/// checked to be 0.
pub(crate) fn drawing_command(tag: u16, payload: &[u8]) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let pair = |payload: &[u8]| -> Option<(u32, u32)> {
        (payload.len() == 8).then(|| (u32_at(payload, 0), u32_at(payload, 4)))
    };
    match tag {
        tag::CMD_SET_TOOL => match pair(payload) {
            Some((tool, flags)) if flags & !TOOL_STAYS == 0 => Ok(Command::SetTool {
                tool,
                stays: flags & TOOL_STAYS != 0,
            }),
            _ => bad,
        },
        tag::CMD_ADD_DRAWING => {
            let (header, anchors, properties) = record_at(payload)?;
            Ok(Command::AddDrawing {
                header,
                anchors,
                properties,
            })
        }
        tag::CMD_UPDATE_DRAWING => {
            if payload.len() < UPDATE_DRAWING_HEAD_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            let pane = u32_at(payload, 4);
            let count = u32_at(payload, 8);
            let (anchors, end) = anchors_at(payload, UPDATE_DRAWING_HEAD_LEN, count)?;
            let properties = properties_at(payload, end)?;
            if !is_drawing_id(id) {
                return bad;
            }
            Ok(Command::UpdateDrawing {
                id,
                pane,
                anchors,
                properties,
            })
        }
        tag::CMD_REMOVE_DRAWING => match pair(payload) {
            Some((id, 0)) if id != NO_DRAWING => Ok(Command::RemoveDrawing { id }),
            _ => bad,
        },
        tag::CMD_SET_DRAWING_FLAGS => {
            if payload.len() != 16 || u32_at(payload, 12) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            let mask = u32_at(payload, 4);
            let values = u32_at(payload, 8);
            let valid = id != NO_DRAWING
                && mask & !drawing_flag::ALL == 0
                && values & !mask == 0
                // Every drawing cannot be the one selected.
                && !(id == ALL_DRAWINGS && values & drawing_flag::SELECTED != 0);
            if !valid {
                return bad;
            }
            Ok(Command::SetDrawingFlags { id, mask, values })
        }
        tag::CMD_REORDER_DRAWING => match pair(payload) {
            Some((id, op)) if is_drawing_id(id) => match Reorder::from_wire(op) {
                Some(op) => Ok(Command::ReorderDrawing { id, op }),
                None => bad,
            },
            _ => bad,
        },
        tag::CMD_KEY => match pair(payload) {
            Some((key, modifiers)) if modifiers & !crate::modifier::ALL == 0 => {
                match Key::from_wire(key) {
                    Some(key) => Ok(Command::Key { key, modifiers }),
                    None => bad,
                }
            }
            _ => bad,
        },
        tag::CMD_SET_MAGNET => match pair(payload) {
            Some((mode, 0)) => match Magnet::from_wire(mode) {
                Some(mode) => Ok(Command::SetMagnet { mode }),
                None => bad,
            },
            _ => bad,
        },
        tag::CMD_UNDO | tag::CMD_REDO => {
            if !payload.is_empty() {
                return bad;
            }
            Ok(if tag == tag::CMD_UNDO {
                Command::Undo
            } else {
                Command::Redo
            })
        }
        tag::CMD_IMPORT_DRAWINGS => {
            if payload.len() < 8 {
                return bad;
            }
            let flags = u32_at(payload, 0);
            let json = padded_str_at(payload, 8, u32_at(payload, 4))?;
            if flags & !IMPORT_REPLACE != 0 {
                return bad;
            }
            Ok(Command::ImportDrawings {
                replace: flags & IMPORT_REPLACE != 0,
                json,
            })
        }
        tag::CMD_EXPORT_DRAWINGS => match pair(payload) {
            Some((request_id, 0)) => Ok(Command::ExportDrawings { request_id }),
            _ => bad,
        },
        tag::CMD_SET_TOOL_DEFAULTS => {
            if payload.len() < 8 || u32_at(payload, 4) != 0 {
                return bad;
            }
            let properties = properties_at(payload, 8)?;
            Ok(Command::SetToolDefaults {
                tool: u32_at(payload, 0),
                properties,
            })
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

/// Size in bytes of the property list `properties` is written as.
pub(crate) fn properties_len(properties: &[(PropKey, PropertyValue<'_>)]) -> usize {
    let mut len = PROPERTIES_HEAD_LEN + properties.len() * PROPERTY_LEN;
    for (_, value) in properties {
        match value {
            PropertyValue::Text(text) => len += BLOCK_HEAD_LEN + pad8(text.len()),
            PropertyValue::Levels(levels) => {
                for label in levels.iter().filter_map(|level| level.label) {
                    len += BLOCK_HEAD_LEN + pad8(label.len());
                }
                len += BLOCK_HEAD_LEN + levels.len() * LEVEL_LEN;
            }
            _ => {}
        }
    }
    len
}

/// Writes a property list. Blocks come in the order of the properties that use them; the
/// labels of a level table come just before the table.
pub(crate) fn put_properties(out: &mut Vec<u8>, properties: &[(PropKey, PropertyValue<'_>)]) {
    let mut blocks = 0u32;
    for (_, value) in properties {
        match value {
            PropertyValue::Text(_) => blocks += 1,
            PropertyValue::Levels(levels) => {
                blocks += 1 + levels.iter().filter(|level| level.label.is_some()).count() as u32;
            }
            _ => {}
        }
    }
    put_u32(out, properties.len() as u32);
    put_u32(out, blocks);
    let mut next = 0u32;
    for &(key, value) in properties {
        put_u32(out, key as u32);
        put_u32(out, key.kind() as u32);
        match value {
            PropertyValue::Color(rgba) => {
                put_u32(out, rgba);
                put_u32(out, 0);
            }
            PropertyValue::Number(number) => out.extend_from_slice(&number.to_le_bytes()),
            PropertyValue::Integer(integer) => out.extend_from_slice(&integer.to_le_bytes()),
            PropertyValue::Boolean(flag) => {
                put_u32(out, u32::from(flag));
                put_u32(out, 0);
            }
            PropertyValue::Text(_) => {
                put_u32(out, next);
                put_u32(out, 0);
                next += 1;
            }
            PropertyValue::Levels(levels) => {
                next += levels.iter().filter(|level| level.label.is_some()).count() as u32;
                put_u32(out, next);
                put_u32(out, 0);
                next += 1;
            }
        }
    }
    let mut index = 0u32;
    for (_, value) in properties {
        match value {
            PropertyValue::Text(text) => {
                put_string_block(out, text);
                index += 1;
            }
            PropertyValue::Levels(levels) => {
                let first_label = index;
                for label in levels.iter().filter_map(|level| level.label) {
                    put_string_block(out, label);
                    index += 1;
                }
                put_u32(out, ValueKind::Levels as u32);
                put_u32(out, (levels.len() * LEVEL_LEN) as u32);
                let mut label_index = first_label;
                for level in levels.iter() {
                    out.extend_from_slice(&level.ratio.to_le_bytes());
                    put_u32(out, level.rgba);
                    put_u32(out, u32::from(level.visible));
                    if level.label.is_some() {
                        put_u32(out, label_index);
                        label_index += 1;
                    } else {
                        put_u32(out, NO_LABEL);
                    }
                    put_u32(out, 0);
                }
                index += 1;
            }
            _ => {}
        }
    }
}

fn put_string_block(out: &mut Vec<u8>, text: &str) {
    put_u32(out, ValueKind::String as u32);
    put_u32(out, text.len() as u32);
    put_padded_str(out, text);
}

/// Writes a drawing record without its message header: the payload of an AddDrawing, a
/// DrawingCreated and a DrawingChanged.
pub(crate) fn put_record(
    out: &mut Vec<u8>,
    header: &DrawingHeader,
    anchors: &[Anchor],
    properties: &[(PropKey, PropertyValue<'_>)],
) {
    put_u32(out, header.id);
    put_u32(out, header.tool);
    put_u32(out, header.pane);
    put_u32(out, header.flags);
    out.extend_from_slice(&header.z.to_le_bytes());
    put_u32(out, anchors.len() as u32);
    for anchor in anchors {
        out.extend_from_slice(&anchor.time_ms.to_le_bytes());
        out.extend_from_slice(&anchor.price.to_le_bytes());
    }
    put_properties(out, properties);
}

/// Size of a record's payload.
pub(crate) fn record_len(anchors: usize, properties: &[(PropKey, PropertyValue<'_>)]) -> usize {
    ADD_DRAWING_HEAD_LEN + anchors * ANCHOR_LEN + properties_len(properties)
}

fn put_pair(out: &mut Vec<u8>, tag: u16, a: u32, b: u32) {
    put_header(out, tag, 8);
    put_u32(out, a);
    put_u32(out, b);
}

/// Appends a `SetTool` command: 16 bytes. `stays` keeps the tool armed after one drawing.
pub fn encode_set_tool(out: &mut Vec<u8>, tool: u32, stays: bool) {
    put_pair(
        out,
        tag::CMD_SET_TOOL,
        tool,
        if stays { TOOL_STAYS } else { 0 },
    );
}

/// Appends an `AddDrawing` command. The values are written as given.
pub fn encode_add_drawing(
    out: &mut Vec<u8>,
    header: &DrawingHeader,
    anchors: &[Anchor],
    properties: &[(PropKey, PropertyValue<'_>)],
) {
    put_header(
        out,
        tag::CMD_ADD_DRAWING,
        record_len(anchors.len(), properties),
    );
    put_record(out, header, anchors, properties);
}

/// Appends an `UpdateDrawing` command. `pane` [`DEFAULT_PANE`](crate::DEFAULT_PANE) keeps the
/// pane; no anchors keep the anchors; properties not listed keep their values.
pub fn encode_update_drawing(
    out: &mut Vec<u8>,
    id: u32,
    pane: u32,
    anchors: &[Anchor],
    properties: &[(PropKey, PropertyValue<'_>)],
) {
    put_header(
        out,
        tag::CMD_UPDATE_DRAWING,
        UPDATE_DRAWING_HEAD_LEN + anchors.len() * ANCHOR_LEN + properties_len(properties),
    );
    put_u32(out, id);
    put_u32(out, pane);
    put_u32(out, anchors.len() as u32);
    put_u32(out, 0);
    for anchor in anchors {
        out.extend_from_slice(&anchor.time_ms.to_le_bytes());
        out.extend_from_slice(&anchor.price.to_le_bytes());
    }
    put_properties(out, properties);
}

/// Appends a `RemoveDrawing` command: 16 bytes. [`ALL_DRAWINGS`] removes every drawing.
pub fn encode_remove_drawing(out: &mut Vec<u8>, id: u32) {
    put_pair(out, tag::CMD_REMOVE_DRAWING, id, 0);
}

/// Appends a `SetDrawingFlags` command: 24 bytes. The bits of `mask` take their values from
/// `values`; the others are kept.
pub fn encode_set_drawing_flags(out: &mut Vec<u8>, id: u32, mask: u32, values: u32) {
    put_header(out, tag::CMD_SET_DRAWING_FLAGS, 16);
    put_u32(out, id);
    put_u32(out, mask);
    put_u32(out, values);
    put_u32(out, 0);
}

/// Appends a `ReorderDrawing` command: 16 bytes.
pub fn encode_reorder_drawing(out: &mut Vec<u8>, id: u32, op: Reorder) {
    put_pair(out, tag::CMD_REORDER_DRAWING, id, op as u32);
}

/// Appends a `Key` command: 16 bytes.
pub fn encode_key(out: &mut Vec<u8>, key: Key, modifiers: u32) {
    put_pair(out, tag::CMD_KEY, key as u32, modifiers);
}

/// Appends a `SetMagnet` command: 16 bytes.
pub fn encode_set_magnet(out: &mut Vec<u8>, mode: Magnet) {
    put_pair(out, tag::CMD_SET_MAGNET, mode as u32, 0);
}

/// Appends an `Undo` command: a header and no payload.
pub fn encode_undo(out: &mut Vec<u8>) {
    put_header(out, tag::CMD_UNDO, 0);
}

/// Appends a `Redo` command: a header and no payload.
pub fn encode_redo(out: &mut Vec<u8>) {
    put_header(out, tag::CMD_REDO, 0);
}

/// Appends an `ImportDrawings` command: 16 bytes, then `json` padded to a multiple of 8.
pub fn encode_import_drawings(out: &mut Vec<u8>, replace: bool, json: &str) {
    put_header(out, tag::CMD_IMPORT_DRAWINGS, 8 + pad8(json.len()));
    put_u32(out, if replace { IMPORT_REPLACE } else { 0 });
    put_u32(out, json.len() as u32);
    put_padded_str(out, json);
}

/// Appends an `ExportDrawings` command: 16 bytes.
pub fn encode_export_drawings(out: &mut Vec<u8>, request_id: u32) {
    put_pair(out, tag::CMD_EXPORT_DRAWINGS, request_id, 0);
}

/// Appends a `SetToolDefaults` command: 16 bytes, then the property list.
pub fn encode_set_tool_defaults(
    out: &mut Vec<u8>,
    tool: u32,
    properties: &[(PropKey, PropertyValue<'_>)],
) {
    put_header(
        out,
        tag::CMD_SET_TOOL_DEFAULTS,
        8 + properties_len(properties),
    );
    put_u32(out, tool);
    put_u32(out, 0);
    put_properties(out, properties);
}

/// An owned copy of a property value, as [`decode_events`](crate::decode_events) returns it.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnedValue {
    Color(u32),
    Number(f64),
    Integer(i64),
    Boolean(bool),
    Text(String),
    /// `(ratio, rgba, visible, label)`.
    Levels(Vec<(f64, u32, bool, Option<String>)>),
}

impl From<Value<'_>> for OwnedValue {
    fn from(value: Value<'_>) -> Self {
        match value {
            Value::Color(rgba) => OwnedValue::Color(rgba),
            Value::Number(number) => OwnedValue::Number(number),
            Value::Integer(integer) => OwnedValue::Integer(integer),
            Value::Boolean(flag) => OwnedValue::Boolean(flag),
            Value::Text(text) => OwnedValue::Text(text.to_owned()),
            Value::Levels(levels) => OwnedValue::Levels(
                levels
                    .iter()
                    .map(|level| {
                        (
                            level.ratio,
                            level.rgba,
                            level.visible,
                            level.label.map(str::to_owned),
                        )
                    })
                    .collect(),
            ),
        }
    }
}

/// A drawing record as the events carry it, owned.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawingRecord {
    pub header: DrawingHeader,
    pub anchors: Vec<Anchor>,
    pub properties: Vec<(PropKey, OwnedValue)>,
}

pub(crate) fn owned_record(payload: &[u8]) -> Result<DrawingRecord, DecodeError> {
    let (header, anchors, properties) = record_at(payload)?;
    Ok(DrawingRecord {
        header,
        anchors: anchors.iter().collect(),
        properties: properties
            .iter()
            .map(|(key, value)| (key, value.into()))
            .collect(),
    })
}
