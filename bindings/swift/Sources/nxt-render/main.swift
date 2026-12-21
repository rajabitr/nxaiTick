// nxt-render [out.png] [bars.csv]: draws a chart of the BTCUSDT sample with Core Graphics into
// a PNG, then runs a backtest on the same bars, and prints a summary of both.

import Foundation
import NxaiTick
import NxaiTickCG

let args = CommandLine.arguments
let out = URL(fileURLWithPath: args.count > 1 ? args[1] : "nxt-render.png")
let csv = args.count > 2 ? args[2] : (findSuite()?.deletingLastPathComponent().path ?? ".") + "/crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv"

do {
    let simBars = try readCSVBars(path: csv)
    let bars = simBars.map {
        Bar(time: $0.time, open: Double($0.open) / 1e8, high: Double($0.high) / 1e8, low: Double($0.low) / 1e8,
            close: Double($0.close) / 1e8, volume: Double($0.volume) / 1e8)
    }
    let painter = CGPainter(width: 1000, height: 520, dpr: 2)
    let chart = try Engine()
    chart.send(Commands()
        .resize(width: 1000, height: 520, dpr: 2)
        .setSymbol("BTCUSDT", description: "Bitcoin / TetherUS", pricePrecision: 2)
        .setBars(bars, intervalMs: 3_600_000, pricePrecision: 2)
        .addIndicator(id: 1, kind: 2, params: [50])   // EMA 50 on the main pane
        .addIndicator(id: 2, kind: 14, params: [14])  // RSI 14 in a pane of its own
        .addDrawing(id: 10, tool: 13, anchors: [Anchor(bars[bars.count - 80].time, 46000)],
                    props: Props().color(Props.lineColor, 0xF59E_0BFF)))
    let frame = try chart.frame(measure: painter.measure)
    try painter.paint(frame.display)
    try painter.writePNG(to: out)
    let ops = try frame.ops()
    print("frame: \(frame.display.count) bytes, \(ops.count) operations, \(frame.renders) renders, painted to \(out.path)")

    let sim = try Simulator()
    var config = SimConfig()
    config.balance = "100000"; config.makerFee = "0.0002"; config.spread = "0.01"
    config.slippage = "atr:0.05:14"; config.tickSize = "0.01"; config.qtyStep = "0.00001"
    let report = try sim.backtest(bars: simBars, strategy: "sma-cross", params: [("fast", "10"), ("slow", "30"), ("qty", "0.5")],
                                  config: config, closeAtEnd: true)
    let json = try JSONSerialization.jsonObject(with: Data(report.utf8)) as! [String: Any]
    let m = json["metrics"] as! [String: Any]
    print("backtest: \(report.utf8.count) bytes of report, equity \(m["initial_balance"]!) -> \(m["final_equity"]!), \(m["trades"]!) trades")
} catch {
    FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
    exit(1)
}
