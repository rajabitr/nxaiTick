# Run the chart on iOS

What works today, what has not been tried, and the steps that would be needed. **No iOS build was made for this guide.** The Swift binding was built and run on macOS only. Steps marked "not verified" have not been run by anyone here.

## Example

<!-- example: examples/guides/ios-xcframework.sh -->
```bash
# NOT RUN: the iOS Rust targets are not installed on the machine that wrote this guide.
# Run from the root of the checkout. The same steps for the macOS slice were run (see the guide).
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
mkdir -p build/headers && cp include/*.h build/headers/
printf 'module CNxaiTick {\n    header "nxaitick.h"\n    header "nxaitick_sim.h"\n    export *\n}\n' > build/headers/module.modulemap
for t in aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build --release -p nxt-abi -p nxt-sim-abi --target $t
  libtool -static -o build/libnxt-$t.a target/$t/release/libnxt_abi.a target/$t/release/libnxt_sim_abi.a
done
xcodebuild -create-xcframework \
  -library build/libnxt-aarch64-apple-ios.a -headers build/headers \
  -library build/libnxt-aarch64-apple-ios-sim.a -headers build/headers \
  -output NxaiTick.xcframework
```

This script is the plan for the native route: build the C libraries for the iPhone and the simulator and wrap them in an XCFramework. **It was not run**, because the machine that wrote this guide has only the `aarch64-apple-darwin` and `wasm32-unknown-unknown` Rust targets (`rustup target list --installed`), and installing another needs a download that I did not make. The machine has Xcode and the iPhoneOS 26.2 SDK, so the second half would run once the targets are there.

## Result

Not available: the script has not produced `NxaiTick.xcframework`. What I did run is the **same recipe for the macOS slice**, in a copy of `bindings/swift` in a scratch folder:

1. `cargo build --release -p nxt-abi -p nxt-sim-abi` (macOS).
2. `libtool -static -o libnxt_all.a libnxt_abi.a libnxt_sim_abi.a` joins the two libraries into one file.
3. `xcodebuild -create-xcframework -library libnxt_all.a -headers headers -output NxaiTick.xcframework` with the two headers and the `module.modulemap` of the script in `headers/`. It wrote `NxaiTick.xcframework/macos-arm64/`.
4. In the copy's `Package.swift`, the line `.systemLibrary(name: "CNxaiTick", path: "Sources/CNxaiTick")` became `.binaryTarget(name: "CNxaiTick", path: "NxaiTick.xcframework")`.
5. `swift run quickstart` then built and ran with **no** `-Xlinker` flags, and printed the labels of the chart (`text at 8.0, 293.0: RSI 14` and the rest).

So the XCFramework route works for a macOS slice with this package. With the iOS slices added it is expected to work the same way, but that is a guess.

## The Swift package already targets iOS

`bindings/swift/Package.swift` declares `.iOS(.v16)`, and `NxaiTickCG` (the Core Graphics painter) uses Core Graphics and Core Text, which exist on iOS. I did not compile either for iOS, so I do not know whether the sources build there as they are.

## Steps (not verified)

1. Install the Rust targets and build the libraries: the script above. `aarch64-apple-ios` is for a device and `aarch64-apple-ios-sim` for the simulator on Apple silicon; add `x86_64-apple-ios` for a simulator on an Intel Mac. Xcode wants one XCFramework with a slice for each.
2. Use the XCFramework in the package as in step 4 above: a copy of the package with a `binaryTarget` in place of the `systemLibrary`. The change is in `Package.swift` of `bindings/swift`, so it is a change in the repository, which I did not make.
3. Add the package to your app and use `Engine`, `Commands` and `CGPainter` as in [Use the core from Swift](swift.md).
4. Draw: in a `UIView`, run `chart.frame(measure: painter.measure)` when there is input or data, `painter.paint(frame.display)`, then draw `painter.image()` in `draw(_:)`. Whether the image needs a vertical flip in a `UIView` I do not know; test it.
5. Input: translate touches into pointer commands (`Commands().raw(...)`; the pointer and wheel commands are in [Write a host for a new platform](write-a-host.md)). A pinch for zoom is the host's to turn into wheel commands: I did not look at how.
6. Fonts: the painter measures with Menlo by default (`fontName`), which iOS has. The Persian and other scripts are drawn by Core Text's font fallback; I did not look at the result.

## The route that works today: a web view

[Show the chart in React Native](react-native.md) wraps the web chart in a WebView and gives it a React component, `<NxaiChartView>`. The same page would run in a `WKWebView` in a native app. How far it has been tested: the bridge in Node with the real core, and the chart page in a desktop browser. **Not on an iPhone, an iPad or the iOS simulator**, and not with a native `WKWebView` at all.

## Pitfalls

- **Assuming the Swift package builds for iOS.** Its manifest says so; no one here has built it.
- **A static library for a simulator and one for a device are not the same file.** Both are `arm64` on Apple silicon, so a plain `lipo` cannot join them. An XCFramework is how you ship both.
- **Linking Rust's standard library twice.** `nxt_abi` and `nxt_sim_abi` are two static libraries that each contain it. Joining them with `libtool` worked on macOS (the program linked and ran); it may not on every toolchain. If it does not, use two XCFrameworks and two `binaryTarget`s, and change the package's one `CNxaiTick` module into two.
- **Binary size.** I did not measure the size of the iOS libraries.

## Related

- [Use the core from Swift](swift.md)
- [Write a host for a new platform](write-a-host.md)
- [Show the chart in React Native](react-native.md)
- [Android](android.md)
- [Render chart images on a server](server-images.md)
