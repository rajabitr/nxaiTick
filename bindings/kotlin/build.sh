#!/bin/sh
# Builds and runs the Kotlin binding with kotlinc and a JDK of version 22 or later, without Gradle.
#
#   ./build.sh            build build/nxaitick.jar
#   ./build.sh test       build, then run the tests (src/test) and the conformance runner
#   ./build.sh sample     build, then draw the sample chart into build/chart.png
#   ./build.sh quickstart build, then run the quickstart
#
# NXAITICK_LIB_DIR names the folder of libnxt_abi and libnxt_sim_abi (default: the
# target/release folder of the checkout). NXT_BIN names the nxt command for the backtest check.
set -eu
cd "$(dirname "$0")"
JAVA="${JAVA_HOME:+$JAVA_HOME/bin/}java"
mkdir -p build
kotlinc src/main/kotlin -include-runtime -d build/nxaitick.jar
run() { "$JAVA" --enable-native-access=ALL-UNNAMED "$@"; }
case "${1:-build}" in
  build) ;;
  test)
    kotlinc -cp build/nxaitick.jar src/test/kotlin -d build/tests.jar
    run -cp build/nxaitick.jar:build/tests.jar SelfTestKt
    run -cp build/nxaitick.jar nxaitick.ConformanceKt
    ;;
  sample)
    kotlinc -cp build/nxaitick.jar src/samples/kotlin -d build/samples.jar
    run -cp build/nxaitick.jar:build/samples.jar RenderSampleKt build/chart.png
    ;;
  quickstart)
    kotlinc -cp build/nxaitick.jar src/samples/kotlin -d build/samples.jar
    run -cp build/nxaitick.jar:build/samples.jar QuickstartKt
    ;;
  *) echo "usage: ./build.sh [build|test|sample|quickstart]" >&2; exit 2 ;;
esac
