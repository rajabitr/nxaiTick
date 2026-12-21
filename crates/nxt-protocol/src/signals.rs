//! Signals, alerts and pattern detection: the commands 0x0030 to 0x0035 and the events
//! AlertFired, Detected and SignalClicked.
//!
//! A signal is data the application computed: points, optional entry, stop and target
//! levels, a type, a label and a direction. A mapping table, also sent by the application,
//! turns each type into drawings. Nothing here knows any application's types.

use crate::drawing::{properties_at, put_properties, put_record, record_len, Anchor, Properties};
use crate::wire::{f64_at, i64_at, pad8, put_header, put_padded_str, put_u32, u32_at};
use crate::{tag, Command, DecodeError, DrawingHeader, PropKey, PropertyValue};

/// The tool number of a template that draws the levels preset: a position box from the
/// entry, stop and first target, and a labeled price line for each level.
pub const PRESET_LEVELS: u32 = 0xFFFF_FFFF;

/// Most bytes in a signal type.
pub const MAX_SIGNAL_TYPE_LEN: u32 = 64;
/// Most bytes in a signal's label or an alert's label.
pub const MAX_SIGNAL_LABEL_LEN: u32 = 256;
/// Most points of one signal.
pub const MAX_SIGNAL_POINTS: u32 = 16;
/// Most targets of one signal.
pub const MAX_SIGNAL_TARGETS: u32 = 8;
/// Most signals one SetSignals carries, and most the core holds.
pub const MAX_SIGNALS: u32 = 10_000;
/// Most templates of one type.
pub const MAX_TEMPLATES: u32 = 32;
/// Most anchors of one template.
pub const MAX_TEMPLATE_ANCHORS: u32 = 16;

/// Price source of a template anchor: the entry level.
pub const SOURCE_ENTRY: u32 = 0x100;
/// Price source of a template anchor: the stop level.
pub const SOURCE_STOP: u32 = 0x101;
/// Price source of a template anchor: target `k` is `SOURCE_TARGET + k`.
pub const SOURCE_TARGET: u32 = 0x200;

/// Template flag: the drawing's `text` is the signal's label.
pub const TEMPLATE_LABEL_TEXT: u32 = 1;

/// Signal flag: the entry level is present.
pub const SIGNAL_HAS_ENTRY: u32 = 1;
/// Signal flag: the stop level is present.
pub const SIGNAL_HAS_STOP: u32 = 2;

/// SetSignals mode bit: add to the signals held, replacing those with the same id, instead
/// of replacing them all.
pub const SIGNALS_MERGE: u32 = 1;

/// RemoveAlert of this id removes every alert.
pub const ALL_ALERTS: u32 = 0xFFFF_FFFF;

/// Every kind the detector knows, as a Detect mask.
pub const DETECT_ALL: u32 = 0x1F;

pub(crate) const SIGNAL_MAP_HEAD_LEN: usize = 8;
pub(crate) const TEMPLATE_HEAD_LEN: usize = 24;
pub(crate) const ANCHOR_REF_LEN: usize = 16;
pub(crate) const SIGNALS_HEAD_LEN: usize = 8;
pub(crate) const SIGNAL_HEAD_LEN: usize = 48;
pub(crate) const POINT_LEN: usize = 16;
pub(crate) const CLEAR_SIGNALS_HEAD_LEN: usize = 16;
pub(crate) const SET_ALERT_HEAD_LEN: usize = 24;
pub(crate) const DETECT_LEN: usize = 32;
pub(crate) const ALERT_FIRED_HEAD_LEN: usize = 40;
pub(crate) const DETECTED_HEAD_LEN: usize = 8;
pub(crate) const CANDIDATE_HEAD_LEN: usize = 24;

crate::wire::wire_enum! {
    /// Which signals a template applies to, by direction.
    DirectionFilter {
        Any = 0 => "any",
        Long = 1 => "long",
        Short = 2 => "short",
    }
}

crate::wire::wire_enum! {
    /// The direction of a signal.
    Direction {
        None = 0 => "none",
        Long = 1 => "long",
        Short = 2 => "short",
    }
}

