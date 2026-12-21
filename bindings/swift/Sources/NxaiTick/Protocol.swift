// The byte formats of docs/reference/protocol.md: a command builder and readers for the display
// list and the events. Little-endian, 8-byte headers, payloads padded to multiples of 8.

import Foundation

public let protocolVersion: UInt32 = 0
/// 0xFFFFFFFF: "the core chooses" for a pane or a price precision.
public let noID: UInt32 = 0xFFFF_FFFF

/// A status code of nxt_input_submit, nxt_render and the simulator's calls.
public struct Status: RawRepresentable, Equatable, CustomStringConvertible, Sendable {
    public let rawValue: UInt32
    public init(rawValue: UInt32) { self.rawValue = rawValue }
    public static let ok = Status(rawValue: 0)
    public static let truncated = Status(rawValue: 1)
    public static let unknownTag = Status(rawValue: 2)
    public static let badPayload = Status(rawValue: 3)
    public static let badEngine = Status(rawValue: 4)
    public static let tooLarge = Status(rawValue: 5)
    public var description: String {
        let names = ["Ok", "Truncated", "UnknownTag", "BadPayload", "BadEngine", "TooLarge"]
        return rawValue < names.count ? names[Int(rawValue)] : "Status(\(rawValue))"
    }
}

@inline(__always) func pad8(_ n: Int) -> Int { (n + 7) / 8 * 8 }

/// A little-endian writer.
struct Writer {
    var bytes: [UInt8] = []
    mutating func u16(_ v: UInt16) { withUnsafeBytes(of: v.littleEndian) { bytes += $0 } }
    mutating func u32(_ v: UInt32) { withUnsafeBytes(of: v.littleEndian) { bytes += $0 } }
    mutating func i32(_ v: Int32) { u32(UInt32(bitPattern: v)) }
    mutating func i64(_ v: Int64) { withUnsafeBytes(of: v.littleEndian) { bytes += $0 } }
    mutating func u64(_ v: UInt64) { withUnsafeBytes(of: v.littleEndian) { bytes += $0 } }
    mutating func f32(_ v: Float) { u32(v.bitPattern) }
    mutating func f64(_ v: Double) { u64(v.bitPattern) }
    mutating func str(_ s: String) { bytes += Array(s.utf8); pad() }
    mutating func pad() { while bytes.count % 8 != 0 { bytes.append(0) } }
}

/// One message: the header and the payload, padded to a multiple of 8.
public func message(tag: UInt16, flags: UInt16 = 0, payload: [UInt8] = []) -> [UInt8] {
    var w = Writer()
    let n = pad8(payload.count)
    w.u16(tag)
    w.u16(flags)
    w.u32(UInt32(n))
    w.bytes += payload
    w.pad()
    return w.bytes
}

/// A bar of the chart: time in milliseconds since 1970 (UTC), prices and volume.
public struct Bar: Equatable, Sendable {
    public var time: Int64, open: Double, high: Double, low: Double, close: Double, volume: Double
    public init(time: Int64, open: Double, high: Double, low: Double, close: Double, volume: Double) {
        self.time = time; self.open = open; self.high = high; self.low = low; self.close = close; self.volume = volume
    }
}

/// A point of a drawing or a signal.
public struct Anchor: Equatable, Sendable {
    public var time: Int64, price: Double
    public init(_ time: Int64, _ price: Double) { self.time = time; self.price = price }
}

extension Writer {
    mutating func bars(_ bars: [Bar]) {
        for b in bars { i64(b.time); f64(b.open); f64(b.high); f64(b.low); f64(b.close); f64(b.volume) }
    }
}

/// A property list (protocol.md, "Property lists"): colors, numbers, integers, booleans, text.
public struct Props: Sendable {
    public static let lineColor: UInt32 = 1, lineWidth: UInt32 = 2, lineDash: UInt32 = 3, fillColor: UInt32 = 4
    public static let textColor: UInt32 = 5, fontSize: UInt32 = 6, text: UInt32 = 11, backgroundColor: UInt32 = 13

    var entries = Writer(), blocks = Writer()
    var count: UInt32 = 0, blockCount: UInt32 = 0
    public init() {}

