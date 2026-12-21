// The simulator through its C ABI (include/nxaitick_sim.h): a paper broker and the backtester.

import CNxaiTick
import Foundation

/// Parses a decimal as fixed-point units (value × 10⁸), exactly as the simulator's own parser:
/// at most 8 decimals, no exponent.
public func fixed(_ text: String) throws -> Int64 {
    var body = Substring(text)
    let negative = body.hasPrefix("-")
    if negative { body = body.dropFirst() }
    let parts = body.split(separator: ".", maxSplits: 1, omittingEmptySubsequences: false)
    let int = parts[0], rawFrac = parts.count > 1 ? parts[1] : ""
    var frac = rawFrac
    while frac.hasSuffix("0") { frac = frac.dropLast() }
    guard !(int.isEmpty && rawFrac.isEmpty), int.allSatisfy(\.isASCII), int.allSatisfy(\.isNumber),
          rawFrac.allSatisfy(\.isASCII), rawFrac.allSatisfy(\.isNumber), frac.count <= 8
    else { throw ProtocolError("\(text) is not a decimal with at most 8 places") }
    var units: Int64 = 0
    for d in int {
        let (m, o1) = units.multipliedReportingOverflow(by: 10)
        let (a, o2) = m.addingReportingOverflow(Int64(d.wholeNumberValue!))
        guard !o1, !o2 else { throw ProtocolError("\(text) does not fit in 64 bits") }
        units = a
    }
    let (scaled, o) = units.multipliedReportingOverflow(by: 100_000_000)
    guard !o else { throw ProtocolError("\(text) does not fit in 64 bits") }
    let f = Int64(String(frac) + String(repeating: "0", count: 8 - frac.count))!
    return negative ? -(scaled + f) : scaled + f
}

/// A bar in fixed-point units.
public struct SimBar: Equatable, Sendable {
    public var time: Int64, open: Int64, high: Int64, low: Int64, close: Int64, volume: Int64
}

/// Reads the CSV of `nxt` (header time_ms,open,high,low,close,volume), exactly.
public func readCSVBars(path: String) throws -> [SimBar] {
    let lines = try String(contentsOfFile: path, encoding: .utf8).split(whereSeparator: \.isNewline)
    guard lines.first?.trimmingCharacters(in: .whitespaces) == "time_ms,open,high,low,close,volume" else {
        throw ProtocolError("\(path): the header is not time_ms,open,high,low,close,volume")
    }
    return try lines.dropFirst().filter { !$0.isEmpty }.map { line in
        let c = line.split(separator: ",").map(String.init)
        guard c.count == 6, let t = Int64(c[0]) else { throw ProtocolError("\(path): bad line \(line)") }
        return SimBar(time: t, open: try fixed(c[1]), high: try fixed(c[2]), low: try fixed(c[3]), close: try fixed(c[4]), volume: try fixed(c[5]))
    }
}

/// SimConfigure. Amounts are decimal strings; the defaults are those of `nxt backtest`.
public struct SimConfig: Sendable {
    public var balance = "10000", leverage = "1", maintenance = "0", takerFee = "0.0004"
    /// nil: the taker fee.
    public var makerFee: String? = nil
    public var fixedFee = "0", spread = "0", tickSize = "0", qtyStep = "0"
    /// none, ticks:N or atr:MULT:LEN.
    public var slippage = "none"
    /// Empty: conservative.
    public var policy = "", currency = ""
    public init() {}

    public func payload() throws -> [UInt8] {
        var kind: UInt32 = 0, n: UInt32 = 0, mult: Int64 = 0
        let parts = slippage.split(separator: ":").map(String.init)
        if parts.first == "ticks", parts.count == 2, let v = UInt32(parts[1]) {
            kind = 1; n = v
        } else if parts.first == "atr", parts.count == 3, let v = UInt32(parts[2]) {
            kind = 2; n = v; mult = try fixed(parts[1])
        } else if slippage != "none" {
            throw ProtocolError("slippage \(slippage) is not none, ticks:N or atr:MULT:LEN")
        }
        var w = Writer()
        for f in [balance, leverage, maintenance, makerFee ?? takerFee, takerFee, fixedFee, spread, tickSize, qtyStep] {
            w.i64(try fixed(f))
        }
        w.u32(kind); w.u32(n); w.i64(mult); w.u32(0)
        w.u32(UInt32(policy.utf8.count)); w.u32(UInt32(currency.utf8.count)); w.u32(0)
        w.str(policy); w.str(currency)
        return w.bytes
    }
}

/// The simulator events this binding types; the others are `.unknown`.
public enum SimEvent: Equatable {
    case backtestProgress(requestID: UInt32, barsDone: UInt64, barsTotal: UInt64)
    /// status 0 done (text is the report JSON), 1 error, 2 cancelled (text is a message).
    case backtestResult(requestID: UInt32, status: UInt32, text: String)
    case simRejected(tag: UInt32, code: UInt32, ref: UInt32, message: String)
    case unknown(tag: UInt16, payload: [UInt8])
}