crate::wire::wire_enum! {
    /// When an alert fires.
    AlertCondition {
        /// The price goes from below the line to at or above it.
        CrossingUp = 1 => "crossing-up",
        /// The price goes from at or above the line to below it.
        CrossingDown = 2 => "crossing-down",
        /// Either.
        Crossing = 3 => "crossing",
    }
}

crate::wire::wire_enum! {
    /// How often an alert fires.
    AlertRepeat {
        /// The first time, then the alert is spent until it is set again.
        Once = 0 => "once",
        /// At most once in each bar of the displayed series.
        OncePerBar = 1 => "once-per-bar",
        /// On every crossing.
        EveryTime = 2 => "every-time",
    }
}

/// One anchor of a template: the time of one of the signal's points, moved by a whole
/// number of intervals of the displayed series, and a price from a point or a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnchorRef {
    /// Index of the point whose time the anchor takes.
    pub time_point: u32,
    /// A point index (`0..16`), [`SOURCE_ENTRY`], [`SOURCE_STOP`] or
    /// `SOURCE_TARGET + k`.
    pub price_source: u32,
    /// Intervals of the displayed series added to the time.
    pub offset: i32,
}

/// A template of a SetSignalMap, still in the buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Template<'a> {
    pub tool: u32,
    pub flags: u32,
    pub direction: DirectionFilter,
    /// The pane the template's drawing goes in; 0 is the main pane. A pane that does not
    /// exist when the signals are drawn gets no drawing.
    pub pane: u32,
    anchors: &'a [[u8; ANCHOR_REF_LEN]],
    pub properties: Properties<'a>,
}

impl<'a> Template<'a> {
    pub fn anchors(&self) -> impl ExactSizeIterator<Item = AnchorRef> + 'a {
        self.anchors.iter().map(|bytes| AnchorRef {
            time_point: u32_at(bytes, 0),
            price_source: u32_at(bytes, 4),
            offset: u32_at(bytes, 8) as i32,
        })
    }
}

/// The templates of a SetSignalMap, checked, still in the buffer.
#[derive(Clone, Copy, PartialEq)]
pub struct Templates<'a> {
    bytes: &'a [u8],
    count: u32,
}

impl<'a> Templates<'a> {
    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = Template<'a>> + 'a {
        let mut rest = self.bytes;
        (0..self.count).map_while(move |_| {
            let (template, len) = template_at(rest).ok()?;
            rest = &rest[len..];
            Some(template)
        })
    }
}

impl std::fmt::Debug for Templates<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// One signal of a SetSignals, still in the buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Signal<'a> {
    pub id: u32,
    pub direction: Direction,
    pub kind: &'a str,
    pub label: &'a str,
    pub entry: Option<f64>,
    pub stop: Option<f64>,
    points: &'a [[u8; POINT_LEN]],
    targets: &'a [[u8; 8]],
}

impl<'a> Signal<'a> {
    pub fn points(&self) -> impl ExactSizeIterator<Item = Anchor> + 'a {
        self.points.iter().map(|bytes| Anchor {
            time_ms: i64_at(bytes, 0),
            price: f64_at(bytes, 8),
        })
    }

    pub fn targets(&self) -> impl ExactSizeIterator<Item = f64> + 'a {
        self.targets.iter().map(|bytes| f64_at(bytes, 0))
    }
}

/// The signals of a SetSignals, checked, still in the buffer.
#[derive(Clone, Copy, PartialEq)]
pub struct Signals<'a> {
    bytes: &'a [u8],
    count: u32,
}

impl<'a> Signals<'a> {
    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = Signal<'a>> + 'a {
        let mut rest = self.bytes;
        (0..self.count).map_while(move |_| {
            let (signal, len) = signal_at(rest).ok()?;
            rest = &rest[len..];
            Some(signal)
        })
    }
}

impl std::fmt::Debug for Signals<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// What a ClearSignals removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalScope<'a> {
    All,
    Id(u32),
    Kind(&'a str),
}