    public func color(_ key: UInt32, _ rgba: UInt32) -> Props { var p = self; p.entry(key, 1); p.entries.u32(rgba); p.entries.u32(0); return p }
    public func number(_ key: UInt32, _ v: Double) -> Props { var p = self; p.entry(key, 2); p.entries.f64(v); return p }
    public func integer(_ key: UInt32, _ v: Int64) -> Props { var p = self; p.entry(key, 3); p.entries.i64(v); return p }
    public func bool(_ key: UInt32, _ v: Bool) -> Props { var p = self; p.entry(key, 4); p.entries.u32(v ? 1 : 0); p.entries.u32(0); return p }
    public func text(_ key: UInt32, _ s: String) -> Props {
        var p = self
        p.entry(key, 5); p.entries.u32(p.blockCount); p.entries.u32(0)
        p.blocks.u32(5); p.blocks.u32(UInt32(s.utf8.count)); p.blocks.str(s)
        p.blockCount += 1
        return p
    }
    mutating func entry(_ key: UInt32, _ kind: UInt32) { entries.u32(key); entries.u32(kind); count += 1 }

    public var bytes: [UInt8] {
        var w = Writer()
        w.u32(count); w.u32(blockCount)
        return w.bytes + entries.bytes + blocks.bytes
    }
}

/// One signal of SetSignals.
public struct Signal: Sendable {
    public var id: UInt32, type: String, direction: UInt32, points: [Anchor]
    public var entry: Double?, stop: Double?, targets: [Double], label: String
    public init(id: UInt32, type: String, direction: UInt32 = 0, points: [Anchor] = [], entry: Double? = nil,
                stop: Double? = nil, targets: [Double] = [], label: String = "") {
        self.id = id; self.type = type; self.direction = direction; self.points = points
        self.entry = entry; self.stop = stop; self.targets = targets; self.label = label
    }
}

/// One template of SetSignalMap. Each anchor is (time_point, price_source, offset).
public struct Template: Sendable {
    public var tool: UInt32, anchors: [(UInt32, UInt32, Int32)], flags: UInt32, direction: UInt32, props: Props
    public init(tool: UInt32, anchors: [(UInt32, UInt32, Int32)], flags: UInt32 = 0, direction: UInt32 = 0, props: Props = Props()) {
        self.tool = tool; self.anchors = anchors; self.flags = flags; self.direction = direction; self.props = props
    }
}

/// A command buffer. Each method appends one command and returns the builder.
public struct Commands: Sendable {
    public private(set) var bytes: [UInt8] = []
    public init() {}

    /// Any command by its tag: the generic form of every method below.
    public func raw(_ tag: UInt16, flags: UInt16 = 0, _ payload: [UInt8] = []) -> Commands {
        var c = self
        c.bytes += message(tag: tag, flags: flags, payload: payload)
        return c
    }

    func put(_ tag: UInt16, _ f: (inout Writer) -> Void) -> Commands {
        var w = Writer()
        f(&w)
        return raw(tag, w.bytes)
    }

