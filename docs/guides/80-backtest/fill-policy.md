# Choose how orders fill inside a bar

Pick the rules that decide at what price, and in what order, orders fill when you only know a bar's open, high, low and close.

## Example

<!-- example: examples/guides/fill-policy.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const bracket = ({ index, close, position, orders }) =>
    index % 10 === 0 && !position.qty && !orders.length ? [{ action: 'place', side: 'buy', qty: 50, stopLoss: close - 1, takeProfit: close + 1 }] : [];
  for (const policy of ['conservative', 'optimistic', 'path', 'next-open', 'signal-close', 'strict-trade-through']) {
    const { metrics } = await sim.backtest({ strategy: bracket, bars: history, config: { policy } });
    console.log(policy.padEnd(22), String(metrics.trades).padStart(3), 'trades', metrics.net_profit.padStart(14));
  }
</script>
```

The page runs one strategy under each of the six presets. The strategy buys at market every 10 bars when it has no position, with a stop-loss one point under the close and a take-profit one point over it. The console shows:

```
conservative            30 trades  -409.08298678
optimistic              30 trades    90.71701322
path                    30 trades  -109.20298678
next-open               30 trades  -409.08298678
signal-close            30 trades  -419.4777946
strict-trade-through    30 trades  -409.08298678
```

## Result

The same 30 entries give results from −419 to +91. The bars are made up, so the numbers are not advice. The point is the spread: the policy decides what a bar "did", and a result always depends on it. That is why every report names its policy (`report.config.policy`).

## Options

`config: { policy: 'conservative' }` in `sim.backtest` and `sim.configure`; `--policy` on the command line. The default is `conservative`.

**What a bar does not tell.** A bar has four prices. It does not say which extreme came first, whether a price inside the range traded once or often, or what a market order placed "now" would have paid. A policy writes those assumptions down.

**One bar, step by step.**

1. The strategy decides after a bar closes. Its orders can fill from the next bar on. The one exception is a policy whose `market` rule is `decision-close`: its market orders fill at once, at the close of the bar just decided on.
2. On the next bar the broker first handles the open: market orders fill at the open; then every resting order that the open has already passed (a gap) fills at the price the policy gives for gaps; then the margin check runs.
3. Then it walks the bar as three straight moves: open to the first extreme, to the second extreme, to the close. It fills orders in the order price reaches them. A fill can create new orders (the stop-loss and take-profit of an entry), and they join the walk from that point if the policy lets them fill on this bar.
4. At the close it marks the position, checks the margin and records the equity.

At the same price, the order is: liquidation, market orders, stops, limits; then the lower order number first.

**The rules.**

| Rule | Values | Meaning |
|---|---|---|
| `market` | `next-open`, `decision-close` | When a market order fills. |
| `entry_limit_touch` | `inclusive`, `strict` | A limit that opens or adds to a position fills when price touches it (`inclusive`) or only when price trades beyond it (`strict`). A strict limit still fills at its own price. |
| `exit_limit_touch` | `inclusive`, `strict` | The same for reduce-only limits, such as take-profits. |
| `path` | `adverse-first`, `favorable-first`, `nearest-first` | Which extreme the bar visits first. Adverse: the one that hurts the position held after the open (low first for a long, high first for a short). Favorable: the other one. Nearest: the one closer to the open, the low on a tie. With no position after the open, adverse and favorable act as nearest. |
| `gap_stop` | `open`, `level` | A stop that the open has passed fills at the open (worse than the stop) or at the stop's own level. |
| `gap_entry_limit` | `open`, `level` | An entry limit that the open has passed fills at the open (better than the limit) or at the limit. |
| `gap_exit_limit` | `open`, `level` | The same for reduce-only limits. |
| `fill_bar_exits` | `all`, `stop-only`, `none` | Which exits of a resting entry may fill on the bar the entry filled. The exits of a market entry filled at the open may always fill on that bar. |

**The presets.** The six names you can pass:

| Preset | market | entry / exit limit | path | gaps: stop, entry limit, exit limit | fill-bar exits |
|---|---|---|---|---|---|
| `conservative` (default) | next-open | inclusive / inclusive | adverse-first | open, level, level | stop-only |
| `optimistic` | next-open | inclusive / inclusive | favorable-first | level, open, open | all |
| `path` | next-open | inclusive / inclusive | nearest-first | open, open, open | all |
| `next-open` | next-open | inclusive / inclusive | adverse-first | level, level, level | all |
| `signal-close` | decision-close | inclusive / inclusive | adverse-first | level, level, level | all |
| `strict-trade-through` | next-open | strict / inclusive | adverse-first | open, level, open | none |

- `conservative` never gives the trader a price better than the order asked for, and lets the stop win: a market order pays the next open, a gapped stop pays the open, a gapped limit gets only its own price, and on the bar a resting entry fills its stop may fill but its target may not. A bar that touches both stop and target closes at the stop.
- `optimistic` is the mirror image. It exists to measure how much a result depends on the unknown path: run both, and if they disagree a lot, the strategy lives on the bar's inside.
- `path` is the usual "open, nearer extreme, farther extreme, close" assumption, with gaps filling at the open.
- `next-open` is `conservative` with gaps filled at the order's level and exits allowed on the fill bar. `signal-close` fills market orders at the close of the bar that decided them. `strict-trade-through` requires price to trade beyond a limit before an entry fills, and lets no exit of a resting entry fill on the bar the entry filled.

Three more names are accepted in `policy` and mean the same as a preset above. They are `bergix-production` (`signal-close`), `bergix-research` (`next-open`) and `bergix-ict` (`strict-trade-through`). The report shows the general name.

**Order types.**

| Type | Fills |
|---|---|
| Market | At the open of the next bar, or at the decision bar's close under `decision-close`. A taker. |
| Limit | When price reaches the limit (touch or trade-through, by the policy), at the limit price. A maker. A limit that is already marketable when it becomes active during a bar fills at the current price as a taker. A limit placed between bars that the next open has passed is a gap. |
| Stop | When price reaches the trigger, at the trigger. A taker. |
| Stop-limit | When price reaches the trigger it becomes a limit. It fills at once, as a taker, if the limit is marketable there; otherwise later as a limit. |

**Attached exits.** When an entry fills, the broker places a reduce-only stop-loss and a reduce-only take-profit for the quantity the fill opened, in their own one-cancels-other pair. Reduce-only orders are cut to the position size, and cancelled when the position is flat or turns the other way. Orders in the same user `oco` group cancel each other when one fills.

**Ticks and bars.** The paper broker applies the same rules to the bars and ticks you send ([Trade on a simulated account](../70-trading/paper-broker.md)). A tick is a bar with one price.

**Not yet verified.** Whether `signal-close`, `next-open` and `strict-trade-through` reproduce another engine trade for trade is not verified: that needs the other engine's runs on shared bars. The tool for it is `nxt compare` ([Run backtests from the command line](cli.md)).

## Pitfalls

- **Comparing results from different policies.** They are different experiments. Keep the policy constant when you compare strategies, and write it next to the result.
- **Trusting one policy.** Run `conservative` and `optimistic`. If the strategy only works under `optimistic`, it depends on a path no bar can show.
- **A bar that touches both stop and target.** Under `conservative` the stop wins. A strategy that ends up in this situation often is too tight for its bar size.
- **`signal-close` and a market order in the paper broker.** `place` resolves with the order already `filled`, at the last close, not `working`.
- **Time limits, break-even stops, session rules.** These are strategy rules, not fill rules. The broker gives the pieces (reduce-only orders, one-cancels-other, cancel); the strategy applies the rule ([Write a strategy in JavaScript](strategy-js.md)).

## Related

- [Run a backtest in ten lines](first-backtest.md)
- [Configure fees, spread, slippage and margin](../70-trading/costs.md)
- [Trade on a simulated account](../70-trading/paper-broker.md)
- [fill-policies.md](../../reference/fill-policies.md), the full reference
