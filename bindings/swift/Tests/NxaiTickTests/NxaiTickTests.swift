import Foundation
import XCTest
@testable import NxaiTick
import NxaiTickCG

private let repo = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
private let t0: Int64 = 1767225600000, t1: Int64 = 1767229200000
private let csv = repo.appendingPathComponent("crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv").path

private func vectors() throws -> [String: [UInt8]] {
    let data = try Data(contentsOf: repo.appendingPathComponent("bindings/testdata/protocol-examples.json"))
    let json = try JSONSerialization.jsonObject(with: data) as! [String: Any]
    return (json["vectors"] as! [String: String]).mapValues { hex in
        stride(from: 0, to: hex.count, by: 2).map {
            let i = hex.index(hex.startIndex, offsetBy: $0)
            return UInt8(hex[i..<hex.index(i, offsetBy: 2)], radix: 16)!
        }
    }
}

final class NxaiTickTests: XCTestCase {
    func testHeadersAreTheRepositorys() throws {
        for name in ["nxaitick.h", "nxaitick_sim.h"] {
            let ours = try Data(contentsOf: repo.appendingPathComponent("bindings/swift/Sources/CNxaiTick/\(name)"))
            let theirs = try Data(contentsOf: repo.appendingPathComponent("include/\(name)"))
            XCTAssertEqual(ours, theirs, "\(name) differs from include/\(name): copy it again")
        }
    }

    func testBuildersWriteTheExamples() throws {
        let v = try vectors()
        let c = Commands()
        let cases: [String: Commands] = [
            "SetBars": c.setBars([Bar(time: t0, open: 100, high: 110.5, low: 99.5, close: 105.25, volume: 1200),
                                  Bar(time: t0 + 60000, open: 105.25, high: 106, low: 104, close: 104.5, volume: 800)], intervalMs: 60000, pricePrecision: 2),
            "UpdateBars": c.updateBars([Bar(time: t0 + 60000, open: 105.25, high: 106, low: 104, close: 104.75, volume: 950)]),
            "Tick": c.tick(timeMs: 1767225665250, price: 104.8, size: 0.25),
            "SetSymbol": c.setSymbol("BTCUSDT", description: "Bitcoin / TetherUS", pricePrecision: 2),
            "SetChartType": c.setChartType(9),
            "SetChartType_2": c.setChartType(10, mode: 0, value: 0.5, count: 0, flags: 1),
            "AddIndicator": c.addIndicator(id: 7, kind: 14, params: [14]),
            "AddDrawing": c.addDrawing(id: 7, tool: 10, anchors: [Anchor(t0, 100), Anchor(t1, 110.5)], props: Props().color(Props.lineColor, 0x3B82_F6FF)),
            "SetSignals": c.setSignals([Signal(id: 1, type: "breakout", direction: 1, points: [Anchor(t0, 100), Anchor(t1, 102)],
                                               entry: 101.5, stop: 99, targets: [105], label: "B1")]),
            "SetSignalMap": c.setSignalMap(type: "breakout", templates: [Template(tool: 10, anchors: [(0, 0, 0), (1, 1, 0)], props: Props().color(Props.lineColor, 0xF59E_0BFF))]),
            "TextMetrics": c.textMetrics(font: 0, size: 11, width: 52.5, text: "46925.65"),
            "Invalidate": c.invalidate(textMetricsChanged: true),
            "Resize": c.resize(width: 800, height: 400, dpr: 2),
            "QueryValues": c.queryValues(requestID: 4, sourceID: 2, fromIndex: 100, count: 50),
            "ReplayStart": c.replayStart(atMs: t0, subIntervalMs: 60000),
            "ReplayStep": c.replayStep(-1),
            "ReplayPlay": c.replayPlay(speed: 10),
            "Advance": c.advance(elapsedMs: 16.5),
        ]
        for (name, built) in cases { XCTAssertEqual(built.bytes, v[name], name) }
    }

