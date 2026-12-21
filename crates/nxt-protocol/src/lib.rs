//! nxaiTick wire format, version 0.
//!
//! A buffer is a sequence of messages. Each message is an 8-byte header and a payload:
//!
//! | bytes | field       | type                                                                  |
//! |-------|-------------|-----------------------------------------------------------------------|
//! | 0..2  | tag         | u16, never 0                                                          |
//! | 2..4  | flags       | u16; 0 in a command but bit 0 of Invalidate; 0 and ignored otherwise  |
//! | 4..8  | payload_len | u32, always a multiple of 8                                           |
//!
//! Everything is little-endian. Because the header is 8 bytes and every payload is a multiple
//! of 8, every message starts at a multiple of 8 bytes from the start of its buffer. The full
//! specification is `docs/reference/protocol.md`.
//!
//! Three kinds of buffer use this framing: commands (host to core, [`decode_commands`]), the
//! display list (core to host, [`DisplayList`]) and events (core to host, [`EventList`]).
#![forbid(unsafe_code)]

mod chart;
mod clamp;
mod commands;
mod draw;
mod drawing;
mod dump;
mod events;
mod frame;
mod replay;
mod signals;
mod trading;
mod view;
mod wire;

pub use chart::{
    encode_add_compare, encode_add_custom_source, encode_add_indicator, encode_add_pane,
    encode_remove_pane, encode_remove_source, encode_set_chart_type, encode_set_chart_type_params,
    encode_set_indicator_params, encode_set_pane_weights, encode_set_plot_data,
    encode_set_plot_style, encode_set_scale_mode, encode_set_style, ChartParams, ChartType,
    CustomPlots, PaneWeights, PlotKind, PlotStyle, ScaleMode, Side, StyleKey, Values,
    CHART_MODE_ATR, CHART_MODE_FIXED, CHART_MODE_PERCENT, DEFAULT_PANE, MAIN_PANE, MAIN_SOURCE,
    MAX_CHART_ATR_LENGTH, MAX_CHART_COUNT, MAX_CUSTOM_PLOTS, MAX_PLOT_WIDTH, PLOT_HIDDEN,
    RENKO_WICKS,
};
pub use clamp::Clamp;
pub use commands::{
    decode_commands, encode_fit, encode_invalidate, encode_invalidate_text_metrics, encode_pointer,
    encode_prepend_bars, encode_resize, encode_set_bars, encode_set_feed_state,
    encode_set_interval, encode_set_symbol, encode_set_theme, encode_set_time_zone,
    encode_text_metrics, encode_tick, encode_update_bars, encode_wheel, modifier, Bar, BarIter,
    Bars, Command, Commands, FeedState, Interval, IntervalUnit, Pointer, PointerKind, PointerType,
    Theme, ZoneEntries, ZoneEntry, INVALIDATE_TEXT_METRICS, MAX_OFFSET_SECONDS,
    MAX_PRICE_PRECISION, PREPEND_NO_MORE, PRICE_PRECISION_AUTO, SECONDS_PER_DAY,
};
pub use draw::{
    decode_display_list, Align, Baseline, Dash, DisplayList, DrawOp, TextStyle, MAX_PATH_VERBS,
};
pub use drawing::{
    drawing_flag, encode_add_drawing, encode_export_drawings, encode_import_drawings, encode_key,
    encode_redo, encode_remove_drawing, encode_reorder_drawing, encode_set_drawing_flags,
    encode_set_magnet, encode_set_tool, encode_set_tool_defaults, encode_undo,
    encode_update_drawing, Anchor, Anchors, DrawingHeader, DrawingRecord, Key, Level, Levels,
    Magnet, OwnedValue, PathVerb, PropKey, Properties, PropertyValue, RejectCode, Reorder, Value,
    ValueKind, ALL_DRAWINGS, IMPORT_REPLACE, MAX_ANCHORS, MAX_BLOCKS, MAX_FONT_SIZE, MAX_LEVELS,
    MAX_LINE_WIDTH, MAX_PROPERTIES, MAX_TEXT_LEN, MIN_FONT_SIZE, NO_DRAWING, NO_LABEL, TOOL_STAYS,
};
pub use dump::{dump_display_list, dump_events};
pub use events::{decode_events, Cursor, Event, EventList};
pub use frame::{check_frame, FrameError, LAYER_COUNT};
pub use replay::{
    encode_advance, encode_query_values, encode_replay_pause, encode_replay_pick,
    encode_replay_play, encode_replay_seek, encode_replay_start, encode_replay_step,
    encode_replay_stop, encode_set_sub_bars, replay_flag, ReplayMode, MAX_QUERY_BARS,
    MAX_REPLAY_SPEED, MIN_REPLAY_SPEED, NO_BAR, NO_PANE, SPEED_PER_FRAME,
};
pub use signals::{
    encode_clear_signals, encode_detect, encode_remove_alert, encode_set_alert,
    encode_set_signal_map, encode_set_signal_map_panes, encode_set_signals, AlertCondition,
    AlertFired, AlertFiredRef, AlertRepeat, AnchorRef, CandidateSpec, DetectedCandidate, Direction,
    DirectionFilter, Signal, SignalScope, SignalSpec, Signals, Template, TemplateSpec, Templates,
    ALERT_REPLAYED, ALL_ALERTS, DETECT_ALL, MAX_SIGNALS, MAX_SIGNAL_LABEL_LEN, MAX_SIGNAL_POINTS,
    MAX_SIGNAL_TARGETS, MAX_SIGNAL_TYPE_LEN, MAX_TEMPLATES, MAX_TEMPLATE_ANCHORS, PRESET_LEVELS,
    SIGNALS_MERGE, SIGNAL_HAS_ENTRY, SIGNAL_HAS_STOP, SOURCE_ENTRY, SOURCE_STOP, SOURCE_TARGET,
    TEMPLATE_LABEL_TEXT,
};
pub use trading::{
    encode_clear_trading, encode_remove_order_line, encode_remove_position_line,
    encode_set_order_line, encode_set_position_line, encode_set_trades, order_flag, position_flag,
    trading_scope, DragPhase, OrderKind, OrderLine, OrderStyle, PositionLine, TradeMark,
    TradeMarks, TradeSide, MAX_TRADES, MAX_TRADING_LINES, MAX_TRADING_TEXT, ORDER_DASH_BY_KIND,
    ORDER_FROM_SINCE, TRADE_CLOSED,
};
pub use view::{
    encode_set_calendar, encode_set_crosshair, encode_set_crosshair_mode,
    encode_set_price_axis_side, encode_set_price_precision, encode_set_price_range,
    encode_set_visible_range, Calendar, CrosshairMode, PaneState, ScaleState, CROSSHAIR_SHOWN,
    SCALE_AUTO,
};