    public func resize(width: Float, height: Float, dpr: Float = 1) -> Commands {
        put(0x0001) { $0.f32(width); $0.f32(height); $0.f32(dpr); $0.u32(0) }
    }
    public func setBars(_ bars: [Bar], intervalMs: Int64, pricePrecision: UInt32 = noID) -> Commands {
        put(0x0002) { $0.u32(UInt32(bars.count)); $0.u32(pricePrecision); $0.i64(intervalMs); $0.bars(bars) }
    }
    public func updateBars(_ bars: [Bar]) -> Commands {
        put(0x0003) { $0.u32(UInt32(bars.count)); $0.u32(0); $0.bars(bars) }
    }
    public func prependBars(_ bars: [Bar], noMore: Bool = false) -> Commands {
        put(0x000A) { $0.u32(UInt32(bars.count)); $0.u32(noMore ? 1 : 0); $0.bars(bars) }
    }
    /// kind: 1 down, 2 move, 3 up, 4 cancel, 5 leave, 6 double click.
    public func pointer(kind: UInt32, x: Float, y: Float, buttons: UInt32 = 0, modifiers: UInt32 = 0,
                        pointerID: UInt32 = 1, pointerType: UInt32 = 0) -> Commands {
        put(0x0004) { $0.u32(kind); $0.u32(pointerID); $0.f32(x); $0.f32(y); $0.u32(buttons); $0.u32(modifiers); $0.u32(pointerType); $0.u32(0) }
    }
    public func wheel(x: Float, y: Float, dx: Float, dy: Float, modifiers: UInt32 = 0) -> Commands {
        put(0x0005) { $0.f32(x); $0.f32(y); $0.f32(dx); $0.f32(dy); $0.u32(modifiers); $0.u32(0) }
    }
    public func setTheme(_ theme: UInt32) -> Commands { put(0x0006) { $0.u32(theme); $0.u32(0) } }
    public func fit() -> Commands { raw(0x0007) }
    public func textMetrics(font: UInt32, size: Float, width: Float, text: String) -> Commands {
        put(0x0008) { $0.u32(font); $0.f32(size); $0.f32(width); $0.u32(UInt32(text.utf8.count)); $0.str(text) }
    }
    public func invalidate(textMetricsChanged: Bool = false) -> Commands { raw(0x0009, flags: textMetricsChanged ? 1 : 0) }
    public func tick(timeMs: Int64, price: Double, size: Double) -> Commands {
        put(0x000B) { $0.i64(timeMs); $0.f64(price); $0.f64(size) }
    }
    public func setInterval(unit: UInt32, count: UInt32) -> Commands { put(0x000C) { $0.u32(unit); $0.u32(count) } }
    public func setSymbol(_ name: String, description: String = "", pricePrecision: UInt32 = noID, sessionStartSeconds: UInt32 = 0) -> Commands {
        put(0x000F) {
            $0.u32(pricePrecision); $0.u32(sessionStartSeconds); $0.u32(UInt32(name.utf8.count)); $0.u32(UInt32(description.utf8.count))
            $0.str(name); $0.str(description)
        }
    }
    /// Types 0 to 9.
    public func setChartType(_ type: UInt32) -> Commands { put(0x0010) { $0.u32(type); $0.u32(0) } }
    /// Types 10 to 13: Renko, Kagi, Line Break, Point & Figure.
    public func setChartType(_ type: UInt32, mode: UInt32, value: Double, count: UInt32, flags: UInt32 = 0) -> Commands {
        put(0x0010) { $0.u32(type); $0.u32(mode); $0.f64(value); $0.u32(count); $0.u32(flags) }
    }
    public func addIndicator(id: UInt32, kind: UInt32, params: [Double] = [], pane: UInt32 = noID, side: UInt32 = 0) -> Commands {
        put(0x0015) {
            $0.u32(id); $0.u32(kind); $0.u32(pane); $0.u32(side); $0.u32(UInt32(params.count)); $0.u32(0)
            for p in params { $0.f64(p) }
        }
    }
    public func setIndicatorParams(id: UInt32, params: [Double]) -> Commands {
        put(0x0016) { $0.u32(id); $0.u32(UInt32(params.count)); for p in params { $0.f64(p) } }
    }
    public func removeSource(id: UInt32) -> Commands { put(0x0017) { $0.u32(id); $0.u32(0) } }
    public func setStyle(key: UInt32, rgba: UInt32) -> Commands { put(0x001C) { $0.u32(key); $0.u32(rgba) } }
    public func queryValues(requestID: UInt32, sourceID: UInt32, fromIndex: Int32, count: UInt32) -> Commands {
        put(0x001D) { $0.u32(requestID); $0.u32(sourceID); $0.i32(fromIndex); $0.u32(count) }
    }
    public func setTool(_ tool: UInt32, stayArmed: Bool = false) -> Commands { put(0x0020) { $0.u32(tool); $0.u32(stayArmed ? 1 : 0) } }
    public func addDrawing(id: UInt32, tool: UInt32, anchors: [Anchor], props: Props = Props(), pane: UInt32 = 0,
                           flags: UInt32 = 0, z: Int32 = 0) -> Commands {
        put(0x0021) {
            $0.u32(id); $0.u32(tool); $0.u32(pane); $0.u32(flags); $0.i32(z); $0.u32(UInt32(anchors.count))
            for a in anchors { $0.i64(a.time); $0.f64(a.price) }
            $0.bytes += props.bytes
        }
    }
    public func removeDrawing(id: UInt32) -> Commands { put(0x0023) { $0.u32(id); $0.u32(0) } }
    public func setSignalMap(type: String, templates: [Template]) -> Commands {
        put(0x0030) {
            $0.u32(UInt32(type.utf8.count)); $0.u32(UInt32(templates.count)); $0.str(type)
            for t in templates {
                let props = t.props.bytes
                $0.u32(t.tool); $0.u32(UInt32(t.anchors.count)); $0.u32(t.flags); $0.u32(t.direction); $0.u32(UInt32(props.count)); $0.u32(0)
                for a in t.anchors { $0.u32(a.0); $0.u32(a.1); $0.i32(a.2); $0.u32(0) }
                $0.bytes += props
            }
        }
    }
    public func setSignals(_ signals: [Signal], merge: Bool = false) -> Commands {
        put(0x0031) {
            $0.u32(merge ? 1 : 0); $0.u32(UInt32(signals.count))
            for s in signals {
                let flags: UInt32 = (s.entry != nil ? 1 : 0) | (s.stop != nil ? 2 : 0)
                $0.u32(s.id); $0.u32(s.direction); $0.u32(UInt32(s.points.count)); $0.u32(UInt32(s.targets.count))
                $0.u32(flags); $0.u32(UInt32(s.type.utf8.count)); $0.u32(UInt32(s.label.utf8.count)); $0.u32(0)
                $0.f64(s.entry ?? 0); $0.f64(s.stop ?? 0)
                for p in s.points { $0.i64(p.time); $0.f64(p.price) }
                for t in s.targets { $0.f64(t) }
                $0.str(s.type); $0.str(s.label)
            }
        }
    }
    public func clearSignals() -> Commands { put(0x0032) { $0.u32(0); $0.u32(0); $0.u32(0); $0.u32(0) } }
    public func replayStart(atMs: Int64, subIntervalMs: Int64 = 0) -> Commands { put(0x0040) { $0.i64(atMs); $0.i64(subIntervalMs) } }
    public func replayStop() -> Commands { raw(0x0041) }
    public func replayPlay(speed: Double) -> Commands { put(0x0042) { $0.f64(speed) } }
    public func replayPause() -> Commands { raw(0x0043) }
    public func replayStep(_ steps: Int32) -> Commands { put(0x0044) { $0.i32(steps); $0.u32(0) } }
    public func replaySeek(atMs: Int64) -> Commands { put(0x0045) { $0.i64(atMs) } }
    public func advance(elapsedMs: Double) -> Commands { put(0x0046) { $0.f64(elapsedMs) } }
    public func setSubBars(_ bars: [Bar], intervalMs: Int64) -> Commands {
        put(0x0047) { $0.u32(UInt32(bars.count)); $0.u32(0); $0.i64(intervalMs); $0.bars(bars) }
    }
    public func replayPick(_ on: Bool) -> Commands { put(0x0048) { $0.u32(on ? 1 : 0); $0.u32(0) } }
}

