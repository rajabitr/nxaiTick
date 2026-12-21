# Fill policies

How the simulated broker (`nxt-sim`) turns bars into fills, and the presets that fix the facts a bar does not tell. Everything here is implemented in `crates/nxt-sim` and checked by its tests.

## What a bar does not tell

A bar has four prices. It does not say which extreme came first, whether a price inside the range traded once or many times, or what a market order placed "now" would have paid. A backtest has to assume these things, and different assumptions give different trades. A fill policy writes the assumptions down, so a result always names the rules that produced it.

## The cycle

1. The strategy decides after a bar closes. It sees that bar and the bars before it, never a later one.
2. Orders it places then can fill from the next bar on. The one exception: under a policy with `market = decision-close`, a market order fills at once, at the close of the bar just decided on.
3. The broker processes the next bar in two steps:
   - **Open.** Market orders fill at the open. Then every resting order that the open has already passed (a *gap*) fills, at the price the policy gives for gaps. Then the margin check runs at the open.
   - **Path.** The broker walks the bar as three straight moves: open → first extreme → second extreme → close. Along each move it fills orders in the order price reaches them. A fill can create new orders (the stop-loss and take-profit of an entry); they join the walk from the point where they were created, if the policy lets them fill on this bar.
4. At the close the broker marks the position, runs the margin check once more and records equity.

At the same price, the order of processing is: liquidation, market orders, stops, limits; then the lower order number first.

## The rules a policy sets

| Rule | Values | Meaning |
|---|---|---|
| `market` | `next-open`, `decision-close` | When a market order fills. |
| `entry_limit_touch` | `inclusive`, `strict` | Whether a limit that opens or adds to a position fills when price touches it (`inclusive`) or only when price trades beyond it (`strict`). A strict limit still fills at its own price. |
| `exit_limit_touch` | `inclusive`, `strict` | The same for reduce-only limits, such as take-profits. |
| `path` | `adverse-first`, `favorable-first`, `nearest-first` | Which extreme the bar visits first. `adverse-first`: the one that hurts the position held after the open (low first for a long, high first for a short). `favorable-first`: the opposite. `nearest-first`: the extreme nearer to the open; on a tie, the low. Without a position after the open, the first two act as `nearest-first`. |
| `gap_stop` | `open`, `level` | Price of a stop that the open has passed: the open (worse than the stop) or the stop's own level. |
| `gap_entry_limit` | `open`, `level` | Price of an entry limit that the open has passed: the open (better than the limit) or the limit. |
| `gap_exit_limit` | `open`, `level` | The same for reduce-only limits. |
| `fill_bar_exits` | `all`, `stop-only`, `none` | Which exits of a resting entry (limit or stop) may fill on the bar the entry filled. The exits of a market entry filled at the open may always fill on that bar. |

`adverse-first` is what makes "a bar that touches both the stop and the target closes at the stop": the stop is on the side the walk visits first.

## Presets

| Preset | market | entry / exit limit | path | gap: stop, entry limit, exit limit | fill-bar exits |
|---|---|---|---|---|---|
| `conservative` (default) | next-open | inclusive / inclusive | adverse-first | open, level, level | stop-only |
| `optimistic` | next-open | inclusive / inclusive | favorable-first | level, open, open | all |
| `path` | next-open | inclusive / inclusive | nearest-first | open, open, open | all |
| `next-open` | next-open | inclusive / inclusive | adverse-first | level, level, level | all |
| `signal-close` | decision-close | inclusive / inclusive | adverse-first | level, level, level | all |
| `strict-trade-through` | next-open | strict / inclusive | adverse-first | open, level, open | none |

`conservative` never gives the trader a price better than the order asked for and always lets the stop win: market orders pay the next open, a gapped stop pays the open, a gapped limit gets only its own price, and on the bar a resting entry fills its stop may fill but its target may not.

`optimistic` is the mirror image and exists to measure how much a result depends on the unknown path. `path` is the common "open, nearer extreme, farther extreme, close" assumption with gaps at the open.

### Presets for the bergix engines

Three preset names are aliases of general presets, kept for comparison runs against an existing engine family:

| Name | Same as | Entry | Exits |
|---|---|---|---|
| `bergix-production` | `signal-close` | At the close of the signal bar. | Tested from the next bar. A bar that touches stop and target is a loss at the stop. Gaps are booked at the level. No costs. |
| `bergix-research` | `next-open` | At the open of the bar after the signal. | Tested from the entry bar on. Stop wins a two-sided bar. Gaps are booked at the level. |
| `bergix-ict` | `strict-trade-through` | A resting limit fills only when price trades strictly through it, at the limit; a market entry fills at the next open. | A limit entry's exits start on the next bar; a market entry's exits on the fill bar. Stop wins a two-sided bar. A gapped stop or target fills at the open. |

The broker reproduces the fill rules. Other behaviour of an engine you compare with may belong to the strategy or the report, not the broker, and must be set up there:

