"""Tests of the Python binding. Run from bindings/python:

    NXAITICK_LIB_DIR=<folder of libnxt_abi> python3 -m unittest discover -s tests -v
"""

import json
import math
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

import nxaitick
from nxaitick import Commands, Engine, NxtError, Props, Signal, SimConfig, Simulator, Template, protocol as p
from nxaitick.conformance import find_suite, run_suite

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
VECTORS = json.loads((REPO / "bindings/testdata/protocol-examples.json").read_text())["vectors"]
CSV = REPO / "crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv"
T0, T1 = 1767225600000, 1767229200000


def hexof(name):
    return bytes.fromhex(VECTORS[name])


class Builders(unittest.TestCase):
    """Every typed builder writes the bytes of the example in protocol.md."""

    def test_commands(self):
        cases = {
            "SetBars": Commands().set_bars([(T0, 100, 110.5, 99.5, 105.25, 1200), (T0 + 60000, 105.25, 106, 104, 104.5, 800)], 60000, 2),
            "UpdateBars": Commands().update_bars([(T0 + 60000, 105.25, 106, 104, 104.75, 950)]),
            "Tick": Commands().tick(1767225665250, 104.8, 0.25),
            "SetSymbol": Commands().set_symbol("BTCUSDT", "Bitcoin / TetherUS", 2, 0),
            "SetChartType": Commands().set_chart_type(9),
            "SetChartType_2": Commands().set_chart_type(10, mode=0, value=0.5, count=0, flags=1),
            "AddIndicator": Commands().add_indicator(7, 14, [14.0]),
            "AddDrawing": Commands().add_drawing(7, 10, [(T0, 100.0), (T1, 110.5)], Props().color(Props.LINE_COLOR, 0x3B82F6FF)),
            "SetSignals": Commands().set_signals([Signal(1, "breakout", [(T0, 100.0), (T1, 102.0)], 1, 101.5, 99.0, [105.0], "B1")]),
            "SetSignalMap": Commands().set_signal_map("breakout", [Template(10, [(0, 0, 0), (1, 1, 0)], Props().color(Props.LINE_COLOR, 0xF59E0BFF).to_bytes())]),
            "TextMetrics": Commands().text_metrics(0, 11.0, 52.5, "46925.65"),
            "Invalidate": Commands().invalidate(True),
            "Resize": Commands().resize(800, 400, 2),
            "QueryValues": Commands().query_values(4, 2, 100, 50),
            "ReplayStart": Commands().replay_start(T0, 60000),
            "ReplayStep": Commands().replay_step(-1),
            "ReplayPlay": Commands().replay_play(10.0),
            "Advance": Commands().advance(16.5),
        }
        for name, built in cases.items():
            with self.subTest(name):
                self.assertEqual(built.to_bytes().hex(), hexof(name).hex())

    def test_columns_equal_rows(self):
        rows = [(T0, 100, 110.5, 99.5, 105.25, 1200), (T0 + 60000, 105.25, 106, 104, 104.5, 800)]
        cols = [list(c) for c in zip(*rows)]
        self.assertEqual(Commands().set_bars_columns(60000, *cols, price_precision=2).to_bytes(), hexof("SetBars"))


class Readers(unittest.TestCase):
    """The readers decode the examples of protocol.md."""

    def one_op(self, name):
        ops = [p.decode_draw_op(m) for m in p.messages(hexof(name))]
        self.assertEqual(len(ops), 1)
        return ops[0]

    def one_event(self, name):
        events = p.decode_events(hexof(name))
        self.assertEqual(len(events), 1)
        return events[0]

    def test_draw_ops(self):
        self.assertEqual(self.one_op("RectBatch"), p.RectBatch(0x11223344, [(1.0, 2.0, 3.0, 4.0)]))
        self.assertEqual(self.one_op("Lines"), p.Lines(0x334155FF, 1.0, 1, [(0.0, 10.5, 740.0, 10.5)]))
        self.assertEqual(self.one_op("Text"), p.Text(0xE2E8F0FF, 0, 2, 1, 792.0, 123.5, 11.0, "09:30"))
        self.assertEqual(self.one_op("Polyline"), p.Polyline(0xF59E0BFF, 1.5, 2, [(0.0, 10.0), (5.0, 12.5)]))
        self.assertEqual(self.one_op("Polygon"), p.Polygon(0x3B82F633, [(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)]))
        self.assertEqual(self.one_op("Path"), p.Path(0x3B82F633, 0x3B82F6FF, 1.5, 1, bytes([0, 2, 4]), [(0.0, 0.0), (5.0, 10.0), (10.0, 0.0)]))

    def test_events(self):
        self.assertEqual(self.one_event("MeasureText"), p.MeasureText(0, 11.0, "46925.65"))
        values = self.one_event("Values")
        self.assertEqual((values.request_id, values.source_id, values.from_index), (4, 2, 100))
        self.assertEqual(values.plots[0], [101.5, 102.25])
        self.assertEqual(values.plots[1][0], 99.0)
        self.assertTrue(math.isnan(values.plots[1][1]))
        self.assertEqual(self.one_event("AlertFired"), p.AlertFired(3, 9, T1, 105.5, 105.25, 1, False, ""))
        self.assertEqual(self.one_event("ReplayState"), p.ReplayState(1, 1, T0, 10.0, 499))
        self.assertEqual(self.one_event("Crosshair"), p.Crosshair(T0 + 60000, 1, 0))
        self.assertEqual(self.one_event("RangeChanged"), p.RangeChanged(T0, 1767231540000, 0, 99))
        self.assertEqual(self.one_event("SourceError"), p.SourceError(7, 4, "length out of range"))
        self.assertEqual(self.one_event("NeedSubBars"), p.NeedSubBars(T0, T1, 60000))
        self.assertEqual(self.one_event("DrawingRemoved"), p.DrawingRemoved(7))

    def test_framing_errors(self):
        with self.assertRaises(p.ProtocolError):
            p.messages(hexof("Lines")[:-1])
        unknown = p.message(0x01FF, b"\1" * 8)
        self.assertIsInstance(p.decode_draw_op(p.messages(unknown)[0]), p.Unknown)


