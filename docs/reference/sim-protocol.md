# nxaiTick simulator protocol, version 0

The simulator is a second WebAssembly module, `nxt-sim-wasm`, next to the chart core. It holds a **paper broker**, which trades live bars and ticks the host sends, and a **backtester**, which runs a strategy over a bar history. It draws nothing: a host shows its orders, position and trades on the chart through the chart core's trading overlay (see [protocol.md, Trading overlay](protocol.md#trading-overlay)): the host turns OrderUpdate, PositionUpdate and a BacktestResult's trades into SetOrderLine, SetPositionLine and SetTrades, and the overlay's drag and click events into OrderModify, OrderCancel and PositionClose.

A host and the simulator exchange byte buffers in the format of the chart core: the same 8-byte headers, little-endian fields, 8-byte alignment, padded strings and status codes. Read [protocol.md](protocol.md), sections "Encoding", "Alignment" and "Strings", first; this document only adds what differs.

| Buffer | Direction | Holds |
|---|---|---|
| Input | host to simulator | **Commands**: settings, bars and ticks, orders, backtests, strategy replies |
| Events | simulator to host | **Events**: orders, fills, the position, the account, backtest progress and results, strategy calls, refusals |

There is no display list.

## Numbers

Every money amount, price, quantity, rate and multiple is an **i64 fixed-point number with 8 decimals**: the field holds the value times 10⁸. 1 is `100000000` (`00 E1 F5 05 00 00 00 00`), 0.0004 is `40000`. The simulator computes in these units with no floating point, so the same commands give the same bytes on every machine. Times are i64 milliseconds since the Unix epoch, UTC.

A price field that is not used is 0.

## Tags

| Range | Use |
|---|---|
| `0x0060`–`0x0068` | Commands (host to simulator) |
| `0x0260`–`0x0267` | Events (simulator to host) |

No tag here is also a tag of the chart protocol, so a buffer sent to the wrong module is refused with `UnknownTag` at its first message.

## C functions

The functions have the shape of the chart core's, with the prefix `nxs_`. Engines are named by `u32` handles from one table; a handle that is 0, freed or made up is refused, never dereferenced. Calls are safe from any thread.

```c
uint32_t nxs_abi_version(void);                     // 0
uint32_t nxs_engine_new(void);                      // 0 when no engine can be made
void     nxs_engine_free(uint32_t engine);
uint8_t *nxs_input_reserve(uint32_t engine, uint32_t len);
uint32_t nxs_input_submit(uint32_t engine, uint32_t len);   // a status
uint32_t nxs_step(uint32_t engine, uint32_t max_bars);      // a status
uint32_t nxs_events_len(uint32_t engine);
const uint8_t *nxs_events_ptr(uint32_t engine);
```