/// `len` bytes of UTF-8 at `at`, then zero padding to a multiple of 8: the string and the
/// padded length.
pub(crate) fn string_at(bytes: &[u8], at: usize, len: u32) -> Result<(&str, usize), DecodeError> {
    let padded = pad8(len as usize);
    let body = bytes.get(at..at + padded).ok_or(DecodeError::BadPayload)?;
    let (text, padding) = body.split_at(len as usize);
    if padding.iter().any(|&b| b != 0) {
        return Err(DecodeError::BadPayload);
    }
    let text = std::str::from_utf8(text).map_err(|_| DecodeError::BadPayload)?;
    Ok((text, padded))
}

fn kind_valid(len: u32) -> bool {
    (1..=MAX_SIGNAL_TYPE_LEN).contains(&len)
}

/// One template at the start of `bytes`, and its length.
fn template_at(bytes: &[u8]) -> Result<(Template<'_>, usize), DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if bytes.len() < TEMPLATE_HEAD_LEN {
        return bad;
    }
    let tool = u32_at(bytes, 0);
    let anchor_count = u32_at(bytes, 4);
    let flags = u32_at(bytes, 8);
    let direction = DirectionFilter::from_wire(u32_at(bytes, 12));
    let properties_len = u32_at(bytes, 16) as usize;
    let pane = u32_at(bytes, 20);
    let (Some(direction), true) = (
        direction,
        anchor_count <= MAX_TEMPLATE_ANCHORS
            && flags & !TEMPLATE_LABEL_TEXT == 0
            && pane != crate::DEFAULT_PANE
            && properties_len.is_multiple_of(8),
    ) else {
        return bad;
    };
    let anchors_end = TEMPLATE_HEAD_LEN + anchor_count as usize * ANCHOR_REF_LEN;
    let end = anchors_end + properties_len;
    if bytes.len() < end {
        return bad;
    }
    let (anchors, _) = bytes[TEMPLATE_HEAD_LEN..anchors_end].as_chunks::<ANCHOR_REF_LEN>();
    for a in anchors {
        let time_point = u32_at(a, 0);
        let source = u32_at(a, 4);
        let source_valid = source < MAX_SIGNAL_POINTS
            || source == SOURCE_ENTRY
            || source == SOURCE_STOP
            || (SOURCE_TARGET..SOURCE_TARGET + MAX_SIGNAL_TARGETS).contains(&source);
        if time_point >= MAX_SIGNAL_POINTS || !source_valid || u32_at(a, 12) != 0 {
            return bad;
        }
    }
    let properties = properties_at(&bytes[..end], anchors_end)?;
    Ok((
        Template {
            tool,
            flags,
            direction,
            pane,
            anchors,
            properties,
        },
        end,
    ))
}

