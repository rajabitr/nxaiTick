//! Replay and the values API: the commands that start, move and stop a replay, the query
//! for the values of a source, and the events that answer them.

use crate::commands::{Bars, Command, BAR_LEN};
use crate::events::{Event, EventList};
use crate::wire::{f64_at, i64_at, items_at, put_header, put_u32, u32_at, wire_enum};
use crate::{tag, Bar, DecodeError};

/// Size of a `QueryValues` payload in bytes.
const QUERY_VALUES_LEN: usize = 16;
/// Size of a `ReplayStart` payload in bytes.
const REPLAY_START_LEN: usize = 16;
/// Size of the fixed part of a `SetSubBars` payload in bytes: `count`, a reserved `u32` and
/// `interval_ms`.
const SET_SUB_BARS_HEAD_LEN: usize = 16;
/// Size of a `Crosshair` payload in bytes.
const CROSSHAIR_LEN: usize = 16;
/// Size of the fixed part of a `Values` payload in bytes.
const VALUES_HEAD_LEN: usize = 24;
/// Size of a `ReplayState` payload in bytes.
const REPLAY_STATE_LEN: usize = 32;
/// Size of a `NeedSubBars` payload in bytes.
const NEED_SUB_BARS_LEN: usize = 24;

/// Most bars one `QueryValues` may ask for.
pub const MAX_QUERY_BARS: u32 = 65_536;

/// Most plots a `Values` event carries: those of the main series and of any indicator.
const MAX_VALUE_PLOTS: u32 = 64;

/// The slowest replay speed, in steps per second.
pub const MIN_REPLAY_SPEED: f64 = 0.1;
/// The fastest replay speed, in steps per second.
pub const MAX_REPLAY_SPEED: f64 = 1000.0;
/// The `speed` of a `ReplayPlay` that takes one step per `Advance`, as fast as frames come.
pub const SPEED_PER_FRAME: f64 = 0.0;

/// The `index` of a `Crosshair` and a `ReplayState` that names no bar.
pub const NO_BAR: i32 = -1;
/// The `pane` of a `Crosshair` when the pointer is over no pane.
pub const NO_PANE: u32 = 0xFFFF_FFFF;

/// Bits of the `flags` of a `ReplayState`.
pub mod replay_flag {
    /// Bars form from sub-bars.
    pub const SUB_BARS: u32 = 1;
    /// The chart waits for a click on the bar to start from.
    pub const PICKING: u32 = 2;
}

wire_enum! {
    /// Where a replay is.
    ReplayMode {
        /// No replay: the chart shows every bar.
        Off = 0 => "off",
        /// In replay and not moving on its own.
        Paused = 1 => "paused",
        /// Moving on with every `Advance`.
        Playing = 2 => "playing",
        /// Paused at the last bar there is.
        Ended = 3 => "ended",
    }
}

