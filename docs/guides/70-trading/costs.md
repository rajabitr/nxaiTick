# Configure fees, spread, slippage and margin

Set the account and the costs of the simulator once, and the paper broker and every backtest charge them the same way.

## Example

<!-- example: examples/guides/costs.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  const base = { strategy: 'sma-cross', params: { fast: 5, slow: 20, qty: 50 }, bars: history };
  for (const [name, config] of [['no costs', { takerFee: 0 }], ['fee 0.1 %', { takerFee: 0.001 }], ['spread 0.2', { takerFee: 0, spread: 0.2 }],
    ['2 ticks', { takerFee: 0, tickSize: 0.01, slippage: 'ticks:2' }], ['atr', { takerFee: 0, tickSize: 0.01, slippage: 'atr:0.1:14' }], ['5x leverage', { takerFee: 0, leverage: 5 }]]) {
    const { metrics } = await sim.backtest({ ...base, config });
    console.log(name.padEnd(12), 'fees', metrics.fees.padStart(11), 'net', metrics.net_profit.padStart(14));
  }
</script>
```

The page runs the same moving-average strategy six times on 300 made-up bars, each time with one cost changed, and prints the fees and the net profit of each run:

```
no costs     fees           0 net    928.0540945
fee 0.1 %    fees 214.33618916 net   718.29208958
spread 0.2   fees           0 net    718.0540945
2 ticks      fees           0 net            874
atr          fees           0 net             19
5x leverage  fees           0 net    928.0540945
```

## Result

Every cost lowers the net profit. Leverage does not change it, because it changes how much margin the account needs, not what a trade earns.

## Options

The same object configures the paper broker (`sim.configure(config)`) and a backtest (`sim.backtest({ config })`), and its names are the options of the command line ([Run backtests from the command line](../80-backtest/cli.md)). Every field is optional.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `balance` | amount | 10000 | Starting cash. |
| `leverage` | number, 1 or more | 1 | Sets the initial margin of a position: its entry value divided by the leverage. |
| `maintenance` | rate | 0 | Maintenance margin rate. |
| `takerFee` | rate | 0.0004 | Fee rate of a fill that takes liquidity (0.0004 is 0.04 %). |
| `makerFee` | rate | the taker rate | Fee rate of a fill that rests on the book. |
| `fixedFee` | amount | 0 | A fee per fill, added to the rate fee. |
| `spread` | price | 0 | The full bid-ask spread in price units. |
| `slippage` | `'none'`, `'ticks:N'`, `'atr:MULT:LEN'`, `{ ticks }` or `{ atr, length }` | `'none'` | Extra price paid by taker fills. |
| `tickSize` | price | 0 | The price grid. 0 for none. |
| `qtyStep` | quantity | 0 | The quantity grid. 0 for none. |
| `policy` | name | `'conservative'` | The fill rules ([Choose how orders fill inside a bar](../80-backtest/fill-policy.md)). |
| `currency` | string up to 64 bytes | none | A label echoed in `account` events. |

A backtest also takes `closeAtEnd` and `periodsPerYear` ([Run a backtest in ten lines](../80-backtest/first-backtest.md)). Amounts, prices and quantities are numbers or decimal strings with at most 8 decimals; a string is exact. Unknown names are not checked, so a typo such as `taker_fee` is silently ignored: check the report's `config`.

**Fees.** `fee = rate × price × quantity + fixedFee`, for each fill. A market order, a stop and a liquidation are taker; a limit order that was resting when it filled is maker; a limit that is already marketable when it becomes active (a stop-limit that just triggered) is taker. A liquidation pays no spread and no slippage.

**Spread.** Bar prices are mid prices. A buy fills half a spread higher, a sell half a spread lower. With a spread of 0.2, a market buy at an open of 100 pays 100.1.

**Slippage.** Only taker fills pay it, in the direction that hurts. `'ticks:2'` is two ticks (it needs `tickSize`, or the broker refuses the settings). `'atr:0.1:14'` is 0.1 times the average true range of the last 14 bars (Wilder's smoothing), as of the last bar that closed before the fill's bar; until there are enough bars there is no slippage.

**Grids.** A price moved by spread or slippage is rounded to the tick, away from the trader. An order quantity is rounded down to the quantity step; a quantity that rounds to 0 is refused.

**Margin and liquidation.**

- A position needs initial margin: entry value ÷ `leverage`. An entry fill that would leave equity below it is refused, and the order is cancelled with reason `margin`.
- A position is kept while equity covers `|quantity| × price × maintenance` plus the taker fee of closing it. `maintenance + takerFee` must be below `1 / leverage`, or `configure` is refused (`maintenance_rate + taker_fee_rate must be below 1 / leverage`).
- The broker finds the price at which equity meets that requirement and liquidates there, as a stop of the highest priority on the bar's path. The account is left at zero or above. When a bar opens beyond that price, the position is liquidated at the open, and the account can end below zero. The trade's exit reason is `liquidation`, and the report counts it in `liquidations`.

<!-- example: examples/guides/leverage.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { createSim } from '../../packages/tick/dist/sim.js';
  import { bars } from './fake-network.js';
  const history = bars(Date.UTC(2026, 0, 10), 3_600_000, 300), chart = createChart(document.getElementById('chart')), sim = createSim();
  chart.setData(history, { interval: '1h' });
  for (const [leverage, qty] of [[1, 90], [5, 90], [20, 150], [20, 190]]) {
    const config = { balance: 1000, leverage, maintenance: 0.01, closeAtEnd: true };
    const { metrics, trades } = await sim.backtest({ strategy: 'sma-cross', params: { fast: 5, slow: 20, qty }, bars: history, config });
    console.log(`leverage ${leverage}, qty ${qty}:`, metrics.trades, 'trades,', metrics.liquidations, 'liquidations, equity', metrics.final_equity);
    if (metrics.liquidations) chart.trading.setTrades(trades);
  }
</script>
```

The page starts each run with 1000 and a maintenance rate of 1 %. With leverage 1 or 5, a position of 90 units at about 100 needs 9000 or 1800, so the broker refuses every entry and there are no trades. With leverage 20 and 150 units, the margin is about 750 and the strategy trades 22 times. With 190 units, the margin is close to the balance, and one position is liquidated.

**Rounding.** Fees, margin requirements, slippage and half the spread round up; fill values and average prices round half to even. The balance is always the initial balance plus the realized results minus the fees, to the last unit. See the end of [fill-policies.md](../../reference/fill-policies.md) for the full table.

## Pitfalls

- **Costs that are not set.** The defaults charge a taker fee of 0.04 % and nothing else. A backtest with no spread or slippage is optimistic for market orders.
- **`makerFee` left out.** It is the taker rate, not 0.
- **Leverage as a way to earn more.** It changes the margin, and with it which orders are refused and when a position is liquidated. P&L per unit is the same.
- **`ticks:N` with no `tickSize`.** `configure` is refused with `tick slippage needs a tick size`.
- **An order larger than the margin.** It is cancelled with reason `margin` when it would fill, so a strategy that sizes its orders too big shows no trades at all. When a run has no trades, check the size against the balance.
- **Costs in the paper broker and in a backtest.** They are the same code; give both the same config if you want to compare them.

## Related

- [Trade on a simulated account](paper-broker.md)
- [Choose how orders fill inside a bar](../80-backtest/fill-policy.md)
- [Read every metric and how it is computed](../80-backtest/metrics.md)
- [Run backtests from the command line](../80-backtest/cli.md)
