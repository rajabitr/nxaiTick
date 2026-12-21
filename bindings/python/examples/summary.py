"""Prints a summary of one chart frame and of one backtest, both on the BTCUSDT sample.

    PYTHONPATH=. NXAITICK_LIB_DIR=<folder of the libraries> python3 examples/summary.py
"""

import json
from collections import Counter
from pathlib import Path

from nxaitick import Commands, Engine, Props, SimConfig, Simulator, read_csv_bars
from nxaitick import protocol as p
from nxaitick.conformance import fnv1a64

CSV = Path(__file__).resolve().parents[3] / "crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv"

rows = [line.split(",") for line in CSV.read_text().splitlines()[1:]]
bars = [(int(r[0]), *map(float, r[1:6])) for r in rows]

with Engine() as chart:
    cmds = (Commands().resize(1000, 520, 2).set_symbol("BTCUSDT", "Bitcoin / TetherUS", 2)
            .set_bars(bars, 3_600_000, 2)
            .add_indicator(1, 2, [50])  # EMA 50 on the main pane
            .add_indicator(2, 14, [14])  # RSI 14 in a pane of its own
            .add_drawing(10, 13, [(bars[-80][0], 46000.0)], Props().color(Props.LINE_COLOR, 0xF59E0BFF))
            .query_values(1, 0, len(bars) - 3, 3))
    chart.send(cmds)
    frame = chart.frame()
    ops = frame.ops()
    kinds = Counter(type(op).__name__ for op in ops)
    print(f"frame: {len(frame.display)} bytes (fnv1a64 {fnv1a64(frame.display)}), {len(ops)} operations, {frame.renders} renders")
    print("  " + ", ".join(f"{k} {v}" for k, v in sorted(kinds.items())))
    print("  layers repainted:", [op.layer for op in ops if isinstance(op, p.Layer) and op.repaint])
    print("  title:", next(op.text for op in ops if isinstance(op, p.Text) and "·" in op.text))
    events = Counter(type(e).__name__ for e in frame.events)
    print("  events:", ", ".join(f"{k} {v}" for k, v in sorted(events.items())))
    closes = next(e for e in frame.events if isinstance(e, p.Values)).plots[3]
    print("  last closes:", closes)

config = SimConfig(balance="100000", taker_fee="0.0004", maker_fee="0.0002", spread="0.01",
                   slippage="atr:0.05:14", tick_size="0.01", qty_step="0.00001")
with Simulator() as sim:
    report = json.loads(sim.backtest(read_csv_bars(str(CSV)), "sma-cross", {"fast": 10, "slow": 30, "qty": "0.5"},
                                     config, close_at_end=True))
m = report["metrics"]
print(f"backtest: {report['strategy']['name']} {report['strategy']['params']} on {report['data']['bars']} bars")
print(f"  equity {m['initial_balance']} -> {m['final_equity']}, {m['trades']} trades, "
      f"profit factor {m['profit_factor']}, max drawdown {m['max_drawdown']}")
