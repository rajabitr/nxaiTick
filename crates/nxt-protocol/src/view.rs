//! Commands of the view and of how the chart writes things: the visible time range, the
//! range of a price scale, the price precision, the calendar and the side of the price
//! axis. And the event that reports the panes and their scales.

use crate::chart::{ScaleMode, Side};
use crate::commands::{Command, MAX_PRICE_PRECISION, PRICE_PRECISION_AUTO};
use crate::wire::{
    f32_at, f64_at, i64_at, put_f32, put_f64, put_header, put_u32, u32_at, wire_enum,
};
use crate::{tag, DecodeError};

const SET_VISIBLE_RANGE_LEN: usize = 16;
const SET_PRICE_RANGE_LEN: usize = 32;
const PAIR_LEN: usize = 8;
const SET_CROSSHAIR_LEN: usize = 24;
/// Size of the fixed part of a `PanesChanged` payload in bytes.
const PANES_CHANGED_HEAD_LEN: usize = 8;
/// Size of one pane of a `PanesChanged` in bytes.
const PANE_STATE_LEN: usize = 56;

/// Bit 0 of the `flags` of a SetPriceRange, and of a scale in PanesChanged: the scale is
/// automatic.
pub const SCALE_AUTO: u32 = 1;

wire_enum! {
    /// The calendar of the time axis, the crosshair's time label and the readout.
    Calendar {
        /// The Gregorian calendar. What a new engine uses.
        Gregorian = 0 => "gregorian",
        /// The Solar Hijri (Jalali, Persian) calendar.
        Jalali = 1 => "jalali",
    }
}

wire_enum! {
    /// How the crosshair is drawn.
    CrosshairMode {
        /// Lines and labels at the pointer. What a new engine uses.
        Normal = 0 => "normal",
        /// The horizontal line snaps to the nearest open, high, low or close of the bar.
        Magnet = 1 => "magnet",
        /// No lines and no labels; readout, events and hover still follow the pointer.
        Hidden = 2 => "hidden",
    }
}

/// One price scale as PanesChanged reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleState {
    pub mode: ScaleMode,
    /// The scale fits itself to what is drawn on it.
    pub auto: bool,
    /// The bottom and the top of a manual scale, in the units of its axis labels (prices
    /// for normal and log, percent for percent, the indexed value for indexed). 0 when
    /// automatic.
    pub from: f64,
    pub to: f64,
}

/// One pane as PanesChanged reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneState {
    pub pane_id: u32,
    pub weight: f32,
    /// The right scale, then the left one.
    pub scales: [ScaleState; 2],
}

