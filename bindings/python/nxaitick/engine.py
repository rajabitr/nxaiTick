"""The chart core: an engine, its commands, its frames and its events."""

from __future__ import annotations

import ctypes
import struct
from dataclasses import dataclass, field
from typing import Callable, Optional, Union

from . import _native
from .protocol import (
    OK,
    PROTOCOL_VERSION,
    STATUS_NAMES,
    Commands,
    DrawOp,
    Event,
    MeasureText,
    conformance_width,
    decode_display_list,
    decode_events,
    message,
)

Measure = Callable[[int, float, str], float]
"""Measures a string: (font role, size in CSS pixels, text) -> width in CSS pixels."""


class NxtError(RuntimeError):
    """A call into the core returned a status other than Ok."""

    def __init__(self, what: str, status: int) -> None:
        super().__init__(f"nxaitick: {what} returned {STATUS_NAMES.get(status, status)} ({status})")
        self.status = status


def abi_version() -> int:
    return _native.chart().nxt_abi_version()


@dataclass
class Frame:
    """What one call of Engine.frame produced."""

    display: bytes  # the display list to paint
    events: list[Event] = field(default_factory=list)  # the events of every render, in order
    renders: int = 0

    def ops(self) -> list[DrawOp]:
        return decode_display_list(self.display)



def _metrics_changed(buf: bytes) -> int:
    """1 when a command buffer holds an Invalidate with bit 0 (text metrics changed) set."""
    at = 0
    while at + 8 <= len(buf):
        tag, flags, n = struct.unpack_from("<HHI", buf, at)
        if tag == 0x0009 and flags & 1:
            return 1
        at += 8 + n
    return 0

class Engine:
    """One chart engine. Use it as a context manager, or call ``close``."""

    def __init__(self) -> None:
        lib = _native.chart()
        if lib.nxt_abi_version() != PROTOCOL_VERSION:
            raise RuntimeError(f"nxaitick: the core speaks protocol {lib.nxt_abi_version()}, this binding {PROTOCOL_VERSION}")
        self._lib = lib
        self.handle = lib.nxt_engine_new()
        if self.handle == 0:
            raise MemoryError("nxaitick: no engine could be created")
        self._pending = bytearray()

    def close(self) -> None:
        if self.handle:
            self._lib.nxt_engine_free(self.handle)
            self.handle = 0

    def __enter__(self) -> "Engine":
        return self

    def __exit__(self, *exc) -> None:
        self.close()

    def __del__(self) -> None:  # pragma: no cover - a safety net, not the way to free
        try:
            self.close()
        except Exception:
            pass

    # ---- The ABI, one call each ----

    def submit_bytes(self, data: Union[bytes, bytearray, Commands]) -> int:
        """Writes a command buffer into the core and applies it. Returns the status."""
        if isinstance(data, Commands):
            data = data.to_bytes()
        ptr = self._lib.nxt_input_reserve(self.handle, len(data))
        if not ptr:
            raise MemoryError("nxaitick: nxt_input_reserve returned null")
        ctypes.memmove(ptr, bytes(data), len(data))
        return self._lib.nxt_input_submit(self.handle, len(data))

    def submit(self, tag: int, payload: bytes = b"", flags: int = 0) -> int:
        """Submits one command by its tag (any of the protocol's commands). Returns the status."""
        return self.submit_bytes(message(tag, payload, flags))

    def render(self) -> int:
        return self._lib.nxt_render(self.handle)

    def display_list(self) -> bytes:
        """A copy of the frame built by the last render."""
        return _native.copy_out(self._lib.nxt_display_ptr(self.handle), self._lib.nxt_display_len(self.handle))

    def events_bytes(self) -> bytes:
        """A copy of the events closed by the last render."""
        return _native.copy_out(self._lib.nxt_events_ptr(self.handle), self._lib.nxt_events_len(self.handle))

    def events(self) -> list[Event]:
        return decode_events(self.events_bytes())

    # ---- The paint loop ----

    def send(self, commands: Union[Commands, bytes]) -> None:
        """Queues commands for the next ``frame``."""
        self._pending += commands.to_bytes() if isinstance(commands, Commands) else commands

    def frame(self, measure: Optional[Measure] = None) -> Frame:
        """Runs "A frame, step by step" of protocol.md: submits what was queued, renders,
        answers MeasureText with ``measure`` and renders again, at most three renders in all.
        ``measure`` defaults to the conformance font (7 x size / 12 per character)."""
        measure = measure or (lambda font, size, text: conformance_width(text, size))
        out = Frame(b"")
        while True:
            if self._pending:
                dropped, self._pending = bytes(self._pending), bytearray()
                status = self.submit_bytes(dropped)
                if status != OK:
                    # Nothing was applied: repaint everything with the next frame, and measure
                    # again if the dropped commands said that text metrics changed.
                    self._pending += message(0x0009, b"", _metrics_changed(dropped))
                    raise NxtError("nxt_input_submit", status)
            status = self.render()
            out.renders += 1
            if status != OK:
                raise NxtError("nxt_render", status)
            events = self.events()
            out.events += events
            answers = Commands()
            for e in events:
                if isinstance(e, MeasureText):
                    answers.text_metrics(e.font, e.size, measure(e.font, e.size, e.text), e.text)
            self._pending += answers.to_bytes()
            if not len(answers) or out.renders == 3:
                out.display = self.display_list()
                return out
