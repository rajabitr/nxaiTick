//! The display list: what the core tells a host to paint.

use crate::drawing::PathVerb;
use crate::wire::{
    f32_at, items_at, pad8, padded_str_at, put_f32s, put_header, put_padded_str, put_u32s, quad_at,
    u32_at, wire_enum, Messages,
};
use crate::{tag, DecodeError};

/// Size of the fixed part of a `RectBatch` payload (`rgba` and `count`) in bytes.
const RECT_BATCH_HEAD_LEN: usize = 8;

/// Size of the fixed part of a `Lines` payload (`rgba`, `count`, `width` and `dash`) in bytes.
const LINES_HEAD_LEN: usize = 16;

/// Size of one rectangle or one line segment in bytes: four `f32`.
const QUAD_LEN: usize = 16;

/// Size of a `Layer` payload in bytes.
const LAYER_LEN: usize = 8;

/// Bit 0 of the `flags` field of a `Layer`: clear the layer and repaint it.
const LAYER_REPAINT: u32 = 1;

/// Size of the fixed part of a `Text` payload in bytes: everything before the string.
const TEXT_HEAD_LEN: usize = 24;

/// Size of a `ClipSet` payload in bytes: four `f32`.
const CLIP_SET_LEN: usize = 16;

/// Size of the fixed part of a `Polyline` payload (`rgba`, `count`, `width` and `dash`) in
/// bytes.
const POLYLINE_HEAD_LEN: usize = 16;

/// Size of the fixed part of a `Polygon` payload (`rgba` and `count`) in bytes.
const POLYGON_HEAD_LEN: usize = 8;

/// Size of one point in bytes: two `f32`.
const POINT_LEN: usize = 8;

/// Size of the fixed part of a `Path` payload in bytes: `fill`, `stroke`, `width`, `dash`,
/// `verb_count` and `point_count`.
const PATH_HEAD_LEN: usize = 24;

/// The most verbs one `Path` may hold.
pub const MAX_PATH_VERBS: u32 = 1 << 16;

wire_enum! {
    /// How a line is dashed. Lengths are in CSS pixels.
    Dash {
        Solid = 0 => "solid",
        /// 4 on, 4 off.
        Dashed = 1 => "dashed",
        /// 1 on, 3 off.
        Dotted = 2 => "dotted",
    }
}

wire_enum! {
    /// Which part of a text sits at its `x`.
    Align {
        Left = 0 => "left",
        Center = 1 => "center",
        Right = 2 => "right",
    }
}

wire_enum! {
    /// Which line of a text sits at its `y`.
    Baseline {
        Alphabetic = 0 => "alphabetic",
        Middle = 1 => "middle",
        Top = 2 => "top",
        Bottom = 3 => "bottom",
    }
}

/// How a text is drawn: everything about a `Text` operation but its place and its string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    /// Color, `0xRRGGBBAA`.
    pub rgba: u32,
    /// Font role. `0` is the interface font; the host maps a role to a font family.
    pub font: u8,
    /// Font size in CSS pixels.
    pub size: f32,
    pub align: Align,
    pub baseline: Baseline,
}

/// A decoded draw operation. Hosts normally paint straight from the bytes; this type exists
/// for tests and for hosts written in Rust.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawOp {
    /// Filled rectangles in one color. `rgba` is `0xRRGGBBAA`: sRGB, with straight (not
    /// premultiplied) alpha. Each rectangle is `[x, y, width, height]` in CSS pixels.
    RectBatch { rgba: u32, rects: Vec<[f32; 4]> },
    /// Line segments in one color, `width` CSS pixels wide. Each is `[x1, y1, x2, y2]`.
    Lines {
        rgba: u32,
        width: f32,
        dash: Dash,
        lines: Vec<[f32; 4]>,
    },
    /// The operations up to the next `Layer` belong to layer `layer`. With `repaint` the host
    /// clears the layer first; without it the layer keeps its picture and no operation
    /// follows.
    Layer { layer: u32, repaint: bool },
    /// One line of text at `(x, y)`.
    Text {
        style: TextStyle,
        x: f32,
        y: f32,
        text: String,
    },
    /// Later operations in this layer are clipped to this rectangle.
    ClipSet {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    /// Later operations in this layer are not clipped.
    ClipClear,
    /// One line through `points` in order, `width` CSS pixels wide, with round joins and
    /// butt ends. Each point is `[x, y]`.
    Polyline {
        rgba: u32,
        width: f32,
        dash: Dash,
        points: Vec<[f32; 2]>,
    },
    /// The area inside `points`, filled by the non-zero rule.
    Polygon { rgba: u32, points: Vec<[f32; 2]> },
    /// A path of straight and curved pieces, filled by the non-zero rule in `fill` and then
    /// stroked in `stroke`, `width` CSS pixels wide. A color with zero alpha is not painted.
    /// Each verb takes its points from `points` in order.
    Path {
        fill: u32,
        stroke: u32,
        width: f32,
        dash: Dash,
        verbs: Vec<PathVerb>,
        points: Vec<[f32; 2]>,
    },
}