/// One signal at the start of `bytes`, and its length.
fn signal_at(bytes: &[u8]) -> Result<(Signal<'_>, usize), DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if bytes.len() < SIGNAL_HEAD_LEN {
        return bad;
    }
    let id = u32_at(bytes, 0);
    let direction = Direction::from_wire(u32_at(bytes, 4));
    let point_count = u32_at(bytes, 8);
    let target_count = u32_at(bytes, 12);
    let flags = u32_at(bytes, 16);
    let kind_len = u32_at(bytes, 20);
    let label_len = u32_at(bytes, 24);
    let reserved = u32_at(bytes, 28);
    let entry = f64_at(bytes, 32);
    let stop = f64_at(bytes, 40);
    let level_valid = |present: bool, value: f64| {
        if present {
            value.is_finite()
        } else {
            value.to_bits() == 0
        }
    };
    let has_entry = flags & SIGNAL_HAS_ENTRY != 0;
    let has_stop = flags & SIGNAL_HAS_STOP != 0;
    let (Some(direction), true) = (
        direction,
        id != 0
            && point_count <= MAX_SIGNAL_POINTS
            && target_count <= MAX_SIGNAL_TARGETS
            && flags & !(SIGNAL_HAS_ENTRY | SIGNAL_HAS_STOP) == 0
            && kind_valid(kind_len)
            && label_len <= MAX_SIGNAL_LABEL_LEN
            && reserved == 0
            && level_valid(has_entry, entry)
            && level_valid(has_stop, stop),
    ) else {
        return bad;
    };
    let points_end = SIGNAL_HEAD_LEN + point_count as usize * POINT_LEN;
    let targets_end = points_end + target_count as usize * 8;
    if bytes.len() < targets_end {
        return bad;
    }
    let (points, _) = bytes[SIGNAL_HEAD_LEN..points_end].as_chunks::<POINT_LEN>();
    let (targets, _) = bytes[points_end..targets_end].as_chunks::<8>();
    if points.iter().any(|p| !f64_at(p, 8).is_finite())
        || targets.iter().any(|t| !f64_at(t, 0).is_finite())
    {
        return bad;
    }
    let (kind, kind_padded) = string_at(bytes, targets_end, kind_len)?;
    let (label, label_padded) = string_at(bytes, targets_end + kind_padded, label_len)?;
    Ok((
        Signal {
            id,
            direction,
            kind,
            label,
            entry: has_entry.then_some(entry),
            stop: has_stop.then_some(stop),
            points,
            targets,
        },
        targets_end + kind_padded + label_padded,
    ))
}

/// Checks and decodes one of the commands 0x0030 to 0x0035. The header's flags were checked
/// to be 0.
pub(crate) fn signal_command(tag: u16, payload: &[u8]) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    match tag {
        tag::CMD_SET_SIGNAL_MAP => {
            if payload.len() < SIGNAL_MAP_HEAD_LEN {
                return bad;
            }
            let kind_len = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            if !kind_valid(kind_len) || count > MAX_TEMPLATES {
                return bad;
            }
            let (kind, padded) = string_at(payload, SIGNAL_MAP_HEAD_LEN, kind_len)?;
            let start = SIGNAL_MAP_HEAD_LEN + padded;
            let mut at = start;
            for _ in 0..count {
                let (_, len) = template_at(&payload[at..])?;
                at += len;
            }
            if at != payload.len() {
                return bad;
            }
            Ok(Command::SetSignalMap {
                kind,
                templates: Templates {
                    bytes: &payload[start..],
                    count,
                },
            })
        }
        tag::CMD_SET_SIGNALS => {
            if payload.len() < SIGNALS_HEAD_LEN {
                return bad;
            }
            let mode = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            if mode & !SIGNALS_MERGE != 0 || count > MAX_SIGNALS {
                return bad;
            }
            let mut at = SIGNALS_HEAD_LEN;
            for _ in 0..count {
                let (_, len) = signal_at(&payload[at..])?;
                at += len;
            }
            if at != payload.len() {
                return bad;
            }
            Ok(Command::SetSignals {
                merge: mode & SIGNALS_MERGE != 0,
                signals: Signals {
                    bytes: &payload[SIGNALS_HEAD_LEN..],
                    count,
                },
            })
        }
        tag::CMD_CLEAR_SIGNALS => {
            if payload.len() < CLEAR_SIGNALS_HEAD_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let scope = u32_at(payload, 0);
            let id = u32_at(payload, 4);
            let kind_len = u32_at(payload, 8);
            let rest = payload.len() - CLEAR_SIGNALS_HEAD_LEN;
            match scope {
                0 if id == 0 && kind_len == 0 && rest == 0 => Ok(Command::ClearSignals {
                    scope: SignalScope::All,
                }),
                1 if id != 0 && kind_len == 0 && rest == 0 => Ok(Command::ClearSignals {
                    scope: SignalScope::Id(id),
                }),
                2 if id == 0 && kind_valid(kind_len) => {
                    let (kind, padded) = string_at(payload, CLEAR_SIGNALS_HEAD_LEN, kind_len)?;
                    if padded != rest {
                        return bad;
                    }
                    Ok(Command::ClearSignals {
                        scope: SignalScope::Kind(kind),
                    })
                }
                _ => bad,
            }
        }
        tag::CMD_SET_ALERT => {
            if payload.len() < SET_ALERT_HEAD_LEN {
                return bad;
            }
            let alert_id = u32_at(payload, 0);
            let drawing_id = u32_at(payload, 4);
            let edge = u32_at(payload, 8);
            let condition = AlertCondition::from_wire(u32_at(payload, 12));
            let repeat = AlertRepeat::from_wire(u32_at(payload, 16));
            let label_len = u32_at(payload, 20);
            let (Some(condition), Some(repeat), true) = (
                condition,
                repeat,
                alert_id != 0
                    && alert_id != ALL_ALERTS
                    && drawing_id != crate::NO_DRAWING
                    && drawing_id != crate::ALL_DRAWINGS
                    && edge <= 2
                    && label_len <= MAX_SIGNAL_LABEL_LEN,
            ) else {
                return bad;
            };
            let (label, padded) = string_at(payload, SET_ALERT_HEAD_LEN, label_len)?;
            if SET_ALERT_HEAD_LEN + padded != payload.len() {
                return bad;
            }
            Ok(Command::SetAlert {
                alert_id,
                drawing_id,
                edge,
                condition,
                repeat,
                label,
            })
        }
        tag::CMD_REMOVE_ALERT => {
            if payload.len() != 8 || u32_at(payload, 4) != 0 || u32_at(payload, 0) == 0 {
                return bad;
            }
            Ok(Command::RemoveAlert {
                alert_id: u32_at(payload, 0),
            })
        }
        tag::CMD_DETECT => {
            if payload.len() != DETECT_LEN {
                return bad;
            }
            let request_id = u32_at(payload, 0);
            let kinds = u32_at(payload, 4);
            let from_ms = i64_at(payload, 8);
            let to_ms = i64_at(payload, 16);
            let sensitivity = f64_at(payload, 24);
            let valid = kinds != 0
                && kinds & !DETECT_ALL == 0
                && from_ms <= to_ms
                && (0.0..=1.0).contains(&sensitivity);
            if !valid {
                return bad;
            }
            Ok(Command::Detect {
                request_id,
                kinds,
                from_ms,
                to_ms,
                sensitivity,
            })
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

// --- encoders of the commands ---

/// A template as the encoder takes it.
#[derive(Debug, Clone, Copy)]
pub struct TemplateSpec<'a> {
    pub tool: u32,
    pub flags: u32,
    pub direction: DirectionFilter,
    pub anchors: &'a [AnchorRef],
    pub properties: &'a [(PropKey, PropertyValue<'a>)],
}

