# Build once: cargo build --release -p nxt-cli   (the program is target/release/nxt)
nxt backtest --bars crates/nxt-backtest/tests/fixtures/btcusdt-1h.csv \
  --strategy signals --signals examples/guides/signals.csv \
  --balance 100000 --close-at-end --json signals.json
