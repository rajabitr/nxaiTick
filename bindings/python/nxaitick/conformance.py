"""The conformance runner: plays every case of conformance/ through this binding and compares
statuses, display lists and events byte for byte.

    python -m nxaitick.conformance [folder] [--features detect,replay]

The features name what the native library was built with (default: detect,replay, the default
build). A case that needs another feature is skipped and listed. Exit status 0 when every case
that ran passed, 1 at a mismatch, 2 on a bad file.
"""

from __future__ import annotations

import json
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path

from .engine import Engine, abi_version
from .protocol import pad8

DEFAULT_FEATURES = ("detect", "replay")


def fnv1a64(data: bytes) -> str:
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


class Mismatch(AssertionError):
    pass


def run_case(data: bytes) -> int:
    """Plays one case file. Returns the number of steps; raises Mismatch or ValueError."""
    if len(data) < 16 or data[:8] != b"NXTCASE\0" or struct.unpack_from("<I", data, 8)[0] != 0:
        raise ValueError("not a case file")
    steps = struct.unpack_from("<I", data, 12)[0]
    at = 16
    with Engine() as engine:
        for step in range(steps):
            kind, a, b, c = struct.unpack_from("<4I", data, at)
            at += 16
            if kind == 1:
                status = engine.submit_bytes(data[at: at + a])
                if status != b:
                    raise Mismatch(f"step {step}: submit returned {status}, the case has {b}")
                at += pad8(a)
            elif kind == 2:
                status = engine.render()
                if status != a:
                    raise Mismatch(f"step {step}: render returned {status}, the case has {a}")
                display, events = engine.display_list(), engine.events_bytes()
                if display != data[at: at + b]:
                    raise Mismatch(f"step {step}: display list differs ({len(display)} bytes, the case has {b})")
                at += pad8(b)
                if events != data[at: at + c]:
                    raise Mismatch(f"step {step}: events differ ({len(events)} bytes, the case has {c})")
                at += pad8(c)
            else:
                raise ValueError(f"step {step}: unknown kind {kind}")
    if at != len(data):
        raise ValueError("bytes after the last step")
    return steps


@dataclass
class Report:
    passed: list[str] = field(default_factory=list)
    skipped: list[tuple[str, list[str]]] = field(default_factory=list)


def run_suite(folder: Path, features=DEFAULT_FEATURES) -> Report:
    index = json.loads((folder / "index.json").read_text())
    if index["protocol_version"] != abi_version():
        raise ValueError(f"the suite is protocol {index['protocol_version']}, the core {abi_version()}")
    report = Report()
    for case in index["cases"]:
        missing = [f for f in case["features"] if f not in features]
        if missing:
            report.skipped.append((case["name"], missing))
            continue
        data = (folder / case["file"]).read_bytes()
        if fnv1a64(data) != case["fnv1a64"]:
            raise ValueError(f"{case['name']}: the file's hash is not the index's")
        try:
            run_case(data)
        except Mismatch as e:
            raise Mismatch(f"{case['name']}: {e}") from None
        report.passed.append(case["name"])
    return report


def find_suite() -> Path:
    for base in [Path.cwd(), *Path.cwd().parents, *Path(__file__).resolve().parents]:
        if (base / "conformance" / "index.json").is_file():
            return base / "conformance"
    raise FileNotFoundError("conformance/index.json not found; pass the folder")


def main(argv: list[str]) -> int:
    features = DEFAULT_FEATURES
    args = list(argv)
    if "--features" in args:
        i = args.index("--features")
        features = tuple(x for x in args[i + 1].split(",") if x)
        del args[i: i + 2]
    folder = Path(args[0]) if args else find_suite()
    try:
        report = run_suite(folder, features)
    except Mismatch as e:
        print(f"MISMATCH {e}", file=sys.stderr)
        return 1
    except ValueError as e:
        print(f"bad file: {e}", file=sys.stderr)
        return 2
    for name, missing in report.skipped:
        print(f"skipped {name}: needs {', '.join(missing)}")
    print(f"{len(report.passed)} cases passed, {len(report.skipped)} skipped")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