/// Version of the protocol: one number for the wire format and the C function signatures.
/// A host must refuse a core that reports a value it does not know.
pub const PROTOCOL_VERSION: u32 = 0;

/// Size of a message header in bytes.
pub const HEADER_LEN: usize = 8;

/// Longest command buffer a host can reserve, in bytes: 16 MiB. `nxt_input_reserve` refuses a
/// longer one.
pub const MAX_INPUT_LEN: u32 = 1 << 24;

/// Message tags. `0x0000` is reserved and never valid. `0x0001..=0x00FF` are commands,
/// `0x0101..=0x01FF` are draw operations and `0x0201..=0x02FF` are events.
pub mod tag {
    pub const CMD_RESIZE: u16 = 0x0001;
    pub const CMD_SET_BARS: u16 = 0x0002;
    pub const CMD_UPDATE_BARS: u16 = 0x0003;
    pub const CMD_POINTER: u16 = 0x0004;
    pub const CMD_WHEEL: u16 = 0x0005;
    pub const CMD_SET_THEME: u16 = 0x0006;
    pub const CMD_FIT: u16 = 0x0007;
    pub const CMD_TEXT_METRICS: u16 = 0x0008;
    pub const CMD_INVALIDATE: u16 = 0x0009;
    pub const CMD_PREPEND_BARS: u16 = 0x000A;
    pub const CMD_TICK: u16 = 0x000B;
    pub const CMD_SET_INTERVAL: u16 = 0x000C;
    pub const CMD_SET_TIME_ZONE: u16 = 0x000D;
    pub const CMD_SET_FEED_STATE: u16 = 0x000E;
    pub const CMD_SET_SYMBOL: u16 = 0x000F;
    pub const CMD_SET_CHART_TYPE: u16 = 0x0010;
    pub const CMD_ADD_PANE: u16 = 0x0011;
    pub const CMD_REMOVE_PANE: u16 = 0x0012;
    pub const CMD_SET_PANE_WEIGHTS: u16 = 0x0013;
    pub const CMD_SET_SCALE_MODE: u16 = 0x0014;
    pub const CMD_ADD_INDICATOR: u16 = 0x0015;
    pub const CMD_SET_INDICATOR_PARAMS: u16 = 0x0016;
    pub const CMD_REMOVE_SOURCE: u16 = 0x0017;
    pub const CMD_SET_PLOT_STYLE: u16 = 0x0018;
    pub const CMD_ADD_CUSTOM_SOURCE: u16 = 0x0019;
    pub const CMD_SET_PLOT_DATA: u16 = 0x001A;
    pub const CMD_ADD_COMPARE: u16 = 0x001B;
    pub const CMD_SET_STYLE: u16 = 0x001C;
    pub const CMD_QUERY_VALUES: u16 = 0x001D;
    pub const CMD_SET_TOOL: u16 = 0x0020;
    pub const CMD_ADD_DRAWING: u16 = 0x0021;
    pub const CMD_UPDATE_DRAWING: u16 = 0x0022;
    pub const CMD_REMOVE_DRAWING: u16 = 0x0023;
    pub const CMD_SET_DRAWING_FLAGS: u16 = 0x0024;
    pub const CMD_REORDER_DRAWING: u16 = 0x0025;
    pub const CMD_KEY: u16 = 0x0026;
    pub const CMD_SET_MAGNET: u16 = 0x0027;
    pub const CMD_UNDO: u16 = 0x0028;
    pub const CMD_REDO: u16 = 0x0029;
    pub const CMD_IMPORT_DRAWINGS: u16 = 0x002A;
    pub const CMD_EXPORT_DRAWINGS: u16 = 0x002B;
    pub const CMD_SET_TOOL_DEFAULTS: u16 = 0x002C;
    pub const CMD_SET_SIGNAL_MAP: u16 = 0x0030;
    pub const CMD_SET_SIGNALS: u16 = 0x0031;
    pub const CMD_CLEAR_SIGNALS: u16 = 0x0032;
    pub const CMD_SET_ALERT: u16 = 0x0033;
    pub const CMD_REMOVE_ALERT: u16 = 0x0034;
    pub const CMD_DETECT: u16 = 0x0035;
    pub const CMD_REPLAY_START: u16 = 0x0040;
    pub const CMD_REPLAY_STOP: u16 = 0x0041;
    pub const CMD_REPLAY_PLAY: u16 = 0x0042;
    pub const CMD_REPLAY_PAUSE: u16 = 0x0043;
    pub const CMD_REPLAY_STEP: u16 = 0x0044;
    pub const CMD_REPLAY_SEEK: u16 = 0x0045;
    pub const CMD_ADVANCE: u16 = 0x0046;
    pub const CMD_SET_SUB_BARS: u16 = 0x0047;
    pub const CMD_REPLAY_PICK: u16 = 0x0048;
    pub const CMD_SET_ORDER_LINE: u16 = 0x0050;
    pub const CMD_REMOVE_ORDER_LINE: u16 = 0x0051;
    pub const CMD_SET_POSITION_LINE: u16 = 0x0052;
    pub const CMD_REMOVE_POSITION_LINE: u16 = 0x0053;
    pub const CMD_SET_TRADES: u16 = 0x0054;
    pub const CMD_CLEAR_TRADING: u16 = 0x0055;
    pub const CMD_SET_VISIBLE_RANGE: u16 = 0x0080;
    pub const CMD_SET_PRICE_RANGE: u16 = 0x0081;
    pub const CMD_SET_PRICE_PRECISION: u16 = 0x0082;
    pub const CMD_SET_CALENDAR: u16 = 0x0083;
    pub const CMD_SET_PRICE_AXIS_SIDE: u16 = 0x0084;
    pub const CMD_SET_CROSSHAIR: u16 = 0x0085;
    pub const CMD_SET_CROSSHAIR_MODE: u16 = 0x0086;

