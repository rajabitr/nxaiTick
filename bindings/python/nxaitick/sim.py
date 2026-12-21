"""The simulator (docs/reference/sim-protocol.md): a paper broker and the backtester."""

from __future__ import annotations

import ctypes
import json
import re
import struct
from dataclasses import dataclass
from typing import Iterable, Mapping, Optional, Sequence, Union

from . import _native
from .protocol import OK, ProtocolError, Unknown, _padded, message, messages, pad8
from .engine import NxtError

SCALE = 100_000_000
I64_MIN, I64_MAX = -(1 << 63), (1 << 63) - 1

EV_ORDER_UPDATE, EV_FILL, EV_POSITION_UPDATE, EV_ACCOUNT_UPDATE = 0x0260, 0x0261, 0x0262, 0x0263
EV_BACKTEST_PROGRESS, EV_BACKTEST_RESULT, EV_STRATEGY_CALL, EV_SIM_REJECTED = 0x0264, 0x0265, 0x0266, 0x0267

_DECIMAL = re.compile(r"^-?(\d*)(?:\.(\d*))?$")

Number = Union[str, int, float]


def fixed(value: Number) -> int:
    """A decimal as fixed-point units (value x 10^8), exactly as the simulator's own parser:
    at most 8 decimals, no exponent. Pass prices as strings to keep them exact."""
    text = value if isinstance(value, str) else (str(value) if isinstance(value, int) else repr(float(value)))
    m = _DECIMAL.match(text)
    if not m or (not m.group(1) and not m.group(2)):
        raise ValueError(f"nxaitick: {value!r} is not a decimal with at most 8 places")
    frac = (m.group(2) or "").rstrip("0")
    if len(frac) > 8:
        raise ValueError(f"nxaitick: {value!r} has more than 8 decimals")
    units = int(m.group(1) or "0") * SCALE + int((frac or "0").ljust(8, "0"))
    units = -units if text.startswith("-") else units
    if not I64_MIN <= units <= I64_MAX:
        raise ValueError(f"nxaitick: {value!r} does not fit in 64 bits")
    return units


@dataclass
class SimBar:
    """A bar in fixed-point units."""

    time: int
    open: int
    high: int
    low: int
    close: int
    volume: int


def read_csv_bars(path: str) -> list[SimBar]:
    """Reads the CSV of `nxt` (header time_ms,open,high,low,close,volume), exactly."""
    out = []
    with open(path, encoding="utf-8") as f:
        header = f.readline().strip()
        if header != "time_ms,open,high,low,close,volume":
            raise ValueError(f"{path}: the header is not time_ms,open,high,low,close,volume")
        for line in f:
            line = line.strip()
            if line:
                c = line.split(",")
                out.append(SimBar(int(c[0]), *(fixed(x) for x in c[1:6])))
    return out


@dataclass
class SimConfig:
    """SimConfigure. The defaults are those of `nxt backtest`."""

    balance: Number = "10000"
    leverage: Number = "1"
    maintenance: Number = "0"
    taker_fee: Number = "0.0004"
    maker_fee: Optional[Number] = None  # None: the taker fee
    fixed_fee: Number = "0"
    spread: Number = "0"
    tick_size: Number = "0"
    qty_step: Number = "0"
    slippage: str = "none"  # none, ticks:N or atr:MULT:LEN
    policy: str = ""  # empty: conservative
    currency: str = ""

    def payload(self) -> bytes:
        kind, n, mult = 0, 0, 0
        parts = self.slippage.split(":")
        if parts[0] == "ticks" and len(parts) == 2:
            kind, n = 1, int(parts[1])
        elif parts[0] == "atr" and len(parts) == 3:
            kind, mult, n = 2, fixed(parts[1]), int(parts[2])
        elif self.slippage != "none":
            raise ValueError(f"nxaitick: slippage {self.slippage!r} is not none, ticks:N or atr:MULT:LEN")
        taker = fixed(self.taker_fee)
        maker = taker if self.maker_fee is None else fixed(self.maker_fee)
        pol, cur = self.policy.encode(), self.currency.encode()
        head = struct.pack(
            "<9qIIqIIII", fixed(self.balance), fixed(self.leverage), fixed(self.maintenance), maker, taker,
            fixed(self.fixed_fee), fixed(self.spread), fixed(self.tick_size), fixed(self.qty_step),
            kind, n, mult, 0, len(pol), len(cur), 0,
        )
        return head + _padded(pol) + _padded(cur)


@dataclass
class BacktestProgress:
    request_id: int
    bars_done: int
    bars_total: int


@dataclass
class BacktestResult:
    request_id: int
    status: int  # 0 done, 1 error, 2 cancelled
    text: str  # status 0: the report JSON; otherwise a message


@dataclass
class SimRejected:
    tag: int
    code: int
    ref: int
    message: str


SimEvent = Union[BacktestProgress, BacktestResult, SimRejected, Unknown]


