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