class Core(unittest.TestCase):
    def test_conformance_suite(self):
        report = run_suite(find_suite())
        self.assertEqual(len(report.passed), 16, report)

    def test_frame_loop(self):
        bars = [(T0 + i * 3600000, 100 + i, 101 + i, 99 + i, 100.5 + i, 10) for i in range(200)]
        with Engine() as engine:
            engine.send(Commands().resize(800, 400, 2).set_symbol("TEST", price_precision=2).set_bars(bars, 3600000)
                        .add_indicator(1, 14, [14.0]).query_values(9, 0, 195, 5))
            frame = engine.frame()
            self.assertEqual(frame.renders, 2, "one render to learn the widths, one to lay out with them")
            ops = frame.ops()
            self.assertEqual([o.layer for o in ops if isinstance(o, p.Layer)], [0, 1, 2])
            self.assertTrue(any(isinstance(o, p.Text) and o.text == "TEST · 1h" for o in ops))
            values = [e for e in frame.events if isinstance(e, p.Values)][0]
            self.assertEqual(values.plots[3], [295.5, 296.5, 297.5, 298.5, 299.5])
            # A frame with nothing new keeps every layer.
            again = engine.frame()
            self.assertEqual(again.renders, 1)
            self.assertEqual([(o.layer, o.repaint) for o in again.ops()], [(0, False), (1, False), (2, False)])
            self.assertEqual(engine.submit(0x00FE), p.UNKNOWN_TAG)
            # A refused buffer is dropped whole; the next frame repaints and measures again.
            engine.send(Commands().invalidate(text_metrics_changed=True).raw(0x00FE, b""))
            with self.assertRaises(NxtError):
                engine.frame()
            self.assertEqual(bytes(engine._pending), p.message(0x0009, b"", 1))
            self.assertEqual(engine.frame().renders, 2)


class Backtest(unittest.TestCase):
    ARGS = ["--strategy", "sma-cross", "--param", "fast=10", "--param", "slow=30", "--param", "qty=0.5",
            "--balance", "100000", "--fee", "0.0004", "--maker-fee", "0.0002", "--spread", "0.01",
            "--slippage", "atr:0.05:14", "--tick-size", "0.01", "--qty-step", "0.00001", "--close-at-end"]

    def expected(self):
        """What `nxt backtest --json` writes; the committed copy when the command is not built."""
        nxt = os.environ.get("NXT_BIN") or shutil.which("nxt")
        if not nxt and os.environ.get("NXAITICK_LIB_DIR"):
            nxt = str(Path(os.environ["NXAITICK_LIB_DIR"]) / "nxt")
        if nxt and Path(nxt).is_file():
            with tempfile.TemporaryDirectory() as d:
                out = Path(d) / "out.json"
                subprocess.run([nxt, "backtest", "--bars", str(CSV), *self.ARGS, "--json", str(out)], check=True, capture_output=True)
                return out.read_bytes(), "nxt backtest --json"
        return (REPO / "packages/tick/test/fixtures/backtest-btcusdt-1h-sma-cross.json").read_bytes(), "the committed report"

    def test_report_is_byte_identical(self):
        config = SimConfig(balance="100000", taker_fee="0.0004", maker_fee="0.0002", spread="0.01",
                           slippage="atr:0.05:14", tick_size="0.01", qty_step="0.00001")
        with Simulator() as sim:
            report = sim.backtest(nxaitick.read_csv_bars(str(CSV)), "sma-cross", {"fast": 10, "slow": 30, "qty": "0.5"},
                                  config, close_at_end=True)
        want, source = self.expected()
        self.assertEqual(report.encode(), want, f"compared with {source}")
        self.assertEqual(json.loads(report)["metrics"]["final_equity"], "109669.268006")

    def test_fixed(self):
        self.assertEqual(nxaitick.fixed("75943.12000000"), 7594312000000)
        self.assertEqual(nxaitick.fixed("-0.00000001"), -1)
        self.assertEqual(nxaitick.fixed(0.5), 50000000)
        with self.assertRaises(ValueError):
            nxaitick.fixed("1.123456789")


if __name__ == "__main__":
    unittest.main()