/// Checks and decodes one replay command or a `QueryValues`. `tag` is known to be one of
/// them; `deep` walks the bars of a `SetSubBars`.
pub(crate) fn replay_command(
    tag: u16,
    payload: &[u8],
    deep: bool,
) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let len = payload.len();
    match tag {
        tag::CMD_QUERY_VALUES => {
            if len != QUERY_VALUES_LEN {
                return bad;
            }
            let count = u32_at(payload, 12);
            if count > MAX_QUERY_BARS {
                return bad;
            }
            Ok(Command::QueryValues {
                request_id: u32_at(payload, 0),
                source_id: u32_at(payload, 4),
                from_index: u32_at(payload, 8) as i32,
                count,
            })
        }
        tag::CMD_REPLAY_START => {
            if len != REPLAY_START_LEN {
                return bad;
            }
            let sub_interval_ms = i64_at(payload, 8);
            if sub_interval_ms < 0 {
                return bad;
            }
            Ok(Command::ReplayStart {
                at_ms: i64_at(payload, 0),
                sub_interval_ms,
            })
        }
        tag::CMD_REPLAY_STOP | tag::CMD_REPLAY_PAUSE => {
            if len != 0 {
                return bad;
            }
            Ok(if tag == tag::CMD_REPLAY_STOP {
                Command::ReplayStop
            } else {
                Command::ReplayPause
            })
        }
        tag::CMD_REPLAY_PLAY => {
            if len != 8 {
                return bad;
            }
            let speed = f64_at(payload, 0);
            let valid =
                speed == SPEED_PER_FRAME || (MIN_REPLAY_SPEED..=MAX_REPLAY_SPEED).contains(&speed);
            if !valid {
                return bad;
            }
            Ok(Command::ReplayPlay { speed })
        }
        tag::CMD_REPLAY_STEP => {
            if len != 8 || u32_at(payload, 4) != 0 {
                return bad;
            }
            Ok(Command::ReplayStep {
                steps: u32_at(payload, 0) as i32,
            })
        }
        tag::CMD_REPLAY_SEEK => {
            if len != 8 {
                return bad;
            }
            Ok(Command::ReplaySeek {
                at_ms: i64_at(payload, 0),
            })
        }
        tag::CMD_ADVANCE => {
            if len != 8 {
                return bad;
            }
            let elapsed_ms = f64_at(payload, 0);
            if !(elapsed_ms.is_finite() && elapsed_ms >= 0.0) {
                return bad;
            }
            Ok(Command::Advance { elapsed_ms })
        }
        tag::CMD_SET_SUB_BARS => {
            if len < SET_SUB_BARS_HEAD_LEN {
                return bad;
            }
            let count = u32_at(payload, 0);
            let interval_ms = i64_at(payload, 8);
            let bars =
                Bars::from_items(items_at::<BAR_LEN>(payload, SET_SUB_BARS_HEAD_LEN, count)?);
            let valid = u32_at(payload, 4) == 0 && interval_ms > 0 && (!deep || bars.valid());
            if !valid {
                return bad;
            }
            Ok(Command::SetSubBars { interval_ms, bars })
        }
        tag::CMD_REPLAY_PICK => {
            if len != 8 || u32_at(payload, 4) != 0 {
                return bad;
            }
            match u32_at(payload, 0) {
                0 => Ok(Command::ReplayPick { on: false }),
                1 => Ok(Command::ReplayPick { on: true }),
                _ => bad,
            }
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

// --- encoders of the commands ---

/// Appends a `QueryValues` command to `out`: 24 bytes.
pub fn encode_query_values(
    out: &mut Vec<u8>,
    request_id: u32,
    source_id: u32,
    from_index: i32,
    count: u32,
) {
    put_header(out, tag::CMD_QUERY_VALUES, QUERY_VALUES_LEN);
    put_u32(out, request_id);
    put_u32(out, source_id);
    put_u32(out, from_index as u32);
    put_u32(out, count);
}

/// Appends a `ReplayStart` command to `out`: 24 bytes. `sub_interval_ms` 0 turns sub-bar
/// simulation off.
pub fn encode_replay_start(out: &mut Vec<u8>, at_ms: i64, sub_interval_ms: i64) {
    put_header(out, tag::CMD_REPLAY_START, REPLAY_START_LEN);
    out.extend_from_slice(&at_ms.to_le_bytes());
    out.extend_from_slice(&sub_interval_ms.to_le_bytes());
}

/// Appends a `ReplayStop` command to `out`: 8 bytes.
pub fn encode_replay_stop(out: &mut Vec<u8>) {
    put_header(out, tag::CMD_REPLAY_STOP, 0);
}

/// Appends a `ReplayPlay` command to `out`: 16 bytes.
pub fn encode_replay_play(out: &mut Vec<u8>, speed: f64) {
    put_header(out, tag::CMD_REPLAY_PLAY, 8);
    out.extend_from_slice(&speed.to_le_bytes());
}

/// Appends a `ReplayPause` command to `out`: 8 bytes.
pub fn encode_replay_pause(out: &mut Vec<u8>) {
    put_header(out, tag::CMD_REPLAY_PAUSE, 0);
}

/// Appends a `ReplayStep` command to `out`: 16 bytes. A negative `steps` goes back.
pub fn encode_replay_step(out: &mut Vec<u8>, steps: i32) {
    put_header(out, tag::CMD_REPLAY_STEP, 8);
    put_u32(out, steps as u32);
    put_u32(out, 0);
}

/// Appends a `ReplaySeek` command to `out`: 16 bytes.
pub fn encode_replay_seek(out: &mut Vec<u8>, at_ms: i64) {
    put_header(out, tag::CMD_REPLAY_SEEK, 8);
    out.extend_from_slice(&at_ms.to_le_bytes());
}

/// Appends an `Advance` command to `out`: 16 bytes.
pub fn encode_advance(out: &mut Vec<u8>, elapsed_ms: f64) {
    put_header(out, tag::CMD_ADVANCE, 8);
    out.extend_from_slice(&elapsed_ms.to_le_bytes());
}

/// Appends a `SetSubBars` command to `out`: 24 bytes and 48 more for each bar.
pub fn encode_set_sub_bars(out: &mut Vec<u8>, interval_ms: i64, bars: &[Bar]) {
    debug_assert!(
        u32::try_from(bars.len()).is_ok(),
        "bar count must fit in u32"
    );
    put_header(
        out,
        tag::CMD_SET_SUB_BARS,
        SET_SUB_BARS_HEAD_LEN + bars.len() * BAR_LEN,
    );
    put_u32(out, bars.len() as u32);
    put_u32(out, 0);
    out.extend_from_slice(&interval_ms.to_le_bytes());
    for bar in bars {
        out.extend_from_slice(&bar.time_ms.to_le_bytes());
        for value in [bar.open, bar.high, bar.low, bar.close, bar.volume] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// Appends a `ReplayPick` command to `out`: 16 bytes.
pub fn encode_replay_pick(out: &mut Vec<u8>, on: bool) {
    put_header(out, tag::CMD_REPLAY_PICK, 8);
    put_u32(out, u32::from(on));
    put_u32(out, 0);
}

// --- events ---

impl EventList {
    /// Appends one `Crosshair`: 24 bytes.
    pub fn crosshair(&mut self, time_ms: i64, index: i32, pane: u32) {
        let bytes = self.bytes_mut();
        put_header(bytes, tag::EVENT_CROSSHAIR, CROSSHAIR_LEN);
        bytes.extend_from_slice(&time_ms.to_le_bytes());
        put_u32(bytes, index as u32);
        put_u32(bytes, pane);
    }

    /// Appends one `Values`: 32 bytes and 8 for each value. `values` has `plot_count`
    /// columns of `count` values, one column after the other.
    pub fn values(
        &mut self,
        request_id: u32,
        source_id: u32,
        from_index: i32,
        plot_count: u32,
        count: u32,
        values: impl Iterator<Item = f64>,
    ) {
        let bytes = self.bytes_mut();
        let total = plot_count as usize * count as usize;
        put_header(bytes, tag::EVENT_VALUES, VALUES_HEAD_LEN + total * 8);
        put_u32(bytes, request_id);
        put_u32(bytes, source_id);
        put_u32(bytes, from_index as u32);
        put_u32(bytes, plot_count);
        put_u32(bytes, count);
        put_u32(bytes, 0);
        let mut written = 0;
        for value in values.take(total) {
            bytes.extend_from_slice(&value.to_le_bytes());
            written += 1;
        }
        for _ in written..total {
            bytes.extend_from_slice(&f64::NAN.to_le_bytes());
        }
    }

    /// Appends one `ReplayState`: 40 bytes.
    pub fn replay_state(
        &mut self,
        mode: ReplayMode,
        flags: u32,
        cursor_ms: i64,
        speed: f64,
        index: i32,
    ) {
        let bytes = self.bytes_mut();
        put_header(bytes, tag::EVENT_REPLAY_STATE, REPLAY_STATE_LEN);
        put_u32(bytes, mode as u32);
        put_u32(bytes, flags);
        bytes.extend_from_slice(&cursor_ms.to_le_bytes());
        bytes.extend_from_slice(&speed.to_le_bytes());
        put_u32(bytes, index as u32);
        put_u32(bytes, 0);
    }

    /// Appends one `NeedSubBars`: 32 bytes.
    pub fn need_sub_bars(&mut self, from_ms: i64, to_ms: i64, interval_ms: i64) {
        let bytes = self.bytes_mut();
        put_header(bytes, tag::EVENT_NEED_SUB_BARS, NEED_SUB_BARS_LEN);
        bytes.extend_from_slice(&from_ms.to_le_bytes());
        bytes.extend_from_slice(&to_ms.to_le_bytes());
        bytes.extend_from_slice(&interval_ms.to_le_bytes());
    }
}

/// Checks and decodes one event of this module. `None` when `tag` is not one of them.
pub(crate) fn replay_event(tag: u16, payload: &[u8]) -> Result<Option<Event>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let len = payload.len();
    let event = match tag {
        tag::EVENT_CROSSHAIR => {
            if len != CROSSHAIR_LEN {
                return bad;
            }
            let index = u32_at(payload, 8) as i32;
            if index < NO_BAR {
                return bad;
            }
            Event::Crosshair {
                time_ms: i64_at(payload, 0),
                index,
                pane: u32_at(payload, 12),
            }
        }
        tag::EVENT_VALUES => {
            if len < VALUES_HEAD_LEN || u32_at(payload, 20) != 0 {
                return bad;
            }
            let plot_count = u32_at(payload, 12);
            let count = u32_at(payload, 16);
            if plot_count > MAX_VALUE_PLOTS || count > MAX_QUERY_BARS {
                return bad;
            }
            let total = plot_count as usize * count as usize;
            if len != VALUES_HEAD_LEN + total * 8 {
                return bad;
            }
            Event::Values {
                request_id: u32_at(payload, 0),
                source_id: u32_at(payload, 4),
                from_index: u32_at(payload, 8) as i32,
                plot_count,
                count,
                values: (0..total)
                    .map(|k| f64_at(payload, VALUES_HEAD_LEN + k * 8))
                    .collect(),
            }
        }
        tag::EVENT_REPLAY_STATE => {
            if len != REPLAY_STATE_LEN || u32_at(payload, 28) != 0 {
                return bad;
            }
            let Some(mode) = ReplayMode::from_wire(u32_at(payload, 0)) else {
                return bad;
            };
            let flags = u32_at(payload, 4);
            let index = u32_at(payload, 24) as i32;
            if flags & !(replay_flag::SUB_BARS | replay_flag::PICKING) != 0 || index < NO_BAR {
                return bad;
            }
            Event::ReplayState {
                mode,
                flags,
                cursor_ms: i64_at(payload, 8),
                speed: f64_at(payload, 16),
                index,
            }
        }
        tag::EVENT_NEED_SUB_BARS => {
            if len != NEED_SUB_BARS_LEN {
                return bad;
            }
            let (from_ms, to_ms) = (i64_at(payload, 0), i64_at(payload, 8));
            let interval_ms = i64_at(payload, 16);
            if from_ms >= to_ms || interval_ms <= 0 {
                return bad;
            }
            Event::NeedSubBars {
                from_ms,
                to_ms,
                interval_ms,
            }
        }
        _ => return crate::trading::trading_event(tag, payload),
    };
    Ok(Some(event))
}