fn template_len(t: &TemplateSpec<'_>) -> usize {
    TEMPLATE_HEAD_LEN
        + t.anchors.len() * ANCHOR_REF_LEN
        + crate::drawing::properties_len(t.properties)
}

/// Appends one SetSignalMap: the templates of signal type `kind`, all for the main pane.
/// No templates removes the type's templates.
pub fn encode_set_signal_map(out: &mut Vec<u8>, kind: &str, templates: &[TemplateSpec<'_>]) {
    encode_set_signal_map_panes(
        out,
        kind,
        &templates.iter().map(|t| (*t, 0)).collect::<Vec<_>>(),
    );
}

/// As [`encode_set_signal_map`], with the pane each template's drawing goes in.
pub fn encode_set_signal_map_panes(
    out: &mut Vec<u8>,
    kind: &str,
    templates: &[(TemplateSpec<'_>, u32)],
) {
    let len = SIGNAL_MAP_HEAD_LEN
        + pad8(kind.len())
        + templates
            .iter()
            .map(|(t, _)| template_len(t))
            .sum::<usize>();
    put_header(out, tag::CMD_SET_SIGNAL_MAP, len);
    put_u32(out, kind.len() as u32);
    put_u32(out, templates.len() as u32);
    put_padded_str(out, kind);
    for (t, pane) in templates {
        put_u32(out, t.tool);
        put_u32(out, t.anchors.len() as u32);
        put_u32(out, t.flags);
        put_u32(out, t.direction as u32);
        put_u32(out, crate::drawing::properties_len(t.properties) as u32);
        put_u32(out, *pane);
        for a in t.anchors {
            put_u32(out, a.time_point);
            put_u32(out, a.price_source);
            put_u32(out, a.offset as u32);
            put_u32(out, 0);
        }
        put_properties(out, t.properties);
    }
}

/// A signal as the encoder takes it.
#[derive(Debug, Clone, Copy)]
pub struct SignalSpec<'a> {
    pub id: u32,
    pub kind: &'a str,
    pub direction: Direction,
    pub points: &'a [Anchor],
    pub entry: Option<f64>,
    pub stop: Option<f64>,
    pub targets: &'a [f64],
    pub label: &'a str,
}

fn signal_len(s: &SignalSpec<'_>) -> usize {
    SIGNAL_HEAD_LEN
        + s.points.len() * POINT_LEN
        + s.targets.len() * 8
        + pad8(s.kind.len())
        + pad8(s.label.len())
}

/// Appends one SetSignals. `merge` adds to the signals held instead of replacing them.
pub fn encode_set_signals(out: &mut Vec<u8>, merge: bool, signals: &[SignalSpec<'_>]) {
    let len = SIGNALS_HEAD_LEN + signals.iter().map(signal_len).sum::<usize>();
    put_header(out, tag::CMD_SET_SIGNALS, len);
    put_u32(out, if merge { SIGNALS_MERGE } else { 0 });
    put_u32(out, signals.len() as u32);
    for s in signals {
        let mut flags = 0;
        if s.entry.is_some() {
            flags |= SIGNAL_HAS_ENTRY;
        }
        if s.stop.is_some() {
            flags |= SIGNAL_HAS_STOP;
        }
        put_u32(out, s.id);
        put_u32(out, s.direction as u32);
        put_u32(out, s.points.len() as u32);
        put_u32(out, s.targets.len() as u32);
        put_u32(out, flags);
        put_u32(out, s.kind.len() as u32);
        put_u32(out, s.label.len() as u32);
        put_u32(out, 0);
        out.extend_from_slice(&s.entry.unwrap_or(0.0).to_le_bytes());
        out.extend_from_slice(&s.stop.unwrap_or(0.0).to_le_bytes());
        for p in s.points {
            out.extend_from_slice(&p.time_ms.to_le_bytes());
            out.extend_from_slice(&p.price.to_le_bytes());
        }
        for t in s.targets {
            out.extend_from_slice(&t.to_le_bytes());
        }
        put_padded_str(out, s.kind);
        put_padded_str(out, s.label);
    }
}

/// Appends one ClearSignals.
pub fn encode_clear_signals(out: &mut Vec<u8>, scope: SignalScope<'_>) {
    let (code, id, kind) = match scope {
        SignalScope::All => (0, 0, ""),
        SignalScope::Id(id) => (1, id, ""),
        SignalScope::Kind(kind) => (2, 0, kind),
    };
    put_header(
        out,
        tag::CMD_CLEAR_SIGNALS,
        CLEAR_SIGNALS_HEAD_LEN + pad8(kind.len()),
    );
    put_u32(out, code);
    put_u32(out, id);
    put_u32(out, kind.len() as u32);
    put_u32(out, 0);
    put_padded_str(out, kind);
}

/// Appends one SetAlert.
pub fn encode_set_alert(
    out: &mut Vec<u8>,
    alert_id: u32,
    drawing_id: u32,
    edge: u32,
    condition: AlertCondition,
    repeat: AlertRepeat,
    label: &str,
) {
    put_header(
        out,
        tag::CMD_SET_ALERT,
        SET_ALERT_HEAD_LEN + pad8(label.len()),
    );
    put_u32(out, alert_id);
    put_u32(out, drawing_id);
    put_u32(out, edge);
    put_u32(out, condition as u32);
    put_u32(out, repeat as u32);
    put_u32(out, label.len() as u32);
    put_padded_str(out, label);
}

/// Appends one RemoveAlert; [`ALL_ALERTS`] removes every alert.
pub fn encode_remove_alert(out: &mut Vec<u8>, alert_id: u32) {
    put_header(out, tag::CMD_REMOVE_ALERT, 8);
    put_u32(out, alert_id);
    put_u32(out, 0);
}

/// Appends one Detect.
pub fn encode_detect(
    out: &mut Vec<u8>,
    request_id: u32,
    kinds: u32,
    from_ms: i64,
    to_ms: i64,
    sensitivity: f64,
) {
    put_header(out, tag::CMD_DETECT, DETECT_LEN);
    put_u32(out, request_id);
    put_u32(out, kinds);
    out.extend_from_slice(&from_ms.to_le_bytes());
    out.extend_from_slice(&to_ms.to_le_bytes());
    out.extend_from_slice(&sensitivity.to_le_bytes());
}

// --- events ---

/// An alert that fired, as [`Event::AlertFired`](crate::Event::AlertFired) carries it.
#[derive(Debug, Clone, PartialEq)]
pub struct AlertFired {
    pub alert_id: u32,
    pub drawing_id: u32,
    pub time_ms: i64,
    /// The price that crossed.
    pub price: f64,
    /// The line's price at `time_ms`.
    pub line_price: f64,
    /// [`AlertCondition::CrossingUp`] or [`AlertCondition::CrossingDown`].
    pub direction: AlertCondition,
    pub label: String,
    /// The price came from a replay, not from the feed.
    pub replayed: bool,
}

/// Bit 0 of the flags byte of an AlertFired (byte 33 of its payload): the price that
/// crossed came from a replay.
pub const ALERT_REPLAYED: u32 = 1;

/// A pattern the detector found, as a Detected event carries it.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedCandidate {
    pub score: f64,
    /// The kind's bit of the Detect mask.
    pub kind: u32,
    /// Times of the bars the pattern was fitted to.
    pub pivots: Vec<i64>,
    pub label: String,
    /// The drawing, as an AddDrawing payload with id 0: the host writes its id at offset
    /// 0 and sends it.
    pub record: Vec<u8>,
}

/// A candidate as the encoder takes it.
#[derive(Debug, Clone, Copy)]
pub struct CandidateSpec<'a> {
    pub score: f64,
    pub kind: u32,
    pub pivots: &'a [i64],
    pub label: &'a str,
    pub tool: u32,
    pub pane: u32,
    pub anchors: &'a [Anchor],
    pub properties: &'a [(PropKey, PropertyValue<'a>)],
}

