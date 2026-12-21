"""Loads the native libraries with ctypes and declares their functions."""

from __future__ import annotations

import ctypes
import os
import sys
from pathlib import Path

_EXT = {"darwin": ".dylib", "win32": ".dll"}.get(sys.platform, ".so")
_PREFIX = "" if sys.platform == "win32" else "lib"


def _candidates(stem: str, env: str) -> list[Path]:
    name = f"{_PREFIX}{stem}{_EXT}"
    out: list[Path] = []
    if os.environ.get(env):
        out.append(Path(os.environ[env]))
    if os.environ.get("NXAITICK_LIB_DIR"):
        out.append(Path(os.environ["NXAITICK_LIB_DIR"]) / name)
    here = Path(__file__).resolve().parent
    out.append(here / name)
    # A checkout of the repository: bindings/python/nxaitick -> target/release.
    for parent in here.parents:
        out.append(parent / "target" / "release" / name)
    return out


def _load(stem: str, env: str) -> ctypes.CDLL:
    tried = _candidates(stem, env)
    for path in tried:
        if path.is_file():
            return ctypes.CDLL(str(path))
    raise OSError(
        f"nxaitick: cannot find {_PREFIX}{stem}{_EXT}. Build it with "
        f"`cargo build --release -p nxt-abi -p nxt-sim-abi` and set NXAITICK_LIB_DIR to the folder "
        f"that holds it (looked in: {', '.join(str(p) for p in tried[:3])}, ...)"
    )


def _declare(lib: ctypes.CDLL, prefix: str, step: bool) -> ctypes.CDLL:
    u32, ptr = ctypes.c_uint32, ctypes.c_void_p
    sigs = {
        "abi_version": ([], u32),
        "engine_new": ([], u32),
        "engine_free": ([u32], None),
        "input_reserve": ([u32, u32], ptr),
        "input_submit": ([u32, u32], u32),
        "events_len": ([u32], u32),
        "events_ptr": ([u32], ptr),
    }
    if step:
        sigs["step"] = ([u32, u32], u32)
    else:
        sigs.update(render=([u32], u32), display_len=([u32], u32), display_ptr=([u32], ptr))
    for name, (args, res) in sigs.items():
        fn = getattr(lib, f"{prefix}_{name}")
        fn.argtypes, fn.restype = args, res
    return lib


_chart = None
_sim = None


def chart() -> ctypes.CDLL:
    """libnxt_abi: the chart core."""
    global _chart
    if _chart is None:
        _chart = _declare(_load("nxt_abi", "NXAITICK_LIB"), "nxt", step=False)
    return _chart


def sim() -> ctypes.CDLL:
    """libnxt_sim_abi: the simulator."""
    global _sim
    if _sim is None:
        _sim = _declare(_load("nxt_sim_abi", "NXAITICK_SIM_LIB"), "nxs", step=True)
    return _sim


def copy_out(ptr: int | None, length: int) -> bytes:
    """The bytes at ``ptr``, copied. A length of 0 is no bytes, whatever the pointer."""
    return ctypes.string_at(ptr, length) if length else b""