// MARK: - Reading

public struct ProtocolError: Error, CustomStringConvertible {
    public let description: String
    init(_ d: String) { description = "nxaitick: protocol error: \(d)" }
}

/// One message of a display list or an events buffer.
public struct Msg {
    public let tag: UInt16
    public let payload: ArraySlice<UInt8>
}

/// Splits a buffer into messages, checking the framing.
public func messages(_ b: [UInt8]) throws -> [Msg] {
    var out: [Msg] = []
    var at = 0
    while at < b.count {
        guard at + 8 <= b.count else { throw ProtocolError("offset \(at): the header runs past the end") }
        let r = Reader(b[at..<(at + 8)])
        let n = Int(r.u32(4))
        guard n % 8 == 0 else { throw ProtocolError("offset \(at): payload_len \(n) is not a multiple of 8") }
        guard at + 8 + n <= b.count else { throw ProtocolError("offset \(at): the payload runs past the end") }
        out.append(Msg(tag: r.u16(0), payload: b[(at + 8)..<(at + 8 + n)]))
        at += 8 + n
    }
    return out
}

struct Reader {
    let p: ArraySlice<UInt8>
    init(_ p: ArraySlice<UInt8>) { self.p = p }
    var count: Int { p.count }
    func byte(_ at: Int) -> UInt8 { p[p.startIndex + at] }
    func u16(_ at: Int) -> UInt16 { UInt16(byte(at)) | UInt16(byte(at + 1)) << 8 }
    func u32(_ at: Int) -> UInt32 { (0..<4).reduce(0) { $0 | UInt32(byte(at + $1)) << (8 * $1) } }
    func u64(_ at: Int) -> UInt64 { (0..<8).reduce(0) { $0 | UInt64(byte(at + $1)) << (8 * $1) } }
    func i32(_ at: Int) -> Int32 { Int32(bitPattern: u32(at)) }
    func i64(_ at: Int) -> Int64 { Int64(bitPattern: u64(at)) }
    func f32(_ at: Int) -> Float { Float(bitPattern: u32(at)) }
    func f64(_ at: Int) -> Double { Double(bitPattern: u64(at)) }
    func str(_ at: Int, _ n: UInt32) throws -> String {
        guard at + pad8(Int(n)) == count,
              let s = String(bytes: p[(p.startIndex + at)..<(p.startIndex + at + Int(n))], encoding: .utf8)
        else { throw ProtocolError("a string with the wrong length or not UTF-8") }
        return s
    }
    func points(_ at: Int, _ n: UInt32) -> [Point] { (0..<Int(n)).map { Point(x: f32(at + 8 * $0), y: f32(at + 8 * $0 + 4)) } }
}