fn candidate_len(c: &CandidateSpec<'_>) -> usize {
    CANDIDATE_HEAD_LEN
        + c.pivots.len() * 8
        + pad8(c.label.len())
        + record_len(c.anchors.len(), c.properties)
}

pub(crate) fn put_alert_fired(out: &mut Vec<u8>, fired: &AlertFiredRef<'_>) {
    put_header(
        out,
        tag::EVENT_ALERT_FIRED,
        ALERT_FIRED_HEAD_LEN + pad8(fired.label.len()),
    );
    put_u32(out, fired.alert_id);
    put_u32(out, fired.drawing_id);
    out.extend_from_slice(&fired.time_ms.to_le_bytes());
    out.extend_from_slice(&fired.price.to_le_bytes());
    out.extend_from_slice(&fired.line_price.to_le_bytes());
    put_u32(
        out,
        fired.direction as u32
            | if fired.replayed {
                ALERT_REPLAYED << 8
            } else {
                0
            },
    );
    put_u32(out, fired.label.len() as u32);
    put_padded_str(out, fired.label);
}

/// An AlertFired as the encoder takes it, borrowing its label.
#[derive(Debug, Clone, Copy)]
pub struct AlertFiredRef<'a> {
    pub alert_id: u32,
    pub drawing_id: u32,
    pub time_ms: i64,
    pub price: f64,
    pub line_price: f64,
    pub direction: AlertCondition,
    pub label: &'a str,
    /// The price came from a replay, not from the feed.
    pub replayed: bool,
}