/// The frame the core hands to a host. Cleared and refilled on every render; the allocation
/// is kept, so a steady scene allocates nothing per frame.
#[derive(Debug, Default)]
pub struct DisplayList {
    bytes: Vec<u8>,
}

impl DisplayList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes every draw operation and keeps the allocation.
    pub fn clear(&mut self) {
        self.bytes.clear();
    }

    /// The encoded frame: zero or more messages, back to back.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Appends the four values of each item, as rectangles and line segments are stored.
    fn put_quads(&mut self, quads: &[[f32; 4]]) {
        put_f32s(&mut self.bytes, quads.as_flattened());
    }

    /// Appends one `RectBatch` with `flags = 0`. An empty `rects` is allowed and writes a
    /// batch with `count = 0`.
    pub fn rect_batch(&mut self, rgba: u32, rects: &[[f32; 4]]) {
        debug_assert!(
            u32::try_from(rects.len()).is_ok(),
            "rectangle count must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::DRAW_RECT_BATCH,
            RECT_BATCH_HEAD_LEN + rects.len() * QUAD_LEN,
        );
        put_u32s(&mut self.bytes, &[rgba, rects.len() as u32]);
        self.put_quads(rects);
    }

    /// Appends one `Lines`: segments `[x1, y1, x2, y2]` in one color, `width` CSS pixels
    /// wide. An empty `lines` is allowed and writes `count = 0`.
    pub fn lines(&mut self, rgba: u32, width: f32, dash: Dash, lines: &[[f32; 4]]) {
        debug_assert!(
            u32::try_from(lines.len()).is_ok(),
            "line count must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::DRAW_LINES,
            LINES_HEAD_LEN + lines.len() * QUAD_LEN,
        );
        put_u32s(
            &mut self.bytes,
            &[rgba, lines.len() as u32, width.to_bits(), dash as u32],
        );
        self.put_quads(lines);
    }

    /// Appends one `Layer`. With `repaint` the host clears layer `layer` and paints the
    /// operations that follow, up to the next `Layer`. Without it the layer keeps its
    /// previous picture and nothing may follow but the next `Layer`.
    pub fn layer(&mut self, layer: u32, repaint: bool) {
        put_header(&mut self.bytes, tag::DRAW_LAYER, LAYER_LEN);
        put_u32s(
            &mut self.bytes,
            &[layer, if repaint { LAYER_REPAINT } else { 0 }],
        );
    }

    /// Appends one `Text`: `text` on one line at `(x, y)`, padded with zero bytes to a
    /// multiple of 8.
    pub fn text(&mut self, style: TextStyle, x: f32, y: f32, text: &str) {
        debug_assert!(
            u32::try_from(text.len()).is_ok(),
            "text length must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::DRAW_TEXT,
            TEXT_HEAD_LEN + pad8(text.len()),
        );
        put_u32s(
            &mut self.bytes,
            &[
                style.rgba,
                u32::from_le_bytes([style.font, style.align as u8, style.baseline as u8, 0]),
                x.to_bits(),
                y.to_bits(),
                style.size.to_bits(),
                text.len() as u32,
            ],
        );
        put_padded_str(&mut self.bytes, text);
    }

    /// Appends one `ClipSet`: later operations in this layer are clipped to the rectangle,
    /// until the next `ClipSet`, `ClipClear` or `Layer`.
    pub fn clip_set(&mut self, x: f32, y: f32, width: f32, height: f32) {
        put_header(&mut self.bytes, tag::DRAW_CLIP_SET, CLIP_SET_LEN);
        put_f32s(&mut self.bytes, &[x, y, width, height]);
    }

    /// Appends one `ClipClear`: later operations in this layer are not clipped.
    pub fn clip_clear(&mut self) {
        put_header(&mut self.bytes, tag::DRAW_CLIP_CLEAR, 0);
    }

    fn put_points(&mut self, points: &[[f32; 2]]) {
        put_f32s(&mut self.bytes, points.as_flattened());
    }

    /// Appends one `Polyline`: one line through `points`, `width` CSS pixels wide. An empty
    /// `points` is allowed and writes `count = 0`.
    pub fn polyline(&mut self, rgba: u32, width: f32, dash: Dash, points: &[[f32; 2]]) {
        debug_assert!(
            u32::try_from(points.len()).is_ok(),
            "point count must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::DRAW_POLYLINE,
            POLYLINE_HEAD_LEN + points.len() * POINT_LEN,
        );
        put_u32s(
            &mut self.bytes,
            &[rgba, points.len() as u32, width.to_bits(), dash as u32],
        );
        self.put_points(points);
    }

    /// Appends one `Polygon`: the area inside `points`, filled by the non-zero rule.
    pub fn polygon(&mut self, rgba: u32, points: &[[f32; 2]]) {
        debug_assert!(
            u32::try_from(points.len()).is_ok(),
            "point count must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::DRAW_POLYGON,
            POLYGON_HEAD_LEN + points.len() * POINT_LEN,
        );
        put_u32s(&mut self.bytes, &[rgba, points.len() as u32]);
        self.put_points(points);
    }

    /// Appends one `Path`. The verbs must take exactly the points given, and the first verb
    /// must be a move; [`decode_display_list`] rejects a path that breaks this.
    pub fn path(
        &mut self,
        fill: u32,
        stroke: u32,
        width: f32,
        dash: Dash,
        verbs: &[PathVerb],
        points: &[[f32; 2]],
    ) {
        debug_assert!(
            u32::try_from(verbs.len()).is_ok() && u32::try_from(points.len()).is_ok(),
            "counts must fit in u32"
        );
        put_header(
            &mut self.bytes,
            tag::DRAW_PATH,
            PATH_HEAD_LEN + pad8(verbs.len()) + points.len() * POINT_LEN,
        );
        put_u32s(
            &mut self.bytes,
            &[
                fill,
                stroke,
                width.to_bits(),
                dash as u32,
                verbs.len() as u32,
                points.len() as u32,
            ],
        );
        self.bytes.extend(verbs.iter().map(|&verb| verb as u8));
        let padded = self.bytes.len() + pad8(verbs.len()) - verbs.len();
        self.bytes.resize(padded, 0);
        self.put_points(points);
    }
}

