"""The byte formats of docs/reference/protocol.md: command builders and readers for the display
list and the events.

Every number is little-endian, every message is an 8-byte header (``u16 tag``, ``u16 flags``,
``u32 payload_len``) and a payload whose length is a multiple of 8.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass
from typing import Iterable, Optional, Sequence, Union

PROTOCOL_VERSION = 0
MAX_INPUT_LEN = 1 << 24

# Status codes.
OK, TRUNCATED, UNKNOWN_TAG, BAD_PAYLOAD, BAD_ENGINE, TOO_LARGE = range(6)
STATUS_NAMES = {0: "Ok", 1: "Truncated", 2: "UnknownTag", 3: "BadPayload", 4: "BadEngine", 5: "TooLarge"}

# Draw operation tags.
RECT_BATCH, LINES, LAYER, TEXT, CLIP_SET, CLIP_CLEAR, POLYLINE, POLYGON, PATH = range(0x0101, 0x010A)

# Event tags.
EV_MEASURE_TEXT = 0x0201
EV_CURSOR = 0x0202
EV_NEED_HISTORY = 0x0203
EV_RANGE_CHANGED = 0x0204
EV_SOURCE_ERROR = 0x0205
EV_CROSSHAIR = 0x0206
EV_VALUES = 0x0207
EV_DRAWING_CREATED = 0x0210
EV_DRAWING_CHANGED = 0x0211
EV_DRAWING_REMOVED = 0x0212
EV_SELECTION_CHANGED = 0x0213
EV_TOOL_CHANGED = 0x0214
EV_EXPORTED = 0x0215
EV_DRAWING_REJECTED = 0x0216
EV_ALERT_FIRED = 0x0220
EV_DETECTED = 0x0221
EV_SIGNAL_CLICKED = 0x0222
EV_REPLAY_STATE = 0x0230
EV_NEED_SUB_BARS = 0x0231

NO_ID = 0xFFFFFFFF


class ProtocolError(ValueError):
    """A display list or an events buffer that breaks a rule of the protocol."""


def pad8(n: int) -> int:
    return (n + 7) // 8 * 8


def _padded(data: bytes) -> bytes:
    return data + b"\0" * (pad8(len(data)) - len(data))


def message(tag: int, payload: bytes = b"", flags: int = 0) -> bytes:
    """One message: the header and the payload, padded to a multiple of 8."""
    payload = _padded(payload)
    return struct.pack("<HHI", tag, flags, len(payload)) + payload


Bar = Sequence[float]  # (time_ms, open, high, low, close, volume)


def _bars(bars: Iterable[Bar]) -> tuple[int, bytes]:
    out = bytearray()
    n = 0
    for b in bars:
        out += struct.pack("<q5d", int(b[0]), float(b[1]), float(b[2]), float(b[3]), float(b[4]), float(b[5]))
        n += 1
    return n, bytes(out)


def bars_from_columns(time, open_, high, low, close, volume) -> bytes:
    """48-byte bar records from six columns. Uses NumPy when the columns are NumPy arrays."""
    try:
        import numpy as np  # noqa: F401
    except ImportError:  # pragma: no cover - NumPy is optional
        np = None
    if np is not None and isinstance(time, np.ndarray):
        rec = np.empty(len(time), dtype=[("t", "<i8"), ("o", "<f8"), ("h", "<f8"), ("l", "<f8"), ("c", "<f8"), ("v", "<f8")])
        rec["t"], rec["o"], rec["h"], rec["l"], rec["c"], rec["v"] = time, open_, high, low, close, volume
        return rec.tobytes()
    return _bars(zip(time, open_, high, low, close, volume))[1]


def _rgba(color: int) -> int:
    return color & 0xFFFFFFFF


class Props:
    """A property list (protocol.md, "Property lists"): colors, numbers, integers, booleans, text."""

    LINE_COLOR, LINE_WIDTH, LINE_DASH, FILL_COLOR, TEXT_COLOR, FONT_SIZE = 1, 2, 3, 4, 5, 6
    EXTEND_LEFT, EXTEND_RIGHT, SHOW_LABELS, TEXT, TEXT_ALIGN = 7, 8, 9, 11, 12
    BACKGROUND_COLOR, BORDER_COLOR, TARGET_COLOR, STOP_COLOR = 13, 14, 18, 19

    def __init__(self) -> None:
        self._entries: list[bytes] = []
        self._blocks: list[bytes] = []

    def color(self, key: int, rgba: int) -> "Props":
        self._entries.append(struct.pack("<IIII", key, 1, _rgba(rgba), 0))
        return self

    def number(self, key: int, value: float) -> "Props":
        self._entries.append(struct.pack("<IId", key, 2, value))
        return self

    def integer(self, key: int, value: int) -> "Props":
        self._entries.append(struct.pack("<IIq", key, 3, value))
        return self

    def boolean(self, key: int, value: bool) -> "Props":
        self._entries.append(struct.pack("<IIII", key, 4, 1 if value else 0, 0))
        return self

    def text(self, key: int, value: str) -> "Props":
        data = value.encode()
        self._entries.append(struct.pack("<IIII", key, 5, len(self._blocks), 0))
        self._blocks.append(struct.pack("<II", 5, len(data)) + _padded(data))
        return self

    def to_bytes(self) -> bytes:
        return struct.pack("<II", len(self._entries), len(self._blocks)) + b"".join(self._entries) + b"".join(self._blocks)


EMPTY_PROPS = struct.pack("<II", 0, 0)


@dataclass
class Signal:
    """One signal of SetSignals."""

    id: int
    type: str
    points: Sequence[tuple[int, float]] = ()
    direction: int = 0  # 0 none, 1 long, 2 short
    entry: Optional[float] = None
    stop: Optional[float] = None
    targets: Sequence[float] = ()
    label: str = ""

    def to_bytes(self) -> bytes:
        t, lab = self.type.encode(), self.label.encode()
        flags = (1 if self.entry is not None else 0) | (2 if self.stop is not None else 0)
        out = struct.pack(
            "<8I2d", self.id, self.direction, len(self.points), len(self.targets), flags, len(t), len(lab), 0,
            self.entry or 0.0, self.stop or 0.0,
        )
        out += b"".join(struct.pack("<qd", int(tm), float(p)) for tm, p in self.points)
        out += b"".join(struct.pack("<d", float(x)) for x in self.targets)
        return out + _padded(t) + _padded(lab)


@dataclass
class Template:
    """One template of SetSignalMap. Each anchor is (time_point, price_source, offset)."""

    tool: int
    anchors: Sequence[tuple[int, int, int]]
    props: bytes = EMPTY_PROPS
    flags: int = 0
    direction: int = 0

    def to_bytes(self) -> bytes:
        out = struct.pack("<6I", self.tool, len(self.anchors), self.flags, self.direction, len(self.props), 0)
        out += b"".join(struct.pack("<IIiI", tp, ps, off, 0) for tp, ps, off in self.anchors)
        return out + self.props


class Commands:
    """A command buffer. Each method appends one command and returns the builder."""

    def __init__(self) -> None:
        self._buf = bytearray()

    def __len__(self) -> int:
        return len(self._buf)

    def to_bytes(self) -> bytes:
        return bytes(self._buf)

    def raw(self, tag: int, payload: bytes = b"", flags: int = 0) -> "Commands":
        """Any command by its tag: the generic form of every method below."""
        self._buf += message(tag, payload, flags)
        return self

    def resize(self, width: float, height: float, dpr: float = 1.0) -> "Commands":
        return self.raw(0x0001, struct.pack("<3fI", width, height, dpr, 0))

    def set_bars(self, bars: Iterable[Bar], interval_ms: int, price_precision: int = NO_ID) -> "Commands":
        n, data = _bars(bars)
        return self.raw(0x0002, struct.pack("<IIq", n, price_precision, interval_ms) + data)

    def set_bars_columns(self, interval_ms: int, time, open_, high, low, close, volume, price_precision: int = NO_ID) -> "Commands":
        data = bars_from_columns(time, open_, high, low, close, volume)
        return self.raw(0x0002, struct.pack("<IIq", len(data) // 48, price_precision, interval_ms) + data)

    def update_bars(self, bars: Iterable[Bar]) -> "Commands":
        n, data = _bars(bars)
        return self.raw(0x0003, struct.pack("<II", n, 0) + data)

    def prepend_bars(self, bars: Iterable[Bar], no_more: bool = False) -> "Commands":
        n, data = _bars(bars)
        return self.raw(0x000A, struct.pack("<II", n, 1 if no_more else 0) + data)

    def pointer(self, kind: int, x: float, y: float, buttons: int = 0, modifiers: int = 0, pointer_id: int = 1, pointer_type: int = 0) -> "Commands":
        return self.raw(0x0004, struct.pack("<IIffIIII", kind, pointer_id, x, y, buttons, modifiers, pointer_type, 0))

    def wheel(self, x: float, y: float, dx: float, dy: float, modifiers: int = 0) -> "Commands":
        return self.raw(0x0005, struct.pack("<4fII", x, y, dx, dy, modifiers, 0))

    def set_theme(self, theme: int) -> "Commands":
        return self.raw(0x0006, struct.pack("<II", theme, 0))

    def fit(self) -> "Commands":
        return self.raw(0x0007)

    def text_metrics(self, font: int, size: float, width: float, text: str) -> "Commands":
        data = text.encode()
        return self.raw(0x0008, struct.pack("<IffI", font, size, width, len(data)) + data)

    def invalidate(self, text_metrics_changed: bool = False) -> "Commands":
        return self.raw(0x0009, b"", 1 if text_metrics_changed else 0)

    def tick(self, time_ms: int, price: float, size: float) -> "Commands":
        return self.raw(0x000B, struct.pack("<qdd", time_ms, price, size))

    def set_interval(self, unit: int, count: int) -> "Commands":
        return self.raw(0x000C, struct.pack("<II", unit, count))

    def set_feed_state(self, state: int) -> "Commands":
        return self.raw(0x000E, struct.pack("<II", state, 0))

    def set_symbol(self, name: str, description: str = "", price_precision: int = NO_ID, session_start_seconds: int = 0) -> "Commands":
        n, d = name.encode(), description.encode()
        return self.raw(0x000F, struct.pack("<4I", price_precision, session_start_seconds, len(n), len(d)) + _padded(n) + _padded(d))

    def set_chart_type(self, type_: int, mode: Optional[int] = None, value: float = 0.0, count: int = 0, flags: int = 0) -> "Commands":
        """Types 0-9 take no parameters. Types 10-13 take ``mode``, ``value``, ``count`` and ``flags``."""
        if type_ >= 10:
            return self.raw(0x0010, struct.pack("<IIdII", type_, mode or 0, value, count, flags))
        return self.raw(0x0010, struct.pack("<II", type_, 0))

    def add_indicator(self, id_: int, kind: int, params: Sequence[float] = (), pane_id: int = NO_ID, side: int = 0) -> "Commands":
        return self.raw(0x0015, struct.pack("<6I", id_, kind, pane_id, side, len(params), 0) + struct.pack(f"<{len(params)}d", *params))

    def set_indicator_params(self, id_: int, params: Sequence[float]) -> "Commands":
        return self.raw(0x0016, struct.pack("<II", id_, len(params)) + struct.pack(f"<{len(params)}d", *params))

    def remove_source(self, id_: int) -> "Commands":
        return self.raw(0x0017, struct.pack("<II", id_, 0))

    def set_style(self, key: int, rgba: int) -> "Commands":
        return self.raw(0x001C, struct.pack("<II", key, _rgba(rgba)))

    def query_values(self, request_id: int, source_id: int, from_index: int, count: int) -> "Commands":
        return self.raw(0x001D, struct.pack("<IIiI", request_id, source_id, from_index, count))

    def set_tool(self, tool: int, stay_armed: bool = False) -> "Commands":
        return self.raw(0x0020, struct.pack("<II", tool, 1 if stay_armed else 0))

    def add_drawing(self, id_: int, tool: int, anchors: Sequence[tuple[int, float]], props: Union[Props, bytes] = EMPTY_PROPS,
                    pane: int = 0, flags: int = 0, z: int = 0) -> "Commands":
        p = props.to_bytes() if isinstance(props, Props) else props
        out = struct.pack("<4IiI", id_, tool, pane, flags, z, len(anchors))
        out += b"".join(struct.pack("<qd", int(t), float(p_)) for t, p_ in anchors)
        return self.raw(0x0021, out + p)

    def remove_drawing(self, id_: int) -> "Commands":
        return self.raw(0x0023, struct.pack("<II", id_, 0))

    def set_signal_map(self, type_: str, templates: Sequence[Template]) -> "Commands":
        t = type_.encode()
        return self.raw(0x0030, struct.pack("<II", len(t), len(templates)) + _padded(t) + b"".join(x.to_bytes() for x in templates))

    def set_signals(self, signals: Sequence[Signal], merge: bool = False) -> "Commands":
        return self.raw(0x0031, struct.pack("<II", 1 if merge else 0, len(signals)) + b"".join(s.to_bytes() for s in signals))

    def clear_signals(self) -> "Commands":
        return self.raw(0x0032, struct.pack("<4I", 0, 0, 0, 0))

    def replay_start(self, at_ms: int, sub_interval_ms: int = 0) -> "Commands":
        return self.raw(0x0040, struct.pack("<qq", at_ms, sub_interval_ms))

    def replay_stop(self) -> "Commands":
        return self.raw(0x0041)

    def replay_play(self, speed: float) -> "Commands":
        return self.raw(0x0042, struct.pack("<d", speed))

    def replay_pause(self) -> "Commands":
        return self.raw(0x0043)

    def replay_step(self, steps: int) -> "Commands":
        return self.raw(0x0044, struct.pack("<iI", steps, 0))

    def replay_seek(self, at_ms: int) -> "Commands":
        return self.raw(0x0045, struct.pack("<q", at_ms))

    def advance(self, elapsed_ms: float) -> "Commands":
        return self.raw(0x0046, struct.pack("<d", elapsed_ms))

    def set_sub_bars(self, bars: Iterable[Bar], interval_ms: int) -> "Commands":
        n, data = _bars(bars)
        return self.raw(0x0047, struct.pack("<IIq", n, 0, interval_ms) + data)

    def replay_pick(self, on: bool) -> "Commands":
        return self.raw(0x0048, struct.pack("<II", 1 if on else 0, 0))


# ---- Reading ----


@dataclass
class Message:
    tag: int
    flags: int
    payload: bytes


def messages(buf: bytes) -> list[Message]:
    """Splits a display list or an events buffer into messages, checking the framing."""
    out, at = [], 0
    while at < len(buf):
        if at + 8 > len(buf):
            raise ProtocolError(f"offset {at}: the header runs past the end")
        tag, flags, n = struct.unpack_from("<HHI", buf, at)
        if n % 8:
            raise ProtocolError(f"offset {at}: payload_len {n} is not a multiple of 8")
        if at + 8 + n > len(buf):
            raise ProtocolError(f"offset {at}: the payload runs past the end")
        out.append(Message(tag, flags, bytes(buf[at + 8: at + 8 + n])))
        at += 8 + n
    return out


def _need(ok: bool, what: str) -> None:
    if not ok:
        raise ProtocolError(what)


def _string(p: bytes, at: int, n: int) -> str:
    _need(at + pad8(n) == len(p), "a string with the wrong length")
    return p[at: at + n].decode()


def _points(p: bytes, at: int, count: int) -> list[tuple[float, float]]:
    return [struct.unpack_from("<2f", p, at + 8 * i) for i in range(count)]


@dataclass
class Layer:
    layer: int
    repaint: bool


@dataclass
class RectBatch:
    rgba: int
    rects: list[tuple[float, float, float, float]]


@dataclass
class Lines:
    rgba: int
    width: float
    dash: int
    segments: list[tuple[float, float, float, float]]


@dataclass
class Text:
    rgba: int
    font: int
    align: int
    baseline: int
    x: float
    y: float
    size: float
    text: str


@dataclass
class ClipSet:
    x: float
    y: float
    width: float
    height: float


@dataclass
class ClipClear:
    pass


@dataclass
class Polyline:
    rgba: int
    width: float
    dash: int
    points: list[tuple[float, float]]


@dataclass
class Polygon:
    rgba: int
    points: list[tuple[float, float]]


@dataclass
class Path:
    fill: int
    stroke: int
    width: float
    dash: int
    verbs: bytes  # 0 M, 1 L, 2 Q, 3 C, 4 Z
    points: list[tuple[float, float]]


@dataclass
class Unknown:
    tag: int
    payload: bytes


DrawOp = Union[Layer, RectBatch, Lines, Text, ClipSet, ClipClear, Polyline, Polygon, Path, Unknown]
_VERB_POINTS = (1, 1, 2, 3, 0)


def decode_draw_op(m: Message) -> DrawOp:
    p, t = m.payload, m.tag
    if t == LAYER:
        _need(len(p) == 8, "Layer: payload_len")
        layer, flags = struct.unpack("<II", p)
        _need(layer < 3 and flags & ~1 == 0, "Layer: bad layer or flags")
        return Layer(layer, bool(flags & 1))
    if t == RECT_BATCH:
        _need(len(p) >= 8, "RectBatch: payload_len")
        rgba, n = struct.unpack_from("<II", p)
        _need(len(p) == 8 + 16 * n, "RectBatch: count")
        return RectBatch(rgba, [struct.unpack_from("<4f", p, 8 + 16 * i) for i in range(n)])
    if t == LINES:
        _need(len(p) >= 16, "Lines: payload_len")
        rgba, n, width, dash = struct.unpack_from("<IIfI", p)
        _need(len(p) == 16 + 16 * n and dash <= 2, "Lines: count or dash")
        return Lines(rgba, width, dash, [struct.unpack_from("<4f", p, 16 + 16 * i) for i in range(n)])
    if t == TEXT:
        _need(len(p) >= 24, "Text: payload_len")
        rgba, font, align, baseline, res, x, y, size, n = struct.unpack_from("<I4B3fI", p)
        _need(align <= 2 and baseline <= 3 and res == 0, "Text: align, baseline or reserved")
        return Text(rgba, font, align, baseline, x, y, size, _string(p, 24, n))
    if t == CLIP_SET:
        _need(len(p) == 16, "ClipSet: payload_len")
        return ClipSet(*struct.unpack("<4f", p))
    if t == CLIP_CLEAR:
        _need(len(p) == 0, "ClipClear: payload_len")
        return ClipClear()
    if t == POLYLINE:
        _need(len(p) >= 16, "Polyline: payload_len")
        rgba, n, width, dash = struct.unpack_from("<IIfI", p)
        _need(len(p) == 16 + 8 * n and dash <= 2, "Polyline: count or dash")
        return Polyline(rgba, width, dash, _points(p, 16, n))
    if t == POLYGON:
        _need(len(p) >= 8, "Polygon: payload_len")
        rgba, n = struct.unpack_from("<II", p)
        _need(len(p) == 8 + 8 * n, "Polygon: count")
        return Polygon(rgba, _points(p, 8, n))
    if t == PATH:
        _need(len(p) >= 24, "Path: payload_len")
        fill, stroke, width, dash, nv, np_ = struct.unpack_from("<IIfIII", p)
        _need(nv <= 65536 and dash <= 2 and len(p) == 24 + pad8(nv) + 8 * np_, "Path: counts")
        verbs = p[24: 24 + nv]
        _need(all(v <= 4 for v in verbs) and (nv == 0 or verbs[0] == 0), "Path: verbs")
        _need(sum(_VERB_POINTS[v] for v in verbs) == np_, "Path: point count")
        return Path(fill, stroke, width, dash, verbs, _points(p, 24 + pad8(nv), np_))
    return Unknown(t, p)


def decode_display_list(buf: bytes) -> list[DrawOp]:
    """The draw operations of a frame. Raises ProtocolError on a message that breaks a rule."""
    ops = [decode_draw_op(m) for m in messages(buf)]
    layers = [op.layer for op in ops if isinstance(op, Layer)]
    if buf:
        _need(layers == [0, 1, 2], "a frame names every layer once, in order")
        known = [o for o in ops if not isinstance(o, Unknown)]
        _need(isinstance(known[0], Layer), "an operation before the first Layer")
    return ops


@dataclass
class MeasureText:
    font: int
    size: float
    text: str


@dataclass
class Cursor:
    cursor: int


@dataclass
class NeedHistory:
    before_ms: int
    count: int


@dataclass
class RangeChanged:
    from_ms: int
    to_ms: int
    first_index: int
    last_index: int


@dataclass
class SourceError:
    id: int
    code: int
    message: str


@dataclass
class Crosshair:
    time_ms: int
    index: int
    pane: int


@dataclass
class Values:
    request_id: int
    source_id: int
    from_index: int
    plots: list[list[float]]  # plots[p][i]: plot p at bar from_index + i


@dataclass
class Drawing:
    """DrawingCreated or DrawingChanged: the record. ``props`` is the raw property list."""

    changed: bool
    id: int
    tool: int
    pane: int
    flags: int
    z: int
    anchors: list[tuple[int, float]]
    props: bytes


@dataclass
class DrawingRemoved:
    id: int


@dataclass
class SelectionChanged:
    id: int


@dataclass
class ToolChanged:
    tool: int
    flags: int


@dataclass
class Exported:
    request_id: int
    json: str


@dataclass
class DrawingRejected:
    id: int
    code: int


@dataclass
class AlertFired:
    alert_id: int
    drawing_id: int
    time_ms: int
    price: float
    line_price: float
    direction: int
    replayed: bool
    label: str


@dataclass
class SignalClicked:
    id: int


@dataclass
class ReplayState:
    mode: int  # 0 off, 1 paused, 2 playing, 3 ended
    flags: int
    cursor_ms: int
    speed: float
    index: int


@dataclass
class NeedSubBars:
    from_ms: int
    to_ms: int
    interval_ms: int


Event = Union[MeasureText, Cursor, NeedHistory, RangeChanged, SourceError, Crosshair, Values, Drawing, DrawingRemoved,
              SelectionChanged, ToolChanged, Exported, DrawingRejected, AlertFired, SignalClicked, ReplayState,
              NeedSubBars, Unknown]


def decode_event(m: Message) -> Event:
    p, t = m.payload, m.tag
    if t == EV_MEASURE_TEXT:
        font, size, n, _ = struct.unpack_from("<IfII", p)
        return MeasureText(font, size, _string(p, 16, n))
    if t == EV_CURSOR:
        return Cursor(struct.unpack_from("<I", p)[0])
    if t == EV_NEED_HISTORY:
        b, n, _ = struct.unpack_from("<qII", p)
        return NeedHistory(b, n)
    if t == EV_RANGE_CHANGED:
        return RangeChanged(*struct.unpack_from("<qqii", p))
    if t == EV_SOURCE_ERROR:
        i, c, n, _ = struct.unpack_from("<4I", p)
        return SourceError(i, c, _string(p, 16, n))
    if t == EV_CROSSHAIR:
        return Crosshair(*struct.unpack_from("<qiI", p))
    if t == EV_VALUES:
        r, s, f, pc, n, _ = struct.unpack_from("<IIiIII", p)
        _need(len(p) == 24 + 8 * pc * n, "Values: counts")
        return Values(r, s, f, [list(struct.unpack_from(f"<{n}d", p, 24 + 8 * k * n)) for k in range(pc)])
    if t in (EV_DRAWING_CREATED, EV_DRAWING_CHANGED):
        i, tool, pane, flags, z, n = struct.unpack_from("<4IiI", p)
        anchors = [struct.unpack_from("<qd", p, 24 + 16 * k) for k in range(n)]
        return Drawing(t == EV_DRAWING_CHANGED, i, tool, pane, flags, z, anchors, p[24 + 16 * n:])
    if t == EV_DRAWING_REMOVED:
        return DrawingRemoved(struct.unpack_from("<I", p)[0])
    if t == EV_SELECTION_CHANGED:
        return SelectionChanged(struct.unpack_from("<I", p)[0])
    if t == EV_TOOL_CHANGED:
        return ToolChanged(*struct.unpack_from("<II", p))
    if t == EV_EXPORTED:
        r, n = struct.unpack_from("<II", p)
        return Exported(r, _string(p, 8, n))
    if t == EV_DRAWING_REJECTED:
        return DrawingRejected(*struct.unpack_from("<II", p))
    if t == EV_ALERT_FIRED:
        a, d, tm, price, line, dirflags, n = struct.unpack_from("<IIqddII", p)
        return AlertFired(a, d, tm, price, line, dirflags & 0xFF, bool((dirflags >> 8) & 1), _string(p, 40, n))
    if t == EV_SIGNAL_CLICKED:
        return SignalClicked(struct.unpack_from("<I", p)[0])
    if t == EV_REPLAY_STATE:
        mode, flags, cur, speed, idx, _ = struct.unpack_from("<IIqdiI", p)
        return ReplayState(mode, flags, cur, speed, idx)
    if t == EV_NEED_SUB_BARS:
        return NeedSubBars(*struct.unpack_from("<qqq", p))
    return Unknown(t, p)


def decode_events(buf: bytes) -> list[Event]:
    """The events of a render. Unknown tags come back as ``Unknown``."""
    try:
        return [decode_event(m) for m in messages(buf)]
    except struct.error as e:
        raise ProtocolError(f"an event too short for its fields: {e}") from e


def _f32(x: float) -> float:
    return struct.unpack("<f", struct.pack("<f", x))[0]


def conformance_width(text: str, size: float) -> float:
    """The width the conformance suite's answers use: each character is 7 x size / 12 wide,
    computed in 32-bit floats as the recorder does."""
    return _f32(_f32(_f32(len(text) * 7.0) * _f32(size)) / 12.0)