pub(crate) fn put_detected(out: &mut Vec<u8>, request_id: u32, candidates: &[CandidateSpec<'_>]) {
    let len = DETECTED_HEAD_LEN + candidates.iter().map(candidate_len).sum::<usize>();
    put_header(out, tag::EVENT_DETECTED, len);
    put_u32(out, request_id);
    put_u32(out, candidates.len() as u32);
    for c in candidates {
        out.extend_from_slice(&c.score.to_le_bytes());
        put_u32(out, c.kind);
        put_u32(out, c.pivots.len() as u32);
        put_u32(out, c.label.len() as u32);
        put_u32(out, record_len(c.anchors.len(), c.properties) as u32);
        for t in c.pivots {
            out.extend_from_slice(&t.to_le_bytes());
        }
        put_padded_str(out, c.label);
        let header = DrawingHeader {
            id: 0,
            tool: c.tool,
            pane: c.pane,
            flags: 0,
            z: 0,
        };
        put_record(out, &header, c.anchors, c.properties);
    }
}

pub(crate) fn alert_fired_at(payload: &[u8]) -> Result<AlertFired, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if payload.len() < ALERT_FIRED_HEAD_LEN {
        return bad;
    }
    let word = u32_at(payload, 32);
    let direction = AlertCondition::from_wire(word & 0xFF);
    let flags = word >> 8;
    if flags & !ALERT_REPLAYED != 0 {
        return bad;
    }
    let label_len = u32_at(payload, 36);
    let Some(direction @ (AlertCondition::CrossingUp | AlertCondition::CrossingDown)) = direction
    else {
        return bad;
    };
    if label_len > MAX_SIGNAL_LABEL_LEN {
        return bad;
    }
    let (label, padded) = string_at(payload, ALERT_FIRED_HEAD_LEN, label_len)?;
    if ALERT_FIRED_HEAD_LEN + padded != payload.len() {
        return bad;
    }
    Ok(AlertFired {
        alert_id: u32_at(payload, 0),
        drawing_id: u32_at(payload, 4),
        time_ms: i64_at(payload, 8),
        price: f64_at(payload, 16),
        line_price: f64_at(payload, 24),
        direction,
        label: label.to_owned(),
        replayed: flags & ALERT_REPLAYED != 0,
    })
}