fn point_at(bytes: &[u8; POINT_LEN]) -> [f32; 2] {
    [f32_at(bytes, 0), f32_at(bytes, 4)]
}

/// Checks and decodes one message of a display list whose framing is already known to be
/// valid. `None` is a message whose tag is not a draw operation this crate knows.
pub(crate) fn draw_op(tag: u16, payload: &[u8]) -> Result<Option<DrawOp>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let op = match tag {
        tag::DRAW_RECT_BATCH => {
            if payload.len() < RECT_BATCH_HEAD_LEN {
                return bad;
            }
            let rgba = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            let rects = items_at::<QUAD_LEN>(payload, RECT_BATCH_HEAD_LEN, count)?;
            DrawOp::RectBatch {
                rgba,
                rects: rects.iter().map(quad_at).collect(),
            }
        }
        tag::DRAW_LINES => {
            if payload.len() < LINES_HEAD_LEN {
                return bad;
            }
            let rgba = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            let width = f32_at(payload, 8);
            let Some(dash) = Dash::from_wire(u32_at(payload, 12)) else {
                return bad;
            };
            let lines = items_at::<QUAD_LEN>(payload, LINES_HEAD_LEN, count)?;
            DrawOp::Lines {
                rgba,
                width,
                dash,
                lines: lines.iter().map(quad_at).collect(),
            }
        }
        tag::DRAW_LAYER => {
            if payload.len() != LAYER_LEN {
                return bad;
            }
            let layer = u32_at(payload, 0);
            let flags = u32_at(payload, 4);
            if flags & !LAYER_REPAINT != 0 || layer >= crate::LAYER_COUNT {
                return bad;
            }
            DrawOp::Layer {
                layer,
                repaint: flags & LAYER_REPAINT != 0,
            }
        }
        tag::DRAW_TEXT => {
            if payload.len() < TEXT_HEAD_LEN {
                return bad;
            }
            let rgba = u32_at(payload, 0);
            let font = payload[4];
            let align = Align::from_wire(u32::from(payload[5]));
            let baseline = Baseline::from_wire(u32::from(payload[6]));
            let reserved = payload[7];
            let x = f32_at(payload, 8);
            let y = f32_at(payload, 12);
            let size = f32_at(payload, 16);
            let byte_len = u32_at(payload, 20);
            let (Some(align), Some(baseline), 0) = (align, baseline, reserved) else {
                return bad;
            };
            let text = padded_str_at(payload, TEXT_HEAD_LEN, byte_len)?;
            DrawOp::Text {
                style: TextStyle {
                    rgba,
                    font,
                    size,
                    align,
                    baseline,
                },
                x,
                y,
                text: text.to_owned(),
            }
        }
        tag::DRAW_CLIP_SET => {
            if payload.len() != CLIP_SET_LEN {
                return bad;
            }
            DrawOp::ClipSet {
                x: f32_at(payload, 0),
                y: f32_at(payload, 4),
                width: f32_at(payload, 8),
                height: f32_at(payload, 12),
            }
        }
        tag::DRAW_CLIP_CLEAR => {
            if !payload.is_empty() {
                return bad;
            }
            DrawOp::ClipClear
        }
        tag::DRAW_POLYLINE => {
            if payload.len() < POLYLINE_HEAD_LEN {
                return bad;
            }
            let rgba = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            let width = f32_at(payload, 8);
            let Some(dash) = Dash::from_wire(u32_at(payload, 12)) else {
                return bad;
            };
            let points = items_at::<POINT_LEN>(payload, POLYLINE_HEAD_LEN, count)?;
            DrawOp::Polyline {
                rgba,
                width,
                dash,
                points: points.iter().map(point_at).collect(),
            }
        }
        tag::DRAW_POLYGON => {
            if payload.len() < POLYGON_HEAD_LEN {
                return bad;
            }
            let rgba = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            let points = items_at::<POINT_LEN>(payload, POLYGON_HEAD_LEN, count)?;
            DrawOp::Polygon {
                rgba,
                points: points.iter().map(point_at).collect(),
            }
        }
        tag::DRAW_PATH => {
            if payload.len() < PATH_HEAD_LEN {
                return bad;
            }
            let fill = u32_at(payload, 0);
            let stroke = u32_at(payload, 4);
            let width = f32_at(payload, 8);
            let Some(dash) = Dash::from_wire(u32_at(payload, 12)) else {
                return bad;
            };
            let verb_count = u32_at(payload, 16);
            let point_count = u32_at(payload, 20);
            if verb_count > MAX_PATH_VERBS {
                return bad;
            }
            // At most 65,536 verbs, so this cannot overflow.
            let points_at = PATH_HEAD_LEN + pad8(verb_count as usize);
            if payload.len() < points_at {
                return bad;
            }
            let (head, tail) = payload.split_at(points_at);
            let verb_bytes = &head[PATH_HEAD_LEN..PATH_HEAD_LEN + verb_count as usize];
            if head[PATH_HEAD_LEN + verb_count as usize..]
                .iter()
                .any(|&byte| byte != 0)
            {
                return bad;
            }
            let points = items_at::<POINT_LEN>(tail, 0, point_count)?;
            let mut verbs = Vec::with_capacity(verb_bytes.len());
            let mut needed = 0usize;
            for (k, &byte) in verb_bytes.iter().enumerate() {
                let Some(verb) = PathVerb::from_wire(u32::from(byte)) else {
                    return bad;
                };
                if k == 0 && verb != PathVerb::Move {
                    return bad;
                }
                needed += verb.points();
                verbs.push(verb);
            }
            if needed != points.len() {
                return bad;
            }
            DrawOp::Path {
                fill,
                stroke,
                width,
                dash,
                verbs,
                points: points.iter().map(point_at).collect(),
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Decodes a display list into owned values, for tests and for hosts written in Rust.
///
/// A message whose tag this function does not know is skipped once its framing has been
/// checked, so the result is never [`DecodeError::UnknownTag`]. The `flags` of a header are
/// ignored. Each message is checked on its own: its `payload_len`, its reserved fields, its
/// padding, that a string is UTF-8, and that `dash`, `align` and `baseline` are values that
/// exist. Coordinates, sizes and colors are not checked, and neither is the order of the
/// messages (the Layer rule of the specification). On an error no draw operation is returned.
///
/// A host in another language walks the buffer the same way: read the header, paint the
/// message if it knows the tag, then move on by `payload_len` bytes.
pub fn decode_display_list(buf: &[u8]) -> Result<Vec<DrawOp>, DecodeError> {
    let mut out = Vec::new();
    for message in Messages::new(buf) {
        let (tag, _flags, payload) = message?;
        if let Some(op) = draw_op(tag, payload)? {
            out.push(op);
        }
    }
    Ok(out)
}