    func testReadersReadTheExamples() throws {
        let v = try vectors()
        func op(_ n: String) throws -> DrawOp { try decodeDrawOp(try messages(v[n]!)[0]) }
        func ev(_ n: String) throws -> Event { try decodeEvents(v[n]!)[0] }
        XCTAssertEqual(try op("RectBatch"), .rectBatch(rgba: 0x1122_3344, rects: [Rect(x: 1, y: 2, width: 3, height: 4)]))
        XCTAssertEqual(try op("Lines"), .lines(rgba: 0x3341_55FF, width: 1, dash: 1, segments: [[0, 10.5, 740, 10.5]]))
        XCTAssertEqual(try op("Text"), .text(rgba: 0xE2E8_F0FF, font: 0, align: 2, baseline: 1, x: 792, y: 123.5, size: 11, text: "09:30"))
        XCTAssertEqual(try op("Polyline"), .polyline(rgba: 0xF59E_0BFF, width: 1.5, dash: 2, points: [Point(x: 0, y: 10), Point(x: 5, y: 12.5)]))
        XCTAssertEqual(try op("Polygon"), .polygon(rgba: 0x3B82_F633, points: [Point(x: 0, y: 0), Point(x: 5, y: 0), Point(x: 5, y: 5)]))
        XCTAssertEqual(try op("Path"), .path(fill: 0x3B82_F633, stroke: 0x3B82_F6FF, width: 1.5, dash: 1, verbs: [0, 2, 4],
                                             points: [Point(x: 0, y: 0), Point(x: 5, y: 10), Point(x: 10, y: 0)]))
        XCTAssertEqual(try ev("MeasureText"), .measureText(font: 0, size: 11, text: "46925.65"))
        XCTAssertEqual(try ev("AlertFired"), .alertFired(alertID: 3, drawingID: 9, timeMs: t1, price: 105.5, linePrice: 105.25, direction: 1, replayed: false, label: ""))
        XCTAssertEqual(try ev("ReplayState"), .replayState(mode: 1, flags: 1, cursorMs: t0, speed: 10, index: 499))
        XCTAssertEqual(try ev("Crosshair"), .crosshair(timeMs: t0 + 60000, index: 1, pane: 0))
        XCTAssertEqual(try ev("RangeChanged"), .rangeChanged(fromMs: t0, toMs: 1767231540000, firstIndex: 0, lastIndex: 99))
        XCTAssertEqual(try ev("SourceError"), .sourceError(id: 7, code: 4, message: "length out of range"))
        XCTAssertEqual(try ev("NeedSubBars"), .needSubBars(fromMs: t0, toMs: t1, intervalMs: 60000))
        XCTAssertEqual(try ev("DrawingRemoved"), .drawingRemoved(id: 7))
        guard case let .values(r, s, f, plots) = try ev("Values") else { return XCTFail("Values") }
        XCTAssertEqual([r, s], [4, 2]); XCTAssertEqual(f, 100)
        XCTAssertEqual(plots[0], [101.5, 102.25]); XCTAssertEqual(plots[1][0], 99); XCTAssertTrue(plots[1][1].isNaN)
        XCTAssertThrowsError(try messages(Array(v["Lines"]!.dropLast())))
    }

    func testConformanceSuite() throws {
        let report = try runSuite(folder: repo.appendingPathComponent("conformance"))
        XCTAssertEqual(report.passed.count, 16)
    }