/// Decodes one command of this module.
pub(crate) fn view_command(tag: u16, payload: &[u8]) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    match tag {
        tag::CMD_SET_VISIBLE_RANGE => {
            if payload.len() != SET_VISIBLE_RANGE_LEN {
                return bad;
            }
            let from_ms = i64_at(payload, 0);
            let to_ms = i64_at(payload, 8);
            if from_ms > to_ms {
                return bad;
            }
            Ok(Command::SetVisibleRange { from_ms, to_ms })
        }
        tag::CMD_SET_PRICE_RANGE => {
            if payload.len() != SET_PRICE_RANGE_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let pane_id = u32_at(payload, 0);
            let Some(side) = Side::from_wire(u32_at(payload, 4)) else {
                return bad;
            };
            let flags = u32_at(payload, 8);
            let from = f64_at(payload, 16);
            let to = f64_at(payload, 24);
            let auto = flags & SCALE_AUTO != 0;
            let valid = flags & !SCALE_AUTO == 0
                && if auto {
                    from.to_bits() == 0 && to.to_bits() == 0
                } else {
                    from.is_finite() && to.is_finite() && from != to
                };
            if !valid {
                return bad;
            }
            Ok(Command::SetPriceRange {
                pane_id,
                side,
                range: (!auto).then_some((from, to)),
            })
        }
        tag::CMD_SET_PRICE_PRECISION => {
            if payload.len() != PAIR_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            let precision = u32_at(payload, 0);
            if precision > MAX_PRICE_PRECISION && precision != PRICE_PRECISION_AUTO {
                return bad;
            }
            Ok(Command::SetPricePrecision { precision })
        }
        tag::CMD_SET_CALENDAR => {
            if payload.len() != PAIR_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            match Calendar::from_wire(u32_at(payload, 0)) {
                Some(calendar) => Ok(Command::SetCalendar { calendar }),
                None => bad,
            }
        }
        tag::CMD_SET_PRICE_AXIS_SIDE => {
            if payload.len() != PAIR_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            match Side::from_wire(u32_at(payload, 0)) {
                Some(side) => Ok(Command::SetPriceAxisSide { side }),
                None => bad,
            }
        }
        tag::CMD_SET_CROSSHAIR => {
            if payload.len() != SET_CROSSHAIR_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            let flags = u32_at(payload, 0);
            let time_ms = i64_at(payload, 8);
            let price = f64_at(payload, 16);
            match flags {
                0 if time_ms == 0 && price.to_bits() == 0 => Ok(Command::SetCrosshair { at: None }),
                CROSSHAIR_SHOWN if price.is_finite() => Ok(Command::SetCrosshair {
                    at: Some((time_ms, price)),
                }),
                _ => bad,
            }
        }
        tag::CMD_SET_CROSSHAIR_MODE => {
            if payload.len() != PAIR_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            match CrosshairMode::from_wire(u32_at(payload, 0)) {
                Some(mode) => Ok(Command::SetCrosshairMode { mode }),
                None => bad,
            }
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

/// Bit 0 of the `flags` of a SetCrosshair: the crosshair is shown at the time and price.
pub const CROSSHAIR_SHOWN: u32 = 1;

/// Appends a `SetCrosshair` command to `out`: 32 bytes. `None` takes away a crosshair
/// that an earlier SetCrosshair showed.
pub fn encode_set_crosshair(out: &mut Vec<u8>, at: Option<(i64, f64)>) {
    put_header(out, tag::CMD_SET_CROSSHAIR, SET_CROSSHAIR_LEN);
    put_u32(out, if at.is_some() { CROSSHAIR_SHOWN } else { 0 });
    put_u32(out, 0);
    let (time_ms, price) = at.unwrap_or((0, 0.0));
    out.extend_from_slice(&time_ms.to_le_bytes());
    put_f64(out, price);
}

/// Appends a `SetVisibleRange` command to `out`: 24 bytes.
pub fn encode_set_visible_range(out: &mut Vec<u8>, from_ms: i64, to_ms: i64) {
    put_header(out, tag::CMD_SET_VISIBLE_RANGE, SET_VISIBLE_RANGE_LEN);
    out.extend_from_slice(&from_ms.to_le_bytes());
    out.extend_from_slice(&to_ms.to_le_bytes());
}

/// Appends a `SetPriceRange` command to `out`: 40 bytes. `None` makes the scale automatic.
pub fn encode_set_price_range(
    out: &mut Vec<u8>,
    pane_id: u32,
    side: Side,
    range: Option<(f64, f64)>,
) {
    put_header(out, tag::CMD_SET_PRICE_RANGE, SET_PRICE_RANGE_LEN);
    put_u32(out, pane_id);
    put_u32(out, side as u32);
    put_u32(out, if range.is_none() { SCALE_AUTO } else { 0 });
    put_u32(out, 0);
    let (from, to) = range.unwrap_or((0.0, 0.0));
    put_f64(out, from);
    put_f64(out, to);
}

fn put_pair(out: &mut Vec<u8>, tag: u16, value: u32) {
    put_header(out, tag, PAIR_LEN);
    put_u32(out, value);
    put_u32(out, 0);
}

/// Appends a `SetPricePrecision` command to `out`: 16 bytes. `precision` is `0..=12` or
/// [`PRICE_PRECISION_AUTO`].
pub fn encode_set_price_precision(out: &mut Vec<u8>, precision: u32) {
    put_pair(out, tag::CMD_SET_PRICE_PRECISION, precision);
}

/// Appends a `SetCalendar` command to `out`: 16 bytes.
pub fn encode_set_calendar(out: &mut Vec<u8>, calendar: Calendar) {
    put_pair(out, tag::CMD_SET_CALENDAR, calendar as u32);
}

/// Appends a `SetCrosshairMode` command to `out`: 16 bytes.
pub fn encode_set_crosshair_mode(out: &mut Vec<u8>, mode: CrosshairMode) {
    put_pair(out, tag::CMD_SET_CROSSHAIR_MODE, mode as u32);
}

/// Appends a `SetPriceAxisSide` command to `out`: 16 bytes.
pub fn encode_set_price_axis_side(out: &mut Vec<u8>, side: Side) {
    put_pair(out, tag::CMD_SET_PRICE_AXIS_SIDE, side as u32);
}

/// Appends a `PanesChanged` event to `out`.
pub(crate) fn put_panes_changed(out: &mut Vec<u8>, panes: &[PaneState]) {
    put_header(
        out,
        tag::EVENT_PANES_CHANGED,
        PANES_CHANGED_HEAD_LEN + PANE_STATE_LEN * panes.len(),
    );
    put_u32(out, panes.len() as u32);
    put_u32(out, 0);
    for pane in panes {
        put_u32(out, pane.pane_id);
        put_f32(out, pane.weight);
        for scale in &pane.scales {
            put_u32(out, scale.mode as u32);
            put_u32(out, if scale.auto { SCALE_AUTO } else { 0 });
            let (from, to) = if scale.auto {
                (0.0, 0.0)
            } else {
                (scale.from, scale.to)
            };
            put_f64(out, from);
            put_f64(out, to);
        }
    }
}

/// Decodes a `PanesChanged` payload.
pub(crate) fn panes_changed_at(payload: &[u8]) -> Result<Vec<PaneState>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if payload.len() < PANES_CHANGED_HEAD_LEN || u32_at(payload, 4) != 0 {
        return bad;
    }
    let count = u32_at(payload, 0) as usize;
    if (payload.len() - PANES_CHANGED_HEAD_LEN) / PANE_STATE_LEN != count
        || !(payload.len() - PANES_CHANGED_HEAD_LEN).is_multiple_of(PANE_STATE_LEN)
    {
        return bad;
    }
    let mut panes = Vec::with_capacity(count);
    for k in 0..count {
        let at = PANES_CHANGED_HEAD_LEN + k * PANE_STATE_LEN;
        let weight = f32_at(payload, at + 4);
        if !weight.is_finite() || weight <= 0.0 {
            return bad;
        }
        let mut scales = [ScaleState {
            mode: ScaleMode::Normal,
            auto: true,
            from: 0.0,
            to: 0.0,
        }; 2];
        for (s, scale) in scales.iter_mut().enumerate() {
            let at = at + 8 + 24 * s;
            let Some(mode) = ScaleMode::from_wire(u32_at(payload, at)) else {
                return bad;
            };
            let flags = u32_at(payload, at + 4);
            let from = f64_at(payload, at + 8);
            let to = f64_at(payload, at + 16);
            let auto = flags & SCALE_AUTO != 0;
            let valid = flags & !SCALE_AUTO == 0
                && if auto {
                    from.to_bits() == 0 && to.to_bits() == 0
                } else {
                    from.is_finite() && to.is_finite()
                };
            if !valid {
                return bad;
            }
            *scale = ScaleState {
                mode,
                auto,
                from,
                to,
            };
        }
        panes.push(PaneState {
            pane_id: u32_at(payload, at),
            weight,
            scales,
        });
    }
    Ok(panes)
}