def decode_sim_events(buf: bytes) -> list[SimEvent]:
    """Typed BacktestProgress, BacktestResult and SimRejected; the rest as Unknown(tag, payload)."""
    out: list[SimEvent] = []
    for m in messages(buf):
        p = m.payload
        if m.tag == EV_BACKTEST_PROGRESS:
            r, _, done, total = struct.unpack_from("<IIQQ", p)
            out.append(BacktestProgress(r, done, total))
        elif m.tag in (EV_BACKTEST_RESULT, EV_SIM_REJECTED):
            a, b, c, d = struct.unpack_from("<4I", p)
            n = c if m.tag == EV_BACKTEST_RESULT else d
            if 16 + pad8(n) != len(p):
                raise ProtocolError("a string with the wrong length")
            text = p[16:16 + n].decode()
            out.append(BacktestResult(a, b, text) if m.tag == EV_BACKTEST_RESULT else SimRejected(a, b, c, text))
        else:
            out.append(Unknown(m.tag, p))
    return out


def _bars_payload(mode: int, bars: Sequence[SimBar]) -> bytes:
    return struct.pack("<II", mode, len(bars)) + b"".join(
        struct.pack("<6q", b.time, b.open, b.high, b.low, b.close, b.volume) for b in bars
    )


def _json_number(key: str, value: Number) -> str:
    text = value if isinstance(value, str) else json.dumps(value)
    if not re.fullmatch(r"-?\d+(\.\d+)?(e-?\d+)?", text, re.IGNORECASE):
        raise ValueError(f"nxaitick: parameter {key} {value!r} is not a number")
    return text


class Simulator:
    """One simulator engine. Use it as a context manager, or call ``close``."""

    def __init__(self) -> None:
        lib = _native.sim()
        self._lib = lib
        self.handle = lib.nxs_engine_new()
        if self.handle == 0:
            raise MemoryError("nxaitick: no simulator engine could be created")
        self._next_request = 1

    def close(self) -> None:
        if self.handle:
            self._lib.nxs_engine_free(self.handle)
            self.handle = 0

    def __enter__(self) -> "Simulator":
        return self

    def __exit__(self, *exc) -> None:
        self.close()

    def submit_bytes(self, data: bytes) -> int:
        ptr = self._lib.nxs_input_reserve(self.handle, len(data))
        if not ptr:
            raise MemoryError("nxaitick: nxs_input_reserve returned null")
        ctypes.memmove(ptr, data, len(data))
        return self._lib.nxs_input_submit(self.handle, len(data))

    def submit(self, tag: int, payload: bytes = b"") -> int:
        """Submits one command by its tag. Returns the status."""
        return self.submit_bytes(message(tag, payload))

    def step(self, max_bars: int = 0) -> int:
        return self._lib.nxs_step(self.handle, max_bars)

    def events_bytes(self) -> bytes:
        return _native.copy_out(self._lib.nxs_events_ptr(self.handle), self._lib.nxs_events_len(self.handle))

    def events(self) -> list[SimEvent]:
        return decode_sim_events(self.events_bytes())

    def _ok(self, what: str, status: int) -> None:
        if status != OK:
            raise NxtError(what, status)

    def configure(self, config: SimConfig) -> None:
        self._ok("SimConfigure", self.submit(0x0060, config.payload()))

    def set_history(self, bars: Sequence[SimBar]) -> None:
        """SimBars, mode 0: the bars backtests run on."""
        self._ok("SimBars", self.submit(0x0061, _bars_payload(0, bars)))

    def trade_bars(self, bars: Sequence[SimBar]) -> None:
        """SimBars, mode 1: bars for the paper broker."""
        self._ok("SimBars", self.submit(0x0061, _bars_payload(1, bars)))

    def backtest(self, bars: Sequence[SimBar], strategy: str, params: Mapping[str, Number] | None = None,
                 config: SimConfig | None = None, close_at_end: bool = False, from_ms: int = I64_MIN,
                 to_ms: int = I64_MAX, periods_per_year: int = 0, step_bars: int = 4096,
                 on_progress=None) -> str:
        """Runs a built-in strategy (sma-cross, rsi-reversion, donchian) and returns the report:
        canonical JSON, byte for byte what `nxt backtest --json` writes."""
        request = self._next_request
        self._next_request += 1
        params_json = "{" + ",".join(f"{json.dumps(k)}:{_json_number(k, v)}" for k, v in (params or {}).items()) + "}"
        name, pj = strategy.encode(), params_json.encode()
        run = struct.pack("<IIqqQII", request, 1 if close_at_end else 0, from_ms, to_ms, periods_per_year, len(name), len(pj))
        buf = message(0x0060, (config or SimConfig()).payload()) + message(0x0061, _bars_payload(0, bars)) + message(0x0067, run + _padded(name) + _padded(pj))
        self._ok("nxs_input_submit", self.submit_bytes(buf))
        while True:
            self._ok("nxs_step", self.step(step_bars))
            for e in self.events():
                if isinstance(e, SimRejected) and e.tag in (0x0060, 0x0061):
                    raise ValueError(f"nxaitick: {e.message}")
                if isinstance(e, BacktestProgress) and on_progress:
                    on_progress(e)
                if isinstance(e, BacktestResult) and e.request_id == request:
                    if e.status != 0:
                        raise RuntimeError(f"nxaitick: the backtest {'was cancelled' if e.status == 2 else 'failed'}: {e.text}")
                    return e.text


def abi_version() -> int:
    return _native.sim().nxs_abi_version()