- **Time limits.** An engine that gives up on a trade after a number of bars: use `max_bars` in `SignalList`, which closes the trade at the close of that bar so it has a price.
- **Costs.** A fixed amount per trade: set `spread` to it (half on entry, half on exit). Slippage proportional to volatility: `Slippage::Atr`. An engine that books slippage as a cost in risk units rather than as a worse price gives slightly different money results while entry and exit times agree.
- **Results in R.** The trade list has `r_multiple` for every trade whose entry carried a stop-loss: net result ÷ (|entry − stop| × quantity).
- **Partial targets, break-even stops, session and expiry rules, limits on trades per day or session.** These are strategy rules. The broker provides the pieces (reduce-only orders, one-cancels-other groups, cancels), not the rules.
- **Re-entry.** `SignalList` accepts a signal on the exit bar itself if the position is already flat; an engine that looks for the next signal only from the following bar needs the strategy to skip that bar.

Whether each preset reproduces its engine trade for trade is **not yet verified**: that needs the engines' own runs on shared fixtures (see "Comparing with another engine").

## Order types

| Type | Fills |
|---|---|
| Market | At the open of the next bar, or at the decision bar's close under `decision-close`. Taker. |
| Limit | When price reaches the limit (touch or trade-through, by policy) at the limit price. Maker. A limit that is already marketable when it becomes active during a bar (a just-triggered stop-limit, an exit created by a fill) fills at the current price as a taker; a limit placed between bars that the next open has passed is treated as a gap. |
| Stop | When price reaches the trigger, at the trigger. Taker. |
| Stop-limit | When price reaches the trigger it becomes a limit; it fills at once (taker) if the limit is marketable there, otherwise later as a limit. |

Attached stop-loss and take-profit: when an entry fills, the broker places a reduce-only stop and a reduce-only limit for the quantity the fill opened, in their own one-cancels-other pair. Reduce-only orders are cut to the position size, and cancelled when the position is flat or turns to their side. Orders in the same user one-cancels-other group cancel each other when one fills.

## Costs

- **Spread.** Bar prices are taken as mid prices. Buys fill half a spread higher, sells half a spread lower. Applies to every fill except liquidations.
- **Slippage.** Taker fills only: a number of ticks, or a multiple of the ATR (Wilder's smoothing) as of the last bar that closed before the fill bar. No slippage until the ATR has enough bars.
- **Fees.** Maker or taker rate times the fill's value, plus a fixed fee per fill.

## Numbers and rounding

Money, prices and quantities are fixed point: a 64-bit integer of hundred-millionths. Products and quotients are computed exactly in 128 bits and rounded once:

| Quantity | Rounding |
|---|---|
| Fill value `price × quantity`, average prices, the share of the cost basis removed by a partial close | half to even |
| Fees, margin requirements, slippage, half spread | up |
| Prices moved by spread or slippage | to the tick, away from the trader |
| Order quantities | down to the quantity step |

The balance is always the initial balance plus realized results minus fees, to the last unit. Metrics such as Sharpe are `f64`, computed from these values in a fixed order with `libm`, so the JSON report is byte-identical on every target.

## Margin and liquidation

- Initial margin of a position: its entry value divided by the leverage. An entry fill that would leave equity below the initial margin is refused, and the order is cancelled.
- Maintenance requirement: `|quantity| × price × maintenance_rate`, plus the taker fee of closing the position at that price. `maintenance_rate + taker_fee_rate` must be below `1 / leverage`.
- The broker solves for the price at which equity meets the requirement and treats it like a stop of highest priority on the bar's path. A liquidation at that price leaves the balance at zero or above. A bar that opens beyond it liquidates at the open; that can leave the account below zero, and it is still recorded as a liquidation.
- An ordinary exit that would leave equity below zero is replaced by a liquidation at the same price.
- After every bar, free margin (equity minus the maintenance requirement) is zero or more, unless that bar liquidated the position or an earlier liquidation through a gap left the flat account below zero.

## Trades

With one netted position, a trade starts when the position leaves zero and ends when it returns to zero or changes side. A fill that turns a long into a short closes one trade and opens the next; its fee is split between them in proportion to quantity. A trade's exit reason is the role of the fill that closed it: `signal` (an order of the strategy), `stop_loss`, `take_profit`, `liquidation` or `end_of_data`.

## Comparing with another engine

`nxt-backtest` reads three CSV formats, all with a header line:

| File | Columns |
|---|---|
| Bars | `time_ms,open,high,low,close,volume` |
| Signals | `time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars` |
| Expected trades | `entry_time_ms,side,entry_price,exit_time_ms,exit_price,exit_reason` |

Feed the same bars and signals to both engines, write the other engine's trades as expected trades, run `SignalList` under the matching preset and call `compare_trades`. An empty list of mismatches means the trade lists agree, trade for trade, on times, prices, sides and exit reasons. `crates/nxt-backtest/tests/fixtures/hand-*.csv` is a worked example whose expected trades were computed by hand.