    func testFrameLoopAndPainter() throws {
        let bars = (0..<200).map { i in
            Bar(time: t0 + Int64(i) * 3_600_000, open: 100 + Double(i), high: 101 + Double(i), low: 99 + Double(i), close: 100.5 + Double(i), volume: 10)
        }
        let engine = try Engine()
        engine.send(Commands().resize(width: 800, height: 400, dpr: 2).setSymbol("TEST", pricePrecision: 2)
            .setBars(bars, intervalMs: 3_600_000).addIndicator(id: 1, kind: 14, params: [14]).queryValues(requestID: 9, sourceID: 0, fromIndex: 195, count: 5))
        let frame = try engine.frame()
        XCTAssertEqual(frame.renders, 2)
        XCTAssertTrue(try frame.ops().contains { if case let .text(_, _, _, _, _, _, _, t) = $0 { return t == "TEST · 1h" }; return false })
        for case let .values(_, _, _, plots) in frame.events { XCTAssertEqual(plots[3], [295.5, 296.5, 297.5, 298.5, 299.5]) }
        let again = try engine.frame()
        XCTAssertEqual(again.renders, 1)
        XCTAssertEqual(try again.ops(), [.layer(layer: 0, repaint: false), .layer(layer: 1, repaint: false), .layer(layer: 2, repaint: false)])
        XCTAssertEqual(engine.submit(tag: 0x00FE), .unknownTag)
        // A refused buffer is dropped whole; the next frame repaints and measures again.
        engine.send(Commands().invalidate(textMetricsChanged: true).raw(0x00FE))
        XCTAssertThrowsError(try engine.frame())
        XCTAssertEqual(metricsChanged(Commands().invalidate(textMetricsChanged: true).bytes), 1)
        XCTAssertEqual(try engine.frame().renders, 2)

        // The painter fills the background of layer 0 everywhere.
        let painter = CGPainter(width: 800, height: 400, dpr: 2)
        try painter.paint(frame.display)
        let image = painter.image()
        XCTAssertEqual([image.width, image.height], [1600, 800])
        XCTAssertGreaterThan(painter.measure(font: 0, size: 11, text: "0"), 0)
    }

    func testBacktestIsByteIdentical() throws {
        var config = SimConfig()
        config.balance = "100000"; config.makerFee = "0.0002"; config.spread = "0.01"
        config.slippage = "atr:0.05:14"; config.tickSize = "0.01"; config.qtyStep = "0.00001"
        let sim = try Simulator()
        let report = try sim.backtest(bars: try readCSVBars(path: csv), strategy: "sma-cross",
                                      params: [("fast", "10"), ("slow", "30"), ("qty", "0.5")], config: config, closeAtEnd: true)
        var want: Data, source: String
        if let nxt = ProcessInfo.processInfo.environment["NXT_BIN"] {
            let out = FileManager.default.temporaryDirectory.appendingPathComponent("nxaitick-swift-\(getpid()).json")
            let p = Process()
            p.executableURL = URL(fileURLWithPath: nxt)
            p.arguments = ["backtest", "--bars", csv, "--strategy", "sma-cross", "--param", "fast=10", "--param", "slow=30", "--param", "qty=0.5",
                           "--balance", "100000", "--fee", "0.0004", "--maker-fee", "0.0002", "--spread", "0.01", "--slippage", "atr:0.05:14",
                           "--tick-size", "0.01", "--qty-step", "0.00001", "--close-at-end", "--json", out.path]
            p.standardOutput = FileHandle.nullDevice
            try p.run(); p.waitUntilExit()
            want = try Data(contentsOf: out); source = "nxt backtest --json"
            try? FileManager.default.removeItem(at: out)
        } else {
            want = try Data(contentsOf: repo.appendingPathComponent("packages/tick/test/fixtures/backtest-btcusdt-1h-sma-cross.json"))
            source = "the committed report (set NXT_BIN to compare with the command)"
        }
        XCTAssertEqual(Data(report.utf8), want, "compared with \(source)")
        print("backtest report byte-identical to \(source): \(want.count) bytes")
    }

    func testFixed() throws {
        XCTAssertEqual(try fixed("75943.12000000"), 7594312000000)
        XCTAssertEqual(try fixed("-0.00000001"), -1)
        XCTAssertEqual(try fixed("0.5"), 50000000)
        XCTAssertThrowsError(try fixed("1.123456789"))
    }
}
