# Run the chart on Android

What exists for Android today, what does not, and the steps that would be needed. **Nothing was built for Android for this guide.** The Kotlin binding cannot be used on Android as it is.

## Example

<!-- example: examples/guides/android-jnilibs.sh -->
```bash
# NOT RUN: there is no Android NDK and no Android Rust target on the machine that wrote this guide.
# Run from the root of the checkout, with ANDROID_NDK_HOME set to an installed NDK.
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o app/src/main/jniLibs \
  build --release -p nxt-abi -p nxt-sim-abi
# Expected: app/src/main/jniLibs/<abi>/libnxt_abi.so and libnxt_sim_abi.so for each ABI.
```

This is the first step of the native route: build the C libraries for the Android CPU types. **It was not run**: this machine has no Android NDK and no Android Rust target, and `cargo-ndk` is not installed. The command is how `cargo-ndk` is documented to be used, from memory of its README; I did not check it against its current version.

## Result

Not available. If the command works, it leaves `libnxt_abi.so` and `libnxt_sim_abi.so` in `app/src/main/jniLibs/<abi>/`, where the Android Gradle plugin packs them into the app.

## What exists

| Part | Android? |
|---|---|
| The Rust core as C libraries (`nxt_abi`, `nxt_sim_abi`) | Should build with the NDK. Not tried. |
| The Kotlin binding in `bindings/kotlin` | **No** as it is. `Engine.kt`, `Native.kt` and `Simulator.kt` call the library through the Java Foreign Function & Memory API (`java.lang.foreign`), which needs Java 22 and is not on Android. |
| `Protocol.kt` of the binding | Yes, in principle. It imports only `java.io`, `java.nio` and Kotlin: the command builders and the display list and event readers. I checked the imports; I did not compile it for Android. |
| `Java2DPainter` | **No.** It uses `java.awt` and `javax.imageio`, which Android does not have. |
| The web chart in a WebView | The route that can work today, see below. |

## Steps for the native route (not verified)

1. Build the libraries for each ABI: the script above.
2. Write the calls into the library. There are ten functions (`nxt_engine_new`, `nxt_input_reserve`, `nxt_input_submit`, `nxt_render`, `nxt_display_ptr`, `nxt_display_len`, `nxt_events_ptr`, `nxt_events_len`, `nxt_engine_free`, `nxt_abi_version`). Two ways: **JNA**, which maps them from a Kotlin interface and needs `net.java.dev.jna:jna` as an AAR; or a **JNI** shim in C or Rust that exposes them to Kotlin. JNI has no dependency but needs the shim built for every ABI. The binding's own README says the same: a small JNI shim or JNA, "neither is written yet".
3. Replace `Engine.kt` and `Native.kt` with that layer and keep `Protocol.kt` as it is.
4. Write a painter on `android.graphics.Canvas`: take each display list operation (`DrawOp.RectBatch`, `Lines`, `Text`, `Polyline`, `Polygon`, `Path`, `Layer`, `ClipSet`) and draw it, one bitmap per layer. `Java2DPainter.kt` is the model: the operations are the same. Measure text with `Paint.measureText` in the font you draw with, and answer the core's `MeasureText` events with it.
5. Translate touches into the core's pointer and wheel commands, as in [Write a host for a new platform](write-a-host.md).

This is a few hundred lines of Kotlin and some C or Rust; I did not write any of it.

## The route that works today: a web view

[Show the chart in React Native](react-native.md) puts the web chart in a WebView. On Android a native `android.webkit.WebView` could load the same page; `WebViewAssetLoader` from `androidx.webkit` is the usual way to serve local files to it, which matters because the page loads `nxt.wasm` with `fetch` and `file://` is refused (see the web guide, [Install the package](../00-start/install.md)). I did not try a native WebView. For React Native, the bridge was tested in Node with the real core, and the page in a desktop browser. **Nothing was run on an Android phone or emulator.**

## Pitfalls

- **Expecting the Kotlin binding to run on Android.** It needs Java 22's `java.lang.foreign`.
- **Missing ABIs.** An app that ships only `arm64-v8a` will not run on an emulator that is `x86_64`. Build each ABI you ship.
- **`file://` for the web route.** The chart's page fetches its WebAssembly file; use an asset loader or an HTTP origin.
- **Fonts.** Measure with the font you paint with. The core never knows which font you use.

## Related

- [iOS](ios.md)
- [Use the core from Kotlin](kotlin.md)
- [Write a host for a new platform](write-a-host.md)
- [Show the chart in React Native](react-native.md)
- [Render chart images on a server](server-images.md)