pub(crate) fn detected_at(payload: &[u8]) -> Result<(u32, Vec<DetectedCandidate>), DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if payload.len() < DETECTED_HEAD_LEN {
        return bad;
    }
    let request_id = u32_at(payload, 0);
    let count = u32_at(payload, 4);
    let mut at = DETECTED_HEAD_LEN;
    let mut out = Vec::new();
    for _ in 0..count {
        let rest = &payload[at..];
        if rest.len() < CANDIDATE_HEAD_LEN {
            return bad;
        }
        let score = f64_at(rest, 0);
        let kind = u32_at(rest, 8);
        let pivot_count = u32_at(rest, 12) as usize;
        let label_len = u32_at(rest, 16);
        let record_len = u32_at(rest, 20) as usize;
        if label_len > MAX_SIGNAL_LABEL_LEN || !record_len.is_multiple_of(8) {
            return bad;
        }
        let pivots_end =
            CANDIDATE_HEAD_LEN + pivot_count.checked_mul(8).ok_or(DecodeError::BadPayload)?;
        if rest.len() < pivots_end {
            return bad;
        }
        let pivots = rest[CANDIDATE_HEAD_LEN..pivots_end]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| i64_at(b, 0))
            .collect();
        let (label, padded) = string_at(rest, pivots_end, label_len)?;
        let record_start = pivots_end + padded;
        let record = rest
            .get(record_start..record_start + record_len)
            .ok_or(DecodeError::BadPayload)?;
        crate::drawing::record_at_with_id(record, true)?;
        out.push(DetectedCandidate {
            score,
            kind,
            pivots,
            label: label.to_owned(),
            record: record.to_vec(),
        });
        at += record_start + record_len;
    }
    if at != payload.len() {
        return bad;
    }
    Ok((request_id, out))
}
