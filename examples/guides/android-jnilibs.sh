# NOT RUN: there is no Android NDK and no Android Rust target on the machine that wrote this guide.
# Run from the root of the checkout, with ANDROID_NDK_HOME set to an installed NDK.
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o app/src/main/jniLibs \
  build --release -p nxt-abi -p nxt-sim-abi
# Expected: app/src/main/jniLibs/<abi>/libnxt_abi.so and libnxt_sim_abi.so for each ABI.