- `nxs_input_reserve` and `nxs_input_submit` follow the chart core's rules, with one difference: the largest buffer is 128 MiB (2²⁷ bytes), room for about 2.7 million bars.
- `nxs_input_submit` checks the whole buffer before it applies anything. A buffer with an error in any message changes nothing and returns that error's status. Once it decodes, the commands are applied in order. A command the simulator refuses for what it asks (an unknown order, a bar out of time order, bad settings) sends a [SimRejected](#0x0267-simrejected) event and does not stop the commands after it; the status is still `Ok`.
- `nxs_step` runs the backtest in progress, if any, for at most `max_bars` bars (0: until it ends or waits for a [StrategyReply](#0x0068-strategyreply)). Then it **closes the events buffer**: from that point `nxs_events_len` and `nxs_events_ptr` give every event produced since the previous step, by submits and by this step. The buffer stays valid until the next `nxs_step` or `nxs_engine_free`. A host calls `nxs_step` after its submits even when no backtest runs, to read their events.

Status codes are those of the chart core: `Ok` 0, `Truncated` 1, `UnknownTag` 2, `BadPayload` 3, `BadEngine` 4, `TooLarge` 5 (from `nxs_step`, when the events do not fit in a `u32` length).

## Commands (host to simulator)

Every command has `flags` 0; anything else is `BadPayload`. A `payload_len` that is wrong for the command, a reserved field that is not 0, or a value outside its type's list is `BadPayload`.

### Order specification

OrderPlace and StrategyReply carry an order in 64 bytes:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `side` | u32 | 0 buy, 1 sell |
| 4 | `type` | u32 | 0 market, 1 limit, 2 stop, 3 stop-limit |
| 8 | `flags` | u32 | Bit 0 reduce-only, bit 1 stop-loss present, bit 2 take-profit present, bit 3 OCO group present. Other bits 0 |
| 12 | `oco` | u32 | OCO group; 0 unless bit 3 |
| 16 | `qty` | i64 | Quantity, rounded down to the quantity step |
| 24 | `price` | i64 | Limit price of a limit or stop-limit; trigger of a stop; 0 for a market |
| 32 | `trigger` | i64 | Trigger of a stop-limit; 0 otherwise |
| 40 | `stop_loss` | i64 | Stop-loss price; 0 unless bit 1 |
| 48 | `take_profit` | i64 | Take-profit price; 0 unless bit 2 |
| 56 | `tag` | u32 | The host's label, copied into fills and the report |
| 60 | `client_id` | u32 | The host's number for the order, echoed in OrderUpdate |

A stop-loss and a take-profit are attached exits: when the order fills, the broker places a stop and a limit on the other side, reduce-only and in one OCO group, and they appear as orders of their own with roles stop-loss and take-profit. Prices that are 0 or negative and a quantity that rounds to 0 are refused by the broker ([SimRejected](#0x0267-simrejected) code 2), not by the decoder.

### `0x0060` SimConfigure

Account, costs and fill rules. They reset the paper broker (orders, position and account start again; the bar history is kept) and apply to every later BacktestRun. Before the first SimConfigure the settings are a balance of 10000, leverage 1, no costs and the `conservative` fill policy.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `balance` | i64 | Starting cash. > 0 |
| 8 | `leverage` | i64 | ≥ 1 |
| 16 | `maintenance_rate` | i64 | Maintenance margin rate, ≥ 0 |
| 24 | `maker_fee_rate` | i64 | Fee rate of fills that rest on the book |
| 32 | `taker_fee_rate` | i64 | Fee rate of fills that take liquidity |
| 40 | `fixed_fee` | i64 | Fee per fill |
| 48 | `spread` | i64 | Full spread; half is paid on each side |
| 56 | `tick_size` | i64 | Price step; 0 for none |
| 64 | `qty_step` | i64 | Quantity step; 0 for none |
| 72 | `slippage_kind` | u32 | 0 none, 1 ticks, 2 a multiple of the ATR |
| 76 | `slippage_n` | u32 | Ticks for kind 1; the ATR length for kind 2; 0 for kind 0 |
| 80 | `atr_mult` | i64 | The ATR multiple for kind 2; 0 otherwise |
| 88 | `position_mode` | u32 | 0 netting, 1 hedged |
| 92 | `policy_len` | u32 | ≤ 64 |
| 96 | `currency_len` | u32 | ≤ 64 |
| 100 | reserved | u32 | 0 |
| 104 | `policy` | bytes | A fill-policy preset name, see `fill-policies.md`; empty for `conservative` |
| 104 + pad8(`policy_len`) | `currency` | bytes | A label for the account currency, echoed in AccountUpdate |

`payload_len` is `104 + pad8(policy_len) + pad8(currency_len)`. Settings the broker finds inconsistent (leverage below 1, a negative rate, tick slippage with no tick size, an unknown preset) are refused with code 1 and change nothing. Position mode 1 is refused with code 9: version 0 nets every fill into one position.

After a SimConfigure the simulator sends a PositionUpdate and an AccountUpdate.

Example: 10000 USDT, maker 0.02 %, taker 0.04 %, tick 0.01, quantity step 0.001, two ticks of slippage, the `conservative` preset.

```
60 00  00 00  80 00 00 00    tag 0x0060, flags 0, payload_len 128
00 10 A5 D4 E8 00 00 00      balance           10000
00 E1 F5 05 00 00 00 00      leverage          1
00 00 00 00 00 00 00 00      maintenance_rate  0
20 4E 00 00 00 00 00 00      maker_fee_rate    0.0002
40 9C 00 00 00 00 00 00      taker_fee_rate    0.0004
00 00 00 00 00 00 00 00      fixed_fee         0
00 00 00 00 00 00 00 00      spread            0
40 42 0F 00 00 00 00 00      tick_size         0.01
A0 86 01 00 00 00 00 00      qty_step          0.001
01 00 00 00                  slippage_kind     1 (ticks)
02 00 00 00                  slippage_n        2 ticks
00 00 00 00 00 00 00 00      atr_mult          0
00 00 00 00                  position_mode     0 (netting)
0C 00 00 00                  policy_len        12
04 00 00 00                  currency_len      4
00 00 00 00                  reserved
63 6F 6E 73 65 72 76 61      "conservative" and 4 bytes of padding
74 69 76 65 00 00 00 00
55 53 44 54 00 00 00 00      "USDT" and 4 bytes of padding
```

### `0x0061` SimBars

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `mode` | u32 | 0 replace the history; 1 trade |
| 4 | `count` | u32 | Number of bars |
| 8 | bars | 48 bytes each | `time` i64, then `open`, `high`, `low`, `close`, `volume` as i64 fixed point |

`payload_len` is `8 + 48 × count`. Times strictly increase. Every bar has positive prices, `low ≤ open, close ≤ high`, and a volume ≥ 0. A bar that breaks one of these makes the whole message `BadPayload`, in both modes.

- **Mode 0** replaces the history that backtests run on. The paper broker does not see these bars.
- **Mode 1** sends each bar through the paper broker in order, then appends it to the history. The first bar must be later than the paper broker's last bar or tick and later than the last bar of the history; if not, nothing happens and a SimRejected with code 3 is sent. After each bar the simulator sends what changed: fills, order updates, the position, the account.

Example: one bar to trade.

```
61 00  00 00  38 00 00 00    tag 0x0061, flags 0, payload_len 56
01 00 00 00                  mode   1 (trade)
01 00 00 00                  count  1
00 A8 DA 76 9B 01 00 00      time   2026-01-01 00:00 UTC
00 E4 0B 54 02 00 00 00      open   100
80 9E A1 92 02 00 00 00      high   110.5
80 F3 10 51 02 00 00 00      low    99.5
40 C1 56 73 02 00 00 00      close  105.25
00 B0 8E F0 1B 00 00 00      volume 1200
```

### `0x0062` SimTick

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `time` | i64 | Later than the paper broker's last bar or tick, else SimRejected code 3 |
| 8 | `price` | i64 | > 0 |
| 16 | `size` | i64 | ≥ 0 |

One trade for the paper broker, processed as a bar whose open, high, low and close are `price`. It is not added to the history. Then the simulator sends what changed.

```
62 00  00 00  18 00 00 00    tag 0x0062, flags 0, payload_len 24
30 1D DB 76 9B 01 00 00      time   2026-01-01 00:00:30 UTC
80 39 D4 74 02 00 00 00      price  105.5
40 78 7D 01 00 00 00 00      size   0.25
```

### `0x0063` OrderPlace

One [order specification](#order-specification), 64 bytes. The paper broker places it; it can fill from the next bar or tick on, or at once for a market order under a policy that fills market orders at the decision bar's close. The simulator sends an OrderUpdate with the new order's number (status working, or filled with its Fill before it).

A refused order is reported twice: an OrderUpdate with `order_id` `0xFFFFFFFFFFFFFFFF`, status 3 (rejected) and the host's `client_id`, so a pending order line can be removed, then a SimRejected with code 2 and `ref` = `client_id`.

Example: buy 0.5 at 100 with a stop-loss at 95, host number 17.

```
63 00  00 00  40 00 00 00    tag 0x0063, flags 0, payload_len 64
00 00 00 00                  side         0 (buy)
01 00 00 00                  type         1 (limit)
02 00 00 00                  flags        bit 1: stop-loss
00 00 00 00                  oco          0
80 F0 FA 02 00 00 00 00      qty          0.5
00 E4 0B 54 02 00 00 00      price        100
00 00 00 00 00 00 00 00      trigger      0
00 7F 3E 36 02 00 00 00      stop_loss    95
00 00 00 00 00 00 00 00      take_profit  0
00 00 00 00                  tag          0
11 00 00 00                  client_id    17
```

### `0x0064` OrderModify

Changes a working order of the paper broker between bars: what a dragged order line or a dragged stop line sends. The order keeps its number, its type and its place in the queue.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `order_id` | u64 | A working order |
| 8 | `flags` | u32 | Bit 0 price, bit 1 trigger, bit 2 qty, bit 3 set stop-loss, bit 4 set take-profit, bit 5 remove stop-loss, bit 6 remove take-profit. Other bits 0; bits 3 and 5, or 4 and 6, not both |
| 12 | reserved | u32 | 0 |
| 16 | `price` | i64 | New limit price (limit, stop-limit) or trigger (stop); 0 unless bit 0 |
| 24 | `trigger` | i64 | New trigger of a stop-limit; 0 unless bit 1 |
| 32 | `qty` | i64 | New quantity, rounded down to the step; 0 unless bit 2 |
| 40 | `stop_loss` | i64 | 0 unless bit 3 |
| 48 | `take_profit` | i64 | 0 unless bit 4 |

The stop-loss and take-profit bits change what an entry order will attach when it fills; they are refused (code 2) on any other order. To move the stop of an open position, modify its stop-loss order: its number is in PositionUpdate. An order that is not working is refused with code 4; a market order's price, a trigger on anything but a stop-limit, and prices or a quantity that are not positive with code 2. A refused change leaves the order as it was. The simulator sends the order's OrderUpdate and, when an exit moved, a PositionUpdate.

```
64 00  00 00  38 00 00 00    tag 0x0064, flags 0, payload_len 56
03 00 00 00 00 00 00 00      order_id     3
01 00 00 00                  flags        bit 0: price
00 00 00 00                  reserved
80 31 25 45 02 00 00 00      price        97.5
00 00 00 00 00 00 00 00      trigger
00 00 00 00 00 00 00 00      qty
00 00 00 00 00 00 00 00      stop_loss
00 00 00 00 00 00 00 00      take_profit
```

### `0x0065` OrderCancel

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `order_id` | u64 | A working order, or `0xFFFFFFFFFFFFFFFF` for every working order |

An order that is not working is refused with code 4.

```
65 00  00 00  08 00 00 00    tag 0x0065, flags 0, payload_len 8
FF FF FF FF FF FF FF FF      order_id  all working orders
```

### `0x0066` PositionClose

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `qty` | i64 | ≥ 0. 0, or at least the position's size, closes all of it |
| 8 | `client_id` | u32 | The host's number for the closing order |
| 12 | reserved | u32 | 0 |

Places a reduce-only market order on the other side; closing all of it also cancels the position's exits once it fills. With no position the command is refused with code 2.

```
66 00  00 00  10 00 00 00    tag 0x0066, flags 0, payload_len 16
00 2D 31 01 00 00 00 00      qty        0.2
12 00 00 00                  client_id  18
00 00 00 00                  reserved
```

### `0x0067` BacktestRun

Starts a backtest over the history's bars with `from_ms ≤ time ≤ to_ms`, with the settings of the last SimConfigure. It runs during later `nxs_step` calls. A BacktestRun while another runs cancels the old one, whose BacktestResult has status 2.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `request_id` | u32 | The host's number for the run, in every event about it |
| 4 | `flags` | u32 | Bit 0: close an open position at the last close. Other bits 0 |
| 8 | `from_ms` | i64 | ≤ `to_ms` |
| 16 | `to_ms` | i64 | |
| 24 | `periods_per_year` | u64 | For annualized metrics; 0 derives it from the spacing of the first two bars |
| 32 | `name_len` | u32 | 1 to 64 |
| 36 | `params_len` | u32 | ≤ 65536 |
| 40 | `name` | bytes | The strategy |
| 40 + pad8(`name_len`) | `params` | bytes | JSON |

`payload_len` is `40 + pad8(name_len) + pad8(params_len)`.

| `name` | `params` |
|---|---|
| `sma-cross` | An object of numbers: `fast` (10), `slow` (30), `qty` (1). `fast` below `slow` |
| `rsi-reversion` | `length` (14), `lower` (30), `exit` (50), `qty` (1). Levels 0 to 100 |
| `donchian` | `entry` (20), `exit` (10), `qty` (1) |
| `host` | `{"name": "…", "params": {"key": "value", …}}`: a strategy the host runs, see [StrategyCall](#0x0266-strategycall). The name and the string parameters are written into the report as given |

These are the strategies, parameter names, defaults and checks of the `nxt backtest` command. Lengths are whole numbers from 1. Empty `params` is `{}`. An unknown name is refused with code 7, an unknown parameter, a value of the wrong type or a value out of range with code 8; then the run ends at once with a BacktestResult of status 1 and the same message. Every BacktestRun ends with exactly one BacktestResult.

Example: request 5, SMA cross with a fast length of 10 and the other parameters at their defaults, over the whole history.

```
67 00  00 00  48 00 00 00    tag 0x0067, flags 0, payload_len 72
05 00 00 00                  request_id        5
01 00 00 00                  flags             bit 0: close_at_end
00 00 00 00 00 00 00 80      from_ms           the earliest
FF FF FF FF FF FF FF 7F      to_ms             the latest
00 00 00 00 00 00 00 00      periods_per_year  0 (from the bar spacing)
09 00 00 00                  name_len          9
0B 00 00 00                  params_len        11
73 6D 61 2D 63 72 6F 73      "sma-cross" and 7 bytes of padding
73 00 00 00 00 00 00 00
7B 22 66 61 73 74 22 3A      {"fast":10} and 5 bytes of padding
31 30 7D 00 00 00 00 00
```

### `0x0068` StrategyReply

A host strategy's decision on one bar: the answer to a StrategyCall.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `request_id` | u32 | The run's number |
| 4 | `count` | u32 | Number of actions |
| 8 | `bar_index` | u32 | The bar of the StrategyCall it answers |
| 12 | reserved | u32 | 0 |
| 16 | actions | 80 bytes each | See below |

Each action:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `kind` | u32 | 1 place, 2 cancel, 3 cancel all, 4 close the position |
| 4 | reserved | u32 | 0 |
| 8 | `order_id` | u64 | The order to cancel (kind 2); 0 otherwise |
| 16 | order | 64 bytes | An [order specification](#order-specification) for kind 1; for kind 4 only `qty` (0 closes all); all 0 for kinds 2 and 3 |

The actions are applied in order, as a Rust strategy's calls would be, and then the bar ends. A reply that answers no waiting call (another run, another bar, or no call) is refused with code 6 and changes nothing. An action the broker refuses sends a SimRejected (code 2 or 4, `ref` = `request_id`); the actions after it still apply.

Example: on bar 30 of run 5, sell 1 at market.

```
68 00  00 00  60 00 00 00    tag 0x0068, flags 0, payload_len 96
05 00 00 00                  request_id  5
01 00 00 00                  count       1
1E 00 00 00                  bar_index   30
00 00 00 00                  reserved
01 00 00 00                  kind        1 (place)
00 00 00 00                  reserved
00 00 00 00 00 00 00 00      order_id    0
01 00 00 00                  side        1 (sell)
00 00 00 00                  type        0 (market)
00 00 00 00                  flags       0
00 00 00 00                  oco         0
00 E1 F5 05 00 00 00 00      qty         1
00 00 00 00 00 00 00 00      price
00 00 00 00 00 00 00 00      trigger
00 00 00 00 00 00 00 00      stop_loss
00 00 00 00 00 00 00 00      take_profit
00 00 00 00                  tag         0
1E 00 00 00                  client_id   30
```

## Events (simulator to host)

A host that does not know an event tag skips the message.

### `0x0260` OrderUpdate

Sent when a paper order appears or any field below changes.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `order_id` | u64 | `0xFFFFFFFFFFFFFFFF` for a refused OrderPlace |
| 8 | `client_id` | u32 | From the order specification; 0 for orders the broker made (exits, liquidations) |
| 12 | `status` | u32 | 0 working, 1 filled, 2 cancelled, 3 rejected |
| 16 | `cancel_reason` | u32 | 0 none, 1 by the host, 2 OCO, 3 the position went flat, 4 margin |
| 20 | `role` | u32 | 0 entry, 1 stop-loss, 2 take-profit, 3 liquidation, 4 end of data |
| 24 | `side` | u32 | 0 buy, 1 sell |
| 28 | `type` | u32 | 0 market, 1 limit, 2 stop, 3 stop-limit |
| 32 | `qty` | i64 | |
| 40 | `price` | i64 | As in the order specification |
| 48 | `trigger` | i64 | |
| 56 | `stop_loss` | i64 | What an entry attaches; 0 for none |
| 64 | `take_profit` | i64 | |
| 72 | `flags` | u32 | Bit 0 reduce-only, bit 1 triggered (a stop-limit whose trigger was reached) |
| 76 | `tag` | u32 | |

```
60 02  00 00  50 00 00 00    tag 0x0260, flags 0, payload_len 80
03 00 00 00 00 00 00 00      order_id       3
11 00 00 00                  client_id      17
00 00 00 00                  status         0 (working)
00 00 00 00                  cancel_reason  0
00 00 00 00                  role           0 (entry)
00 00 00 00                  side           0 (buy)
01 00 00 00                  type           1 (limit)
80 F0 FA 02 00 00 00 00      qty            0.5
00 E4 0B 54 02 00 00 00      price          100
00 00 00 00 00 00 00 00      trigger        0
00 7F 3E 36 02 00 00 00      stop_loss      95
00 00 00 00 00 00 00 00      take_profit    0
00 00 00 00                  flags          0
00 00 00 00                  tag            0
```

### `0x0261` Fill

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `order_id` | u64 | `0xFFFFFFFFFFFFFFFF` for a liquidation |
| 8 | `time` | i64 | Time of the bar or tick that filled it |
| 16 | `side` | u32 | |
| 20 | `role` | u32 | As in OrderUpdate |
| 24 | `liquidity` | u32 | 0 maker, 1 taker |
| 28 | `tag` | u32 | |
| 32 | `qty` | i64 | |
| 40 | `price` | i64 | After spread and slippage |
| 48 | `fee` | i64 | |
| 56 | `realized` | i64 | Profit or loss this fill closed, before the fee |

```
61 02  00 00  40 00 00 00    tag 0x0261, flags 0, payload_len 64
03 00 00 00 00 00 00 00      order_id   3
60 92 DB 76 9B 01 00 00      time       2026-01-01 00:01 UTC
00 00 00 00                  side       0 (buy)
00 00 00 00                  role       0 (entry)
00 00 00 00                  liquidity  0 (maker)
00 00 00 00                  tag        0
80 F0 FA 02 00 00 00 00      qty        0.5
00 E4 0B 54 02 00 00 00      price      100
40 42 0F 00 00 00 00 00      fee        0.01
00 00 00 00 00 00 00 00      realized   0
```

### `0x0262` PositionUpdate

Sent when any field changes; with a position open that is every bar, since the mark moves.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `qty` | i64 | Signed: negative is short, 0 flat |
| 8 | `avg_price` | i64 | 0 when flat |
| 16 | `unrealized` | i64 | At `mark` |
| 24 | `mark` | i64 | The last close or tick price; 0 before the first |
| 32 | `stop_loss_order` | u64 | The working stop-loss order; `0xFFFFFFFFFFFFFFFF` for none |
| 40 | `stop_loss` | i64 | Its trigger; 0 for none |
| 48 | `take_profit_order` | u64 | The working take-profit order; `0xFFFFFFFFFFFFFFFF` for none |
| 56 | `take_profit` | i64 | Its limit price; 0 for none |

```
62 02  00 00  40 00 00 00    tag 0x0262, flags 0, payload_len 64
80 F0 FA 02 00 00 00 00      qty                0.5 (long)
00 E4 0B 54 02 00 00 00      avg_price          100
C0 68 78 04 00 00 00 00      unrealized         0.75
80 B5 FC 5C 02 00 00 00      mark               101.5
04 00 00 00 00 00 00 00      stop_loss_order    4
00 7F 3E 36 02 00 00 00      stop_loss          95
FF FF FF FF FF FF FF FF      take_profit_order  none
00 00 00 00 00 00 00 00      take_profit        0
```

### `0x0263` AccountUpdate

Sent when a number changes. All amounts are at the mark of PositionUpdate.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `balance` | i64 | Cash: starting balance plus realized results minus fees |
| 8 | `equity` | i64 | Balance plus the unrealized result |
| 16 | `realized` | i64 | Sum of realized results |
| 24 | `fees` | i64 | Sum of fees |
| 32 | `initial_margin` | i64 | `|cost basis| ÷ leverage` |
| 40 | `free_margin` | i64 | Equity above the maintenance requirement |
| 48 | `available` | i64 | Equity above the initial margin: what new positions can use |
| 56 | `currency_len` | u32 | |
| 60 | reserved | u32 | 0 |
| 64 | `currency` | bytes | From SimConfigure |

```
63 02  00 00  48 00 00 00    tag 0x0263, flags 0, payload_len 72
C0 CD 95 D4 E8 00 00 00      balance         9999.99
80 36 0E D9 E8 00 00 00      equity          10000.74
00 00 00 00 00 00 00 00      realized        0
40 42 0F 00 00 00 00 00      fees            0.01
00 F2 05 2A 01 00 00 00      initial_margin  50
40 EB C1 D8 E8 00 00 00      free_margin     10000.69
80 44 08 AF E7 00 00 00      available       9950.74
04 00 00 00                  currency_len    4
00 00 00 00                  reserved
55 53 44 54 00 00 00 00      "USDT" and 4 bytes of padding
```

### `0x0264` BacktestProgress

Sent once per `nxs_step` while a backtest runs, before that step's StrategyCall or BacktestResult.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `request_id` | u32 | |
| 4 | reserved | u32 | 0 |
| 8 | `bars_done` | u64 | Bars that have ended |
| 16 | `bars_total` | u64 | Bars in the run |

```
64 02  00 00  18 00 00 00    tag 0x0264, flags 0, payload_len 24
05 00 00 00                  request_id  5
00 00 00 00                  reserved
00 10 00 00 00 00 00 00      bars_done   4096
A0 86 01 00 00 00 00 00      bars_total  100000
```

### `0x0265` BacktestResult

The end of a run.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `request_id` | u32 | |
| 4 | `status` | u32 | 0 done, 1 error, 2 cancelled by a later BacktestRun |
| 8 | `byte_len` | u32 | |
| 12 | reserved | u32 | 0 |
| 16 | text | bytes | Status 0: the report as canonical JSON (format `nxaitick-backtest/1`), byte for byte what `nxt backtest --json` writes for the same bars, strategy and settings. Otherwise a message |

```
65 02  00 00  30 00 00 00    tag 0x0265, flags 0, payload_len 48
05 00 00 00                  request_id  5
02 00 00 00                  status      2 (cancelled)
20 00 00 00                  byte_len    32
00 00 00 00                  reserved
63 61 6E 63 65 6C 6C 65      "cancelled by a later BacktestRun"
64 20 62 79 20 61 20 6C
61 74 65 72 20 42 61 63
6B 74 65 73 74 52 75 6E
```

### `0x0266` StrategyCall

A bar of a `host` run has begun: the broker has filled what the bar fills, and the run waits for a StrategyReply for `bar_index`. Later steps send nothing more for the run until that reply arrives (a BacktestProgress each). The host computes its indicators from the bars of the calls, as a Rust strategy reads them from its context.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `request_id` | u32 | |
| 4 | `bar_index` | u32 | Index of the bar in the run, from 0 |
| 8 | `time` | i64 | The bar |
| 16 | `open` | i64 | |
| 24 | `high` | i64 | |
| 32 | `low` | i64 | |
| 40 | `close` | i64 | |
| 48 | `volume` | i64 | |
| 56 | `position_qty` | i64 | Signed |
| 64 | `avg_price` | i64 | 0 when flat |
| 72 | `balance` | i64 | |
| 80 | `equity` | i64 | At the bar's close |
| 88 | `working_count` | u32 | |
| 92 | reserved | u32 | 0 |
| 96 | orders | 40 bytes each | `order_id` u64, `client_id` u32, `side` u32, `type` u32, `role` u32, `qty` i64, `price` i64 (limit price, or a stop's trigger) |

Example: bar 30 of run 5, long 1 at 98, with the position's stop-loss working at 95.

```
66 02  00 00  88 00 00 00    tag 0x0266, flags 0, payload_len 136
05 00 00 00                  request_id     5
1E 00 00 00                  bar_index      30
40 1F F6 76 9B 01 00 00      time           2026-01-01 00:30 UTC
00 E4 0B 54 02 00 00 00      open           100
00 C5 01 5A 02 00 00 00      high           101
00 03 16 4E 02 00 00 00      low            99
80 D4 06 57 02 00 00 00      close          100.5
00 8C 86 47 00 00 00 00      volume         12
00 E1 F5 05 00 00 00 00      position_qty   1
00 22 20 48 02 00 00 00      avg_price      98
00 10 A5 D4 E8 00 00 00      balance        10000
80 C2 8B E3 E8 00 00 00      equity         10002.5
01 00 00 00                  working_count  1
00 00 00 00                  reserved
07 00 00 00 00 00 00 00      order_id       7
00 00 00 00                  client_id      0
01 00 00 00                  side           1 (sell)
02 00 00 00                  type           2 (stop)
01 00 00 00                  role           1 (stop-loss)
00 E1 F5 05 00 00 00 00      qty            1
00 7F 3E 36 02 00 00 00      price          95
```

### `0x0267` SimRejected

A command the simulator decoded but would not carry out.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `tag` | u32 | The command's tag |
| 4 | `code` | u32 | 1 bad settings, 2 bad order, 3 bad bar, 4 unknown order, 5 overflow, 6 unexpected reply, 7 unknown strategy, 8 bad parameters, 9 not supported |
| 8 | `ref` | u32 | The command's `client_id` or `request_id`, else 0 |
| 12 | `byte_len` | u32 | |
| 16 | message | bytes | For people, not for parsing |

```
67 02  00 00  28 00 00 00    tag 0x0267, flags 0, payload_len 40
65 00 00 00                  tag        0x0065 (OrderCancel)
04 00 00 00                  code       4 (unknown order)
00 00 00 00                  ref        0
16 00 00 00                  byte_len   22
6F 72 64 65 72 20 39 20      "order 9 is not working" and 1 byte of padding
69 73 20 6E 6F 74 20 77
6F 72 6B 69 6E 67 00 00
```

## Determinism

A backtest's report depends only on the bars, the strategy, its parameters and the settings: the simulator, the `nxt` command line and the `nxt-backtest` library give the same bytes, natively and in WebAssembly. A `host` strategy that places the same orders as a built-in one gives the same report but for the name and parameters, which come from its `params`.