public struct Point: Equatable, Sendable { public var x: Float, y: Float }
public struct Rect: Equatable, Sendable { public var x: Float, y: Float, width: Float, height: Float }

/// One draw operation.
public enum DrawOp: Equatable {
    case layer(layer: UInt32, repaint: Bool)
    case rectBatch(rgba: UInt32, rects: [Rect])
    /// dash: 0 solid, 1 dashed, 2 dotted. Each segment is x1, y1, x2, y2.
    case lines(rgba: UInt32, width: Float, dash: UInt32, segments: [[Float]])
    /// align: 0 left, 1 center, 2 right. baseline: 0 alphabetic, 1 middle, 2 top, 3 bottom.
    case text(rgba: UInt32, font: UInt8, align: UInt8, baseline: UInt8, x: Float, y: Float, size: Float, text: String)
    case clipSet(Rect)
    case clipClear
    case polyline(rgba: UInt32, width: Float, dash: UInt32, points: [Point])
    case polygon(rgba: UInt32, points: [Point])
    /// verbs: 0 M, 1 L, 2 Q, 3 C, 4 Z.
    case path(fill: UInt32, stroke: UInt32, width: Float, dash: UInt32, verbs: [UInt8], points: [Point])
    case unknown(tag: UInt16, payload: [UInt8])
}

private let verbPoints = [1, 1, 2, 3, 0]