public func decodeSimEvents(_ b: [UInt8]) throws -> [SimEvent] {
    try messages(b).map { m in
        let r = Reader(m.payload)
        switch m.tag {
        case 0x0264:
            guard r.count == 24 else { throw ProtocolError("BacktestProgress") }
            return .backtestProgress(requestID: r.u32(0), barsDone: r.u64(8), barsTotal: r.u64(16))
        case 0x0265:
            guard r.count >= 16 else { throw ProtocolError("BacktestResult") }
            return .backtestResult(requestID: r.u32(0), status: r.u32(4), text: try r.str(16, r.u32(8)))
        case 0x0267:
            guard r.count >= 16 else { throw ProtocolError("SimRejected") }
            return .simRejected(tag: r.u32(0), code: r.u32(4), ref: r.u32(8), message: try r.str(16, r.u32(12)))
        default:
            return .unknown(tag: m.tag, payload: Array(m.payload))
        }
    }
}

/// nxs_abi_version().
public func simABIVersion() -> UInt32 { nxs_abi_version() }

/// One simulator engine. It is freed when the last reference goes.
public final class Simulator {
    public private(set) var handle: UInt32
    private var nextRequest: UInt32 = 1

    public init() throws {
        handle = nxs_engine_new()
        guard handle != 0 else { throw ProtocolError("no simulator engine could be created") }
    }

    deinit { close() }

    public func close() {
        if handle != 0 { nxs_engine_free(handle); handle = 0 }
    }

    @discardableResult
    public func submit(bytes: [UInt8]) -> Status {
        guard let ptr = nxs_input_reserve(handle, UInt32(bytes.count)) else { return .badEngine }
        bytes.withUnsafeBufferPointer { src in
            if let base = src.baseAddress { ptr.update(from: base, count: bytes.count) }
        }
        return Status(rawValue: nxs_input_submit(handle, UInt32(bytes.count)))
    }

    /// Submits one command by its tag.
    @discardableResult
    public func submit(tag: UInt16, payload: [UInt8] = []) -> Status { submit(bytes: message(tag: tag, payload: payload)) }

    /// Runs the backtest in progress for at most maxBars bars (0: to the end) and closes the events buffer.
    public func step(maxBars: UInt32 = 0) -> Status { Status(rawValue: nxs_step(handle, maxBars)) }

    public func eventsBytes() -> [UInt8] { copyOut(nxs_events_ptr(handle), nxs_events_len(handle)) }

    public func events() throws -> [SimEvent] { try decodeSimEvents(eventsBytes()) }

    static func barsPayload(mode: UInt32, _ bars: [SimBar]) -> [UInt8] {
        var w = Writer()
        w.u32(mode); w.u32(UInt32(bars.count))
        for b in bars { for v in [b.time, b.open, b.high, b.low, b.close, b.volume] { w.i64(v) } }
        return w.bytes
    }

    public func configure(_ config: SimConfig) throws {
        let s = submit(tag: 0x0060, payload: try config.payload())
        if s != .ok { throw StatusError(call: "SimConfigure", status: s) }
    }

    /// SimBars, mode 1: bars for the paper broker.
    public func tradeBars(_ bars: [SimBar]) throws {
        let s = submit(tag: 0x0061, payload: Simulator.barsPayload(mode: 1, bars))
        if s != .ok { throw StatusError(call: "SimBars", status: s) }
    }

    /// Runs a built-in strategy (sma-cross, rsi-reversion, donchian) over bars and returns the
    /// report: canonical JSON, byte for byte what `nxt backtest --json` writes. Each parameter
    /// is a name and a JSON number token such as "10" or "0.5".
    public func backtest(bars: [SimBar], strategy: String, params: [(String, String)] = [], config: SimConfig = SimConfig(),
                         closeAtEnd: Bool = false, fromMs: Int64 = .min, toMs: Int64 = .max, periodsPerYear: UInt64 = 0,
                         stepBars: UInt32 = 4096, onProgress: ((UInt64, UInt64) -> Void)? = nil) throws -> String {
        let number = try NSRegularExpression(pattern: "^-?[0-9]+(\\.[0-9]+)?$")
        var json = "{"
        for (i, (k, v)) in params.enumerated() {
            guard number.firstMatch(in: v, range: NSRange(v.startIndex..., in: v)) != nil else {
                throw ProtocolError("parameter \(k) \(v) is not a number")
            }
            let key = String(data: try JSONEncoder().encode(k), encoding: .utf8)!
            json += (i > 0 ? "," : "") + key + ":" + v
        }
        json += "}"
        let request = nextRequest
        nextRequest += 1
        var run = Writer()
        run.u32(request); run.u32(closeAtEnd ? 1 : 0); run.i64(fromMs); run.i64(toMs); run.u64(periodsPerYear)
        run.u32(UInt32(strategy.utf8.count)); run.u32(UInt32(json.utf8.count)); run.str(strategy); run.str(json)
        let input = message(tag: 0x0060, payload: try config.payload())
            + message(tag: 0x0061, payload: Simulator.barsPayload(mode: 0, bars))
            + message(tag: 0x0067, payload: run.bytes)
        let s = submit(bytes: input)
        if s != .ok { throw StatusError(call: "nxs_input_submit", status: s) }
        while true {
            let st = step(maxBars: stepBars)
            if st != .ok { throw StatusError(call: "nxs_step", status: st) }
            for e in try events() {
                switch e {
                case let .simRejected(tag, _, _, message) where tag == 0x0060 || tag == 0x0061:
                    throw ProtocolError(message)
                case let .backtestProgress(_, done, total):
                    onProgress?(done, total)
                case let .backtestResult(id, status, text) where id == request:
                    if status != 0 { throw ProtocolError("the backtest ended with status \(status): \(text)") }
                    return text
                default:
                    break
                }
            }
        }
    }
}
