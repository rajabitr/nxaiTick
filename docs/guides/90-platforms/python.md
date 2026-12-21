# Use the core from Python

`nxaitick` in `bindings/python`: the native chart core and the backtester through `ctypes`, with no compiled extension.

## Example

<!-- example: bindings/python/examples/quickstart.py -->
```python
from nxaitick import Commands, Engine

bars = [(1767225600000 + i * 60_000, 100 + i, 101 + i, 99 + i, 100.5 + i, 10) for i in range(120)]
with Engine() as chart:
    chart.send(Commands().resize(800, 400).set_symbol("DEMO").set_bars(bars, 60_000).add_indicator(1, 14, [14]))
    frame = chart.frame()  # renders, answers MeasureText, renders again
    for op in frame.ops():
        print(type(op).__name__, getattr(op, "text", ""))
```

**The guide checker compares this block with the file; it does not run it.** The file was run on macOS (arm64) with Python 3.14 against the libraries built from this repository. The binding's tests (`bindings/python/tests`) run the same calls, play the [conformance suite](../../../conformance/README.md) through the binding, and compare a backtest report byte for byte with `nxt backtest --json`.

## Result

One line per draw operation of the first painted frame of a chart with 120 one-minute bars and an RSI pane: the three `Layer` operations, the `RectBatch` and `Lines` of the background, grid and candles, the `ClipSet` and `ClipClear` around each pane, and a `Text` for each label, such as `Text RSI 14`. `chart.frame()` rendered twice: once to learn which strings to measure, once to lay out with their widths.

## Install

1. Build the native libraries: `cargo build --release -p nxt-abi -p nxt-sim-abi` ([Native libraries and C headers](../../../include/README.md)).
2. Put `bindings/python` on `PYTHONPATH`, and set `NXAITICK_LIB_DIR` to the folder of the libraries (`target/release`). The [binding's README](../../../bindings/python/README.md) lists the other places it looks.

## Draw a frame

`frame()` returns the display list and every event of the renders it made. It answers `MeasureText` with the conformance suite's widths (7 × size / 12 per character) unless you pass a function. A host that draws text passes one that measures with the font it draws with:

```python
from PIL import ImageFont   # any text library; Pillow is one example

fonts = {}
def measure(role, size, text):
    font = fonts.setdefault(size, ImageFont.truetype("DejaVuSansMono.ttf", size))
    return font.getlength(text)

frame = chart.frame(measure=measure)
for op in frame.ops():
    ...  # paint RectBatch, Lines, Text, Polyline, Polygon, Path on the target layer
```

This sketch was not run: Pillow is not installed on the machine the binding was checked on, and the binding does not depend on it.

The readers return dataclasses (`p.RectBatch(rgba, rects)`, `p.Text(rgba, font, align, baseline, x, y, size, text)`, and so on, from `nxaitick.protocol`). Colors are `0xRRGGBBAA`. [Write a host](write-a-host.md) explains what to do with each operation.

To change the chart, queue more commands and run another frame:

```python
chart.send(Commands().update_bars([(t, o, h, l, c, v)]).pointer(2, 400, 200))
frame = chart.frame()
```

`Commands` has a method for the common commands. For any other, pass the tag and payload of the [protocol reference](../../reference/protocol.md): `Commands().raw(0x0007)` is Fit.

## Run a backtest

```python
from nxaitick import SimConfig, Simulator, read_csv_bars

with Simulator() as sim:
    report = sim.backtest(read_csv_bars("btcusdt-1h.csv"), "sma-cross", {"fast": 10, "slow": 30, "qty": "0.5"},
                          SimConfig(balance="100000", maker_fee="0.0002", spread="0.01"), close_at_end=True)
```

`report` is the canonical report JSON, the bytes `nxt backtest --json` writes for the same inputs. Prices are fixed-point decimals with 8 places in the simulator, so `read_csv_bars` reads the CSV text exactly.

## Check the binding

```sh
cd bindings/python
python3 -m nxaitick.conformance
```

It prints `15 cases passed, 0 skipped`. With `--features replay` it skips the case that needs the pattern detector, for a core built without it.
