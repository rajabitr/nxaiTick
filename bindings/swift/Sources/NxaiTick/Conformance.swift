// The conformance runner: plays every case of conformance/ through this binding and compares
// statuses, display lists and events byte for byte.

import Foundation

public enum ConformanceError: Error, CustomStringConvertible {
    case badFile(String)
    case mismatch(String)
    public var description: String {
        switch self {
        case let .badFile(s): return "bad file: \(s)"
        case let .mismatch(s): return "MISMATCH \(s)"
        }
    }
}

/// The Cargo features of the default build of the core.
public let defaultFeatures = ["detect", "replay"]

public func fnv1a64(_ bytes: [UInt8]) -> String {
    var h: UInt64 = 0xcbf2_9ce4_8422_2325
    for b in bytes { h = (h ^ UInt64(b)) &* 0x0000_0100_0000_01b3 }
    return String(format: "%016llx", h)
}

/// Plays one case file through a new engine. Throws at the first difference.
public func runCase(_ data: [UInt8]) throws {
    let r = Reader(data[...])
    guard data.count >= 16, Array(data[0..<8]) == Array("NXTCASE\0".utf8), r.u32(8) == 0 else {
        throw ConformanceError.badFile("not a case file")
    }
    let engine = try Engine()
    defer { engine.close() }
    var at = 16
    for step in 0..<Int(r.u32(12)) {
        guard at + 16 <= data.count else { throw ConformanceError.badFile("a step runs past the end") }
        let kind = r.u32(at), a = Int(r.u32(at + 4)), b = Int(r.u32(at + 8)), c = Int(r.u32(at + 12))
        at += 16
        switch kind {
        case 1:
            guard at + pad8(a) <= data.count else { throw ConformanceError.badFile("step \(step)") }
            let status = engine.submit(bytes: Array(data[at..<(at + a)]))
            guard status.rawValue == UInt32(b) else {
                throw ConformanceError.mismatch("step \(step): submit returned \(status.rawValue), the case has \(b)")
            }
            at += pad8(a)
        case 2:
            guard at + pad8(b) + pad8(c) <= data.count else { throw ConformanceError.badFile("step \(step)") }
            let status = engine.render()
            guard status.rawValue == UInt32(a) else {
                throw ConformanceError.mismatch("step \(step): render returned \(status.rawValue), the case has \(a)")
            }
            let display = engine.displayList()
            guard display[...] == data[at..<(at + b)] else {
                throw ConformanceError.mismatch("step \(step): display list differs (\(display.count) bytes, the case has \(b))")
            }
            at += pad8(b)
            let events = engine.eventsBytes()
            guard events[...] == data[at..<(at + c)] else {
                throw ConformanceError.mismatch("step \(step): events differ (\(events.count) bytes, the case has \(c))")
            }
            at += pad8(c)
        default:
            throw ConformanceError.badFile("step \(step) has kind \(kind)")
        }
    }
    guard at == data.count else { throw ConformanceError.badFile("bytes after the last step") }
}

public struct SuiteReport {
    public var passed: [String] = []
    public var skipped: [(String, [String])] = []
}

/// Plays every case of a conformance folder; skips the cases that need a feature not in `features`.
public func runSuite(folder: URL, features: [String] = defaultFeatures) throws -> SuiteReport {
    let index = try JSONSerialization.jsonObject(with: Data(contentsOf: folder.appendingPathComponent("index.json"))) as! [String: Any]
    guard (index["protocol_version"] as? Int).map(UInt32.init) == abiVersion() else {
        throw ConformanceError.badFile("the suite's protocol is not the core's")
    }
    var report = SuiteReport()
    for case let c as [String: Any] in index["cases"] as! [Any] {
        let name = c["name"] as! String
        let missing = (c["features"] as! [String]).filter { !features.contains($0) }
        if !missing.isEmpty { report.skipped.append((name, missing)); continue }
        let data = [UInt8](try Data(contentsOf: folder.appendingPathComponent(c["file"] as! String)))
        guard fnv1a64(data) == c["fnv1a64"] as! String else { throw ConformanceError.badFile("\(name): the hash is not the index's") }
        do { try runCase(data) } catch let ConformanceError.mismatch(s) { throw ConformanceError.mismatch("\(name): \(s)") }
        report.passed.append(name)
    }
    return report
}

/// Looks for conformance/index.json in the working folder and its parents.
public func findSuite() -> URL? {
    var dir = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
    while true {
        let candidate = dir.appendingPathComponent("conformance/index.json")
        if FileManager.default.fileExists(atPath: candidate.path) { return dir.appendingPathComponent("conformance") }
        let parent = dir.deletingLastPathComponent()
        if parent.path == dir.path { return nil }
        dir = parent
    }
}