    pub const DRAW_RECT_BATCH: u16 = 0x0101;
    pub const DRAW_LINES: u16 = 0x0102;
    pub const DRAW_LAYER: u16 = 0x0103;
    pub const DRAW_TEXT: u16 = 0x0104;
    pub const DRAW_CLIP_SET: u16 = 0x0105;
    pub const DRAW_CLIP_CLEAR: u16 = 0x0106;
    pub const DRAW_POLYLINE: u16 = 0x0107;
    pub const DRAW_POLYGON: u16 = 0x0108;
    pub const DRAW_PATH: u16 = 0x0109;

    pub const EVENT_MEASURE_TEXT: u16 = 0x0201;
    pub const EVENT_CURSOR: u16 = 0x0202;
    pub const EVENT_NEED_HISTORY: u16 = 0x0203;
    pub const EVENT_RANGE_CHANGED: u16 = 0x0204;
    pub const EVENT_SOURCE_ERROR: u16 = 0x0205;
    pub const EVENT_CROSSHAIR: u16 = 0x0206;
    pub const EVENT_VALUES: u16 = 0x0207;
    pub const EVENT_DRAWING_CREATED: u16 = 0x0210;
    pub const EVENT_DRAWING_CHANGED: u16 = 0x0211;
    pub const EVENT_DRAWING_REMOVED: u16 = 0x0212;
    pub const EVENT_SELECTION_CHANGED: u16 = 0x0213;
    pub const EVENT_TOOL_CHANGED: u16 = 0x0214;
    pub const EVENT_EXPORTED: u16 = 0x0215;
    pub const EVENT_DRAWING_REJECTED: u16 = 0x0216;
    pub const EVENT_ALERT_FIRED: u16 = 0x0220;
    pub const EVENT_DETECTED: u16 = 0x0221;
    pub const EVENT_SIGNAL_CLICKED: u16 = 0x0222;
    pub const EVENT_REPLAY_STATE: u16 = 0x0230;
    pub const EVENT_NEED_SUB_BARS: u16 = 0x0231;
    pub const EVENT_ORDER_LINE_DRAGGED: u16 = 0x0240;
    pub const EVENT_ORDER_CANCEL_CLICKED: u16 = 0x0241;
    pub const EVENT_POSITION_CLOSE_CLICKED: u16 = 0x0242;
    pub const EVENT_POSITION_LEVEL_DRAGGED: u16 = 0x0243;
    pub const EVENT_TRADE_CLICKED: u16 = 0x0244;
    pub const EVENT_PANES_CHANGED: u16 = 0x0250;
}

