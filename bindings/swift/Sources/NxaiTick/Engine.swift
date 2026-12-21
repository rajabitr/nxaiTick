// The chart core through its C ABI (include/nxaitick.h).

import CNxaiTick
import Foundation

/// nxt_abi_version(): the protocol the native core speaks.
public func abiVersion() -> UInt32 { nxt_abi_version() }

/// A call that returned a status other than Ok.
public struct StatusError: Error, CustomStringConvertible {
    public let call: String
    public let status: Status
    public var description: String { "nxaitick: \(call) returned \(status) (\(status.rawValue))" }
}

func copyOut(_ ptr: UnsafePointer<UInt8>?, _ len: UInt32) -> [UInt8] {
    guard let ptr, len > 0 else { return [] }
    return Array(UnsafeBufferPointer(start: ptr, count: Int(len)))
}

/// Measures a string: font role, size in CSS pixels, text -> width in CSS pixels.
public typealias Measure = (UInt32, Float, String) -> Float

/// What one call of Engine.frame produced.
public struct Frame {
    /// The display list to paint.
    public var display: [UInt8] = []
    /// The events of every render, in order.
    public var events: [Event] = []
    public var renders = 0
    public func ops() throws -> [DrawOp] { try decodeDisplayList(display) }
}

/// One chart engine. It is freed when the last reference goes.
public final class Engine {
    public private(set) var handle: UInt32
    private var pending: [UInt8] = []

    public init() throws {
        guard nxt_abi_version() == protocolVersion else {
            throw ProtocolError("the core speaks protocol \(nxt_abi_version()), this binding \(protocolVersion)")
        }
        handle = nxt_engine_new()
        guard handle != 0 else { throw ProtocolError("no engine could be created") }
    }

    deinit { close() }

    /// Frees the engine now. Closing twice is harmless.
    public func close() {
        if handle != 0 { nxt_engine_free(handle); handle = 0 }
    }

    /// Writes a command buffer into the core and applies it.
    @discardableResult
    public func submit(bytes: [UInt8]) -> Status {
        guard let ptr = nxt_input_reserve(handle, UInt32(bytes.count)) else { return .badEngine }
        bytes.withUnsafeBufferPointer { src in
            if let base = src.baseAddress { ptr.update(from: base, count: bytes.count) }
        }
        return Status(rawValue: nxt_input_submit(handle, UInt32(bytes.count)))
    }

    @discardableResult
    public func submit(_ commands: Commands) -> Status { submit(bytes: commands.bytes) }

    /// Submits one command by its tag (any command of the protocol).
    @discardableResult
    public func submit(tag: UInt16, payload: [UInt8] = []) -> Status { submit(bytes: message(tag: tag, payload: payload)) }

    public func render() -> Status { Status(rawValue: nxt_render(handle)) }

    /// A copy of the frame built by the last render.
    public func displayList() -> [UInt8] { copyOut(nxt_display_ptr(handle), nxt_display_len(handle)) }

    /// A copy of the events closed by the last render.
    public func eventsBytes() -> [UInt8] { copyOut(nxt_events_ptr(handle), nxt_events_len(handle)) }

    public func events() throws -> [Event] { try decodeEvents(eventsBytes()) }

    /// Queues commands for the next frame.
    public func send(_ commands: Commands) { pending += commands.bytes }

    /// Runs "A frame, step by step" of protocol.md: submits what was queued, renders, answers
    /// MeasureText with `measure` and renders again, at most three renders in all.
    public func frame(measure: Measure = conformanceWidth) throws -> Frame {
        var out = Frame()
        while true {
            if !pending.isEmpty {
                let dropped = pending
                pending = []
                let status = submit(bytes: dropped)
                if status != .ok {
                    // Nothing was applied: repaint everything with the next frame, and measure
                    // again if the dropped commands said that text metrics changed.
                    pending = message(tag: 0x0009, flags: metricsChanged(dropped))
                    throw StatusError(call: "nxt_input_submit", status: status)
                }
            }
            let status = render()
            out.renders += 1
            if status != .ok { throw StatusError(call: "nxt_render", status: status) }
            let events = try self.events()
            out.events += events
            var answers = Commands()
            for case let .measureText(font, size, text) in events {
                answers = answers.textMetrics(font: font, size: size, width: measure(font, size, text), text: text)
            }
            pending += answers.bytes
            if answers.bytes.isEmpty || out.renders == 3 {
                out.display = displayList()
                return out
            }
        }
    }
}

/// 1 when a command buffer holds an Invalidate with bit 0 (text metrics changed) set.
func metricsChanged(_ b: [UInt8]) -> UInt16 {
    var at = 0
    while at + 8 <= b.count {
        let tag = UInt16(b[at]) | UInt16(b[at + 1]) << 8
        let flags = UInt16(b[at + 2]) | UInt16(b[at + 3]) << 8
        if tag == 0x0009 && flags & 1 == 1 { return 1 }
        at += 8 + Int(UInt32(b[at + 4]) | UInt32(b[at + 5]) << 8 | UInt32(b[at + 6]) << 16 | UInt32(b[at + 7]) << 24)
    }
    return 0
}
