// nxt-conformance [--features detect,replay] [folder]: plays the conformance suite through the
// Swift binding. Exit status 0 when every case that ran passed, 1 at a mismatch, 2 on a bad file.

import Foundation
import NxaiTick

var args = Array(CommandLine.arguments.dropFirst())
var features = defaultFeatures
if let i = args.firstIndex(of: "--features"), i + 1 < args.count {
    features = args[i + 1].split(separator: ",").map(String.init)
    args.removeSubrange(i...(i + 1))
}
guard let folder = args.first.map({ URL(fileURLWithPath: $0) }) ?? findSuite() else {
    FileHandle.standardError.write("conformance/index.json not found; pass the folder\n".data(using: .utf8)!)
    exit(2)
}
do {
    let report = try runSuite(folder: folder, features: features)
    for (name, missing) in report.skipped { print("skipped \(name): needs \(missing.joined(separator: ", "))") }
    print("\(report.passed.count) cases passed, \(report.skipped.count) skipped")
} catch let e as ConformanceError {
    FileHandle.standardError.write("\(e)\n".data(using: .utf8)!)
    if case .mismatch = e { exit(1) }
    exit(2)
} catch {
    FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
    exit(2)
}
