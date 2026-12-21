# nxaitick for Python

A Python binding for the native core of nxaiTick. It uses `ctypes` only: there is no compiled extension, and NumPy is optional (it gives `Commands.set_bars_columns` a fast path).

- `Engine`: one chart. `send` queues commands, `frame()` runs the paint loop of the protocol (submit, render, answer `MeasureText`, render again) and returns the display list and the events. `submit_bytes`, `submit(tag, payload)`, `render`, `display_list`, `events_bytes` and `events` are the C calls one to one.
- `Commands`: a builder with a method for each common command (`resize`, `set_bars`, `update_bars`, `tick`, `set_symbol`, `set_chart_type`, `add_indicator`, `add_drawing`, `set_signals`, `set_signal_map`, the replay commands, `query_values`, and others) and `raw(tag, payload)` for every other command.
- `decode_display_list` and `decode_events`: typed draw operations (`RectBatch`, `Lines`, `Text`, `Polyline`, `Polygon`, `Path`, `Layer`, `ClipSet`, `ClipClear`) and events (`MeasureText`, `Values`, `Drawing`, `AlertFired`, `ReplayState`, and the rest). Unknown tags come back as `Unknown`; a broken frame raises `ProtocolError`.
- `Simulator`: the paper broker and the backtester. `backtest(bars, strategy, params, config)` returns the report JSON, byte for byte what `nxt backtest --json` writes.

Written for Python 3.9 or later; tested here only with Python 3.14 on macOS (arm64).

## Install

1. Build the native libraries from a clone of the repository ([include/README.md](../../include/README.md#building)):

   ```sh
   cargo build --release -p nxt-abi -p nxt-sim-abi
   ```

2. Put `bindings/python` on `PYTHONPATH`, or install it with `pip install ./bindings/python` (a setuptools project; the pip install was not tried here, because it fetches setuptools from the network).

3. Tell it where the libraries are. It looks, in order, at `NXAITICK_LIB` and `NXAITICK_SIM_LIB` (the paths of the two files), `NXAITICK_LIB_DIR` (their folder), the package's own folder, and the `target/release` folder of a checkout above the working folder. To ship the libraries with your program, copy `libnxt_abi` and `libnxt_sim_abi` next to `nxaitick/__init__.py`. On macOS give them a relative install name first ([Linking](../../include/README.md#linking)).

## Example

```python
from nxaitick import Commands, Engine

bars = [(1767225600000 + i * 60_000, 100 + i, 101 + i, 99 + i, 100.5 + i, 10) for i in range(120)]
with Engine() as chart:
    chart.send(Commands().resize(800, 400).set_symbol("DEMO").set_bars(bars, 60_000).add_indicator(1, 14, [14]))
    frame = chart.frame()  # renders, answers MeasureText, renders again
    for op in frame.ops():
        print(type(op).__name__, getattr(op, "text", ""))
```

`frame()` answers `MeasureText` with the width of the conformance suite (7 × size / 12 per character) unless you pass `measure=lambda font, size, text: width`. A host that draws text must measure it with the font it draws with.

A backtest:

```python
from nxaitick import SimConfig, Simulator, read_csv_bars

with Simulator() as sim:
    report = sim.backtest(read_csv_bars("btcusdt-1h.csv"), "sma-cross", {"fast": 10, "slow": 30, "qty": "0.5"},
                          SimConfig(balance="100000", maker_fee="0.0002"), close_at_end=True)
```

Amounts are decimal strings, integers or floats. A float is read through its shortest decimal form (`repr`), so `0.1` is `0.1`; a value with more than 8 decimals is refused, as the simulator refuses it.

`examples/summary.py` prints a summary of a frame of the BTCUSDT sample and of a backtest on it:

```sh
cd bindings/python
export PYTHONPATH=$PWD NXAITICK_LIB_DIR=$PWD/../../target/release
python3 examples/summary.py
```

## Conformance and tests

```sh
cd bindings/python
export NXAITICK_LIB_DIR=$PWD/../../target/release
python3 -m nxaitick.conformance                     # 16 cases passed, 0 skipped
python3 -m nxaitick.conformance --features replay   # for a core built without the detector
NXT_BIN=$NXAITICK_LIB_DIR/nxt python3 -m unittest discover -s tests
```

The runner plays every case in `conformance/` and compares statuses, display lists and events byte for byte. The tests also check the builders and readers against the examples of the protocol reference (`bindings/testdata/protocol-examples.json`) and compare a backtest report with `nxt backtest --json` (with the committed report when `NXT_BIN` is not set).