public func decodeDrawOp(_ m: Msg) throws -> DrawOp {
    let r = Reader(m.payload), n = r.count
    func need(_ ok: Bool, _ what: String) throws { if !ok { throw ProtocolError(what) } }
    switch m.tag {
    case 0x0103:
        try need(n == 8 && r.u32(0) < 3 && r.u32(4) & ~1 == 0, "Layer")
        return .layer(layer: r.u32(0), repaint: r.u32(4) & 1 == 1)
    case 0x0101:
        try need(n >= 8 && n == 8 + 16 * Int(r.u32(4)), "RectBatch: count")
        return .rectBatch(rgba: r.u32(0), rects: (0..<Int(r.u32(4))).map {
            let a = 8 + 16 * $0
            return Rect(x: r.f32(a), y: r.f32(a + 4), width: r.f32(a + 8), height: r.f32(a + 12))
        })
    case 0x0102:
        try need(n >= 16 && n == 16 + 16 * Int(r.u32(4)) && r.u32(12) <= 2, "Lines: count or dash")
        return .lines(rgba: r.u32(0), width: r.f32(8), dash: r.u32(12), segments: (0..<Int(r.u32(4))).map {
            let a = 16 + 16 * $0
            return [r.f32(a), r.f32(a + 4), r.f32(a + 8), r.f32(a + 12)]
        })
    case 0x0104:
        try need(n >= 24 && r.byte(5) <= 2 && r.byte(6) <= 3 && r.byte(7) == 0, "Text")
        return .text(rgba: r.u32(0), font: r.byte(4), align: r.byte(5), baseline: r.byte(6), x: r.f32(8), y: r.f32(12),
                     size: r.f32(16), text: try r.str(24, r.u32(20)))
    case 0x0105:
        try need(n == 16, "ClipSet")
        return .clipSet(Rect(x: r.f32(0), y: r.f32(4), width: r.f32(8), height: r.f32(12)))
    case 0x0106:
        try need(n == 0, "ClipClear")
        return .clipClear
    case 0x0107:
        try need(n >= 16 && n == 16 + 8 * Int(r.u32(4)) && r.u32(12) <= 2, "Polyline: count or dash")
        return .polyline(rgba: r.u32(0), width: r.f32(8), dash: r.u32(12), points: r.points(16, r.u32(4)))
    case 0x0108:
        try need(n >= 8 && n == 8 + 8 * Int(r.u32(4)), "Polygon: count")
        return .polygon(rgba: r.u32(0), points: r.points(8, r.u32(4)))
    case 0x0109:
        try need(n >= 24, "Path")
        let nv = Int(r.u32(16)), np = Int(r.u32(20))
        try need(nv <= 65536 && r.u32(12) <= 2 && n == 24 + pad8(nv) + 8 * np, "Path: counts")
        let verbs = (0..<nv).map { r.byte(24 + $0) }
        try need(verbs.allSatisfy { $0 <= 4 } && (verbs.first ?? 0) == 0, "Path: verbs")
        try need(verbs.reduce(0) { $0 + verbPoints[Int($1)] } == np, "Path: point count")
        return .path(fill: r.u32(0), stroke: r.u32(4), width: r.f32(8), dash: r.u32(12), verbs: verbs, points: r.points(24 + pad8(nv), UInt32(np)))
    default:
        return .unknown(tag: m.tag, payload: Array(m.payload))
    }
}

/// Reads a frame and checks the rules of "Frames and layers".
public func decodeDisplayList(_ b: [UInt8]) throws -> [DrawOp] {
    var ops: [DrawOp] = [], layers: [UInt32] = [], kept = false
    for m in try messages(b) {
        let op = try decodeDrawOp(m)
        switch op {
        case let .layer(layer, repaint): layers.append(layer); kept = !repaint
        case .unknown: break
        default: if layers.isEmpty || kept { throw ProtocolError("an operation before the first Layer or after a kept layer") }
        }
        ops.append(op)
    }
    if !b.isEmpty && layers != [0, 1, 2] { throw ProtocolError("a frame names every layer once, in order") }
    return ops
}

/// One event of the core.
public enum Event: Equatable {
    case measureText(font: UInt32, size: Float, text: String)
    case cursor(UInt32)
    case needHistory(beforeMs: Int64, count: UInt32)
    case rangeChanged(fromMs: Int64, toMs: Int64, firstIndex: Int32, lastIndex: Int32)
    case sourceError(id: UInt32, code: UInt32, message: String)
    case crosshair(timeMs: Int64, index: Int32, pane: UInt32)
    /// plots[p][i] is plot p at bar fromIndex + i.
    case values(requestID: UInt32, sourceID: UInt32, fromIndex: Int32, plots: [[Double]])
    /// DrawingCreated (changed false) or DrawingChanged; props is the raw property list.
    case drawing(changed: Bool, id: UInt32, tool: UInt32, pane: UInt32, flags: UInt32, z: Int32, anchors: [Anchor], props: [UInt8])
    case drawingRemoved(id: UInt32)
    case selectionChanged(id: UInt32)
    case toolChanged(tool: UInt32, flags: UInt32)
    case exported(requestID: UInt32, json: String)
    case drawingRejected(id: UInt32, code: UInt32)
    case alertFired(alertID: UInt32, drawingID: UInt32, timeMs: Int64, price: Double, linePrice: Double, direction: UInt8, replayed: Bool, label: String)
    case signalClicked(id: UInt32)
    /// mode: 0 off, 1 paused, 2 playing, 3 ended.
    case replayState(mode: UInt32, flags: UInt32, cursorMs: Int64, speed: Double, index: Int32)
    case needSubBars(fromMs: Int64, toMs: Int64, intervalMs: Int64)
    case unknown(tag: UInt16, payload: [UInt8])
}