/// Status code the core returns across the C ABI. The numeric values are part of the ABI.
/// Zero is success and every other value is a failure. New codes may be added without a
/// change of [`PROTOCOL_VERSION`], so a host treats a value it does not know as a failure.
///
/// The decoders in this crate report failures as [`DecodeError`], which converts into the
/// matching status. `Ok`, `BadEngine` and `TooLarge` are never produced by a decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Status {
    /// The call did what it was asked to do.
    Ok = 0,
    /// A header or payload runs past the end of the buffer, or more bytes were submitted
    /// than were reserved.
    Truncated = 1,
    /// A command tag is not known to this core.
    UnknownTag = 2,
    /// A `payload_len` that is not a multiple of 8 or is wrong for the tag, a flag a command
    /// does not define or a non-zero reserved field in a command, or values that make no
    /// sense.
    BadPayload = 3,
    /// The engine handle is 0, was freed, or was never issued.
    BadEngine = 4,
    /// A frame is too long for its length to be reported as a `u32`.
    TooLarge = 5,
}

/// Why a buffer was rejected.
///
/// A buffer is checked in one pass, in buffer order, and the first invalid message decides
/// the error. Within one message the checks run in this order:
///
/// 1. the header runs past the end of the buffer: `Truncated`
/// 2. `payload_len` is not a multiple of 8: `BadPayload`
/// 3. the payload runs past the end of the buffer: `Truncated`
/// 4. the tag is not a known command: `UnknownTag` ([`decode_commands`] only)
/// 5. the flags (commands only) or the payload contents are invalid: `BadPayload`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// A header or payload runs past the end of the buffer.
    Truncated,
    /// A command tag is not known. Only [`decode_commands`] returns this;
    /// [`decode_display_list`] and [`decode_events`] skip the tags they do not know.
    UnknownTag,
    /// A `payload_len` that is not a multiple of 8 or is wrong for the tag, a flag a command
    /// does not have, a non-zero reserved field, or values that make no sense.
    BadPayload,
}

impl From<DecodeError> for Status {
    fn from(error: DecodeError) -> Self {
        match error {
            DecodeError::Truncated => Status::Truncated,
            DecodeError::UnknownTag => Status::UnknownTag,
            DecodeError::BadPayload => Status::BadPayload,
        }
    }
}
