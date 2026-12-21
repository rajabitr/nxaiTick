# Build once: cargo build --release -p nxt-cli   (the program is target/release/nxt)
nxt backtest --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv --strategy sma-cross \
  --param fast=10 --param slow=30 --param qty=0.5 --balance 100000 \
  --json report.json --html report.html