private let eventSizes: [UInt16: Int] = [
    0x0201: 16, 0x0202: 8, 0x0203: 16, 0x0204: 24, 0x0205: 16, 0x0206: 16, 0x0207: 24, 0x0210: 24, 0x0211: 24,
    0x0212: 8, 0x0213: 8, 0x0214: 8, 0x0215: 8, 0x0216: 8, 0x0220: 40, 0x0222: 8, 0x0230: 32, 0x0231: 24,
]

public func decodeEvent(_ m: Msg) throws -> Event {
    let r = Reader(m.payload)
    if let min = eventSizes[m.tag], r.count < min { throw ProtocolError(String(format: "event 0x%04x: payload too short", m.tag)) }
    switch m.tag {
    case 0x0201: return .measureText(font: r.u32(0), size: r.f32(4), text: try r.str(16, r.u32(8)))
    case 0x0202: return .cursor(r.u32(0))
    case 0x0203: return .needHistory(beforeMs: r.i64(0), count: r.u32(8))
    case 0x0204: return .rangeChanged(fromMs: r.i64(0), toMs: r.i64(8), firstIndex: r.i32(16), lastIndex: r.i32(20))
    case 0x0205: return .sourceError(id: r.u32(0), code: r.u32(4), message: try r.str(16, r.u32(8)))
    case 0x0206: return .crosshair(timeMs: r.i64(0), index: r.i32(8), pane: r.u32(12))
    case 0x0207:
        let pc = Int(r.u32(12)), n = Int(r.u32(16))
        guard r.count == 24 + 8 * pc * n else { throw ProtocolError("Values: counts") }
        return .values(requestID: r.u32(0), sourceID: r.u32(4), fromIndex: r.i32(8),
                       plots: (0..<pc).map { p in (0..<n).map { r.f64(24 + 8 * (p * n + $0)) } })
    case 0x0210, 0x0211:
        let n = Int(r.u32(20))
        guard r.count >= 24 + 16 * n else { throw ProtocolError("Drawing: anchors") }
        return .drawing(changed: m.tag == 0x0211, id: r.u32(0), tool: r.u32(4), pane: r.u32(8), flags: r.u32(12), z: r.i32(16),
                        anchors: (0..<n).map { Anchor(r.i64(24 + 16 * $0), r.f64(32 + 16 * $0)) },
                        props: Array(m.payload.dropFirst(24 + 16 * n)))
    case 0x0212: return .drawingRemoved(id: r.u32(0))
    case 0x0213: return .selectionChanged(id: r.u32(0))
    case 0x0214: return .toolChanged(tool: r.u32(0), flags: r.u32(4))
    case 0x0215: return .exported(requestID: r.u32(0), json: try r.str(8, r.u32(4)))
    case 0x0216: return .drawingRejected(id: r.u32(0), code: r.u32(4))
    case 0x0220:
        return .alertFired(alertID: r.u32(0), drawingID: r.u32(4), timeMs: r.i64(8), price: r.f64(16), linePrice: r.f64(24),
                           direction: r.byte(32), replayed: r.byte(33) & 1 == 1, label: try r.str(40, r.u32(36)))
    case 0x0222: return .signalClicked(id: r.u32(0))
    case 0x0230: return .replayState(mode: r.u32(0), flags: r.u32(4), cursorMs: r.i64(8), speed: r.f64(16), index: r.i32(24))
    case 0x0231: return .needSubBars(fromMs: r.i64(0), toMs: r.i64(8), intervalMs: r.i64(16))
    default: return .unknown(tag: m.tag, payload: Array(m.payload))
    }
}

/// Reads an events buffer. Unknown tags come back as `.unknown`.
public func decodeEvents(_ b: [UInt8]) throws -> [Event] { try messages(b).map(decodeEvent) }

/// The width the conformance suite's answers use: each character is 7 × size / 12 wide.
public func conformanceWidth(font: UInt32, size: Float, text: String) -> Float {
    Float(text.unicodeScalars.count) * 7 * size / 12
}
