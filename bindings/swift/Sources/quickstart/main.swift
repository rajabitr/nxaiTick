import NxaiTick

let bars = (0..<120).map { i in
    Bar(time: 1_767_225_600_000 + Int64(i) * 60_000, open: 100 + Double(i), high: 101 + Double(i), low: 99 + Double(i), close: 100.5 + Double(i), volume: 10)
}
let chart = try Engine()
chart.send(Commands().resize(width: 800, height: 400).setSymbol("DEMO").setBars(bars, intervalMs: 60_000).addIndicator(id: 1, kind: 14, params: [14]))
let frame = try chart.frame()  // renders, answers MeasureText, renders again
for op in try frame.ops() {
    if case let .text(_, _, _, _, x, y, _, text) = op { print("text at \(x), \(y): \(text)") }
}
