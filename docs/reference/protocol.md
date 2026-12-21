# nxaiTick protocol, version 0

A host and the core exchange byte buffers. This document is enough to write a host in any language.

There are three kinds of buffer, and all three are built the same way:

| Buffer | Direction | Holds |
|---|---|---|
| Input | host to core | **Commands**: the size of the drawing area, data, pointer and wheel input, answers to requests |
| Display list | core to host | **Draw operations**: one frame to paint |
| Events | core to host | **Events**: what the core asks of the host besides painting |

## Encoding

- All integers and floats are little-endian.
- A buffer is zero or more **messages**, back to back. An empty buffer is valid.
- A message is an 8-byte **header** followed by a **payload**.

| Bytes | Field | Type | Notes |
|---|---|---|---|
| 0–1 | `tag` | u16 | What the message is. Never 0 |
| 2–3 | `flags` | u16 | 0 in a command, except bit 0 of [Invalidate](#0x0009-invalidate). Written as 0 and ignored in a draw operation and in an event |
| 4–7 | `payload_len` | u32 | Payload size in bytes. Always a multiple of 8 |

### Alignment

The header is 8 bytes and every payload is a multiple of 8 bytes, so every message starts at an offset that is a multiple of 8 **from the start of the buffer**. Inside a message, every 32-bit field defined in this document is at a multiple of 4 from the start of the buffer, and every 64-bit field is at a multiple of 8.

Version 0 makes **no guarantee about the alignment of the buffer's own address**. These offsets are relative; the address they are added to may be odd. A host must therefore read fields in a way that is safe for unaligned addresses. In JavaScript, use `DataView`, not a `Float32Array` or `Uint32Array` placed over the buffer.

### Strings

Nine messages carry strings in this way. `TextMetrics`, `AddCustomSource`, `AddCompare`, `ImportDrawings`, `Text`, `MeasureText`, `SourceError` and `Exported` carry one, as the last thing in the payload, with a length field among the fixed fields before it. `SetSymbol` carries two, one after the other, each with its own length field and its own padding.

- The string is `byte_len` bytes of UTF-8. `byte_len` counts bytes, not characters.
- After the string come zero bytes up to the next multiple of 8. `pad8(n)` in this document means `n` rounded up to a multiple of 8, so the string and its padding take `pad8(byte_len)` bytes. A string of 5 bytes is followed by 3 zero bytes. A string of 8 bytes, or of 0, is followed by none.
- There is no terminator. A string may contain any character, U+0000 included; only `byte_len` says where it ends.
- `payload_len` must equal the size of the fixed fields plus `pad8(byte_len)`. Every padding byte must be 0. The bytes must be valid UTF-8. A message that breaks one of these is invalid (`BadPayload`).
- `byte_len + 7` can be larger than a 32-bit number holds, so work out `pad8` in a wider type.

### Tags

| Range | Use |
|---|---|
| `0x0000` | Invalid. No message has this tag |
| `0x0001`–`0x00FF` | Commands (host to core) |
| `0x0101`–`0x01FF` | Draw operations (core to host) |
| `0x0201`–`0x02FF` | Events (core to host) |

Tag 0 is never assigned. The core rejects it in a command buffer with `UnknownTag`, so a zero-filled buffer is never accepted as commands. The core never writes it in a display list or in an events buffer.

## Versioning

`nxt_abi_version()` returns the protocol version. A host must refuse to run against a core that reports a version it does not know.

Version 0 uses one number for both the wire format and the C function signatures.

**The version stays 0 until the first public release.** While it is 0, the format may change between any two commits: a message may get a new layout, and a message or a function may be added or removed, with no change of the number. So a host and a core are always built from the same commit, and a version-0 host must not be paired with a core from another commit.

Three rules already hold and become the compatibility rules when the version leaves 0:

- A core that does not know a command returns `UnknownTag`.
- A host that does not know a draw tag or an event tag skips the message.
- A host that does not know a status code treats it as a failure.

## Commands (host to core)

Tags `0x0001`–`0x00FF`.

`flags` must be 0 in every command except Invalidate, which defines bit 0. A command with a flag bit it does not define is rejected with `BadPayload`: any non-zero `flags` on another command, and any bit other than bit 0 on Invalidate.

### `0x0001` Resize

The drawing area changed.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `width` | f32 | CSS pixels, finite, ≥ 0 |
| 4 | `height` | f32 | CSS pixels, finite, ≥ 0 |
| 8 | `dpr` | f32 | Device pixel ratio, finite, > 0 |
| 12 | `reserved` | u32 | Must be 0 |

`payload_len` is 16. With the header, a Resize message is 24 bytes.

A Resize that breaks a rule in the table, or whose `payload_len` is not 16, is rejected with `BadPayload`.

A host that changes the size of its surfaces loses what was painted on them. After a Resize the next frame therefore repaints every layer, also when `width`, `height` and `dpr` are the same as before.

Example: an 800 × 400 area at device pixel ratio 2.

```
01 00  00 00  10 00 00 00    tag 0x0001, flags 0, payload_len 16
00 00 48 44                  width    800.0
00 00 C8 43                  height   400.0
00 00 00 40                  dpr      2.0
00 00 00 00                  reserved
```

### `0x0002` SetBars

Replaces the series with these bars. A `count` of 0 clears it.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of bars. May be 0 |
| 4 | `price_precision` | u32 | Decimal places of a price label, 0 to 12, or `0xFFFFFFFF` to let the core choose |
| 8 | `interval_ms` | i64 | Nominal time from one bar to the next, in milliseconds. Greater than 0 |
| 16 + 48·i | `time_ms` | i64 | Opening time of bar `i`, in milliseconds since the Unix epoch (UTC). Greater than the `time_ms` of bar `i − 1` |
| 24 + 48·i | `open`, `high`, `low`, `close`, `volume` | 5 × f64 | Bar `i`. Each is finite |

`payload_len` is `16 + 48 × count`.

- **Count.** `payload_len` must equal `16 + 48 × count`, and must be at least 16. `48 × count` can be larger than a 32-bit number holds, so work it out in a wider type.
- **Order.** Times strictly increase: no two bars have the same time, and no bar is earlier than the one before it. Times are signed; a time before 1970 is negative.
- **Numbers.** Every `open`, `high`, `low`, `close` and `volume` is finite (not NaN, not infinite). Nothing else about them is checked: the core does not require `high ≥ low` or `volume ≥ 0`.
- A SetBars that breaks a rule is rejected with `BadPayload`, and the series is left as it was.
- **Base interval.** `interval_ms` becomes the chart's **base interval**: the period of the bars the host sends, and of the candles the core builds from [Tick](#0x000b-tick). A whole number of weeks is a period of weeks, another whole number of days a period of local trading days (see [Buckets](#buckets)), and anything else a fixed length. If the displayed interval chosen by [SetInterval](#0x000c-setinterval) cannot be built from the new base interval, the chart shows the base interval again.
- **Precision.** An explicit `price_precision` wins. With `0xFFFFFFFF` the precision of the last [SetSymbol](#0x000f-setsymbol) applies, and if that is also `0xFFFFFFFF`, or there was none, the core chooses from the data.
- **History.** A SetBars starts history paging afresh: the core may ask for older bars again with [NeedHistory](#0x0203-needhistory), even after a PrependBars that said there are no more.
- **Size.** An input buffer holds at most 16 MiB (see [Writing commands](#writing-commands)), so one SetBars holds at most 349,524 bars.

Example: two one-minute bars, prices shown with 2 decimal places. The first opens at 2026-01-01 00:00:00 UTC.

```
02 00  00 00  70 00 00 00    tag 0x0002, flags 0, payload_len 112
02 00 00 00                  count            2
02 00 00 00                  price_precision  2
60 EA 00 00 00 00 00 00      interval_ms      60000
00 A8 DA 76 9B 01 00 00      time_ms          1767225600000
00 00 00 00 00 00 59 40      open             100.0
00 00 00 00 00 A0 5B 40      high             110.5
00 00 00 00 00 E0 58 40      low              99.5
00 00 00 00 00 50 5A 40      close            105.25
00 00 00 00 00 C0 92 40      volume           1200.0
60 92 DB 76 9B 01 00 00      time_ms          1767225660000
00 00 00 00 00 50 5A 40      open             105.25
00 00 00 00 00 80 5A 40      high             106.0
00 00 00 00 00 00 5A 40      low              104.0
00 00 00 00 00 20 5A 40      close            104.5
00 00 00 00 00 00 89 40      volume           800.0
```

### `0x0003` UpdateBars

New bars at the end of the series, or a new version of the last bar. A feed sends it whenever the exchange reports a bar.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of bars. May be 0 |
| 4 | `reserved` | u32 | Must be 0 |
| 8 + 48·i | `time_ms` | i64 | Opening time of bar `i`. Greater than the `time_ms` of bar `i − 1` |
| 16 + 48·i | `open`, `high`, `low`, `close`, `volume` | 5 × f64 | Bar `i`. Each is finite |

`payload_len` is `8 + 48 × count`. The bars follow the rules of SetBars for count, order and numbers; one that breaks them is rejected with `BadPayload`.

- Each bar in turn: a bar with the time of the last bar replaces it; a later bar is added after it.
- **The first bar must not be older than the last bar of the series.** A buffer with such an UpdateBars is rejected with `BadPayload` as a whole; see [Checks against the data](#checks-against-the-data).
- On an empty series the bars become the series, with the base interval it has (one minute if no SetBars came first).
- When the last bar was in view, new bars move the view along so that the last bar stays where it was. When the user has scrolled back, the picture does not move. A replaced last bar never moves the view.

Example: a new version of the second bar of the SetBars example: it closes at 104.75 now.

```
03 00  00 00  38 00 00 00    tag 0x0003, flags 0, payload_len 56
01 00 00 00                  count     1
00 00 00 00                  reserved
60 92 DB 76 9B 01 00 00      time_ms          1767225660000
00 00 00 00 00 50 5A 40      open             105.25
00 00 00 00 00 80 5A 40      high             106.0
00 00 00 00 00 00 5A 40      low              104.0
00 00 00 00 00 30 5A 40      close            104.75
00 00 00 00 00 B0 8D 40      volume           950.0
```

### `0x0004` Pointer

A pointer (mouse, finger or pen) did something over the chart.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `kind` | u32 | 1 down, 2 move, 3 up, 4 cancel, 5 leave, 6 double click |
| 4 | `pointer_id` | u32 | The host's number for this pointer. Any value |
| 8 | `x` | f32 | CSS pixels from the left edge of the chart. Finite |
| 12 | `y` | f32 | CSS pixels from the top edge of the chart. Finite |
| 16 | `buttons` | u32 | Buttons held down. Any value |
| 20 | `modifiers` | u32 | Keys held down: bit 0 (1) shift, bit 1 (2) control, bit 2 (4) alt, bit 3 (8) meta. Every other bit must be 0 |
| 24 | `pointer_type` | u32 | 0 mouse, 1 touch, 2 pen |
| 28 | `reserved` | u32 | Must be 0 |

`payload_len` is 32. A Pointer that breaks a rule in the table, or whose `payload_len` is not 32, is rejected with `BadPayload`.

- **Coordinates** may be negative or larger than the chart. A host that captures the pointer keeps sending moves while it is dragged outside.
- **`pointer_id`** is the same from a pointer's `down` to its `up` or `cancel`, and differs between two pointers that are down at the same time. That is how the core tells two fingers apart. A mouse can use one constant.
- **`buttons`** is a bit mask in the numbering of the DOM: 1 primary, 2 secondary, 4 middle. The core accepts every value, so a host passes on what its platform reports.
- **`leave`** (5) says the pointer is no longer over the chart. `x` and `y` are the last known position.
- **`double click`** (6) is detected by the host, because platforms differ in how they time it. The host sends it after the `up` of the second click, in addition to the two `down` and `up` pairs. Its `pointer_id` and `pointer_type` are those of the most recent `down`, or 1 and mouse when there was none.

Example: a pen with id 7 lifts at (120.5, 80) while shift and meta are held and the middle button is still down.

```
04 00  00 00  20 00 00 00    tag 0x0004, flags 0, payload_len 32
03 00 00 00                  kind          3, up
07 00 00 00                  pointer_id    7
00 00 F1 42                  x             120.5
00 00 A0 42                  y             80.0
04 00 00 00                  buttons       4
09 00 00 00                  modifiers     1 | 8, shift and meta
02 00 00 00                  pointer_type  2, pen
00 00 00 00                  reserved
```

### `0x0005` Wheel

The wheel turned, or a trackpad scrolled or pinched.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `x` | f32 | Position of the pointer, CSS pixels from the left edge of the chart. Finite |
| 4 | `y` | f32 | CSS pixels from the top edge of the chart. Finite |
| 8 | `dx` | f32 | Horizontal scroll in CSS pixels. Finite |
| 12 | `dy` | f32 | Vertical scroll in CSS pixels. Finite |
| 16 | `modifiers` | u32 | As in Pointer. Every unknown bit must be 0 |
| 20 | `reserved` | u32 | Must be 0 |

`payload_len` is 24. A Wheel that breaks a rule in the table, or whose `payload_len` is not 24, is rejected with `BadPayload`.

- The deltas have the signs of a DOM `WheelEvent`: a positive `dy` scrolls down, a positive `dx` scrolls right.
- The deltas are always pixels. A host whose platform reports lines or pages converts them first.
- A trackpad pinch arrives in a browser as a wheel event with control held. The host passes it on as it is, with the control bit set.

### `0x0006` SetTheme

Selects one of the palettes built into the core.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `theme` | u32 | 0 dark, 1 light |
| 4 | `reserved` | u32 | Must be 0 |

`payload_len` is 8. Another `theme`, a non-zero `reserved` or another `payload_len` is rejected with `BadPayload`. A new engine uses the dark theme.

### `0x0007` Fit

Shows the whole series and returns the price scale to automatic. It has no payload: `payload_len` is 0, and any other is rejected with `BadPayload`.

### `0x0008` TextMetrics

The width of a string, measured by the host. It answers a [MeasureText](#0x0201-measuretext) event.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `font` | u32 | Font role, copied from the event |
| 4 | `size` | f32 | Font size in CSS pixels, copied from the event. Finite, ≥ 0 |
| 8 | `width` | f32 | Width of the string in CSS pixels. Finite, ≥ 0 |
| 12 | `byte_len` | u32 | Length of the string in bytes |
| 16 | string | bytes | Copied from the event. See [Strings](#strings) |

`payload_len` is `16 + pad8(byte_len)`. A TextMetrics that breaks a rule in the table or a rule for strings is rejected with `BadPayload`.

- `width` is the advance width of the whole string when the host draws it on one line in the font it uses for that role, at that size. The core adds such widths together; see [MeasureText](#0x0201-measuretext) for what that asks of a host.
- The core keeps the answer under `font`, `size` and the string. Copy the four bytes of `size` and the bytes of the string as they came; a size or a string that differs by one bit answers a question the core did not ask.
- The field order differs from MeasureText: there `byte_len` is at offset 8, here `width` is.

Example: the answer to the MeasureText example below. "46925.65" in font role 0 at 11 pixels is 52.5 pixels wide. The string is 8 bytes, so it has no padding.

```
08 00  00 00  18 00 00 00    tag 0x0008, flags 0, payload_len 24
00 00 00 00                  font      0
00 00 30 41                  size      11.0
00 00 52 42                  width     52.5
08 00 00 00                  byte_len  8
34 36 39 32 35 2E 36 35      "46925.65"
```

### `0x0009` Invalidate

Asks the core to repaint every layer in the next frame. It has no payload: `payload_len` is 0, and any other is rejected with `BadPayload`.

| Header `flags` | Meaning |
|---|---|
| 0 | Repaint every layer |
| bit 0 (1) set | **Text metrics changed.** Repaint every layer, and forget every text width the host has measured: the core asks for each width again, with MeasureText, when it next needs it |

Any other bit is rejected with `BadPayload`.

- A host sends it with flags 0 when it has lost the picture of a layer: it recreated a surface, or the platform dropped one.
- A host sends it with bit 0 set when the widths it measured are no longer right: fonts finished loading after the first measurements, or the font family of a role changed.
- After a Resize it is allowed and redundant: a Resize already makes the next frame repaint every layer.

Example: text metrics changed.

```
09 00  01 00  00 00 00 00    tag 0x0009, flags 1, payload_len 0
```

### `0x000A` PrependBars

Older bars in front of the series. It answers a [NeedHistory](#0x0203-needhistory) event.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of bars. May be 0 |
| 4 | `flags` | u32 | Bit 0 (1): there is no more history. Every other bit must be 0 |
| 8 + 48·i | `time_ms` | i64 | Opening time of bar `i`. Greater than the `time_ms` of bar `i − 1` |
| 16 + 48·i | `open`, `high`, `low`, `close`, `volume` | 5 × f64 | Bar `i`. Each is finite |

`payload_len` is `8 + 48 × count`. The bars follow the rules of SetBars for count, order and numbers; one that breaks them is rejected with `BadPayload`.

- **The last bar must be older than the first bar of the series.** A buffer with such a PrependBars is rejected with `BadPayload` as a whole; see [Checks against the data](#checks-against-the-data).
- Every bar on screen stays where it was. The bars that were already there get higher indexes, so a host that keeps indexes from [RangeChanged](#0x0204-rangechanged) waits for the next one.
- After a PrependBars the core may ask for history again. With bit 0 set it does not ask again until the next SetBars. An empty PrependBars without bit 0 says "nothing this time": the core may ask again when the view next needs it.

Example: one older bar, and the feed has nothing before it.

```
0A 00  00 00  38 00 00 00    tag 0x000A, flags 0, payload_len 56
01 00 00 00                  count     1
01 00 00 00                  flags     1, no more history
A0 BD D9 76 9B 01 00 00      time_ms          1767225540000
00 00 00 00 00 C0 58 40      open             99.0
00 00 00 00 00 20 59 40      high             100.5
00 00 00 00 00 A0 58 40      low              98.5
00 00 00 00 00 00 59 40      close            100.0
00 00 00 00 00 00 84 40      volume           640.0
```

### `0x000B` Tick

One trade. The core builds candles of the base interval from trades.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `time_ms` | i64 | Time of the trade, in milliseconds since the Unix epoch (UTC) |
| 8 | `price` | f64 | Finite |
| 16 | `size` | f64 | Finite, ≥ 0 |

`payload_len` is 24. A Tick that breaks a rule in the table, or whose `payload_len` is not 24, is rejected with `BadPayload`.

- The trade falls in the [bucket](#buckets) of the base interval that contains `time_ms`.
- The bucket of the last bar: the bar's high, low and close take the price, and its volume grows by `size`.
- A later bucket: a new bar starts at the bucket's start, with every price equal to `price` and volume `size`. Buckets with no trade get no bar.
- An earlier bucket: the trade is ignored and counted. It is not an error, because trades from a feed can arrive late.
- A Tick that starts a new bar counts as the last bar for the commands after it in the same buffer.

Example: a trade of 0.25 at 104.8, five seconds into the second bar of the SetBars example.

```
0B 00  00 00  18 00 00 00    tag 0x000B, flags 0, payload_len 24
E2 A6 DB 76 9B 01 00 00      time_ms   1767225665250
33 33 33 33 33 33 5A 40      price     104.8
00 00 00 00 00 00 D0 3F      size      0.25
```

### `0x000C` SetInterval

Chooses the interval the chart shows. The core builds its bars from the base series.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `unit` | u32 | 1 second, 2 minute, 3 hour, 4 day, 5 week, 6 month |
| 4 | `count` | u32 | At least 1. At most 86,400 seconds, 1,440 minutes or 24 hours |

`payload_len` is 8. A SetInterval that breaks a rule in the table, or whose `payload_len` is not 8, is rejected with `BadPayload`.

- 24 hours is the same interval as 1 day: local trading days, not fixed 24-hour buckets.
- The interval must be buildable from the base interval. The base interval itself always is. Otherwise:
  - a fixed length from a fixed base interval it is a whole multiple of;
  - days, weeks and months from a fixed base interval that divides 24 hours;
  - `n` days from a base of `k` days, and `n` weeks from a base of `k` weeks, when `k` divides `n`;
  - weeks and months from a base of 1 day.

  Another interval makes the buffer `BadPayload`; see [Checks against the data](#checks-against-the-data). A SetBars whose `interval_ms` is 7 days, or a multiple of it, has a base of weeks; another whole number of days is a base of days.
- The base interval shows the base series with no second copy.
- The chart shows its default view of the new bars: the latest ones, at the default bar spacing.
- The interval stays when new data arrives, as long as it can be built from the new base interval (see SetBars).

Example: 15 minutes.

```
0C 00  00 00  08 00 00 00    tag 0x000C, flags 0, payload_len 8
02 00 00 00                  unit      2, minute
0F 00 00 00                  count     15
```

### `0x000D` SetTimeZone

The chart's time zone, as a table of offsets from UTC. The core has no time-zone database; a browser host reads the offsets from `Intl` for the time the chart shows.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of entries. May be 0 |
| 4 | `reserved` | u32 | Must be 0 |
| 8 + 16·i | `from_ms` | i64 | From this time on, entry `i` applies. Greater than the `from_ms` of entry `i − 1` |
| 16 + 16·i | `offset_seconds` | i32 | Local time is UTC plus this. At most 64,800 (18 hours) either way |
| 20 + 16·i | `reserved` | u32 | Must be 0 |

`payload_len` is `8 + 16 × count`. A SetTimeZone that breaks a rule in the table is rejected with `BadPayload`.

- Each entry applies from its `from_ms` until the next entry's. Before the first entry, the first entry's offset applies. No entries is UTC, which is also what a new engine uses.
- The time axis, the crosshair's time label and the buckets of days, weeks and months use local time. Fixed-length buckets do not depend on the zone (see [Buckets](#buckets)).
- A table equal to the current one changes nothing.

Example: Berlin from the end of daylight-saving time in October 2025 (+1 hour) to its start in March 2026 (+2 hours).

```
0D 00  00 00  28 00 00 00    tag 0x000D, flags 0, payload_len 40
02 00 00 00                  count           2
00 00 00 00                  reserved
80 82 07 1E 9A 01 00 00      from_ms         1761440400000
10 0E 00 00                  offset_seconds  3600
00 00 00 00                  reserved
80 DA 1A 37 9D 01 00 00      from_ms         1774746000000
20 1C 00 00                  offset_seconds  7200
00 00 00 00                  reserved
```

### `0x000E` SetFeedState

The state of the host's data feed, shown at the top right of the chart.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `state` | u32 | 0 live, 1 stale, 2 reconnecting, 3 ended |
| 4 | `reserved` | u32 | Must be 0 |

`payload_len` is 8. Another `state`, a non-zero `reserved` or another `payload_len` is rejected with `BadPayload`.

- Live shows nothing; it is what a new engine uses. Stale shows "Stale", reconnecting "Reconnecting", ended "Ended". The word is drawn in the overlay layer, so a change repaints only that layer. It is left out when the plot is too small to hold it.
- The state is only shown. The core does not stop accepting data in any state.

Example: the feed is reconnecting.

```
0E 00  00 00  08 00 00 00    tag 0x000E, flags 0, payload_len 8
02 00 00 00                  state     2, reconnecting
00 00 00 00                  reserved
```

### `0x000F` SetSymbol

What the chart shows: the symbol's name, its price precision and when its trading day starts.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `price_precision` | u32 | 0 to 12, or `0xFFFFFFFF` to let the core choose |
| 4 | `session_start_seconds` | u32 | Local time of day at which a trading day starts, in seconds. Less than 86,400 |
| 8 | `name_len` | u32 | Length of the name in bytes |
| 12 | `description_len` | u32 | Length of the description in bytes |
| 16 | name | bytes | UTF-8, then zero bytes up to a multiple of 8. See [Strings](#strings) |
| 16 + pad8(`name_len`) | description | bytes | UTF-8, then zero bytes up to a multiple of 8 |

`payload_len` is `16 + pad8(name_len) + pad8(description_len)`. A SetSymbol that breaks a rule in the table or a rule for strings is rejected with `BadPayload`.

- The readout starts with the name and the displayed interval, as in `BTCUSDT · 15m`. Intervals are written `30s`, `15m`, `4h`, `1D`, `1W` and `1M`. With an empty name the readout has no title.
- `price_precision` applies when SetBars leaves the precision to the core.
- `session_start_seconds` moves the start of every bucket (see [Buckets](#buckets)). A change rebuilds the displayed bars.
- This core does not show the description yet. A host may send an empty one.
- A SetSymbol does not change the data. A host that switches symbols sends SetSymbol and SetBars in one buffer.

Example: BTCUSDT with 2 decimal places and a trading day that starts at midnight.

```
0F 00  00 00  30 00 00 00    tag 0x000F, flags 0, payload_len 48
02 00 00 00                  price_precision        2
00 00 00 00                  session_start_seconds  0
07 00 00 00                  name_len               7
12 00 00 00                  description_len        18
42 54 43 55 53 44 54 00      "BTCUSDT" and 1 zero byte
42 69 74 63 6F 69 6E 20      "Bitcoin "
2F 20 54 65 74 68 65 72      "/ Tether"
55 53 00 00 00 00 00 00      "US" and 6 zero bytes
```

### `0x0010` SetChartType

How the main series is drawn. Types 0 to 9 draw the displayed bars; types 10 to 13 build their own elements from them and draw those.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `type` | u32 | One of the chart types below |
| 4 | `reserved` | u32 | Must be 0 |

For types 0 to 9 `payload_len` is 8, as above. For types 10 to 13 `payload_len` is 24 and the payload carries the type's parameters:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `type` | u32 | 10 to 13 |
| 4 | `mode` | u32 | How `value` and `count` are read: 0 fixed, 1 ATR, 2 percent. See the rules of each type |
| 8 | `value` | f64 | A box size, a reversal amount or a percent, by type and mode; 0 where unused |
| 16 | `count` | u32 | An ATR length, a number of lines or a reversal in boxes, by type and mode; 0 where unused |
| 20 | `flags` | u32 | Renko: bit 0 draws wicks. Other bits, and every bit for the other types, must be 0 |

Another `type`, another `payload_len` for the type, a non-zero `reserved`, or parameters that break a rule of the next table are rejected with `BadPayload`.

| `type` | Name | What is drawn for each bar |
|---|---|---|
| 0 | candles | A body from open to close and a wick from low to high, in the up or down color. What a new engine uses |
| 1 | hollow candles | As candles, but a bar that closed at or above its open has an empty body: its outline only |
| 2 | bars | OHLC bars: a vertical line from low to high, a tick left at the open and a tick right at the close |
| 3 | line | A line through the closes |
| 4 | step line | Horizontal steps through the closes |
| 5 | area | A line through the closes, and the area between it and the bottom of the pane filled |
| 6 | baseline | A line through the closes, filled up to a base line in the up colors above it and down to it in the down colors below it. The base line is the price in the middle of the pane's height |
| 7 | high-low | A vertical line from low to high in the line color |
| 8 | columns | A column from the bottom of the pane to the close, in the up color if the close is at or above the close before it, in the down color otherwise |
| 9 | Heikin Ashi | Candles of the Heikin Ashi bars, computed from the displayed bars |
| 10 | Renko | Bricks of one box size, drawn as candles |
| 11 | Kagi | A line that turns on a reversal: thick (yang) in the up color, thin (yin) in the down color |
| 12 | Line Break | Lines that turn only beyond the last `count` lines, drawn as candles |
| 13 | Point & Figure | Columns of X (rising, up color) and O (falling, down color), one mark for each box |

| `type` | `mode` | `value` | `count` | Default (what the encoder writes without parameters) |
|---|---|---|---|---|
| 10 Renko | 0 fixed | box size, finite, above 0 | 0 | mode 1, count 14 |
|  | 1 ATR | 0 | ATR length, 1 to 500 |  |
| 11 Kagi | 0 fixed | reversal amount, finite, above 0 | 0 | mode 1, count 14 |
|  | 1 ATR | 0 | ATR length, 1 to 500 |  |
|  | 2 percent | reversal in percent of the price, above 0, at most 100 | 0 |  |
| 12 Line Break | 0 | 0 | number of lines, 1 to 10 | count 3 |
| 13 Point & Figure | 0 | box size, finite, above 0 | reversal in boxes, 1 to 10 | value 1.0, count 3 |

- **Heikin Ashi.** For bar `i` of the displayed series: close = (open + high + low + close) / 4; open = (open + close) / 2 of the Heikin Ashi bar `i − 1`, or (open + close) / 2 of the bar itself for the first bar; high = the largest of high, the Heikin Ashi open and close; low = the smallest of low, the Heikin Ashi open and close. The readout, the last-price label and the price fit use these values. Indicators use the real bars.
- With a line type (line, step line, area, baseline, columns) the price fit uses the closes only, not the highs and lows.
- The type does not change the data. Changing it makes the main pane's right scale automatic and repaints the base layer.

Example: Heikin Ashi candles.

```
10 00  00 00  08 00 00 00    tag 0x0010, flags 0, payload_len 8
09 00 00 00                  type      9, Heikin Ashi
00 00 00 00                  reserved
```

Example: Renko with a box of 0.5 and wicks.

```
10 00  00 00  18 00 00 00    tag 0x0010, flags 0, payload_len 24
0A 00 00 00                  type      10, Renko
00 00 00 00                  mode      0, fixed
00 00 00 00 00 00 E0 3F      value     0.5
00 00 00 00                  count     0
01 00 00 00                  flags     1, wicks
```

#### Renko, Kagi, Line Break and Point & Figure

These four types build **elements** from the closes of the displayed bars (the bars of the displayed interval) and show the elements in place of the bars. An element is a bar: open where it starts, close where it ends (it rose when close > open), high and low its extent.

- **Element times.** An element's time is the time of the bar whose close made it. When one bar makes several elements, each one after the first is 1 ms later than the one before, so times always increase. The time axis labels elements by these times; the crosshair's time label, the readout and Crosshair and Values events read the element under the pointer.
- **Volume.** Renko and Line Break: the volume of the bars since the element before (the bar that made it included) goes to the first element a bar makes, 0 to the others. Kagi and Point & Figure: each bar's volume goes to the line or column it extends; the bar that turns gives its volume to the new one. Volume before the first element goes to the first element.
- **Counting.** Everything that counts bars counts elements: the time scale (zoom, pan, Fit, the default view), RangeChanged, NeedHistory, QueryValues positions and the replay cursor's display. **Indicators compute on the elements as if they were bars** (open, high, low, close, volume of each element); a host source's columns (SetPlotData) are per element. **Drawings, signals, alerts and trading marks are placed by time**, as everywhere: a point at time `t` is on the last element whose time is at or before `t`.
- **Live data and replay.** A new or changed last bar is read again from the state before it: the last element may grow, change or be taken back, and new elements may follow, exactly as a full build from the same bars gives. Elements before the one the last bar started from do not change. A replay step reads its bars the same way; a step back builds the elements again. PrependBars and a new interval, time zone or session start build all elements again.
- **Changing type or parameters** builds every element again, computes every indicator again and shows the default view of the elements.
- **Limits.** A build stops at 1,048,576 elements. A box or reversal so small that a price needs more is still accepted; the elements end there.
- **Precision.** Elements have the price precision of the bars. Their prices are not rounded to it.

**Renko.** Bricks from closes. The first close is the reference; a brick is never smaller than the box. With a top `T` and a bottom `B` of the last brick (both the first close before the first brick), a close at or above `T + box` adds up bricks `[T, T + box]`, `[T + box, T + 2·box]`, … as many as fit; a close at or below `B − box` adds down bricks the same way. A turn needs two boxes: from an up brick `[B, T]`, a down brick needs a close at or below `B − box`. With ATR mode the box is the Wilder ATR of `count` bars as of the bar being read (it can change from brick to brick); before the ATR is known (the first `count` bars) no brick is made. With wicks (flag bit 0), the first brick a bar makes reaches down to the lowest low (up bricks) or up to the highest high (down bricks) of the bars since the brick before; without wicks high and low are the brick's ends.

**Kagi.** One element per line. The first line starts at the first close and goes the way the closes first move by the reversal amount. A line goes on while the close goes on in its direction. It turns when the close moves the reversal amount back from the line's end: the new line starts at the old line's end. Reversal amount: fixed `value`; percent: `value` % of the line's end (of the first close before the first line); ATR: the Wilder ATR of `count` bars as of the bar being read. **Yang and yin**: a line becomes yang (thick, up color) where it rises above the start of the line before it (a shoulder), and yin (thin, down color) where it falls below the start of the line before it (a waist); otherwise it keeps the thickness it had. A line can change once at that price. Drawn as vertical lines joined by horizontal steps at the price where each line ended.

**Line Break.** The first line goes from the first close to the first close that differs. A close beyond the last line's end in its direction adds a line the same way, from the last line's end. A close beyond the lowest low (after a rising line) or the highest high (after a falling line) of the last `count` lines (fewer while there are fewer) adds a line the other way: it starts where the last line started. Anything else adds nothing.

**Point & Figure.** Prices are in boxes of `value`: box `k` is `[k·value, (k + 1)·value]`. Only closes are read. For a close `c`, `under(c) = floor(c / value) − 1` is the highest box wholly below it and `over(c) = ceil(c / value)` the lowest box wholly above it. The reference is box `floor(first close / value)`. The first column is X from the box above the reference up to `under(c)`, made by the first close with `under(c)` above the reference, or O from `over(c)` up to the box below the reference, made by the first close with `over(c)` below the reference. An X column with top box `t` grows to `under(c)` when that is above `t`; otherwise, when `over(c) ≤ t − count`, an O column from `over(c)` to `t − 1` follows. An O column with bottom box `b` grows down to `over(c)` when that is below `b`; otherwise, when `under(c) ≥ b + count`, an X column from `b + 1` to `under(c)` follows. A column's low is its lowest box's bottom and its high its highest box's top; X columns open at the low and close at the high, O columns the other way. Marks are drawn when a box is at least 5 device pixels high and a slot 5 wide, and a mark is no wider than high; otherwise columns are filled rectangles. Only marks whole inside the pane are drawn.

### Panes

The plot area is split into **panes**, stacked top to bottom with one time axis under the lowest. Every pane shows the same bars at the same x positions; each has its own price scales.

- A new engine has one pane, the **main pane**, with id 0 and weight 3. It holds the main series and its volume. It cannot be removed.
- A pane's height is its share of the sum of the weights. The panes are separated by a line one device pixel thick. A pane is never less than 24 CSS pixels high while the plot area is high enough for that; when it is not, all panes shrink in proportion.
- The user drags a separator to move height between the two panes next to it. The drag changes their weights and keeps the sum of all weights. The separator takes pointer input within 4 CSS pixels of its line, and the cursor there is `ResizeVertical`.
- Each pane has two price scales, right and left. The right axis is always shown. The left axis is shown, for every pane, when any source in any pane uses a left scale; it is as wide as its widest label, like the right one.
- Each scale fits itself to every source on it: auto-scale looks at the values of all of them in the visible bars. Dragging a price axis or double-clicking it works on that pane's scale as for the main pane.
- The crosshair's vertical line crosses every pane. Its horizontal line and its price label are drawn in the pane under the pointer.
- The main pane keeps 10% of its height free at the top and 25% at the bottom (where the volume is). Other panes keep 10% at the top and at the bottom.

### `0x0011` AddPane

A new pane at the bottom.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `pane_id` | u32 | Not 0, not `0xFFFFFFFF` |
| 4 | `weight` | f32 | Finite and greater than 0 |

`payload_len` is 8. A value that breaks a rule, or another `payload_len`, is rejected with `BadPayload`. A `pane_id` that a pane already has is rejected with `BadPayload` too (see [Checks against the data](#checks-against-the-data)).

Example: pane 1 with weight 1, so that the main pane, with weight 3, takes three quarters of the height.

```
11 00  00 00  08 00 00 00    tag 0x0011, flags 0, payload_len 8
01 00 00 00                  pane_id   1
00 00 80 3F                  weight    1.0
```

### `0x0012` RemovePane

Removes a pane and every source in it.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `pane_id` | u32 | Not 0, not `0xFFFFFFFF`. A pane that exists |
| 4 | `reserved` | u32 | Must be 0 |

`payload_len` is 8. A value that breaks a rule is rejected with `BadPayload`.

### `0x0013` SetPaneWeights

New weights for some panes.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of pairs. May be 0 |
| 4 | `reserved` | u32 | Must be 0 |
| 8 + 8·i | `pane_id` | u32 | A pane that exists |
| 12 + 8·i | `weight` | f32 | Finite and greater than 0 |

`payload_len` is `8 + 8 × count`. A pane may appear more than once; the last pair wins. A pane that is not listed keeps its weight.

Example: the main pane gets weight 3 and pane 1 weight 1.

```
13 00  00 00  18 00 00 00    tag 0x0013, flags 0, payload_len 24
02 00 00 00                  count     2
00 00 00 00                  reserved
00 00 00 00                  pane_id   0
00 00 40 40                  weight    3.0
01 00 00 00                  pane_id   1
00 00 80 3F                  weight    1.0
```

### `0x0014` SetScaleMode

How one price scale maps values to heights.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `pane_id` | u32 | A pane that exists |
| 4 | `side` | u32 | 0 right, 1 left |
| 8 | `mode` | u32 | 0 normal, 1 log, 2 percent, 3 indexed to 100 |
| 12 | `reserved` | u32 | Must be 0 |

`payload_len` is 16. A value that breaks a rule is rejected with `BadPayload`.

| `mode` | Name | Height is linear in | Axis labels |
|---|---|---|---|
| 0 | normal | the value | the value |
| 1 | log | the natural logarithm of the value. A value at or below 0 is not drawn | the value, at 1, 2 and 5 times a power of 10 when the range spans a factor of 4 or more, otherwise as for normal |
| 2 | percent | `(value / base − 1) × 100` | the percentage, with a `%` sign |
| 3 | indexed to 100 | `value / base × 100` | the indexed value |

- `base` belongs to each source on the scale: its first value at or after the first bar in view (the close for the main series and for a compare series). A source with no such value, or with a base of 0, is not drawn. Panning therefore moves the base: a percent scale always shows the change since the left edge.
- A new scale is normal. A mode change makes the scale automatic: a range in one mode's units means nothing in another's.

Example: the right scale of the main pane becomes logarithmic.

```
14 00  00 00  10 00 00 00    tag 0x0014, flags 0, payload_len 16
00 00 00 00                  pane_id   0
00 00 00 00                  side      0, right
01 00 00 00                  mode      1, log
00 00 00 00                  reserved
```

### Sources

A **source** is anything drawn in a pane other than the main series: an indicator the core computes, a source whose values the host computes (a custom source) or a compare series. Each has an id that the host chooses, not 0 and not `0xFFFFFFFF`, unique among all sources of the engine.

A source has **plots**, numbered from 0. The plot number is what SetPlotStyle names.

- An indicator's plots are its outputs in order, then one plot for each band fill and two for each cloud fill (the first colors the cloud where output `a` is above `b`, the second where `b` is above `a`), then its levels, then its optional outputs. The outputs of each indicator are listed in the `nxt-indicators` documentation.
- An **optional output** is one that a parameter can switch off: RSI's `ma`, the moving average of the RSI, is off while its `ma` parameter is `none`. Its plot is numbered after the levels, not among the outputs, so that adding one to an indicator never renumbers the plots a host already styles: RSI's plots are `rsi` 0, `overbought` 1, `oversold` 2 and `ma` 3, with or without the average. While an optional output is off it is not drawn, has no value in the legend, is left out of the price range, and its parameters that nothing else reads (RSI's `ma_length`) are left out of the legend title (`RSI 14`, and `RSI 14 9` with a 9-value average). Its column still exists and holds `NaN`. It takes no place in the palette, so the sources added after it keep the colors they would have had; its own default color is the next one after the fixed outputs. SetPlotStyle may style its plot whether it is on or off. A custom source has none.
- A custom source's plots are those of its AddCustomSource.
- A compare series has one plot, its line.

Each plot gets a default color from the palette of eight plot colors (style keys 19–26), in turn across the sources in the order they were added. When the last source is removed (by RemoveSource or RemovePane), the turn starts again at the first color, so a chart that is cleared and given the same indicators again draws them in the same colors. A band fill is the color of its first output at an alpha of 0x1F, a cloud the colors of its two outputs at an alpha of 0x33. Levels are dashed lines in the level color, 1 CSS pixel wide. Lines are 1.5 CSS pixels wide.

How each kind of plot is drawn:

| Plot | Drawn as |
|---|---|
| line | A [Polyline](#0x0107-polyline) through the values. A missing value (NaN) breaks the line |
| step line | A Polyline that holds each value until the next bar, then jumps |
| histogram | A bar from 0 to the value, as wide as a candle body. The scale fits 0 as well as the values |
| columns | A column from the bottom of the pane up to the value, as wide as a candle body. The scale fits 0 as well as the values. Indicators color them by the bar's direction in the volume colors |
| dots | A square dot, twice the line width wide, at each value; one per device-pixel column |
| level | A dashed horizontal line across the pane at the last value |
| profile | Horizontal bars along the price scale, anchored at the start of the profile's period and at most a quarter of the plot wide: the volume at each price, split into the part from rising bars (volume up color) and the rest (volume down color). The value area is opaque, the rest at half alpha |
| hidden | Nothing. The values are in the legend |

When there are more bars than device pixels, a line keeps the lowest and the highest value of each device-pixel column, in the order they occur, so a spike is never lost.

Indicators that shift an output (the Ichimoku spans forward, its lagging line back) draw value `i` at bar `i + offset`. Points past the last bar are placed where future bars would be.

**The legend.** At the top left of each pane, one line per source under the main readout: the source's title (an indicator's name in capitals and its numeric parameters, as in `RSI 14`, or the name a custom source or a compare series was given), then the value of each plot at the bar under the crosshair, or at the last bar when there is no crosshair, in the plot's color. Values are written with the main series' price decimals, except columns, which are volumes and are written as the readout writes volume (`4.44K`). A missing value is shown as `∅`. The legend is drawn in the overlay layer.

### `0x0015` AddIndicator

An indicator computed by the core.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0, not `0xFFFFFFFF`. No source has it yet |
| 4 | `kind` | u32 | Which indicator: the kind numbers of `nxt-indicators`, 1 to 23 for the built-in ones |
| 8 | `pane_id` | u32 | A pane that exists, or `0xFFFFFFFF` to let the core choose |
| 12 | `side` | u32 | 0 right, 1 left: which price scale of the pane |
| 16 | `param_count` | u32 | Number of parameters |
| 20 | `reserved` | u32 | Must be 0 |
| 24 + 8·i | `param` | f64 | Parameter `i` |

`payload_len` is `24 + 8 × param_count`. A value that breaks a rule is rejected with `BadPayload`.

- Parameters are given in the order the indicator lists them. Trailing parameters that are left out take their defaults; a choice (a source, a smoothing) is its index.
- The kind and the parameters are not part of the decoder's checks. An unknown kind, too many parameters, or a parameter that is not finite, not in range, not a whole number where one is needed, or not valid with the others adds no indicator: the core sends a [SourceError](#0x0205-sourceerror) and applies the rest of the buffer. Commands later in the buffer that name that `id` are ignored.
- With `pane_id` `0xFFFFFFFF`, an overlay indicator (moving averages, bands, Ichimoku, and others) goes into the main pane; any other gets a new pane at the bottom, with weight 1 and the indicator's `id` as its pane id. That pane is removed with the last source in it. If a pane with that id already exists, the indicator goes into it.
- On the main pane's right scale, an indicator shares the scale of the main series.
- The indicator is computed over the displayed bars when it is added, and updated bar by bar as the data change (see [Indicators and the data](#indicators-and-the-data)).

Example: RSI 14 (kind 14) with the core choosing the pane.

```
15 00  00 00  20 00 00 00    tag 0x0015, flags 0, payload_len 32
07 00 00 00                  id           7
0E 00 00 00                  kind         14, rsi
FF FF FF FF                  pane_id      0xFFFFFFFF, the core chooses
00 00 00 00                  side         0, right
01 00 00 00                  param_count  1
00 00 00 00                  reserved
00 00 00 00 00 00 2C 40      param 0      14.0
```

### `0x0016` SetIndicatorParams

New parameters for an indicator. It is computed again over all the displayed bars.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | An indicator |
| 4 | `param_count` | u32 | Number of parameters |
| 8 + 8·i | `param` | f64 | Parameter `i` |

`payload_len` is `8 + 8 × param_count`. Parameters the indicator rejects leave it as it was, with its old parameters, and the core sends a SourceError.

Example: indicator 7 gets a length of 21.

```
16 00  00 00  10 00 00 00    tag 0x0016, flags 0, payload_len 16
07 00 00 00                  id           7
01 00 00 00                  param_count  1
00 00 00 00 00 00 35 40      param 0      21.0
```

### `0x0017` RemoveSource

Removes an indicator, a custom source or a compare series.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | A source that exists |
| 4 | `reserved` | u32 | Must be 0 |

`payload_len` is 8. The id can be used again afterwards. Removing the last compare series can change the main pane's right scale (see [AddCompare](#0x001b-addcompare)).

### `0x0018` SetPlotStyle

How one plot of a source is drawn.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | A source that exists |
| 4 | `plot` | u32 | A plot of that source (see [Sources](#sources)) |
| 8 | `rgba` | u32 | Color, `0xRRGGBBAA` |
| 12 | `width` | f32 | Line width or dot size in CSS pixels. Greater than 0 and at most 16 |
| 16 | `dash` | u32 | 0 solid, 1 dashed, 2 dotted |
| 20 | `flags` | u32 | Bit 0: hidden, the plot is not drawn but stays in the legend. Every other bit must be 0 |

`payload_len` is 24. A value that breaks a rule is rejected with `BadPayload`.

- `width` and `dash` apply to lines, step lines, dots and levels. Fills, histograms, columns and profiles use only the color.
- A style lasts until the source is removed. SetIndicatorParams keeps it.

Example: plot 0 of source 7, amber, 2 pixels, dashed.

```
18 00  00 00  18 00 00 00    tag 0x0018, flags 0, payload_len 24
07 00 00 00                  id        7
00 00 00 00                  plot      0
FF 0B 9E F5                  rgba      0xF59E0BFF
00 00 00 40                  width     2.0
01 00 00 00                  dash      1, dashed
00 00 00 00                  flags     0, shown
```

### `0x0019` AddCustomSource

A source whose values the host computes, in the host's language, and sends with SetPlotData.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0, not `0xFFFFFFFF`. No source has it yet |
| 4 | `pane_id` | u32 | A pane that exists, or `0xFFFFFFFF` for a new pane, as for AddIndicator |
| 8 | `side` | u32 | 0 right, 1 left |
| 12 | `plot_count` | u32 | 1 to 64 |
| 16 | `name_len` | u32 | Length of the name in bytes |
| 20 | `reserved` | u32 | Must be 0 |
| 24 + 8·i | `kind` | u32 | How plot `i` is drawn: 0 line, 1 step line, 2 histogram, 3 columns, 4 dots, 5 level, 6 hidden |
| 28 + 8·i | `rgba` | u32 | Color of plot `i` |
| 24 + 8·plot_count | name | bytes | UTF-8, then zero bytes up to a multiple of 8. See [Strings](#strings) |

`payload_len` is `24 + 8 × plot_count + pad8(name_len)`. A value that breaks a rule is rejected with `BadPayload`.

- Every value starts missing. The name is the source's title in the legend.
- Columns of a custom source are drawn in the plot's color.

Example: source 8, "my-ma", one blue line, in the main pane.

```
19 00  00 00  28 00 00 00    tag 0x0019, flags 0, payload_len 40
08 00 00 00                  id          8
00 00 00 00                  pane_id     0
00 00 00 00                  side        0, right
01 00 00 00                  plot_count  1
05 00 00 00                  name_len    5
00 00 00 00                  reserved
00 00 00 00                  kind        0, line
FF F6 82 3B                  rgba        0x3B82F6FF
6D 79 2D 6D 61 00 00 00      "my-ma" and 3 zero bytes
```

### `0x001A` SetPlotData

Values for one plot of a custom source, one for each bar of the displayed series.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | A custom source |
| 4 | `plot` | u32 | Less than its `plot_count` |
| 8 | `start_index` | i32 | Index of the bar the first value belongs to, in the displayed series |
| 12 | `count` | u32 | Number of values |
| 16 + 8·i | `value` | f64 | The value at bar `start_index + i`. NaN means missing. An infinity is rejected |

`payload_len` is `16 + 8 × count`. A value that breaks a rule is rejected with `BadPayload`.

- The indexes are those of RangeChanged. Values for an index below 0 or past the last bar are dropped.
- A PrependBars moves the values with their bars. New bars at the end start with missing values. A SetBars, a SetInterval, a SetTimeZone or a SetSymbol that changes the session start renumbers the bars, so it clears every value of every custom source: the host sends them again.

Example: the first two bars of plot 0 of source 8; the second value is missing.

```
1A 00  00 00  20 00 00 00    tag 0x001A, flags 0, payload_len 32
08 00 00 00                  id           8
00 00 00 00                  plot         0
00 00 00 00                  start_index  0
02 00 00 00                  count        2
00 00 00 00 00 50 5A 40      value 0      105.25
00 00 00 00 00 00 F8 7F      value 1      NaN
```

### `0x001B` AddCompare

A second instrument drawn as a line over the main series, on the main pane's right scale.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0, not `0xFFFFFFFF`. No source has it, or a compare series has it |
| 4 | `rgba` | u32 | Color of the line |
| 8 | `interval_ms` | i64 | Length of one of its bars. Greater than 0 |
| 16 | `count` | u32 | Number of bars |
| 20 | `name_len` | u32 | Length of the name in bytes |
| 24 + 48·i | bar `i` | 48 bytes | As in [SetBars](#0x0002-setbars): times strictly increase, every value finite |
| 24 + 48·count | name | bytes | UTF-8, then zero bytes up to a multiple of 8 |

`payload_len` is `24 + 48 × count + pad8(name_len)`. A value that breaks a rule is rejected with `BadPayload`.

- An AddCompare with the id of a compare series replaces its bars, color and name.
- The first compare series puts the main pane's right scale in percent mode, since two instruments rarely share a price range. The host can set another mode afterwards.
- Removing the last compare series puts that scale back in the mode it had before the first one came, unless a SetScaleMode set the main pane's right scale in between: then the mode the host chose stays.
- **Alignment by time.** For each bar of the displayed series, from its start to the start of the next bucket, the compare value is the close of the last compare bar that starts before that end and whose own end (`time + interval_ms`) is after that start. A bar with no such compare bar has no value, so gaps in either series leave gaps in the line. Different intervals work: a daily compare series against hourly bars gives each hour the close of its day so far as known.
- A compare series is not updated by UpdateBars or Tick. The host sends another AddCompare with the same id.

Example: compare series 9, "ETHUSDT", one one-minute bar.

```
1B 00  00 00  50 00 00 00    tag 0x001B, flags 0, payload_len 80
09 00 00 00                  id           9
FF F7 55 A8                  rgba         0xA855F7FF
60 EA 00 00 00 00 00 00      interval_ms  60000
01 00 00 00                  count        1
07 00 00 00                  name_len     7
00 A8 DA 76 9B 01 00 00      time_ms      1767225600000
00 00 00 00 00 B0 A6 40      open         2904.0
00 00 00 00 00 E0 A6 40      high         2928.0
00 00 00 00 00 A0 A6 40      low          2896.0
00 00 00 00 00 D0 A6 40      close        2920.0
00 00 00 00 00 00 59 40      volume       100.0
45 54 48 55 53 44 54 00      "ETHUSDT" and 1 zero byte
```

### `0x001C` SetStyle

Replaces one color of the theme.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `key` | u32 | One of the keys below |
| 4 | `rgba` | u32 | The color, `0xRRGGBBAA` |

`payload_len` is 8. Another `key` is rejected with `BadPayload`. A SetTheme removes every replacement.

| `key` | Color of |
|---|---|
| 0 | background |
| 1 | grid lines |
| 2 | axis labels |
| 3 | pane separators and axis borders |
| 4, 5 | rising and falling bars (up, down) |
| 6, 7 | rising and falling volume (volume up, volume down) |
| 8 | crosshair lines |
| 9, 10 | crosshair label background and text |
| 11 | text of the last-price label |
| 12 | the readout's title |
| 13 | the feed-state notice |
| 14 | the line of the line, step line, area and high-low types |
| 15 | the area fill of the area type |
| 16, 17 | the fills of the baseline type above and below the base line |
| 18 | indicator levels |
| 19–26 | plot colors 0 to 7, the default colors of source plots |
| 27, 28 | the trading overlay's buy and sell: order lines, positions and trade entries by side |
| 29, 30 | the trading overlay's profit and loss: results, take-profit and stop-loss lines |

Example: rising bars in green `0x22C55EFF`.

```
1C 00  00 00  08 00 00 00    tag 0x001C, flags 0, payload_len 8
04 00 00 00                  key       4, up
FF 5E C5 22                  rgba      0x22C55EFF
```

### `0x001D` QueryValues

Asks for the values of a source, or of the main series, at a run of bars. The answer is a [Values](#0x0207-values) event with the same `request_id`, in the events of the next render, like every event. A host uses it for a data window, a table or an export of what the chart computed.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `request_id` | u32 | Chosen by the host; the answer carries it |
| 4 | `source_id` | u32 | A source's id, or 0 for the main series |
| 8 | `from_index` | i32 | The first bar, by its index in the displayed series (0 is the oldest). May be negative |
| 12 | `count` | u32 | How many bars. At most 65,536 |

`payload_len` is 16. A `count` above 65,536, or another `payload_len`, is rejected with `BadPayload`. QueryValues is not checked against the data.

- **Bars.** The indexes are those of the displayed series, the same as [RangeChanged](#0x0204-rangechanged) and [Crosshair](#0x0206-crosshair) report. The run is cut to the bars there are: a `from_index` below 0 starts at 0, and the run ends at the last bar. The answer's `from_index` and `count` say which bars it holds. **During a replay the last bar is the one at the replay's cursor**: a value after the cursor cannot be read.
- **The main series** (`source_id` 0) has 5 plots: the open, high, low, close and volume of each bar as it is drawn. With chart type Heikin Ashi those are the Heikin Ashi bars; otherwise the bars of the displayed interval.
- **A source** (an indicator, a custom source or a compare series) has one plot per plot of the source, in order, at most 64. Each value is the one drawn at that bar, so a plot with an offset is shifted as it is drawn. A bar at which the source has no value gives NaN.
- **An id that no source has** is answered with a Values of 0 plots and 0 bars. It is not an error.

Example: request 4 asks for 50 bars of source 2, from bar 100.

```
1D 00  00 00  10 00 00 00    tag 0x001D, flags 0, payload_len 16
04 00 00 00                  request_id  4
02 00 00 00                  source_id   2
64 00 00 00                  from_index  100
32 00 00 00                  count       50
```

### Drawings

A **drawing** is a shape that the user or the host's code puts on the chart: a trend line, a horizontal line, a Fibonacci retracement. Which tools exist, how many anchors each takes and which properties each has is for the drawings engine to define; this document defines what crosses the wire. Drawings are painted in layer 1, between the series and the overlay (see [Frames and layers](#frames-and-layers)). The drawing that is being made or dragged is painted in layer 2, so layer 1 is not repainted for every pointer move.

A drawing has these fields. They are the first 24 bytes of [AddDrawing](#0x0021-adddrawing), and of the [DrawingCreated](#0x0210-drawingcreated) and [DrawingChanged](#0x0211-drawingchanged) events.

| Field | Type | Meaning |
|---|---|---|
| `id` | u32 | Not 0 and not `0xFFFFFFFF`. See **Ids** below |
| `tool` | u32 | The tool's number, for example 10 `trend_line`, 13 `horizontal_line`, 70 `fib_retracement` |
| `pane` | u32 | The pane the drawing is in. Not `0xFFFFFFFF` |
| `flags` | u32 | The bits below |
| `z` | i32 | Higher is painted later, on top. Equal values go by creation order |
| anchors | 16 bytes each | The points that fix its place |
| properties | a [property list](#property-lists) | Colors, widths, text, levels |

**Anchors.** An anchor is 16 bytes: `time_ms` (i64, milliseconds since the Unix epoch) and `price` (f64, finite). A drawing is placed in data space, so it keeps its place on the bars when the chart scrolls or zooms. A drawing has at most 4096 anchors. A screen-anchored tool stores a place on the plot instead: `time_ms` is the distance from the left edge of the plot in millionths of its width (0 to 1,000,000), and `price` is the distance from the top of the pane as a fraction of its height (0 to 1).

**Flags.** A bit that is not in this table is invalid (`BadPayload`).

| Bit | Value | Name | Meaning |
|---|---|---|---|
| 0 | 1 | locked | The user cannot move it, edit it by pointer or delete it by key. Commands still change it |
| 1 | 2 | hidden | It is not painted and cannot be hit |
| 2 | 4 | selected | It is the selected drawing. At most one drawing is selected |
| 3 | 8 | unselectable | The user cannot hover, select, move, edit or delete it by pointer, key or eraser. A press on it passes through to what is under it: another drawing, or the chart (pan, zoom). Commands still change it, and a command can still select it |
| 4 | 16 | no-export | It is left out of the JSON of [ExportDrawings](#0x002b-exportdrawings) |
| 5 | 32 | no-undo | Its creation, its changes by command and its removal are not steps of the undo history, and undo and redo never add, remove or change it |

Bit 1 is **hidden**: set, the drawing is not shown; clear, it is shown. In `nxt-protocol` the bits are `drawing_flag::LOCKED`, `HIDDEN`, `SELECTED`, `UNSELECTABLE`, `NO_EXPORT` and `NO_UNDO`, and the JSON of a drawing has `"locked"` and `"hidden"`, and `"selectable":false` and `"excludeFromUndo":true`, written only when set and read back (an absent member is the other value). There is no JSON member for no-export: such a drawing is not written. The three newer bits travel wherever `flags` do: AddDrawing, the `mask` and `values` of SetDrawingFlags, and the headers of DrawingCreated and DrawingChanged.

The **no-undo** rules, so that the history stays consistent. A step that changes a no-undo drawing (before or after the step) is not recorded, and does not clear what can be redone; a step that changes several drawings, like removing every drawing or a replacing import, is recorded without the parts that concern no-undo drawings. Undo and redo skip every part of a step that would add a drawing whose id is taken (a no-undo drawing may have taken the id since), or remove or change a drawing that is no-undo now, so undoing a step recorded before a no-undo drawing was added leaves it as it is, and ids never collide. The level table of a drawing (property 10) is the other way round: its bit 0 is **visible**, as is its JSON field `"visible"`.

**Ids.** A drawing's id is never 0 and never `0xFFFFFFFF`.

- 0 means **no drawing**: a [SelectionChanged](#0x0213-selectionchanged) with `id` 0 says nothing is selected, and a [DrawingRejected](#0x0216-drawingrejected) with `id` 0 is about a command that names no single drawing (an ImportDrawings, a signal command). A command that names drawing 0 is rejected with `BadPayload`.
- `0xFFFFFFFF` means **every drawing**, where a command says so (RemoveDrawing, SetDrawingFlags).
- The host picks the ids of the drawings it adds, below `0x80000000`. The engine gives the drawings it makes (by the pointer, by a clone, and imported drawings whose id is taken) ids from `0x80000000` up, each one not in use. A host learns them from [DrawingCreated](#0x0210-drawingcreated).

**Limits.**

| What | At most |
|---|---|
| Anchors in a drawing | 4096 |
| Entries in a property list | 64 |
| Blocks in a property list | 64 |
| Levels in a level table | 32 |
| A text property, in bytes | 4096 |

**Two kinds of error.** Drawings follow the rule of the rest of this document.

- **Bytes that are not valid** fail the whole buffer with `BadPayload`, before anything is applied: a wrong `payload_len`, a value out of its range, a property list that breaks a rule, an `id` of 0. The decoder checks this and knows nothing of tools or of which drawings exist.
- **A valid command that the engine cannot carry out** does not fail the buffer. The engine skips that command, applies the rest, and writes a [DrawingRejected](#0x0216-drawingrejected) event with a code:

| `code` | Name | The engine did not make or change the drawing because |
|---|---|---|
| 1 | unknown-tool | No tool has that number |
| 2 | anchor-count | The tool takes another number of anchors |
| 3 | bad-property | A property that the tool does not have, or an icon that does not exist |
| 4 | unknown-pane | No pane has that id |
| 5 | unknown-drawing | No drawing has that id |
| 6 | id-in-use | A drawing has that id already |
| 7 | bad-json | The JSON of an ImportDrawings cannot be read |
| 8 | too-many | The engine holds the most drawings it can, or the most signals, signal types or alerts |
| 9 | no-alert | A SetAlert names a drawing that cannot carry an alert: not a line-like tool, not on pane 0, or an edge the tool does not have |
| 10 | unknown-alert | A RemoveAlert names no alert |

A `code` above 10 or of 0 in a DrawingRejected is invalid. Each command below says which codes it can cause.

**Export and import.** [ExportDrawings](#0x002b-exportdrawings) answers with every drawing as one JSON document, and [ImportDrawings](#0x002a-importdrawings) reads one. The document is `{"version":1,"drawings":[...]}`: a version number and an array with one object per drawing. The fields of a drawing object, and how unknown tools and properties are kept when a document is read and written back, are defined by the drawings engine, not by this document. A host treats the JSON as opaque: it stores what Exported gave it and hands it back to ImportDrawings. The core's reader and writer are its own, so every platform writes the same document.

- **Order.** Exported lists the drawings in the order they are painted: by `z`, lowest first, and drawings of equal `z` in the order they were made. Drawings of tools the engine does not know, kept from an earlier import, come last, as they were read.
- **Ids.** An imported drawing keeps the id in the document when no drawing has it (none of the drawings that stay, none earlier in the same document). Otherwise the engine gives it a new id from `0x80000000` up, which its DrawingCreated reports. So a host that imports a document twice without replace gets two copies with different ids, and a host must not assume an imported drawing has the id it had in the document.

**The core's tools.** The drawings engine of this core knows these tools. Numbers 0 to 4 are cursor tools for [SetTool](#0x0020-settool): they make no drawing. A host that sends another number gets `unknown-tool`. "Data" anchors are times and prices; "screen" anchors are places on the plot, as above. The properties are the keys of the [property table](#property-lists).

| Number | Name | Anchors | Kind | Properties |
|---|---|---|---|---|
| 0 | `cursor` | – | cursor | – |
| 1 | `dot` | – | cursor: the crosshair is a dot | – |
| 2 | `arrow_cursor` | – | cursor: no crosshair | – |
| 3 | `eraser` | – | cursor: a press removes the drawing under it | – |
| 4 | `zoom` | – | cursor: a drag shows the bars between its ends | – |
| 10 | `trend_line` | 2 | data | 1, 2, 3, 5, 6, 7, 8, 11, 12, 22 |
| 11 | `ray` | 2 | data | 1, 2, 3, 7, 8 |
| 12 | `extended` | 2 | data | 1, 2, 3, 7, 8 |
| 13 | `horizontal_line` | 1 | data | 1, 2, 3, 5, 6, 11, 12, 22 |
| 14 | `horizontal_ray` | 1 | data | 1, 2, 3, 22 |
| 15 | `vertical_line` | 1 | data | 1, 2, 3, 5, 6, 11, 12 |
| 16 | `cross_line` | 1 | data | 1, 2, 3 |
| 17 | `info_line` | 2 | data | 1, 2, 3, 5, 6 |
| 18 | `trend_angle` | 2 | data | 1, 2, 3, 5, 6 |
| 19 | `arrow` | 2 | data | 1, 2, 3 |
| 20 | `parallel_channel` | 3: the upper edge's two ends, then a point the lower edge passes through | data | 1, 2, 3, 4, 7, 8, 20 |
| 21 | `disjoint_angle` | 3 | data | 1, 2, 3, 4 |
| 22 | `flat_bottom` | 3: the sloped edge's ends, then the bottom's price | data | 1, 2, 3, 4 |
| 23 | `regression_trend` | 2: first and last time | data | 1, 2, 3, 4 |
| 30 | `rectangle` | 2: opposite corners | data | 1, 2, 3, 4, 5, 6, 7, 8, 11, 12 |
| 31 | `rotated_rectangle` | 3: one edge, then a point on the opposite edge | data | 1, 2, 3, 4 |
| 32 | `circle` | 2: center, a point on the circle | data | 1, 2, 3, 4 |
| 33 | `ellipse` | 3: the ends of one axis, a point on the ellipse | data | 1, 2, 3, 4 |
| 34 | `triangle` | 3 | data | 1, 2, 3, 4 |
| 35 | `polyline` | 2 or more | data | 1, 2, 3, 4 |
| 36 | `path` | 2 or more | data | 1, 2, 3 |
| 37 | `curve` | 3: ends, then the point it passes halfway | data | 1, 2, 3 |
| 38 | `double_curve` | 4: ends, then the points it passes at a third and two thirds | data | 1, 2, 3 |
| 39 | `arc` | 3: ends, then a point it passes | data | 1, 2, 3, 4 |
| 40 | `brush` | 2 or more | data | 1, 2, 3, 4 |
| 41 | `highlighter` | 2 or more | data | 1, 2 |
| 50 | `text` | 1 | data | 5, 6, 11, 12, 13, 14 |
| 51 | `anchored_text` | 1 | screen | 5, 6, 11, 12, 13, 14 |
| 52 | `note` | 1 | data | 1, 5, 6, 11, 12, 13, 14 |
| 53 | `anchored_note` | 1 | screen | 1, 5, 6, 11, 12, 13, 14 |
| 54 | `signpost` | 1 | data | 1, 5, 6, 11, 12, 13, 14 |
| 55 | `callout` | 2: the point, then the box | data | 1, 5, 6, 11, 12, 13, 14 |
| 56 | `balloon` | 1 | data | 1, 5, 6, 11, 12, 13, 14 |
| 57 | `price_label` | 1 | data | 1, 5, 6 |
| 58 | `price_note` | 2 | data | 1, 2, 3, 5, 6 |
| 59 | `arrow_marker` | 2 | data | 4, 5, 6, 11 |
| 60 | `arrow_up` | 1 | data | 4, 5, 6, 11 |
| 61 | `arrow_down` | 1 | data | 4, 5, 6, 11 |
| 62 | `arrow_left` | 1 | data | 4, 5, 6, 11 |
| 63 | `arrow_right` | 1 | data | 4, 5, 6, 11 |
| 64 | `flag` | 1 | data | 4 |
| 65 | `icon` | 1 | data | 4, 6, 17 |
| 70 | `fib_retracement` | 2: start and end of the move | data | 1, 2, 3, 4, 7, 8, 9, 10, 21, 22 |
| 71 | `fib_trend_ext` | 3: start and end of the move, then the point the levels are measured from | data | 1, 2, 3, 4, 7, 8, 9, 10, 22 |
| 72 | `fib_channel` | 3: the base line's two points, then a point the 1 level passes through | data | 1, 2, 3, 4, 7, 8, 9, 10 |
| 73 | `fib_timezone` | 2: start and end of the base span | data | 1, 2, 3, 9, 10 |
| 74 | `fib_trend_time` | 3: start and end of the move, then the point the zones start from | data | 1, 2, 3, 9, 10 |
| 75 | `fib_speed_resist_fan` | 2: origin and opposite corner of the box | data | 1, 2, 3, 4, 9, 10 |
| 76 | `fib_speed_resist_arcs` | 2: center and a point at the distance of ratio 1 | data | 1, 2, 3, 4, 9, 10 |
| 77 | `fib_circles` | 2: center and a point on the circle of ratio 1 | data | 1, 2, 3, 4, 9, 10 |
| 78 | `fib_spiral` | 2: center and the point the spiral passes through | data | 1, 2, 3 |
| 79 | `fib_wedge` | 3: apex, then one point on each side | data | 1, 2, 3, 4, 9, 10 |
| 80 | `pitchfork` | 3: handle start, then the two pivots | data | 1, 2, 3, 4, 10 |
| 81 | `schiff_pitchfork` | 3: handle start, then the two pivots; the handle starts halfway in price to the first pivot | data | 1, 2, 3, 4, 10 |
| 82 | `schiff_pitchfork_modified` | 3: handle start, then the two pivots; the handle starts halfway to the first pivot | data | 1, 2, 3, 4, 10 |
| 83 | `inside_pitchfork` | 3: handle start, then the two pivots; tines at half the spacing | data | 1, 2, 3, 4, 10 |
| 84 | `pitchfan` | 3: fan origin, then the two pivots | data | 1, 2, 3, 4, 10 |
| 85 | `gannbox` | 2: opposite corners of the box | data | 1, 2, 3, 4, 9, 10 |
| 86 | `gannbox_square` | 2: corner A, then the point B that sets the square's side | data | 1, 2, 3, 4, 9, 10 |
| 87 | `gannbox_fixed` | 2: corner A, then B (sets the end time and whether the box goes up or down); the height is `scale_ratio` per bar | data | 1, 2, 3, 4, 9, 10, 25 |
| 88 | `gannbox_fan` | 2: origin A, then B on the 1x1 line | data | 1, 2, 3, 4, 9, 10 |
| 90 | `triangle_pattern` | 4: A and C on one line, B and D on the other, in time order | data | 1, 2, 3, 4, 9 |
| 91 | `abcd_pattern` | 4: A, B, C, D | data | 1, 2, 3, 5, 6, 9 |
| 92 | `xabcd_pattern` | 5: X, A, B, C, D | data | 1, 2, 3, 4, 5, 6, 9 |
| 93 | `cypher_pattern` | 5: X, A, B, C, D | data | 1, 2, 3, 4, 5, 6, 9 |
| 94 | `3divers_pattern` | 7: start, drive 1, A, drive 2, B, drive 3, end | data | 1, 2, 3, 5, 6, 9 |
| 95 | `head_and_shoulders` | 7: start, left shoulder, neck 1, head, neck 2, right shoulder, end | data | 1, 2, 3, 4, 5, 6, 9 |
| 96 | `elliott_impulse_wave` | 6: 0, 1, 2, 3, 4, 5 | data | 1, 2, 3, 5, 6, 9 |
| 97 | `elliott_correction` | 4: 0, A, B, C | data | 1, 2, 3, 5, 6, 9 |
| 98 | `elliott_triangle_wave` | 6: 0, A, B, C, D, E | data | 1, 2, 3, 5, 6, 9 |
| 99 | `elliott_double_combo` | 4: 0, W, X, Y | data | 1, 2, 3, 5, 6, 9 |
| 100 | `elliott_triple_combo` | 6: 0, W, X, Y, X, Z | data | 1, 2, 3, 5, 6, 9 |
| 105 | `cyclic_lines` | 2: A and B one period apart | data | 1, 2, 3 |
| 106 | `time_cycles` | 2: A on the baseline, B the arch's height and side | data | 1, 2, 3, 4 |
| 107 | `sine_line` | 2: a crest or trough, then the next trough or crest | data | 1, 2, 3 |
| 110 | `long_position` | 2: entry, target; the stop is at `stop_ratio` of the target's distance on the other side | data | 1, 5, 6, 18, 19, 23, 24 |
| 111 | `short_position` | 2: as `long_position` | data | 1, 5, 6, 18, 19, 23, 24 |
| 112 | `measure` | 2 | data | 1, 4, 5, 6 |
| 113 | `price_range` | 2: the two prices (and times) bounding the band | data | 1, 4, 5, 6 |
| 114 | `date_range` | 2: start and end of the time range; reads the bars' volume | data | 1, 4, 5, 6 |
| 115 | `date_and_price_range` | 2: opposite corners of the box; reads the bars' volume | data | 1, 4, 5, 6 |
| 116 | `forecast` | 2: the source, then the target; reads the bars to show Hit, Missed or Pending | data | 1, 5, 6, 18, 19 |
| 117 | `projection` | 3: A, B, C; the leg from C repeats A to B | data | 1, 2, 3, 4, 5, 6 |
| 118 | `bars_pattern` | 2: A and B; the bars between are copied to start at B | data | 1, 18, 19 |
| 119 | `ghost_feed` | 2 or more: the points of the path | data | 1, 18, 19 |
| 120 | `fixed_range_volume_profile` | 2: start and end time of the range; reads the bars | data | 1, 4, 13, 14 |

**Text on lines and boxes.** `trend_line`, `horizontal_line`, `vertical_line` and `rectangle` draw their `text` (key 11) with `text_color`, `font_size` and `text_align` (0 left, 1 center, 2 right). Empty text draws nothing. The defaults are the color of the line, 12 pixels, and an alignment of the tool's own: 2 right for `horizontal_line`, 1 center for the others. A drawing added with a `line_color` and no `text_color` takes the line's color for its text. Lines of text are one per line feed; the text has no rotation.

- `horizontal_line`: above the line, 3 pixels over it, at the left (0), the center (1) or the right (2) of the plot.
- `vertical_line`: horizontal text near the top of the pane, 4 pixels under its top edge: 0 right of the line, 2 left of the line, 1 centered on it.
- `trend_line`: centered above the middle of the segment between the anchors (the part drawn when the line is extended is not used). `text_align` aligns the lines of a text of several lines.
- `rectangle`: inside the box at its top edge, 4 pixels in from the left edge (0), centered (1) or 4 pixels in from the right edge (2). The `rectangle`'s `extend_left` (7) and `extend_right` (8) make the box reach the plot's left and right edge; its anchors and handles stay where they were.

`show_price` (22) on a `trend_line` writes the prices of both anchors in boxes at the right edge of the plot, level with each end, as it does for a `horizontal_line`'s price. Unlike the `horizontal_line`'s, a `trend_line`'s defaults to off. The `ray` and the `extended` line do not have it.

The tools that read bars (`date_range`, `date_and_price_range`, `forecast`, `bars_pattern`, `ghost_feed`, `fixed_range_volume_profile`, `regression_trend`) read the displayed series, the bars after SetInterval, so they follow the interval and a replay. Every Fibonacci, pitchfork and Gann tool takes the same `levels` table (key 10) with defaults of its own.

### Property lists

A property list ends the payload of AddDrawing, UpdateDrawing, SetToolDefaults, DrawingCreated and DrawingChanged. It runs to the end of the payload.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of entries. At most 64 |
| 4 | `block_count` | u32 | Number of blocks. At most 64 |
| 8 + 16·i | entry `i` | 16 bytes | Below |
| 8 + 16·`count` | blocks | | `block_count` blocks, back to back, and nothing after them |

An **entry** is a key, a kind and a value.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `key` | u32 | A key of the table below. A key may appear once |
| 4 | `kind` | u32 | The kind of that key |
| 8 | `value` | 8 bytes | Read as the kind says |

| `kind` | Name | The 8 bytes of `value` |
|---|---|---|
| 1 | color | `0xRRGGBBAA` as a u32, then 4 zero bytes |
| 2 | number | An f64 |
| 3 | integer | An i64 |
| 4 | boolean | 0 or 1 as a u32, then 4 zero bytes |
| 5 | string | The index of a string block as a u32, then 4 zero bytes |
| 6 | levels | The index of a level-table block as a u32, then 4 zero bytes |

A **block** is a `kind` (u32: 5 for a string, 6 for a level table), a `byte_len` (u32), `byte_len` bytes, and zero bytes up to a multiple of 8. Blocks are counted from 0 in buffer order. An entry names a block by that index, and the block must be of the kind the entry needs.

- A string block holds UTF-8 of at most 4096 bytes. A line feed starts a new line of text.
- A level-table block holds `byte_len / 24` levels. `byte_len` is a multiple of 24 and there are at most 32 levels.

A **level** is 24 bytes:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `ratio` | f64 | Finite |
| 8 | `rgba` | u32 | Color of the level |
| 12 | `flags` | u32 | Bit 0: the level is visible. Every other bit must be 0 |
| 16 | `label` | u32 | The index of a string block that holds the label, or `0xFFFFFFFF` for none: the ratio is written instead |
| 20 | `reserved` | u32 | 0 |

The encoders write the blocks in the order of the entries that use them, and the labels of a level table just before the table. A decoder accepts any order.

The keys are one table, so that a key means the same thing on every tool.

| `key` | Name | Kind | Range |
|---|---|---|---|
| 1 | `line_color` | color | |
| 2 | `line_width` | number | Greater than 0, at most 16 (CSS pixels) |
| 3 | `line_dash` | integer | 0 solid, 1 dashed, 2 dotted |
| 4 | `fill_color` | color | An alpha of 0 is no fill |
| 5 | `text_color` | color | |
| 6 | `font_size` | number | 4 to 96 (CSS pixels) |
| 7 | `extend_left` | boolean | |
| 8 | `extend_right` | boolean | |
| 9 | `show_labels` | boolean | |
| 10 | `levels` | levels | At most 32 levels |
| 11 | `text` | string | At most 4096 bytes |
| 12 | `text_align` | integer | 0 left, 1 center, 2 right |
| 13 | `background_color` | color | |
| 14 | `border_color` | color | |
| 15 | `arrow_start` | boolean | |
| 16 | `arrow_end` | boolean | |
| 17 | `icon` | integer | 0 to 255, the number of a built-in icon |
| 18 | `target_color` | color | |
| 19 | `stop_color` | color | |
| 20 | `show_middle` | boolean | |
| 21 | `reverse` | boolean | |
| 22 | `show_price` | boolean | |
| 23 | `show_stats` | boolean | |
| 24 | `stop_ratio` | number | Greater than 0, at most 100: the stop of a position tool as a share of the distance from the entry to the target |
| 25 | `scale_ratio` | number | Greater than 0: price units per bar of a Gann tool with a fixed scale |

A number that is not finite, or that is out of its range, an integer out of its range, a key or a kind that is not in the tables, a kind that is not the key's, a key twice, a color or a boolean with non-zero upper bytes, a boolean above 1, a string or level index that names no block of that kind, and every other rule above that is broken make the message invalid (`BadPayload`). Whether a tool has a property is not checked here: the engine answers a property that the tool does not have with a DrawingRejected, code 3.

### `0x0020` SetTool

Arms a tool, or disarms the armed one.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `tool` | u32 | A tool number. 0 is the cursor, which arms no drawing tool |
| 4 | `flags` | u32 | Bit 0 (1): the tool stays armed after it has made a drawing. Every other bit must be 0 |

`payload_len` is 8. Another `payload_len`, or a `flags` with another bit set, is rejected with `BadPayload`. A `tool` that no tool has is not an error of the decoder: the engine writes a DrawingRejected, code 1.

Without the flag, a tool disarms itself after it has made one drawing. Every change of the armed tool, by this command or by the engine, is reported by a [ToolChanged](#0x0214-toolchanged) event.

Example: arm `trend_line` (tool 10) and keep it armed.

```
20 00  00 00  08 00 00 00    tag 0x0020, flags 0, payload_len 8
0A 00 00 00                  tool      10, trend_line
01 00 00 00                  flags     1, stays armed
```

### `0x0021` AddDrawing

A drawing made by code.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0, not `0xFFFFFFFF` |
| 4 | `tool` | u32 | A tool number |
| 8 | `pane` | u32 | Not `0xFFFFFFFF`. 0 is the main pane |
| 12 | `flags` | u32 | Only the bits of the [drawing flags](#drawings) |
| 16 | `z` | i32 | |
| 20 | `anchor_count` | u32 | At most 4096 |
| 24 + 16·i | anchor `i` | 16 bytes | `time_ms` (i64), `price` (f64, finite) |
| 24 + 16·`anchor_count` | properties | | A [property list](#property-lists), to the end of the payload |

`payload_len` is `24 + 16 × anchor_count` plus the size of the property list. A value that breaks a rule, or a payload that is too short for its counts or longer than its contents, is rejected with `BadPayload`.

The engine rejects the drawing, and applies the rest of the buffer, with these codes of DrawingRejected: 1 unknown-tool, 2 anchor-count, 3 bad-property, 4 unknown-pane, 6 id-in-use, 8 too-many. A property that the list does not hold takes the default of its tool (see [SetToolDefaults](#0x002c-settooldefaults)). A drawing that was made is reported by a [DrawingCreated](#0x0210-drawingcreated) event.

Example: drawing 7, a trend line (tool 10) in the main pane, from (1767225600000, 100.0) to (1767229200000, 110.5), with a blue line.

```
21 00  00 00  50 00 00 00    tag 0x0021, flags 0, payload_len 80
07 00 00 00                  id            7
0A 00 00 00                  tool          10, trend_line
00 00 00 00                  pane          0
00 00 00 00                  flags         0
00 00 00 00                  z             0
02 00 00 00                  anchor_count  2
00 A8 DA 76 9B 01 00 00      time_ms       1767225600000
00 00 00 00 00 00 59 40      price         100.0
80 96 11 77 9B 01 00 00      time_ms       1767229200000
00 00 00 00 00 A0 5B 40      price         110.5
01 00 00 00                  count         1 entry
00 00 00 00                  block_count   0
01 00 00 00                  key           1, line_color
01 00 00 00                  kind          1, color
FF F6 82 3B                  value         0x3B82F6FF, AA BB GG RR
00 00 00 00                  upper bytes   0
```

Example with a level table: drawing 8, a Fibonacci retracement (tool 70) over the same two anchors, with two levels. The first has no label. The second is labelled "golden", which is block 0; the level table is block 1, and the `levels` entry names it.

```
21 00  00 00  98 00 00 00    tag 0x0021, flags 0, payload_len 152
08 00 00 00                  id            8
46 00 00 00                  tool          70, fib_retracement
00 00 00 00                  pane          0
00 00 00 00                  flags         0
00 00 00 00                  z             0
02 00 00 00                  anchor_count  2
00 A8 DA 76 9B 01 00 00      time_ms       1767225600000
00 00 00 00 00 00 59 40      price         100.0
80 96 11 77 9B 01 00 00      time_ms       1767229200000
00 00 00 00 00 A0 5B 40      price         110.5
01 00 00 00                  count         1 entry
02 00 00 00                  block_count   2 blocks
0A 00 00 00                  key           10, levels
06 00 00 00                  kind          6, levels
01 00 00 00                  value         block 1
00 00 00 00                  upper bytes   0
05 00 00 00                  block 0 kind  5, string
06 00 00 00                  byte_len      6
67 6F 6C 64 65 6E 00 00      "golden" and 2 zero bytes
06 00 00 00                  block 1 kind  6, levels
30 00 00 00                  byte_len      48, two levels
00 00 00 00 00 00 00 00      level 0 ratio    0.0
FF 86 7B 78                  level 0 rgba     0x787B86FF
01 00 00 00                  level 0 flags    1, visible
FF FF FF FF                  level 0 label    none
00 00 00 00                  level 0 reserved 0
2D B2 9D EF A7 C6 E3 3F      level 1 ratio    0.618
FF 0B 9E F5                  level 1 rgba     0xF59E0BFF
01 00 00 00                  level 1 flags    1, visible
00 00 00 00                  level 1 label    block 0, "golden"
00 00 00 00                  level 1 reserved 0
```

### `0x0022` UpdateDrawing

Changes a drawing: new anchors, a new pane, new values for some properties.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0, not `0xFFFFFFFF` |
| 4 | `pane` | u32 | A pane, or `0xFFFFFFFF` to keep the drawing's pane |
| 8 | `anchor_count` | u32 | At most 4096. 0 keeps the anchors |
| 12 | `reserved` | u32 | 0 |
| 16 + 16·i | anchor `i` | 16 bytes | As in AddDrawing |
| 16 + 16·`anchor_count` | properties | | A [property list](#property-lists), to the end of the payload |

`payload_len` is `16 + 16 × anchor_count` plus the size of the property list. A value that breaks a rule is rejected with `BadPayload`.

A property that the list does not hold keeps its value. The engine rejects the change with: 2 anchor-count (anchors that the tool cannot take), 3 bad-property, 4 unknown-pane, 5 unknown-drawing. A change is reported by a [DrawingChanged](#0x0211-drawingchanged) event.

Example: drawing 7 keeps its pane and its anchors, and gets a line 2 pixels wide.

```
22 00  00 00  28 00 00 00    tag 0x0022, flags 0, payload_len 40
07 00 00 00                  id            7
FF FF FF FF                  pane          0xFFFFFFFF, keep
00 00 00 00                  anchor_count  0, keep
00 00 00 00                  reserved      0
01 00 00 00                  count         1 entry
00 00 00 00                  block_count   0
02 00 00 00                  key           2, line_width
02 00 00 00                  kind          2, number
00 00 00 00 00 00 00 40      value         2.0
```

### `0x0023` RemoveDrawing

Removes a drawing, or every drawing.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0. `0xFFFFFFFF` removes every drawing |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. A value that breaks a rule, or another `payload_len`, is rejected with `BadPayload`. An `id` that no drawing has is a DrawingRejected, code 5. Each drawing that is removed is reported by a [DrawingRemoved](#0x0212-drawingremoved) event.

Example: remove drawing 7.

```
23 00  00 00  08 00 00 00    tag 0x0023, flags 0, payload_len 8
07 00 00 00                  id        7
00 00 00 00                  reserved  0
```

### `0x0024` SetDrawingFlags

Sets some of the flags of a drawing, or of every drawing.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0. `0xFFFFFFFF` is every drawing |
| 4 | `mask` | u32 | The bits to set. Only the bits of the [drawing flags](#drawings) |
| 8 | `values` | u32 | The value of each bit of `mask`. No bit outside `mask` |
| 12 | `reserved` | u32 | 0 |

`payload_len` is 16. A value that breaks a rule, another `payload_len`, or `values` with the selected bit and an `id` of `0xFFFFFFFF` (every drawing cannot be the selected one) is rejected with `BadPayload`. The bits outside `mask` keep their values. An `id` that no drawing has is a DrawingRejected, code 5. A change is reported by a [DrawingChanged](#0x0211-drawingchanged) event.

Example: drawing 7 is locked and made visible; its selected bit is kept.

```
24 00  00 00  10 00 00 00    tag 0x0024, flags 0, payload_len 16
07 00 00 00                  id        7
03 00 00 00                  mask      3, locked and hidden
01 00 00 00                  values    1, locked set, hidden clear
00 00 00 00                  reserved  0
```

### `0x0025` ReorderDrawing

Moves a drawing among the others.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0, not `0xFFFFFFFF` |
| 4 | `op` | u32 | 0 front (above every other drawing), 1 back (below every other), 2 forward (one step up), 3 backward (one step down) |

`payload_len` is 8. An `op` above 3, or another `payload_len`, is rejected with `BadPayload`. An `id` that no drawing has is a DrawingRejected, code 5.

Example: bring drawing 7 to the front.

```
25 00  00 00  08 00 00 00    tag 0x0025, flags 0, payload_len 8
07 00 00 00                  id        7
00 00 00 00                  op        0, front
```

### `0x0026` Key

A key for the drawing engine. The host forwards only these keys.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `key` | u32 | One of the keys below |
| 4 | `modifiers` | u32 | Bits as in [Pointer](#0x0004-pointer): 1 shift, 2 control, 4 alt, 8 meta. Another bit is invalid |

| `key` | Name | What the engine does |
|---|---|---|
| 0 | none | Nothing: only the modifiers changed |
| 1 | delete | Removes the selected drawing |
| 2 | escape | Cancels the drawing being made, or disarms the tool, or clears the selection |
| 3 | enter | Finishes a drawing that takes any number of anchors |
| 4 | undo | As [Undo](#0x0028-undo) |
| 5 | redo | As [Redo](#0x0029-redo) |
| 6 | clone | Copies the selected drawing: one bar to the right, at the same prices |

`payload_len` is 8. A `key` above 6, a `modifiers` with another bit, or another `payload_len` is rejected with `BadPayload`.

**Clone.** The copy has a new id from `0x80000000` up, every anchor one bar later (the time of the same place in the next bar of the displayed series; after the last bar, one interval later) at the same price, and the style of the original. A screen-anchored drawing is copied in place. The copy is not locked, even when the original is, keeps the original's hidden bit and `z`, and is selected: a DrawingCreated and a SelectionChanged report it. A clone is one step of the history. With nothing selected, or at the most drawings the engine holds, the key does nothing.

Example: the delete key, with no modifier.

```
26 00  00 00  08 00 00 00    tag 0x0026, flags 0, payload_len 8
01 00 00 00                  key        1, delete
00 00 00 00                  modifiers  0
```

### `0x0027` SetMagnet

How the pointer snaps to the bars while a drawing is made or a handle is dragged.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `mode` | u32 | 0 off, 1 weak (snaps to a bar's open, high, low or close within a few pixels), 2 strong (always snaps to the nearest of the four) |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. A `mode` above 2, a non-zero `reserved` or another `payload_len` is rejected with `BadPayload`.

Example: weak magnet.

```
27 00  00 00  08 00 00 00    tag 0x0027, flags 0, payload_len 8
01 00 00 00                  mode      1, weak
00 00 00 00                  reserved  0
```

### `0x0028` Undo

Undoes the last step of the history of drawings: a creation, a change, a removal or a reorder. One drag is one step. The engine keeps a bounded history. The events of what changed are written as for any other change.

`payload_len` is 0. Another `payload_len` is rejected with `BadPayload`.

Example:

```
28 00  00 00  00 00 00 00    tag 0x0028, flags 0, payload_len 0
```

### `0x0029` Redo

Redoes the step that Undo undid. `payload_len` is 0, as for Undo.

Example:

```
29 00  00 00  00 00 00 00    tag 0x0029, flags 0, payload_len 0
```

### `0x002A` ImportDrawings

Reads drawings from the JSON that an [Exported](#0x0215-exported) event gave.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `flags` | u32 | Bit 0 (1): replace, which removes every drawing first. Without it the drawings are added to those there are. Every other bit must be 0 |
| 4 | `byte_len` | u32 | Length of the JSON in bytes |
| 8 | json | bytes | UTF-8, then zero bytes up to a multiple of 8. See [Strings](#strings) |

`payload_len` is `8 + pad8(byte_len)`. A `flags` with another bit set, or a string that breaks the rules for strings, is rejected with `BadPayload`. The decoder does not read the JSON.

The engine reads the whole document before it changes anything, and a document is taken whole or not at all:

- **Code 7, bad-json** (`id` 0): the JSON cannot be read, or one drawing in it is not valid: an id of 0 or `0xFFFFFFFF`, a number of anchors its tool does not take, a property value out of range, or a pane the chart does not have. Nothing is imported and, with replace, nothing is removed. A host that imports drawings in other panes adds those panes first.
- **Code 8, too-many** (`id` 0): the drawings kept plus those of the document are more than the engine holds. Nothing is imported.
- **Ids in use are not an error**: the drawing is given a new id (see [Drawings](#drawings)). Codes 1 to 6 never come from an ImportDrawings.
- A drawing of a tool the engine does not know is not an error either: it is not shown, and it is kept as it was read and written back by the next ExportDrawings. A property the tool does not have is kept the same way.
- An import is one step of the history: one Undo removes everything it added and brings back what replace removed.

Example: replace every drawing with the document that holds none.

```
2A 00  00 00  28 00 00 00    tag 0x002A, flags 0, payload_len 40
01 00 00 00                  flags     1, replace
1B 00 00 00                  byte_len  27
7B 22 76 65 72 73 69 6F      {"versio
6E 22 3A 31 2C 22 64 72      n":1,"dr
61 77 69 6E 67 73 22 3A      awings":
5B 5D 7D 00 00 00 00 00      [] } and 5 zero bytes
```

### `0x002B` ExportDrawings

Asks for every drawing as JSON.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `request_id` | u32 | Chosen by the host; the answer carries it |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. A non-zero `reserved` or another `payload_len` is rejected with `BadPayload`. The answer is an [Exported](#0x0215-exported) event with the same `request_id`, in the events of the next render, like every event.

Example:

```
2B 00  00 00  08 00 00 00    tag 0x002B, flags 0, payload_len 8
01 00 00 00                  request_id  1
00 00 00 00                  reserved    0
```

### `0x002C` SetToolDefaults

The properties that new drawings of a tool start with. A drawing that is made by the user, or by an AddDrawing that does not list a property, takes the value set here, or the tool's own default if none was set.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `tool` | u32 | A tool number |
| 4 | `reserved` | u32 | 0 |
| 8 | properties | | A [property list](#property-lists), to the end of the payload |

`payload_len` is `8` plus the size of the property list. A value that breaks a rule is rejected with `BadPayload`. A `tool` that no tool has is a DrawingRejected, code 1, and a property that the tool does not have is code 3.

Example: new horizontal lines (tool 13) are orange and dashed.

```
2C 00  00 00  30 00 00 00    tag 0x002C, flags 0, payload_len 48
0D 00 00 00                  tool          13, horizontal_line
00 00 00 00                  reserved      0
02 00 00 00                  count         2 entries
00 00 00 00                  block_count   0
01 00 00 00                  key           1, line_color
01 00 00 00                  kind          1, color
FF 0B 9E F5                  value         0xF59E0BFF, AA BB GG RR
00 00 00 00                  upper bytes   0
03 00 00 00                  key           3, line_dash
03 00 00 00                  kind          3, integer
01 00 00 00 00 00 00 00      value         1, dashed
```

### Signals

A **signal** is something the application computed and wants shown: a breakout, a harmonic pattern, a trade idea. The core does not know what a signal means. It holds the signals and a **mapping table**, both sent by the application, and the table turns each signal into drawings.

A signal has an `id` (u32, not 0), a `type` (a string of 1 to 64 bytes), up to 16 `points` (a time and a price each), optional `entry` and `stop` levels, up to 8 `targets`, a `direction` (0 none, 1 long, 2 short) and a `label` (at most 256 bytes).

The mapping table has, for each type, a list of **templates**. A template names a tool and says where each of the tool's anchors comes from: the time of one of the signal's points moved by a whole number of intervals of the displayed series, and a price from a point or a level. A template may apply to long or short signals only, and it carries a property list like AddDrawing. The tool number `0xFFFFFFFF` is the **levels preset**: a position box from the entry, the stop and the first target, and a labeled price line for each level.

Signal drawings are painted in layer 1 under the user's drawings. The user cannot select, move or delete them, and they are not in the undo history or in ExportDrawings. A click on one sends a [SignalClicked](#0x0222-signalclicked) event.

How a signal is drawn:

- Signals are drawn in the order they are held, each with its type's templates in table order. A signal whose type has no templates is kept and draws nothing until they arrive.
- A template with direction filter 1 draws long signals only, 2 short signals only, 0 every signal.
- An anchor's time is `points[time_point].time_ms + offset × interval`, where `interval` is the displayed series' interval; the drawings move when SetInterval changes it. Its price is `points[price_source].price` for a `price_source` below 16, the entry for `0x100`, the stop for `0x101` and target `k` for `0x200 + k`. When a template names a point or a level the signal does not have, it draws nothing for that signal.
- A tool template makes one drawing on the template's pane (`pane`, 0 the main pane) with the tool's defaults and the template's properties. The anchors' prices are read on that pane's price scale. With template flag bit 0 its `text` (key 11) is the signal's label, on every tool that has `text`: the text tools, `trend_line`, `horizontal_line`, `vertical_line` and `rectangle`. A template that names a pane that does not exist when the signals are drawn draws nothing, with no error, and draws again when the pane exists. Without a `text_color` in its properties, a drawing whose `line_color` the template sets gets that color for its text.
- The levels preset takes two anchors: their times are the start and the end; their prices are not used. For a long or short signal with an entry, a stop and a first target that differs from the entry it draws a `long_position` or `short_position` from the entry to the first target, with `stop_ratio` the stop's distance over the target's (kept within 0.01 to 100). For each level the signal has it draws a horizontal line from the start to the end, in `line_color` for the entry, `stop_color` for the stop and `target_color` for the targets, and a text at the end: `Entry`, `Stop`, `TP1` to `TP8`. Its properties may be `line_color`, `line_width`, `text_color`, `font_size`, `target_color` and `stop_color`. All its drawings go in the template's `pane`.

The engine holds at most 10,000 signals and 256 types. The rest of the rules are in the commands below.

**Anchor reference.** 16 bytes:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `time_point` | u32 | The point whose time the anchor takes. Below 16 |
| 4 | `price_source` | u32 | Below 16: a point; `0x100` entry; `0x101` stop; `0x200 + k`, `k` below 8: target `k` |
| 8 | `offset` | i32 | Intervals added to the time |
| 12 | `reserved` | u32 | 0 |

**Template.** 24 bytes, the anchor references, then a property list:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `tool` | u32 | A tool number, or `0xFFFFFFFF` for the levels preset |
| 4 | `anchor_count` | u32 | At most 16 |
| 8 | `flags` | u32 | Bit 0: the drawing's `text` is the signal's label. Every other bit must be 0 |
| 12 | `direction` | u32 | 0 any signal, 1 long signals, 2 short signals |
| 16 | `properties_len` | u32 | Length of the property list in bytes, a multiple of 8 |
| 20 | `pane` | u32 | The pane the template's drawing goes in. 0 is the main pane. Not `0xFFFFFFFF` |
| 24 | anchors | 16 bytes each | `anchor_count` anchor references |
| 24 + 16·`anchor_count` | properties | | A [property list](#property-lists) of `properties_len` bytes |

**Signal.** 48 bytes, then the points, the targets, the type and the label:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0 |
| 4 | `direction` | u32 | 0 none, 1 long, 2 short |
| 8 | `point_count` | u32 | At most 16 |
| 12 | `target_count` | u32 | At most 8 |
| 16 | `flags` | u32 | Bit 0: `entry` is present. Bit 1: `stop` is present. Every other bit must be 0 |
| 20 | `type_len` | u32 | 1 to 64 |
| 24 | `label_len` | u32 | At most 256 |
| 28 | `reserved` | u32 | 0 |
| 32 | `entry` | f64 | Finite when present, all zero bits when not |
| 40 | `stop` | f64 | Finite when present, all zero bits when not |
| 48 | points | 16 bytes each | `time_ms` (i64) and `price` (f64, finite) |
| 48 + 16·`point_count` | targets | 8 bytes each | f64, finite |
| then | type | bytes | UTF-8, then zero bytes up to a multiple of 8 |
| then | label | bytes | UTF-8, then zero bytes up to a multiple of 8 |

### `0x0030` SetSignalMap

The templates of one signal type. They replace the type's templates; no templates remove them.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `type_len` | u32 | 1 to 64 |
| 4 | `template_count` | u32 | At most 32 |
| 8 | type | bytes | UTF-8, then zero bytes up to a multiple of 8 |
| 8 + pad8(`type_len`) | templates | | `template_count` templates, back to back, to the end of the payload |

A value that breaks a rule, a template that runs past the payload, or bytes after the last template are `BadPayload`. The engine checks every template before it changes anything; on the first that it cannot draw, the command is not applied and a DrawingRejected with `id` 0 says why: code 1 for a tool that makes no drawing, 2 for an anchor count the tool does not take (the levels preset takes 2), 3 for a property the tool does not have or flag bit 0 on a tool without `text`, 8 for a 257th type.

Example: signals of type `breakout` draw an orange trend line from point 0 to point 1.

```
30 00  00 00  60 00 00 00    tag 0x0030, flags 0, payload_len 96
08 00 00 00                  type_len         8
01 00 00 00                  template_count   1
62 72 65 61 6B 6F 75 74      breakout
0A 00 00 00                  tool             10, trend_line
02 00 00 00                  anchor_count     2
00 00 00 00                  flags            0
00 00 00 00                  direction        0, any
18 00 00 00                  properties_len   24
00 00 00 00                  pane             0, the main pane
00 00 00 00                  time_point       0
00 00 00 00                  price_source     0, point 0
00 00 00 00                  offset           0
00 00 00 00                  reserved         0
01 00 00 00                  time_point       1
01 00 00 00                  price_source     1, point 1
00 00 00 00                  offset           0
00 00 00 00                  reserved         0
01 00 00 00                  count            1 entry
00 00 00 00                  block_count      0
01 00 00 00                  key              1, line_color
01 00 00 00                  kind             1, color
FF 0B 9E F5                  value            0xF59E0BFF
00 00 00 00                  upper bytes      0
```

### `0x0031` SetSignals

Signals to draw.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `mode` | u32 | 0: the signals replace every signal held. 1: merge: a signal replaces the one with its id, in its place, and the others are added after those held |
| 4 | `count` | u32 | At most 10,000 |
| 8 | signals | | `count` signals, back to back, to the end of the payload |

A value that breaks a rule is `BadPayload`. Within one command the last signal of an id wins. When the engine would hold more than 10,000 signals the command is not applied: DrawingRejected, `id` 0, code 8.

Example: one long signal of type `breakout` with two points, entry 101.5, stop 99, target 105 and label `B1`.

```
31 00  00 00  70 00 00 00    tag 0x0031, flags 0, payload_len 112
00 00 00 00                  mode           0, replace
01 00 00 00                  count          1
01 00 00 00                  id             1
01 00 00 00                  direction      1, long
02 00 00 00                  point_count    2
01 00 00 00                  target_count   1
03 00 00 00                  flags          3, entry and stop
08 00 00 00                  type_len       8
02 00 00 00                  label_len      2
00 00 00 00                  reserved       0
00 00 00 00 00 60 59 40      entry          101.5
00 00 00 00 00 C0 58 40      stop           99.0
00 A8 DA 76 9B 01 00 00      time_ms        1767225600000
00 00 00 00 00 00 59 40      price          100.0
80 96 11 77 9B 01 00 00      time_ms        1767229200000
00 00 00 00 00 80 59 40      price          102.0
00 00 00 00 00 40 5A 40      target 0       105.0
62 72 65 61 6B 6F 75 74      breakout
42 31 00 00 00 00 00 00      B1 and 6 zero bytes
```

### `0x0032` ClearSignals

Removes signals.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `scope` | u32 | 0 every signal, 1 the signal `id`, 2 the signals of a type |
| 4 | `id` | u32 | Scope 1: not 0. Otherwise 0 |
| 8 | `type_len` | u32 | Scope 2: 1 to 64. Otherwise 0 |
| 12 | `reserved` | u32 | 0 |
| 16 | type | bytes | Scope 2: UTF-8, then zero bytes up to a multiple of 8. Otherwise nothing |

`payload_len` is 16, or `16 + pad8(type_len)` for scope 2. An id or a type that no signal has removes nothing.

Example: remove the signals of type `breakout`.

```
32 00  00 00  18 00 00 00    tag 0x0032, flags 0, payload_len 24
02 00 00 00                  scope      2, by type
00 00 00 00                  id         0
08 00 00 00                  type_len   8
00 00 00 00                  reserved   0
62 72 65 61 6B 6F 75 74      breakout
```

### Alerts

An **alert** watches a line-like drawing on pane 0: a `trend_line`, `ray`, `extended`, `horizontal_line`, `horizontal_ray`, or an edge of a `parallel_channel` (edge 0 the line through its first two anchors, 1 the parallel edge, 2 the middle). The other tools have no edges. It fires an [AlertFired](#0x0220-alertfired) event when the price crosses the line.

- **The prices.** The close of every bar an UpdateBars adds or replaces, in buffer order, and the price of every Tick. A SetBars starts every alert over. PrependBars and SetInterval watch nothing new.
- **The line.** The line is evaluated at the price's time, straight in bar position of the displayed series and in the price scale of pane 0 (in log price on a logarithmic scale), as it is drawn: across a gap in the data it follows the bars, not the clock. A segment without `extend_left` or `extend_right` exists between its anchors only, a ray from its first anchor on, a horizontal ray from its anchor's time on.
- **Sides and crossings.** A price is above the line when it is at or above it, below otherwise. Crossing up is below then above; crossing down is above then below. The first price after the alert is set, after a SetBars, after the drawing changed in any way, or after a time where the line does not exist only learns the side and never fires.
- **How often.** Once (repeat 0): the first crossing fires and the alert is spent until it is set again. Once per bar (1): at most one firing in each bar of the displayed series, the bar being known by its open time; a later crossing in the same bar is not reported, the first of the next bar is. Every time (2): every crossing.
- A removed drawing's alerts stay and watch nothing; an Undo that brings the drawing back brings them back. The engine holds at most 1000 alerts.

Everything is arithmetic on the anchors in the order the prices arrive, so the same data gives the same alerts live and in a replay.

### `0x0033` SetAlert

Sets an alert, replacing and arming the one with the same id.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `alert_id` | u32 | Not 0 and not `0xFFFFFFFF` |
| 4 | `drawing_id` | u32 | Not 0 and not `0xFFFFFFFF` |
| 8 | `edge` | u32 | 0 to 2 |
| 12 | `condition` | u32 | 1 crossing up, 2 crossing down, 3 crossing either way |
| 16 | `repeat` | u32 | 0 once, 1 once per bar, 2 every time |
| 20 | `label_len` | u32 | At most 256 |
| 24 | label | bytes | UTF-8, then zero bytes up to a multiple of 8. The AlertFired event carries it |

`payload_len` is `24 + pad8(label_len)`. A value that breaks a rule is `BadPayload`. A drawing that does not exist is DrawingRejected code 5, one that cannot carry the alert code 9, a 1001st alert code 8; the event's `id` is `alert_id`.

Example: alert 3 fires the first time the price crosses up through drawing 9.

```
33 00  00 00  18 00 00 00    tag 0x0033, flags 0, payload_len 24
03 00 00 00                  alert_id     3
09 00 00 00                  drawing_id   9
00 00 00 00                  edge         0
01 00 00 00                  condition    1, crossing up
00 00 00 00                  repeat       0, once
00 00 00 00                  label_len    0
```

### `0x0034` RemoveAlert

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `alert_id` | u32 | Not 0. `0xFFFFFFFF` removes every alert |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. An id that no alert has is DrawingRejected code 10, with `id` the alert id.

Example:

```
34 00  00 00  08 00 00 00    tag 0x0034, flags 0, payload_len 8
03 00 00 00                  alert_id   3
00 00 00 00                  reserved   0
```

### `0x0035` Detect

Runs the pattern detector over the bars of the displayed series whose times are from `from_ms` to `to_ms` (at most the newest 20,000 of them) and answers with a [Detected](#0x0221-detected) event.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `request_id` | u32 | Chosen by the host; the answer carries it |
| 4 | `kinds` | u32 | Not 0. Bits: 1 trend lines, 2 channels, 4 wedges and triangles, 8 Fibonacci swings, 16 horizontal levels. Every other bit must be 0 |
| 8 | `from_ms` | i64 | |
| 16 | `to_ms` | i64 | Not before `from_ms` |
| 24 | `sensitivity` | f64 | 0 to 1; higher finds more. 0.5 is the detector's default |

`payload_len` is 32. A value that breaks a rule is `BadPayload`. A range without bars is answered with no candidates, and so is every Detect to a core built without the detector (the `detect` feature of `nxt-scene`, `nxt-abi` and `nxt-wasm`, on by default).

Example: request 5, every kind, over one day, at the default sensitivity.

```
35 00  00 00  20 00 00 00    tag 0x0035, flags 0, payload_len 32
05 00 00 00                  request_id    5
1F 00 00 00                  kinds         0x1F, every kind
00 A8 DA 76 9B 01 00 00      from_ms       1767225600000
00 04 01 7C 9B 01 00 00      to_ms         1767312000000
00 00 00 00 00 00 E0 3F      sensitivity   0.5
```

### Replay

A **replay** plays the chart's history back as if it arrived from a feed, from a bar the user picks. The bars after the replay's **cursor** are not in the chart: nothing draws them, the readout and the crosshair do not reach them, [QueryValues](#0x001d-queryvalues) does not read them: the series ends at the cursor. Drawings stay as they are. Signals whose time is after the cursor are hidden until the cursor reaches them.

- **The host owns the clock.** The core never reads the time. It moves only on a [ReplayStep](#0x0044-replaystep), a [ReplaySeek](#0x0045-replayseek), or, while playing, an [Advance](#0x0046-advance) that says how much real time passed. A host that plays sends one Advance per animation frame and renders after it.
- **The history.** A [ReplayStart](#0x0040-replaystart) takes the bars the chart has (the base series) as the history and shows them up to the start. Live data during a replay, an UpdateBars or a Tick, goes into the history and is not shown. A PrependBars adds older bars to the history and to the bars shown. A [ReplayStop](#0x0041-replaystop) shows every bar of the history, the live data that came in included. A SetBars ends the replay and replaces everything.
- **Steps.** A step shows one more bar of the base series. The displayed interval is built from those bars as from live ones, so with a SetInterval a step can change the last displayed bar instead of adding one. The **cursor** is the time of the newest step shown: the bar's time, or with sub-bars the time of the last sub-bar shown.
- **Forward is live data.** A step forward, by ReplayStep or by Advance, takes the same path as an UpdateBars of that bar: indicators, Heikin Ashi bars, the tools that read bars, signals and alerts follow it as they follow live data, and give the same values and the same alerts. An alert that fires in a replay has the replayed bit set in its [AlertFired](#0x0220-alertfired).
- **Back, seek and start are loads.** They show another set of bars as a SetBars would: no alert fires, and every alert starts over (the first price after the move only learns the side). The indicators keep a copy of their state every 256 bars and compute again from the nearest one, so a step back costs at most 256 bars of each indicator.
- **Sub-bars.** A ReplayStart with a `sub_interval_ms` turns sub-bar simulation on. The core asks for bars of that shorter interval with [NeedSubBars](#0x0231-needsubbars), for the next 500 bars, and again when fewer than 250 of them are left; the host answers with [SetSubBars](#0x0047-setsubbars). A bar that has two or more sub-bars then takes one step per sub-bar: the first steps show it forming from its first sub-bars (the open of the first, the highest high, the lowest low, the close of the last, the sum of the volumes), and the last step shows the bar as the history has it. A bar whose sub-bars have not come appears whole, in one step.
- **Playing.** A [ReplayPlay](#0x0042-replayplay) with a speed in steps per second plays: each Advance takes `elapsed_ms × speed / 1000` steps and carries the fraction to the next Advance. Speed 0 takes one step per Advance. One Advance counts at most 1000 ms and takes at most 1000 steps, so a host that was asleep does not get its whole absence at once. At the last step the replay pauses and its mode is ended. The speed is kept from one replay to the next.
- **Picking the start.** With [ReplayPick](#0x0048-replaypick) on, the plot shows a line at the bar under the pointer and shades the bars after it. A press of the primary button in the plot starts a replay at that bar, with the sub-bar interval of the replay that is on (none when off), and picking turns off. While picking, moves and primary-button presses in the plot are for picking only: they do not draw, select or pan. Pointer input outside the plot, other buttons and the wheel work as usual.
- **Reports.** A [ReplayState](#0x0230-replaystate) event says the mode, the cursor, the speed and the picking state whenever one of them changes. While a replay is on, a small triangle on the time axis under the last bar marks the cursor.
- **Builds without replay.** Replay is the `replay` feature of `nxt-scene`, `nxt-abi` and `nxt-wasm`, on by default; it adds about 12 KB to the gzipped WebAssembly module. A core built without it decodes and checks every replay command and does nothing with it: no replay starts and ReplayState is never sent. QueryValues and Crosshair work in every build.

ReplayStart is checked against the data (see [Checks against the data](#checks-against-the-data)). The other replay commands are not: ReplayStop, ReplayPlay, ReplayPause, ReplayStep, ReplaySeek, Advance and SetSubBars do nothing when no replay is on.

### `0x0040` ReplayStart

Starts a replay, paused, with the bars up to `at_ms` shown.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `at_ms` | i64 | The start: the last step whose time is at or before it is shown. Before the first bar, the first bar is shown |
| 8 | `sub_interval_ms` | i64 | 0, no sub-bars; or the interval of the sub-bars, in milliseconds. Not negative |

`payload_len` is 16. A negative `sub_interval_ms`, or another `payload_len`, is rejected with `BadPayload`. Against the data: the chart has at least one bar, and a `sub_interval_ms` above 0 is shorter than the base interval; otherwise the buffer fails with `BadPayload`.

A ReplayStart during a replay starts again in the same history at the new time, paused; the sub-bars it holds are kept when the interval is the same. A ReplayStart turns picking off.

Example: a replay from 2026-01-01 00:00 UTC with one-minute sub-bars.

```
40 00  00 00  10 00 00 00    tag 0x0040, flags 0, payload_len 16
00 A8 DA 76 9B 01 00 00      at_ms            1767225600000
60 EA 00 00 00 00 00 00      sub_interval_ms  60000, one-minute sub-bars
```

### `0x0041` ReplayStop

Ends the replay: every bar of the history is shown, live data that came during the replay included, and the indicators compute on them. Nothing fires. `payload_len` is 0; another is rejected with `BadPayload`.

Example:

```
41 00  00 00  00 00 00 00    tag 0x0041, flags 0, payload_len 0
```

### `0x0042` ReplayPlay

Plays at a speed. The host then sends [Advance](#0x0046-advance) commands.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `speed` | f64 | Steps per second, from 0.1 to 1000; or 0, one step per Advance |

`payload_len` is 8. Another `speed` (NaN included) or another `payload_len` is rejected with `BadPayload`. At the end of the history the speed is kept and the replay stays ended. A ReplayPlay while playing changes the speed.

Example: ten steps a second.

```
42 00  00 00  08 00 00 00    tag 0x0042, flags 0, payload_len 8
00 00 00 00 00 00 24 40      speed  10.0 steps a second
```

### `0x0043` ReplayPause

Stops playing. The cursor stays. `payload_len` is 0; another is rejected with `BadPayload`.

Example:

```
43 00  00 00  00 00 00 00    tag 0x0043, flags 0, payload_len 0
```

### `0x0044` ReplayStep

Moves the cursor by a number of steps, playing or paused.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `steps` | i32 | Forward when positive, back when negative. 0 does nothing |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. A non-zero `reserved` or another `payload_len` is rejected with `BadPayload`. The move stops at the first step and at the last. A step forward is live data and a step back is a load (see [Replay](#replay)).

Example: one step back.

```
44 00  00 00  08 00 00 00    tag 0x0044, flags 0, payload_len 8
FF FF FF FF                  steps     -1, one step back
00 00 00 00                  reserved  0
```

### `0x0045` ReplaySeek

Moves the cursor to a time, as a load: nothing fires. Playing goes on from there.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `at_ms` | i64 | As in ReplayStart: the last step at or before it, or the first step |

`payload_len` is 8. Another `payload_len` is rejected with `BadPayload`.

Example:

```
45 00  00 00  08 00 00 00    tag 0x0045, flags 0, payload_len 8
80 96 11 77 9B 01 00 00      at_ms  1767229200000
```

### `0x0046` Advance

The host's clock: real time passed since the last Advance. While playing, the replay takes the steps that time is worth at its speed. Otherwise it does nothing.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `elapsed_ms` | f64 | Milliseconds. Finite, not negative. Above 1000 counts as 1000 |

`payload_len` is 8. A NaN, an infinite or a negative `elapsed_ms`, or another `payload_len`, is rejected with `BadPayload`.

Example: one frame of a 60 Hz display, give or take.

```
46 00  00 00  08 00 00 00    tag 0x0046, flags 0, payload_len 8
00 00 00 00 00 80 30 40      elapsed_ms  16.5
```

### `0x0047` SetSubBars

Sub-bars for the replay, the answer to a [NeedSubBars](#0x0231-needsubbars).

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `count` | u32 | Number of bars. May be 0 |
| 4 | `reserved` | u32 | 0 |
| 8 | `interval_ms` | i64 | The sub-bars' interval. Greater than 0 |
| 16 + 48·i | bar `i` | 48 bytes | `time_ms`, `open`, `high`, `low`, `close`, `volume`, as in [SetBars](#0x0002-setbars) |

`payload_len` is `16 + 48 × count`. The bars follow the rules of SetBars: times strictly increase and every number is finite. A command that breaks one is rejected with `BadPayload`.

- The sub-bars replace those the replay holds from the first one's time on. A host may send them in pieces, oldest first, and may send more than was asked for.
- The sub-bars of a bar are those from its time to the next bar's time (for the last bar, to one base interval after its time).
- A SetSubBars with another `interval_ms` than the replay's, or when no replay with sub-bars is on, is ignored.

Example: one one-minute sub-bar.

```
47 00  00 00  40 00 00 00    tag 0x0047, flags 0, payload_len 64
01 00 00 00                  count        1 bar
00 00 00 00                  reserved     0
60 EA 00 00 00 00 00 00      interval_ms  60000
00 A8 DA 76 9B 01 00 00      time_ms      1767225600000
00 00 00 00 00 00 59 40      open         100.0
00 00 00 00 00 40 59 40      high         101.0
00 00 00 00 00 E0 58 40      low          99.5
00 00 00 00 00 20 59 40      close        100.5
00 00 00 00 00 00 28 40      volume       12.0
```

### `0x0048` ReplayPick

Turns picking the start of a replay on or off (see [Replay](#replay)).

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `on` | u32 | 1 on, 0 off |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another `on`, a non-zero `reserved`, or another `payload_len` is rejected with `BadPayload`. Picking works with or without a replay on; a press starts a new replay in either case.

Example:

```
48 00  00 00  08 00 00 00    tag 0x0048, flags 0, payload_len 8
01 00 00 00                  on        1, picking
00 00 00 00                  reserved  0
```

### Trading overlay

The **trading overlay** draws what a broker holds: **order lines**, **position lines** and **trades**. The chart does not trade and keeps no account. The host (or the simulator of [sim-protocol.md](sim-protocol.md), which runs in its own module, not in the chart's) sends what to draw, and the chart reports what the user did with it. The host decides what follows and sends the lines again.

- **Levels.** Each order line has one level, at its price, and a second one at its second price when it has one (the trigger of a stop-limit). Each position line has a level at its average price, and one at its stop-loss and one at its take-profit when it has them. A level is a horizontal line across the main pane's plot, a label box at the plot's right edge, and a price tag on the right price axis. A level whose price is outside the main pane is not drawn.
- **Looks.** Order lines are drawn in the color of their side (style keys 27 buy and 28 sell): dashed for a limit, dotted for a stop, dashed with a dotted second price for a stop-limit, solid for a market order not yet filled. The label box holds the label, the quantity and, when the order can be cancelled, a cancel button `×`. A second price has no label box. A position's average price is a solid line in the color of its side; its box holds the quantity, the result in the color of `pnl_sign` (29 profit, 30 loss, the axis text color for 0), and a close button `×` when it can be closed. Its stop-loss is dashed in the loss color with a box `SL`, its take-profit dashed in the profit color with a box `TP`. Tags are filled with the level's color, their text in the color of the last-price label (key 11). Label boxes are kept inside the pane; when the plot is too small for one, the level has no box.
- **Trades.** A trade is a triangle at its entry, pointing up for a buy with its tip at the entry price and down for a sell, in the color of its side. A trade with an exit has a second triangle at the exit, pointing the other way, and a dashed line from entry to exit, both in the color of `result`. Its label is drawn beside the entry triangle when bars are at least 6 CSS pixels apart.
- **Layers.** The overlay is painted in the drawings layer (1), over the signals and under the user's drawings. While a level is dragged, that level is painted in the overlay layer (2) and nothing else of it is repainted: a move during a drag repaints layer 2 only.
- **The replay.** During a replay, an order line or a position line whose `since_ms` is after the cursor is not drawn, a trade whose entry is after the cursor is not drawn, and a trade whose exit is after the cursor is drawn as open.
- **Presses.** With a cursor tool armed (tools 0 to 9) and no gesture of the chart or of a drawing in progress, a press of the primary button in the plot goes first to the overlay, before signals and drawings:
  - on a cancel button: [OrderCancelClicked](#0x0241-ordercancelclicked); on a close button: [PositionCloseClicked](#0x0242-positioncloseclicked). The press is used: nothing else sees it.
  - on a level that can be dragged, within 4 CSS pixels of its line or on its label box: a drag starts and the press is used. Every event of that pointer belongs to the drag until it ends. Each move puts the level at the price under the pointer, kept at the same distance from the pointer as at the press and rounded to the decimals of the series' prices, and sends an [OrderLineDragged](#0x0240-orderlinedragged) or a [PositionLevelDragged](#0x0243-positionleveldragged) with phase 0 when that price changed. The release sends phase 1 with the final price and leaves the level there until the host sends the line again. Escape ([Key](#0x0026-key) 2) or a pointer Cancel sends phase 2 with the price before the drag and puts the level back. A press during a drag (its release was lost) ends the drag as a release would, then is handled as any press. Removing the line or clearing the orders or positions during its drag ends the drag with no event.
  - on the label box of a level that cannot be dragged: the press is used and nothing is sent.
  - on a trade's entry triangle: [TradeClicked](#0x0244-tradeclicked). The press is not used: the chart pans with it as usual.
- **Cursor.** Over a level that can be dragged the cursor is `ns-resize`; over a button or a trade's entry triangle, `pointer`.
- **Limits.** At most 1,024 order lines and 1,024 position lines: a new id beyond that is ignored. At most 100,000 trades: a SetTrades that would go beyond keeps the first ones. Texts are at most 64 bytes of UTF-8.

The trading commands are not checked against the data. Their `flags` (header) are 0; another is rejected with `BadPayload`.

### `0x0050` SetOrderLine

Adds an order line, or replaces the one with the same `id`.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0 and not `0xFFFFFFFF` |
| 4 | `side` | u32 | 0 buy, 1 sell |
| 8 | `kind` | u32 | 0 limit, 1 stop, 2 stop-limit, 3 market order not yet filled, 4 take-profit |
| 12 | `flags` | u32 | Bit 0 (1): the line can be dragged. Bit 1 (2): the label has a cancel button. Bit 2 (4): the order has a second price. Bit 3 (8): a style block ends the payload. Every other bit is 0 |
| 16 | `price` | f64 | Finite |
| 24 | `price2` | f64 | With bit 2: the second price, finite. Without it: all bits 0 |
| 32 | `since_ms` | i64 | When the order was placed; a replay whose cursor is before it hides the line. −2⁶³ for always |
| 40 | `qty_len` | u32 | Length of `qty` in bytes, at most 64 |
| 44 | `label_len` | u32 | Length of `label` in bytes, at most 64 |
| 48 | `qty` | bytes | UTF-8, zero-padded to a multiple of 8 |
| … | `label` | bytes | UTF-8, zero-padded to a multiple of 8 |
| … | `style` | 32 bytes | Only with bit 3; see below |

`payload_len` is 48 plus both padded texts, plus 32 with bit 3. Anything else, a field out of its rule, or non-zero padding is rejected with `BadPayload`.

Without a style, the line takes the color of its side (a take-profit line the profit color) and its dash from its kind: limit, stop-limit and take-profit dashed, stop dotted, a market order solid. It runs across the whole plot. The style block changes that:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `line_rgba` | u32 | Color of the line, the label's border and the axis tag; 0 for the default |
| 4 | `body_rgba` | u32 | Fill of the label box; 0 for the background |
| 8 | `text_rgba` | u32 | Color of the label's texts; 0 for the line's color |
| 12 | `dash` | u32 | 0 solid, 1 dashed, 2 dotted, 3 by kind as above |
| 16 | `line_width` | f32 | Width of the line in CSS pixels, more than 0 and at most 16; 0 for one device pixel |
| 20 | `flags` | u32 | Bit 0 (1): the line starts at `since_ms` instead of the left edge of the plot. Every other bit is 0 |
| 24 | `reserved` | u64 | 0 |

The engine does not keep a dragged line at its new price on its own: when the drag ends, the line stays where it was dropped until the host sends the order again. A host that wants to confirm a drag first sends the old order back to undo it, or the new one to keep it.

Example: a buy limit at 100.5 for "0.5", labelled "Buy", that can be dragged and cancelled, shown always.

```
50 00  00 00  40 00 00 00    tag 0x0050, flags 0, payload_len 64
01 00 00 00                  id         1
00 00 00 00                  side       0, buy
00 00 00 00                  kind       0, limit
03 00 00 00                  flags      3, can be dragged, cancel button
00 00 00 00 00 20 59 40      price      100.5
00 00 00 00 00 00 00 00      price2     none
00 00 00 00 00 00 00 80      since_ms   -2^63, always
03 00 00 00                  qty_len    3
03 00 00 00                  label_len  3
30 2E 35 00 00 00 00 00      qty        "0.5", padded
42 75 79 00 00 00 00 00      label      "Buy", padded
```

Example: a sell take-profit at 105 for "0.5", labelled "TP", with its own colors, a dotted line 2 pixels wide that starts when the order was placed.

```
50 00  00 00  60 00 00 00    tag 0x0050, flags 0, payload_len 96
02 00 00 00                  id         2
01 00 00 00                  side       1, sell
04 00 00 00                  kind       4, take-profit
0B 00 00 00                  flags      11, can be dragged, cancel button, style block
00 00 00 00 00 40 5A 40      price      105
00 00 00 00 00 00 00 00      price2     none
00 A8 DA 76 9B 01 00 00      since_ms   1767225600000
03 00 00 00                  qty_len    3
02 00 00 00                  label_len  2
30 2E 35 00 00 00 00 00      qty        "0.5", padded
54 50 00 00 00 00 00 00      label      "TP", padded
FF 9A A6 26                  line_rgba  0x26A69AFF
FF 2D 22 1E                  body_rgba  0x1E222DFF
FF FF FF FF                  text_rgba  0xFFFFFFFF
02 00 00 00                  dash       2, dotted
00 00 00 40                  line_width 2
01 00 00 00                  flags      1, the line starts at since_ms
00 00 00 00 00 00 00 00      reserved   0
```

### `0x0051` RemoveOrderLine

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0 and not `0xFFFFFFFF`. An id that is not there is ignored |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another, a bad `id` or a non-zero `reserved` is rejected with `BadPayload`. To remove every order line, use [ClearTrading](#0x0055-cleartrading).

Example:

```
51 00  00 00  08 00 00 00    tag 0x0051, flags 0, payload_len 8
01 00 00 00                  id         1
00 00 00 00                  reserved   0
```

### `0x0052` SetPositionLine

Adds a position line, or replaces the one with the same `id`.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `id` | u32 | Not 0 and not `0xFFFFFFFF` |
| 4 | `side` | u32 | 0 long, 1 short |
| 8 | `flags` | u32 | Bit 0 (1): has a stop-loss. Bit 1 (2): has a take-profit. Bit 2 (4): the stop-loss can be dragged (needs bit 0). Bit 3 (8): the take-profit can be dragged (needs bit 1). Bit 4 (16): the label has a close button. Every other bit is 0 |
| 12 | `pnl_sign` | i32 | −1 a loss, 0 none, 1 a profit: the color of `pnl` |
| 16 | `price` | f64 | The average entry price. Finite |
| 24 | `stop` | f64 | With bit 0: finite. Without it: all bits 0 |
| 32 | `target` | f64 | With bit 1: finite. Without it: all bits 0 |
| 40 | `since_ms` | i64 | When the position was opened; a replay whose cursor is before it hides the line. −2⁶³ for always |
| 48 | `qty_len` | u32 | At most 64 |
| 52 | `pnl_len` | u32 | At most 64 |
| 56 | `qty` | bytes | UTF-8, zero-padded to a multiple of 8 |
| … | `pnl` | bytes | UTF-8, zero-padded to a multiple of 8: the result as the host writes it |

`payload_len` is 56 plus both padded texts. Anything else, a field out of its rule, or non-zero padding is rejected with `BadPayload`. A host sends the line again when the result changes; only the drawings layer is repainted.

Example: short 2 at 100.0, a loss of 1.50, stop-loss 102.0 and take-profit 95.0 that can both be dragged, a close button, opened at 2026-01-01 00:00 UTC.

```
52 00  00 00  48 00 00 00    tag 0x0052, flags 0, payload_len 72
01 00 00 00                  id         1
01 00 00 00                  side       1, short
1F 00 00 00                  flags      31, stop, target, both draggable, close button
FF FF FF FF                  pnl_sign   -1, a loss
00 00 00 00 00 00 59 40      price      100.0
00 00 00 00 00 80 59 40      stop       102.0
00 00 00 00 00 C0 57 40      target     95.0
00 A8 DA 76 9B 01 00 00      since_ms   1767225600000
01 00 00 00                  qty_len    1
05 00 00 00                  pnl_len    5
32 00 00 00 00 00 00 00      qty        "2", padded
2D 31 2E 35 30 00 00 00      pnl        "-1.50", padded
```

### `0x0053` RemovePositionLine

The same payload as [RemoveOrderLine](#0x0051-removeorderline), for a position line.

Example:

```
53 00  00 00  08 00 00 00    tag 0x0053, flags 0, payload_len 8
01 00 00 00                  id         1
00 00 00 00                  reserved   0
```

### `0x0054` SetTrades

Trades to mark. They are numbered from 0 in the order they were sent since the last replace; [TradeClicked](#0x0244-tradeclicked) reports that number.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `mode` | u32 | 0 replaces the trades held, 1 appends to them |
| 4 | `count` | u32 | At most 100,000 |
| 8 | trades | | `count` trades, each as below |

A trade:

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `entry_ms` | i64 | |
| 8 | `entry_price` | f64 | Finite |
| 16 | `exit_ms` | i64 | Closed: at or after `entry_ms`. Open: 0 |
| 24 | `exit_price` | f64 | Closed: finite. Open: all bits 0 |
| 32 | `side` | u32 | 0 buy (long), 1 sell (short) |
| 36 | `flags` | u32 | Bit 0 (1): closed, it has an exit. Every other bit is 0 |
| 40 | `result` | i32 | −1 a loss, 0 even, 1 a profit |
| 44 | `label_len` | u32 | At most 64 |
| 48 | `label` | bytes | UTF-8, zero-padded to a multiple of 8 |

`payload_len` is 8 plus the trades, which end exactly at the end of the payload. Anything else, or a field out of its rule, is rejected with `BadPayload`.

Example: one long trade from 100.0 at 2026-01-01 00:00 UTC to 104.5 an hour later, a profit, labelled "#1".

```
54 00  00 00  40 00 00 00    tag 0x0054, flags 0, payload_len 64
00 00 00 00                  mode         0, replace
01 00 00 00                  count        1
00 A8 DA 76 9B 01 00 00      entry_ms     1767225600000
00 00 00 00 00 00 59 40      entry_price  100.0
80 96 11 77 9B 01 00 00      exit_ms      1767229200000
00 00 00 00 00 20 5A 40      exit_price   104.5
00 00 00 00                  side         0, buy
01 00 00 00                  flags        1, closed
01 00 00 00                  result       1, a profit
02 00 00 00                  label_len    2
23 31 00 00 00 00 00 00      label        "#1", padded
```

### `0x0055` ClearTrading

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `scope` | u32 | Bit 0 (1): every order line. Bit 1 (2): every position line. Bit 2 (4): every trade. At least one bit; every other bit is 0 |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another, a bad `scope` or a non-zero `reserved` is rejected with `BadPayload`.

Example: clear everything.

```
55 00  00 00  08 00 00 00    tag 0x0055, flags 0, payload_len 8
07 00 00 00                  scope      7, orders, positions and trades
00 00 00 00                  reserved   0
```

### View

These commands set what the chart shows and how it writes it. A new engine shows the last bars, fits every price scale to its data, writes prices with the precision of the data, writes dates in the Gregorian calendar, draws the crosshair at the pointer and draws the right price scales on the right.

### `0x0080` SetVisibleRange

Shows the bars from the first one at or after `from_ms` to the last one at or before `to_ms`, edge to edge across the plot. Until the user pans or zooms, the same bars are shown again when the plot changes width. Sent before the chart has bars or a size, it waits for them. A range that holds more bars than fit at the narrowest bar spacing, or fewer than fit at the widest, is shown at that spacing with its last bar at the right edge.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `from_ms` | i64 | |
| 8 | `to_ms` | i64 | Not less than `from_ms` |

`payload_len` is 16. Another, or `to_ms` less than `from_ms`, is rejected with `BadPayload`.

Example: the first day of 2026.

```
80 00  00 00  10 00 00 00    tag 0x0080, flags 0, payload_len 16
00 A8 DA 76 9B 01 00 00      from_ms    1767225600000
00 04 01 7C 9B 01 00 00      to_ms      1767312000000
```

### `0x0081` SetPriceRange

Sets the bottom and the top of one price scale, or makes it fit its data again. The range is in the units of the scale's labels: prices for a normal or a log scale, percent for a percent scale, the indexed value for an indexed one. A log scale ignores a range that reaches 0 or below. A double click on the axis and a Fit make the scale automatic again.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `pane_id` | u32 | A pane that exists (checked against the data) |
| 4 | `side` | u32 | 0 right, 1 left |
| 8 | `flags` | u32 | Bit 0 (1): automatic. Every other bit is 0 |
| 12 | `reserved` | u32 | 0 |
| 16 | `from` | f64 | Automatic: all bits 0. Otherwise finite |
| 24 | `to` | f64 | Automatic: all bits 0. Otherwise finite and not equal to `from` |

`payload_len` is 32. Another, or a field out of its rule, is rejected with `BadPayload`.

Example: the main pane's right scale from 95 to 110.

```
81 00  00 00  20 00 00 00    tag 0x0081, flags 0, payload_len 32
00 00 00 00                  pane_id    0
00 00 00 00                  side       0, right
00 00 00 00                  flags      0, manual
00 00 00 00                  reserved   0
00 00 00 00 00 C0 57 40      from       95
00 00 00 00 00 80 5B 40      to         110
```

### `0x0082` SetPricePrecision

Writes prices with `precision` decimals, whatever the precision of SetBars and SetSymbol, until it is sent again with `0xFFFFFFFF` (automatic). The precision of the data then applies again.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `precision` | u32 | 0 to 12, or `0xFFFFFFFF` for automatic |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another, or a field out of its rule, is rejected with `BadPayload`.

Example: four decimals.

```
82 00  00 00  08 00 00 00    tag 0x0082, flags 0, payload_len 8
04 00 00 00                  precision  4
00 00 00 00                  reserved   0
```

### `0x0083` SetCalendar

Sets the calendar of the time axis, the crosshair's time label and the readout. With the Jalali (Solar Hijri) calendar the axis puts its ticks on the first days of Jalali months and years, names the months `Far`, `Ord`, `Kho`, `Tir`, `Mor`, `Sha`, `Meh`, `Aba`, `Aza`, `Dey`, `Bah` and `Esf`, and writes dates as `1403-12-30`. Times of day and the time zone do not change. The conversion follows the leap years of the official calendar of Iran from Jalali year −61 to 3177 (Gregorian 560 to 3798); outside those years it uses years of the mean length of the 2,820-year cycle.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `calendar` | u32 | 0 Gregorian, 1 Jalali |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another, or a field out of its rule, is rejected with `BadPayload`.

Example: the Jalali calendar.

```
83 00  00 00  08 00 00 00    tag 0x0083, flags 0, payload_len 8
01 00 00 00                  calendar   1, jalali
00 00 00 00                  reserved   0
```

### `0x0084` SetPriceAxisSide

Puts the axis of the right price scales on the left of the plot, for right-to-left layouts, or back on the right. The left scales then go to the right. Scales keep their names: `side` 0 in other commands is still the main scale.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `side` | u32 | 0 right, 1 left |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another, or a field out of its rule, is rejected with `BadPayload`.

Example: the price axis on the left.

```
84 00  00 00  08 00 00 00    tag 0x0084, flags 0, payload_len 8
01 00 00 00                  side       1, left
00 00 00 00                  reserved   0
```

### `0x0085` SetCrosshair

Shows the crosshair at a time and a price of the main pane, as if a pointer were there, for charts that follow each other's crosshair. The time snaps to its bar as the pointer's does, and a [Crosshair](#0x0206-crosshair) event reports it. A pointer over the chart takes its place: any Pointer command removes it. Sent without bit 0, it removes it.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `flags` | u32 | Bit 0 (1): shown. Every other bit is 0 |
| 4 | `reserved` | u32 | 0 |
| 8 | `time_ms` | i64 | Without bit 0: 0 |
| 16 | `price` | f64 | With bit 0: finite. Without it: all bits 0 |

`payload_len` is 24. Another, or a field out of its rule, is rejected with `BadPayload`.

Example: the crosshair on the first bar of 2026 at 100.5.

```
85 00  00 00  18 00 00 00    tag 0x0085, flags 0, payload_len 24
01 00 00 00                  flags      1, shown
00 00 00 00                  reserved   0
00 A8 DA 76 9B 01 00 00      time_ms    1767225600000
00 00 00 00 00 20 59 40      price      100.5
```

### `0x0086` SetCrosshairMode

Sets how the crosshair is drawn. Mode 0 (normal) draws it at the pointer, as before. With mode 1 (magnet) the horizontal line, and the label it has on the price axis, snap to the nearest of the open, high, low and close of the bar under the pointer, measured in pixels; this holds in the main pane only, and in other panes the crosshair is drawn as in mode 0. With mode 2 (hidden) the crosshair's lines and labels are not drawn, neither for the pointer nor for one that [SetCrosshair](#0x0085-setcrosshair) shows; the readout, the legends, [Crosshair](#0x0206-crosshair) events, hovered drawings and cursors keep following the pointer. The Crosshair event reports the bar, not a price, and does not change with the mode. The mode stays until changed; a new engine uses normal. It only affects what a frame draws.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `mode` | u32 | 0 normal, 1 magnet, 2 hidden |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another, or a field out of its rule, is rejected with `BadPayload`.

Example: the magnet.

```
86 00  00 00  08 00 00 00    tag 0x0086, flags 0, payload_len 8
01 00 00 00                  mode       1, magnet
00 00 00 00                  reserved   0
```

### Checks against the data

Some commands are valid on their own but not for the data the engine has: an UpdateBars older than the last bar, a PrependBars that is not older than the first bar, a SetInterval that cannot be built from the base interval. The engine checks every command of a buffer against the data before it applies any, with the effect of each earlier command of the same buffer taken into account: a SetBars earlier in the buffer, or a Tick that starts a new bar. If one fails, the whole buffer is rejected with `BadPayload` and nothing is applied.

The commands of panes and sources are checked the same way, against the panes and sources the engine will have at that point of the buffer:

- AddPane: the pane id is new. RemovePane, SetPaneWeights, SetScaleMode and SetPriceRange: every pane they name exists, and RemovePane does not name pane 0.
- An engine has at most 32 panes. An AddPane, or an AddIndicator or AddCustomSource that needs a new pane, is refused when there are 32 already.
- AddIndicator and AddCustomSource: the id is not a source's, and the pane exists or is `0xFFFFFFFF`. AddCompare: the id is not a source's, or is a compare series'.
- SetIndicatorParams: the id is an indicator's. SetPlotData: the id is a custom source's and the plot is less than its `plot_count`. RemoveSource: the id is a source's. SetPlotStyle: the id is a source's and the plot is one of its plots.
- A command that names the id of an AddIndicator that the same buffer refused with a SourceError is not checked and not applied.
- ReplayStart: the chart has at least one bar, and its `sub_interval_ms` is 0 or shorter than the base interval.
- The drawing, signal, alert, Detect, QueryValues and other replay commands are not checked against the data. A drawing that cannot be made or changed is refused by the engine with a [DrawingRejected](#0x0216-drawingrejected) event, and the rest of the buffer is applied (see [Drawings](#drawings)).

A host that gets `BadPayload` for data it believes is right has lost track of the engine's series; it sends a SetBars to start again.

### Indicators and the data

Indicators follow the displayed series, the bars after SetInterval.

- An UpdateBars or a Tick that changes the last bar updates each indicator with that bar as a replacement of its last bar, then with each new bar. That costs the same whatever the number of bars.
- A SetBars, a PrependBars, a SetInterval, a SetTimeZone, a SetSymbol that changes the session start, a SetIndicatorParams and the AddIndicator itself compute the indicator again from the first bar.

### Buckets

The base interval and the displayed interval cut time into buckets. A bar's time is the start of its bucket. Every calculation is integer arithmetic, so the result is the same on every platform.

- **Fixed lengths** (seconds, minutes, hours): bucket `k` starts at `session_start + k × length`, in UTC, counted from the Unix epoch. The time zone plays no part, so bars the core builds line up with the bars an exchange sends whatever zone the chart shows.
- **Trading days**: a day starts at the first instant whose local time is that day at the session start. Across a daylight-saving change a day is 23 or 25 hours long. `n` days are counted from 1970-01-01.
- **Weeks** start on Monday at the session start, counted from the week of 1969-12-29.
- **Months** are calendar months that start on the first day at the session start, counted from January of year 0.

## Draw operations (core to host)

Tags `0x0101`–`0x01FF`. Coordinates are CSS pixels with the origin at the top left. The host scales by the device pixel ratio. The core knows that ratio from Resize and has already placed its coordinates so that edges land on device pixels; a host does not round or snap them.

The background rectangle that a repaint of layer 0 starts with is rounded up to a whole device pixel, so it may exceed the CSS size of the drawing area by less than one device pixel. It covers a surface whose size the host rounded up.

The core always writes `flags` as 0. A host ignores `flags` on a draw operation: it must not reject a message because they are non-zero.

A color is the number `0xRRGGBBAA` stored as a little-endian u32, so the four bytes on the wire are AA, BB, GG, RR in that order. Red, green and blue are sRGB. Alpha is straight, not premultiplied.

### Frames and layers

A display list is one **frame**. A frame does not repaint everything: the picture is split into **layers**, and a frame says for each layer whether it is repainted or kept.

- A host keeps one surface per layer, all the size of the drawing area, stacked by layer number with the higher number on top. A surface is transparent where nothing was painted. This version has three layers: `0`, the base (background, grid, series, axes), `1`, the drawings, and `2`, the overlay (crosshair, its labels, the readout, and the drawing that is being made or dragged).
- A frame is a sequence of [Layer](#0x0103-layer) messages, each followed by the operations of that layer. **Every frame lists every layer once, in increasing order, and no operation comes before the first Layer message.** A Layer message with a layer number of 3 or more is invalid in this version.
- An operation, for these rules, is a draw operation with a known tag. A message with a draw tag the host does not know is not an operation: it is skipped wherever it is, also before the first Layer message and after a kept layer.
- A Layer message with flag bit 0 set means: clear this layer to transparent, then paint the operations that follow, up to the next Layer message or the end of the frame.
- A Layer message with flag bit 0 clear means: this layer keeps the picture it has. No operation follows it; the next message, if there is one, is the next Layer.
- A host does only what the frame says. It never clears a surface on its own.
- A host that finds a frame that breaks one of these rules must not paint it: it checks the frame before it paints, reports an error and leaves every surface as it was. `nxt_protocol::check_frame` is the reference check of these rules.

**An empty frame.** A frame of length 0 has no Layer message. It is the one exception to "every layer once": the core writes it when there is nothing to paint on, which is when the width or the height of the drawing area is 0 (also before the first Resize). The host clears nothing and paints nothing.

**A frame the host does not paint.** When the events of a render hold a MeasureText, the frame of that render was laid out with estimated text widths. The host may drop such a frame without painting it (see [A frame, step by step](#a-frame-step-by-step)). The core allows for that: every layer that such a frame repaints is repainted again by the next frame. A frame whose render produced no MeasureText must be painted, because its layers will not be sent again.

### `0x0101` RectBatch

Filled rectangles in one color.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `rgba` | u32 | Color, `0xRRGGBBAA` |
| 4 | `count` | u32 | Number of rectangles. May be 0 |
| 8 + 16·i | `x`, `y`, `width`, `height` | 4 × f32 | Rectangle `i` |

`payload_len` is `8 + 16 × count`.

- **Count.** `payload_len` must equal `8 + 16 × count`. A RectBatch where it does not is invalid (`BadPayload`). So is one whose `payload_len` is less than 8, which has no `count` to read. Check this before reading any rectangle. `16 × count` can be larger than a 32-bit number holds, so work it out in a wider type.
- **Values.** The rectangle values are not validated. The reference decoder returns them as they are.

Example: one rectangle at (1, 2), 3 wide and 4 high, in color `0x11223344`.

```
01 01  00 00  18 00 00 00    tag 0x0101, flags 0, payload_len 24
44 33 22 11                  rgba     AA BB GG RR
01 00 00 00                  count    1
00 00 80 3F                  x        1.0
00 00 00 40                  y        2.0
00 00 40 40                  width    3.0
00 00 80 40                  height   4.0
```

### `0x0102` Lines

Straight line segments in one color.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `rgba` | u32 | Color, `0xRRGGBBAA` |
| 4 | `count` | u32 | Number of segments. May be 0 |
| 8 | `width` | f32 | Line width in CSS pixels |
| 12 | `dash` | u32 | 0 solid, 1 dashed, 2 dotted |
| 16 + 16·i | `x1`, `y1`, `x2`, `y2` | 4 × f32 | Segment `i`, from (`x1`, `y1`) to (`x2`, `y2`) |

`payload_len` is `16 + 16 × count`.

- **Count.** `payload_len` must equal `16 + 16 × count`, and must be at least 16. Otherwise the message is invalid (`BadPayload`). Work the product out in a wider type, as for RectBatch.
- **Dash.** `dashed` is 4 pixels on, 4 off. `dotted` is 1 on, 3 off. The lengths are CSS pixels and the pattern starts at (`x1`, `y1`) of each segment. A `dash` above 2 is invalid (`BadPayload`).
- **Drawing.** Each segment is stroked on its own, centred on the line between its two points, with square ends that stop at the points (butt caps). Segments are not joined.
- **Values.** `width` and the coordinates are not validated. The reference decoder returns them as they are.

Example: one dashed line, 1 pixel wide, from (0, 10.5) to (740, 10.5), in color `0x334155FF`.

```
02 01  00 00  20 00 00 00    tag 0x0102, flags 0, payload_len 32
FF 55 41 33                  rgba     AA BB GG RR
01 00 00 00                  count    1
00 00 80 3F                  width    1.0
01 00 00 00                  dash     1, dashed
00 00 00 00                  x1       0.0
00 00 28 41                  y1       10.5
00 00 39 44                  x2       740.0
00 00 28 41                  y2       10.5
```

### `0x0103` Layer

Starts the part of the frame that belongs to one layer. See [Frames and layers](#frames-and-layers).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `layer` | u32 | Layer number: 0 base, 1 drawings, 2 overlay. Not 3 or more |
| 4 | `flags` | u32 | Bit 0 (1) set: clear the layer and paint what follows. Bit 0 clear: keep the layer. Every other bit must be 0 |

`payload_len` is 8. Another `payload_len`, a `layer` of 3 or more, or a `flags` with a bit other than bit 0 set, is invalid (`BadPayload`). The decoder refuses a layer that does not exist on its own; the order of the layers is a rule of the [frame](#frames-and-layers), which `check_frame` checks.

This `flags` field is part of the payload. It is not the `flags` of the header, which a host ignores.

A new Layer message also ends the clip of the layer before it: every layer starts unclipped.

Example: a frame in which only the overlay changed. Layers 0 and 1 are kept. Layer 2 is cleared, and since no operation follows, it stays empty.

```
03 01  00 00  08 00 00 00    tag 0x0103, flags 0, payload_len 8
00 00 00 00                  layer    0
00 00 00 00                  flags    0, keep
03 01  00 00  08 00 00 00    tag 0x0103, flags 0, payload_len 8
01 00 00 00                  layer    1
00 00 00 00                  flags    0, keep
03 01  00 00  08 00 00 00    tag 0x0103, flags 0, payload_len 8
02 00 00 00                  layer    2
01 00 00 00                  flags    1, clear and repaint
```

### `0x0104` Text

One line of text in one color.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `rgba` | u32 | Color, `0xRRGGBBAA` |
| 4 | `font` | u8 | Font role. 0 is the interface font |
| 5 | `align` | u8 | 0 left, 1 center, 2 right |
| 6 | `baseline` | u8 | 0 alphabetic, 1 middle, 2 top, 3 bottom |
| 7 | `reserved` | u8 | Must be 0 |
| 8 | `x` | f32 | CSS pixels |
| 12 | `y` | f32 | CSS pixels |
| 16 | `size` | f32 | Font size in CSS pixels |
| 20 | `byte_len` | u32 | Length of the string in bytes |
| 24 | string | bytes | See [Strings](#strings) |

`payload_len` is `24 + pad8(byte_len)`. A Text that is shorter than 24 bytes, that breaks a rule for strings, whose `align` is above 2, whose `baseline` is above 3 or whose `reserved` is not 0 is invalid (`BadPayload`).

- **Font.** The core names a font by its role, not by its family. The host decides which family a role is, and uses the same one when it measures for TextMetrics. This version uses role 0 only. The field is a `u8` here and a `u32` in MeasureText and TextMetrics: the same role numbers in fields of different widths.
- **`align`** says which point of the text is at `x`: its left end, its centre or its right end.
- **`baseline`** says which line of the text is at `y`: the alphabetic baseline, the middle of the em box, its top or its bottom. These are the meanings of `textBaseline` on an HTML canvas.
- The text is drawn on one line as it is: no wrapping, and no meaning for a line feed.
- **Values.** `x`, `y`, `size` and the color are not validated.

Example: "09:30" in color `0xE2E8F0FF`, font role 0 at 11 pixels, ending at x = 792 with its middle at y = 123.5. The string is 5 bytes, so 3 zero bytes follow it.

```
04 01  00 00  20 00 00 00    tag 0x0104, flags 0, payload_len 32
FF F0 E8 E2                  rgba      AA BB GG RR
00                           font      0
02                           align     2, right
01                           baseline  1, middle
00                           reserved
00 00 46 44                  x         792.0
00 00 F7 42                  y         123.5
00 00 30 41                  size      11.0
05 00 00 00                  byte_len  5
30 39 3A 33 30               "09:30"
00 00 00                     padding
```

### `0x0105` ClipSet

Limits painting to a rectangle.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `x`, `y`, `width`, `height` | 4 × f32 | The rectangle, in CSS pixels |

`payload_len` is 16; any other is invalid (`BadPayload`). The values are not validated.

The operations that follow in this layer paint only inside the rectangle. That lasts until the next ClipSet, the next ClipClear or the next Layer. A ClipSet replaces the clip before it; two in a row do not intersect.

### `0x0106` ClipClear

Ends the clip: the operations that follow in this layer are not clipped. It has no payload: `payload_len` is 0, and any other is invalid (`BadPayload`). A ClipClear with no clip set does nothing.

### `0x0107` Polyline

One line through a list of points: indicator lines and the line chart types.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `rgba` | u32 | Color, `0xRRGGBBAA` |
| 4 | `count` | u32 | Number of points. May be 0 |
| 8 | `width` | f32 | Line width in CSS pixels |
| 12 | `dash` | u32 | 0 solid, 1 dashed, 2 dotted |
| 16 + 8·i | `x`, `y` | 2 × f32 | Point `i` |

`payload_len` is `16 + 8 × count`.

- **Count.** `payload_len` must equal `16 + 8 × count`, and must be at least 16. Otherwise the message is invalid (`BadPayload`). Work the product out in a wider type. A `dash` above 2 is invalid too.
- **Drawing.** One stroke from point 0 to the last point, centred on the line, with round joins and butt ends. The dash pattern (the lengths of [Lines](#0x0102-lines)) starts at point 0 and runs on along the whole line. Fewer than 2 points paint nothing. In a canvas: `lineJoin = "round"`, `lineCap = "butt"`, one path, one `stroke()`.
- **Values.** Not validated.

Example: a line 1.5 pixels wide from (0, 10) to (5, 12.5), dotted, in color `0xF59E0BFF`.

```
07 01  00 00  20 00 00 00    tag 0x0107, flags 0, payload_len 32
FF 0B 9E F5                  rgba     AA BB GG RR
02 00 00 00                  count    2
00 00 C0 3F                  width    1.5
02 00 00 00                  dash     2, dotted
00 00 00 00                  x        0.0
00 00 20 41                  y        10.0
00 00 A0 40                  x        5.0
00 00 48 41                  y        12.5
```

### `0x0108` Polygon

A filled area: indicator bands and clouds, the area and baseline chart types.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `rgba` | u32 | Color, `0xRRGGBBAA` |
| 4 | `count` | u32 | Number of points. May be 0 |
| 8 + 8·i | `x`, `y` | 2 × f32 | Point `i` |

`payload_len` is `8 + 8 × count`, under the same rules as RectBatch.

- **Drawing.** The closed outline through the points in order, back to point 0, filled by the non-zero winding rule. No stroke. Fewer than 3 points paint nothing. In a canvas: one path, `closePath()`, `fill("nonzero")`.
- **Values.** Not validated.

Example: a triangle in a translucent blue, `0x3B82F633`.

```
08 01  00 00  20 00 00 00    tag 0x0108, flags 0, payload_len 32
33 F6 82 3B                  rgba     AA BB GG RR
03 00 00 00                  count    3
00 00 00 00                  x        0.0
00 00 00 00                  y        0.0
00 00 A0 40                  x        5.0
00 00 00 00                  y        0.0
00 00 A0 40                  x        5.0
00 00 A0 40                  y        5.0
```

### `0x0109` Path

A shape of straight and curved pieces, filled and then stroked: the drawings, which need curves and ellipses. The core writes an ellipse or an arc as cubic curves, so a host needs no arc code and every host draws the same shape.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `fill` | u32 | Fill color, `0xRRGGBBAA`. An alpha of 0 paints no fill |
| 4 | `stroke` | u32 | Stroke color, `0xRRGGBBAA`. An alpha of 0 paints no stroke |
| 8 | `width` | f32 | Stroke width in CSS pixels |
| 12 | `dash` | u32 | 0 solid, 1 dashed, 2 dotted |
| 16 | `verb_count` | u32 | Number of verbs. At most 65,536 |
| 20 | `point_count` | u32 | Number of points |
| 24 | verbs | `verb_count` bytes | One byte each, then zero bytes up to a multiple of 8 |
| 24 + pad8(`verb_count`) + 8·i | `x`, `y` | 2 × f32 | Point `i` |

`payload_len` is `24 + pad8(verb_count) + 8 × point_count`. Work the sums out in a wider type.

| Verb | Name | Points it takes | Meaning |
|---|---|---|---|
| 0 | M | 1 | Starts a new figure at the point |
| 1 | L | 1 | A straight line to the point |
| 2 | Q | 2 | A quadratic curve: a control point, then the end point |
| 3 | C | 3 | A cubic curve: two control points, then the end point |
| 4 | Z | 0 | A straight line back to the start of the figure |

- **Checks.** A message is invalid (`BadPayload`) when `payload_len` is not what the counts say, `verb_count` is above 65,536, a verb is above 4, the first verb is not 0 (M), a padding byte is not 0, a `dash` is above 2, or the verbs together take another number of points than `point_count`. A path with no verb is valid and paints nothing.
- **Points.** Each verb takes its points from the list in order. A new figure starts at an M; a Z closes the figure and the current point goes back to its start.
- **Drawing.** The path is filled by the non-zero winding rule with `fill`, then stroked with `stroke`, `width` wide, round joins and butt ends, in the dash pattern of [Lines](#0x0102-lines). An open figure is filled as if it were closed. In a canvas: one path, `fill("nonzero")`, then `stroke()`.
- **Values.** Colors, `width` and the coordinates are not validated. The core writes a `width` greater than 0 and at most 16 (a drawing's `line_width`, or 1 for its thin parts) and any `fill` color, alpha 0 when the shape has no fill; a host draws what it gets.

Example: a quadratic shape in a translucent blue, `0x3B82F633`, with a dashed stroke `0x3B82F6FF` 1.5 pixels wide: M (0, 0), Q (5, 10) (10, 0), Z.

```
09 01  00 00  38 00 00 00    tag 0x0109, flags 0, payload_len 56
33 F6 82 3B                  fill         0x3B82F633, AA BB GG RR
FF F6 82 3B                  stroke       0x3B82F6FF, AA BB GG RR
00 00 C0 3F                  width        1.5
01 00 00 00                  dash         1, dashed
03 00 00 00                  verb_count   3
03 00 00 00                  point_count  3
00 02 04 00 00 00 00 00      verbs        M, Q, Z and 5 zero bytes
00 00 00 00                  x            0.0
00 00 00 00                  y            0.0
00 00 A0 40                  x            5.0
00 00 20 41                  y            10.0
00 00 20 41                  x            10.0
00 00 00 00                  y            0.0
```

## Events (core to host)

Tags `0x0201`–`0x02FF`. Events are the third buffer: what the core wants from the host besides painting.

- The events buffer holds every event the core produced since the previous `nxt_render`, in the order they were produced: those from applying commands, then those from building the frame. `nxt_render` closes it and starts the next one.
- A host reads it after `nxt_render`, with `nxt_events_len` and `nxt_events_ptr`, as it reads the display list. See [Buffers](#buffers) for how long the pointer is valid.
- **Each event is delivered once.** The next `nxt_render` replaces the buffer, so a host reads the events after every `nxt_render`, also after one whose frame it does not paint.
- The core always writes `flags` as 0, and a host ignores them, as for draw operations. A host skips an event tag it does not know.
- Most frames have no events, and the buffer is empty.

### `0x0201` MeasureText

The core needed the width of a string and did not know it, so it used an estimate. The host measures the string and answers with a [TextMetrics](#0x0008-textmetrics) command.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `font` | u32 | Font role, as in Text |
| 4 | `size` | f32 | Font size in CSS pixels |
| 8 | `byte_len` | u32 | Length of the string in bytes |
| 12 | `reserved` | u32 | Written as 0 |
| 16 | string | bytes | See [Strings](#strings) |

`payload_len` is `16 + pad8(byte_len)`. A MeasureText that is shorter than 16 bytes, that breaks a rule for strings or whose `reserved` is not 0 is invalid (`BadPayload`). A decoder does not validate `size`; the core always writes a finite `size` that is 0 or more.

**What this engine asks for.** It does not ask for whole numbers, which change with every pointer move. It asks for single characters and short runs:

- With the first frame that has data, it asks for each character a number is written with: the digits `0` to `9`, `.`, `,`, `-`, `+`, `%`, `:` and a lone space. In the same frame it asks for the words of the readout (`O`, `H`, `L`, `C`, `(`, `)`, `Vol` and the like).
- The width of a numeric string is the sum of the widths of its characters. Any other text is split into numeric characters, each measured alone, and maximal runs of other characters, each measured as one string; its width is the sum of those pieces. A month name on the time axis is one run.

So a host must:

- return the advance of a lone space, which is not zero in most fonts;
- draw font role 0 so that the width of a string equals the sum of the widths of its pieces: no kerning and no ligatures across pieces. A font with tabular digits is recommended, so that every digit has the same width.

Other rules:

- The core asks once for each new combination of font, size and string, and remembers the answer. A chart that has been on screen for a moment rarely asks.
- The core remembers a limited number of answers (4,096) and forgets all of them when that is full. It also forgets all of them after an [Invalidate](#0x0009-invalidate) with bit 0 set. It then asks again, so a host must be ready to measure a string it has measured before.
- The string lives in the events buffer. Copy it, or measure it, before the next `nxt_render`.

Example: a MeasureText for "46925.65" in font role 0 at 11 pixels. This engine would ask for the characters of such a number one at a time, but the format allows any string, and a host measures whatever it is asked.

```
01 02  00 00  18 00 00 00    tag 0x0201, flags 0, payload_len 24
00 00 00 00                  font      0
00 00 30 41                  size      11.0
08 00 00 00                  byte_len  8
00 00 00 00                  reserved
34 36 39 32 35 2E 36 35      "46925.65"
```

### `0x0202` Cursor

The mouse cursor the core wants over the chart changed.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `cursor` | u32 | 0 default, 1 crosshair, 2 grab, 3 grabbing, 4 vertical resize, 5 horizontal resize, 6 pointer, 7 zoom in, 8 none |
| 4 | `reserved` | u32 | Written as 0 |

`payload_len` is 8. Another `payload_len`, a `cursor` above 8 or a non-zero `reserved` is invalid (`BadPayload`).

- The names are those of CSS: `default`, `crosshair`, `grab`, `grabbing`, `ns-resize` for 4, `ew-resize` for 5, `pointer` for 6 (over a drawing that a click selects, or that the eraser removes) and `zoom-in` for 7 (the zoom tool is armed). 8 is no cursor at all (`none`): the cursor tool that draws a dot paints its own, so the host hides the mouse cursor.
- The event is sent when the wanted cursor changes, not with every frame. Until the first one, the cursor is `default`.
- It may arrive with any render, including during a touch drag. A host applies it whatever the pointer type.

Example: the core wants the crosshair.

```
02 02  00 00  08 00 00 00    tag 0x0202, flags 0, payload_len 8
01 00 00 00                  cursor    1, crosshair
00 00 00 00                  reserved
```

### `0x0203` NeedHistory

The view is close to the first bar, and the core wants older bars. The host answers with a [PrependBars](#0x000a-prependbars), when it has them.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `before_ms` | i64 | Time of the first bar of the series. The host sends bars older than this |
| 8 | `count` | u32 | How many bars of the base interval the core would like. At least 1 |
| 12 | `reserved` | u32 | Written as 0 |

`payload_len` is 16. Another `payload_len`, a `count` of 0 or a non-zero `reserved` is invalid (`BadPayload`).

- The core asks after a frame in which the first visible bar is within one plot width of the first bar. That includes the first frame of a series too short to fill two screens.
- `count` is two screens of bars at the current zoom, in bars of the base interval, between 300 and 5,000.
- It asks once and waits: not again until a PrependBars arrives. After a PrependBars with the "no more history" bit, it does not ask again until the next SetBars.
- A host may send fewer bars than asked, or more. It answers with an empty PrependBars without the bit when it has nothing now but may later.

Example: 300 bars older than 2026-01-01 00:00 UTC.

```
03 02  00 00  10 00 00 00    tag 0x0203, flags 0, payload_len 16
00 A8 DA 76 9B 01 00 00      before_ms  1767225600000
2C 01 00 00                  count      300
00 00 00 00                  reserved
```

### `0x0204` RangeChanged

The bars in view changed. A host uses it to load what the view needs, or to keep other charts in step.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `from_ms` | i64 | Time of the first bar in view |
| 8 | `to_ms` | i64 | Time of the last bar in view. Not less than `from_ms` |
| 16 | `first_index` | i32 | Index of the first bar in view in the displayed series, from 0. Not negative |
| 20 | `last_index` | i32 | Index of the last bar in view. Not less than `first_index` |

`payload_len` is 24. Another `payload_len`, or values that break the notes, are invalid (`BadPayload`).

- It comes with the render after which the bars in view differ from those last reported, and not otherwise. A crosshair that moves sends none.
- The indexes count bars of the displayed interval. A PrependBars shifts them; the next RangeChanged has the new ones.
- No bar in view, or no bars at all, sends none.

Example: the first 100 one-minute bars of 2026 are in view.

```
04 02  00 00  18 00 00 00    tag 0x0204, flags 0, payload_len 24
00 A8 DA 76 9B 01 00 00      from_ms      1767225600000
20 4B 35 77 9B 01 00 00      to_ms        1767231540000
00 00 00 00                  first_index  0
63 00 00 00                  last_index   99
```

### `0x0205` SourceError

An indicator could not be added, or could not take new parameters, because of its kind or its parameters. See [AddIndicator](#0x0015-addindicator).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The source id of the AddIndicator or SetIndicatorParams |
| 4 | `code` | u32 | Why, below |
| 8 | `byte_len` | u32 | Length of the message in bytes |
| 12 | `reserved` | u32 | 0 |
| 16 | message | bytes | UTF-8, then zero bytes up to a multiple of 8. See [Strings](#strings) |

`payload_len` is `16 + pad8(byte_len)`. A non-zero `reserved` or a message that breaks the rules for strings is invalid (`BadPayload`).

| `code` | Meaning |
|---|---|
| 1 | No indicator has this kind |
| 2 | More parameters than the indicator takes |
| 3 | A parameter is NaN or infinite |
| 4 | A parameter is out of its range |
| 5 | A parameter that must be a whole number has a fraction |
| 6 | Each parameter is valid, but together they are not |

The message is an English sentence for people, which names the indicator, the parameter and the values it accepts. Its wording may change; a host that acts on the error uses `code`.

Example: indicator 7 was given a length of 0.

```
05 02  00 00  28 00 00 00    tag 0x0205, flags 0, payload_len 40
07 00 00 00                  id        7
04 00 00 00                  code      4, out of range
13 00 00 00                  byte_len  19
00 00 00 00                  reserved
6C 65 6E 67 74 68 20 6F      "length o"
75 74 20 6F 66 20 72 61      "ut of ra"
6E 67 65 00 00 00 00 00      "nge" and 5 zero bytes
```

### `0x0206` Crosshair

The bar under the crosshair changed, or the pane it is in. A host uses it for a data window: it can then ask for the values with [QueryValues](#0x001d-queryvalues).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `time_ms` | i64 | The bar's time. 0 when there is no bar |
| 8 | `index` | i32 | The bar's index in the displayed series, as RangeChanged and QueryValues count. −1 when there is no bar. Not below −1 |
| 12 | `pane` | u32 | The id of the pane under the pointer: 0 the main pane. `0xFFFFFFFF` when there is no bar |

`payload_len` is 16. Another `payload_len`, or an `index` below −1, is invalid (`BadPayload`).

- It comes at the end of a render, after RangeChanged, when the bar, its index or the pane differs from the last Crosshair sent. A move within one bar sends none.
- The bar is the one the crosshair is drawn on: the nearest bar to the pointer in the plot.
- Beyond the last bar the bar is the last one; before the first, the first. There is no bar when the pointer is not over a plot, while a drag is under way, and when there are no bars. Then `time_ms` is 0, `index` −1 and `pane` `0xFFFFFFFF`. The core starts in that state, so the first Crosshair comes when the pointer first reaches a bar.
- A PrependBars or a SetInterval changes the indexes; a Crosshair with the new index comes with the next render.
- During a replay the bar is never after the cursor.

Example: the pointer is on bar 1 of the main pane.

```
06 02  00 00  10 00 00 00    tag 0x0206, flags 0, payload_len 16
60 92 DB 76 9B 01 00 00      time_ms  1767225660000
01 00 00 00                  index    1
00 00 00 00                  pane     0
```

### `0x0207` Values

The answer to a [QueryValues](#0x001d-queryvalues).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `request_id` | u32 | The QueryValues' |
| 4 | `source_id` | u32 | The QueryValues' |
| 8 | `from_index` | i32 | The index of the first bar in the answer |
| 12 | `plot_count` | u32 | Number of plots. At most 64 |
| 16 | `count` | u32 | Number of bars. At most 65,536 |
| 20 | `reserved` | u32 | 0 |
| 24 + 8·(p·`count` + i) | value | f64 | Plot `p` at bar `from_index + i`. NaN where there is no value |

`payload_len` is `24 + 8 × plot_count × count`. Another `payload_len`, a `plot_count` above 64, a `count` above 65,536 or a non-zero `reserved` is invalid (`BadPayload`). The values are plot by plot: every bar of plot 0, then every bar of plot 1. See QueryValues for what the plots are.

Example: source 2 has two plots; bars 100 and 101. Plot 1 has no value at bar 101.

```
07 02  00 00  38 00 00 00    tag 0x0207, flags 0, payload_len 56
04 00 00 00                  request_id  4
02 00 00 00                  source_id   2
64 00 00 00                  from_index  100
02 00 00 00                  plot_count  2
02 00 00 00                  count       2
00 00 00 00                  reserved    0
00 00 00 00 00 60 59 40      value       plot 0, bar 100: 101.5
00 00 00 00 00 90 59 40      value       plot 0, bar 101: 102.25
00 00 00 00 00 C0 58 40      value       plot 1, bar 100: 99.0
00 00 00 00 00 00 F8 7F      value       plot 1, bar 101: NaN
```

### `0x0210` DrawingCreated

A drawing was made: by the user with a tool, by an AddDrawing, by an ImportDrawings, by a clone, or by an undo or a redo.

The payload is the record of the drawing, laid out as the payload of an [AddDrawing](#0x0021-adddrawing): the 24 bytes of the fields, the anchors, then the property list. The rules for the record are those of AddDrawing; a record that breaks one is invalid (`BadPayload`).

Example: drawing 9, a horizontal line (tool 13) at 105.25, made with `z` 1.

```
10 02  00 00  40 00 00 00    tag 0x0210, flags 0, payload_len 64
09 00 00 00                  id            9
0D 00 00 00                  tool          13, horizontal_line
00 00 00 00                  pane          0
00 00 00 00                  flags         0
01 00 00 00                  z             1
01 00 00 00                  anchor_count  1
00 A8 DA 76 9B 01 00 00      time_ms       1767225600000
00 00 00 00 00 50 5A 40      price         105.25
01 00 00 00                  count         1 entry
00 00 00 00                  block_count   0
01 00 00 00                  key           1, line_color
01 00 00 00                  kind          1, color
FF 0B 9E F5                  value         0xF59E0BFF, AA BB GG RR
00 00 00 00                  upper bytes   0
```

### `0x0211` DrawingChanged

A drawing changed: its anchors, properties, flags, `z` or pane, by the user or by a command. The payload is the full record, as in DrawingCreated.

Example: drawing 9, now locked, moved to 106.0.

```
11 02  00 00  40 00 00 00    tag 0x0211, flags 0, payload_len 64
09 00 00 00                  id            9
0D 00 00 00                  tool          13, horizontal_line
00 00 00 00                  pane          0
01 00 00 00                  flags         1, locked
01 00 00 00                  z             1
01 00 00 00                  anchor_count  1
00 A8 DA 76 9B 01 00 00      time_ms       1767225600000
00 00 00 00 00 80 5A 40      price         106.0
01 00 00 00                  count         1 entry
00 00 00 00                  block_count   0
01 00 00 00                  key           1, line_color
01 00 00 00                  kind          1, color
FF 0B 9E F5                  value         0xF59E0BFF, AA BB GG RR
00 00 00 00                  upper bytes   0
```

### `0x0212` DrawingRemoved

A drawing was removed: by the user, by a RemoveDrawing, by an import that replaces, or by an undo.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The drawing. Not 0 |
| 4 | `reserved` | u32 | Written as 0 |

`payload_len` is 8. Another `payload_len`, an `id` of 0 or a non-zero `reserved` is invalid (`BadPayload`).

Example: drawing 7 was removed.

```
12 02  00 00  08 00 00 00    tag 0x0212, flags 0, payload_len 8
07 00 00 00                  id        7
00 00 00 00                  reserved  0
```

### `0x0213` SelectionChanged

The selected drawing changed.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The selected drawing, or 0 when none is selected |
| 4 | `reserved` | u32 | Written as 0 |

`payload_len` is 8. Another `payload_len` or a non-zero `reserved` is invalid (`BadPayload`).

Example: drawing 7 is selected.

```
13 02  00 00  08 00 00 00    tag 0x0213, flags 0, payload_len 8
07 00 00 00                  id        7
00 00 00 00                  reserved  0
```

### `0x0214` ToolChanged

The armed tool changed: the user picked one, a SetTool armed one, or a tool disarmed itself after one drawing.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `tool` | u32 | The tool that is armed now. 0 is the cursor |
| 4 | `flags` | u32 | Bit 0 (1): the tool stays armed after a drawing, as in [SetTool](#0x0020-settool). Every other bit is 0 |

`payload_len` is 8. Another `payload_len`, or a `flags` with another bit set, is invalid (`BadPayload`).

- Every SetTool that the engine accepts sends one, also when the tool and the flag are those already armed, so a host can treat it as the answer to the SetTool.
- The engine sends `tool` 0 (the cursor) with `flags` 0 when a tool disarms itself: after the one drawing of a tool that does not stay, after an Escape that disarms it, and after a drag of the zoom tool that does not stay.
- A SetTool with a tool that does not exist sends no ToolChanged; it is a DrawingRejected with code 1.

Example: `trend_line` (tool 10) is armed and disarms itself after one drawing.

```
14 02  00 00  08 00 00 00    tag 0x0214, flags 0, payload_len 8
0A 00 00 00                  tool      10, trend_line
00 00 00 00                  flags     0, does not stay
```

### `0x0215` Exported

The answer to an [ExportDrawings](#0x002b-exportdrawings).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `request_id` | u32 | The `request_id` of the ExportDrawings |
| 4 | `byte_len` | u32 | Length of the JSON in bytes |
| 8 | json | bytes | UTF-8, then zero bytes up to a multiple of 8. See [Strings](#strings) |

`payload_len` is `8 + pad8(byte_len)`. A string that breaks the rules for strings is invalid (`BadPayload`). The JSON is the document that [Drawings](#drawings) describes.

Example: the answer to request 1 when there is no drawing.

```
15 02  00 00  28 00 00 00    tag 0x0215, flags 0, payload_len 40
01 00 00 00                  request_id  1
1B 00 00 00                  byte_len    27
7B 22 76 65 72 73 69 6F      {"versio
6E 22 3A 31 2C 22 64 72      n":1,"dr
61 77 69 6E 67 73 22 3A      awings":
5B 5D 7D 00 00 00 00 00      [] } and 5 zero bytes
```

### `0x0216` DrawingRejected

A drawing command was valid but the engine could not carry it out. See [Drawings](#drawings) for the codes.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The id of the drawing in the command, or 0 when the command has none, as an ImportDrawings with JSON that cannot be read |
| 4 | `code` | u32 | 1 unknown-tool, 2 anchor-count, 3 bad-property, 4 unknown-pane, 5 unknown-drawing, 6 id-in-use, 7 bad-json, 8 too-many, 9 no-alert, 10 unknown-alert |

`payload_len` is 8. Another `payload_len`, or a `code` that is 0 or above 10, is invalid (`BadPayload`). For a SetAlert or a RemoveAlert, `id` is the alert's id; for a signal command it is 0. A host that acts on the error uses `code`.

Example: a command for drawing 12 named a tool that does not exist.

```
16 02  00 00  08 00 00 00    tag 0x0216, flags 0, payload_len 8
0C 00 00 00                  id        12
01 00 00 00                  code      1, unknown-tool
```

### `0x0220` AlertFired

An alert fired. See [Alerts](#alerts).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `alert_id` | u32 | |
| 4 | `drawing_id` | u32 | |
| 8 | `time_ms` | i64 | The time of the price that crossed: the bar's time, or the tick's |
| 16 | `price` | f64 | The price that crossed |
| 24 | `line_price` | f64 | The line's price at `time_ms` |
| 32 | `direction` | u8 | 1 crossing up, 2 crossing down |
| 33 | `flags` | 3 bytes, a 24-bit number | Bit 0 (1): replayed, the price came from a [replay](#replay) step, not from the feed. Every other bit is 0 |
| 36 | `label_len` | u32 | At most 256 |
| 40 | label | bytes | The SetAlert's label: UTF-8, then zero bytes up to a multiple of 8 |

`payload_len` is `40 + pad8(label_len)`. Another `payload_len`, a `direction` that is not 1 or 2, a `flags` with another bit, or a label that breaks the rules for strings is invalid (`BadPayload`). Read bytes 32 to 35 as one u32: the low byte is `direction`, the rest is `flags`.

Example: alert 3 on drawing 9 fired when the price rose to 105.5 over the line at 105.25.

```
20 02  00 00  28 00 00 00    tag 0x0220, flags 0, payload_len 40
03 00 00 00                  alert_id     3
09 00 00 00                  drawing_id   9
80 96 11 77 9B 01 00 00      time_ms      1767229200000
00 00 00 00 00 60 5A 40      price        105.5
00 00 00 00 00 50 5A 40      line_price   105.25
01 00 00 00                  direction    1, up; flags 0, from the feed
00 00 00 00                  label_len    0
```

### `0x0221` Detected

The answer to a [Detect](#0x0035-detect): the patterns found, best first.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `request_id` | u32 | The Detect's |
| 4 | `count` | u32 | Number of candidates |
| 8 | candidates | | `count` candidates, back to back, to the end of the payload |

A **candidate**:

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `score` | f64 | 0 to 1: how convincing it is |
| 8 | `kind` | u32 | The kind's bit of the Detect mask |
| 12 | `pivot_count` | u32 | |
| 16 | `label_len` | u32 | At most 256 |
| 20 | `record_len` | u32 | Length of the record, a multiple of 8 |
| 24 | pivots | 8 bytes each | The times (i64) of the bars the pattern was fitted to |
| then | label | bytes | `support`, `resistance`, `ascending channel`, `rising wedge`, `upswing` and so on: UTF-8, then zero bytes up to a multiple of 8 |
| then | record | `record_len` bytes | An [AddDrawing](#0x0021-adddrawing) payload with `id` 0, pane 0, flags 0, z 0, the tool's anchors and no properties |

The tools are `trend_line` (kind 1), `parallel_channel` (2), `triangle_pattern` (4), `fib_retracement` (8) and `horizontal_line` (16). To add a candidate, a host writes its own drawing id over the record's first 4 bytes and sends the record as the payload of an AddDrawing. A record that breaks the rules of AddDrawing, other than its `id` of 0, is invalid (`BadPayload`).

Example: request 5 found one horizontal level at 105.25, touched at two bars.

```
21 02  00 00  70 00 00 00    tag 0x0221, flags 0, payload_len 112
05 00 00 00                  request_id     5
01 00 00 00                  count          1
00 00 00 00 00 00 E8 3F      score          0.75
10 00 00 00                  kind           16, horizontal level
02 00 00 00                  pivot_count    2
0A 00 00 00                  label_len      10
30 00 00 00                  record_len     48
00 A8 DA 76 9B 01 00 00      pivot          1767225600000
80 96 11 77 9B 01 00 00      pivot          1767229200000
72 65 73 69 73 74 61 6E      resistan
63 65 00 00 00 00 00 00      ce and 6 zero bytes
00 00 00 00                  id             0
0D 00 00 00                  tool           13, horizontal_line
00 00 00 00                  pane           0
00 00 00 00                  flags          0
00 00 00 00                  z              0
01 00 00 00                  anchor_count   1
00 A8 DA 76 9B 01 00 00      time_ms        1767225600000
00 00 00 00 00 50 5A 40      price          105.25
00 00 00 00                  count          0 properties
00 00 00 00                  block_count    0
```

### `0x0222` SignalClicked

The user pressed on a drawing of a signal, with a cursor tool armed and no drawing of their own at that point.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The signal's id |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another `payload_len`, an `id` of 0 or a non-zero `reserved` is invalid (`BadPayload`).

Example:

```
22 02  00 00  08 00 00 00    tag 0x0222, flags 0, payload_len 8
01 00 00 00                  id         1
00 00 00 00                  reserved   0
```

### `0x0230` ReplayState

The state of the replay changed. See [Replay](#replay).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `mode` | u32 | 0 off, 1 paused, 2 playing, 3 ended (paused at the last step of the history) |
| 4 | `flags` | u32 | Bit 0 (1): sub-bar simulation is on. Bit 1 (2): picking is on. Every other bit is 0 |
| 8 | `cursor_ms` | i64 | The cursor: the time of the newest step shown. 0 when off |
| 16 | `speed` | f64 | The speed, steps per second, 0 for one step per Advance. Kept when off |
| 24 | `index` | i32 | The index of the last bar shown in the displayed series. −1 when off. Not below −1 |
| 28 | `reserved` | u32 | 0 |

`payload_len` is 32. Another `payload_len`, a `mode` above 3, a `flags` with another bit, an `index` below −1 or a non-zero `reserved` is invalid (`BadPayload`).

It comes at the end of a render when one of the fields differs from the last ReplayState sent. The core starts off, at speed 1, and sends nothing until that changes: the first ReplayState comes with a ReplayStart, a ReplayPlay or picking. A step reports the new cursor; a host that plays gets one ReplayState per render in which the cursor moved.

Example: paused at bar 499, with sub-bars, at ten steps a second.

```
30 02  00 00  20 00 00 00    tag 0x0230, flags 0, payload_len 32
01 00 00 00                  mode       1, paused
01 00 00 00                  flags      1, sub-bars
00 A8 DA 76 9B 01 00 00      cursor_ms  1767225600000
00 00 00 00 00 00 24 40      speed      10.0
F3 01 00 00                  index      499
00 00 00 00                  reserved   0
```

### `0x0231` NeedSubBars

The replay needs sub-bars. The host answers with [SetSubBars](#0x0047-setsubbars).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `from_ms` | i64 | The time of the first sub-bar wanted |
| 8 | `to_ms` | i64 | The end: the sub-bars wanted have times from `from_ms` up to, not including, `to_ms`. Greater than `from_ms` |
| 16 | `interval_ms` | i64 | The sub-bars' interval, the ReplayStart's. Greater than 0 |

`payload_len` is 24. Another `payload_len`, a `to_ms` not greater than `from_ms`, or an `interval_ms` not above 0 is invalid (`BadPayload`).

Each range is asked for once. A host that cannot get sub-bars does not answer: those bars appear whole. A host that answers late is fine: a bar uses its sub-bars if they came before its first step.

Example: the sub-bars of one hour.

```
31 02  00 00  18 00 00 00    tag 0x0231, flags 0, payload_len 24
00 A8 DA 76 9B 01 00 00      from_ms      1767225600000
80 96 11 77 9B 01 00 00      to_ms        1767229200000
60 EA 00 00 00 00 00 00      interval_ms  60000
```

### `0x0240` OrderLineDragged

The user dragged a level of an order line. See [Trading overlay](#trading-overlay).

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The order line's id. Not 0 |
| 4 | `which` | u32 | 0 the price, 1 the second price |
| 8 | `price` | f64 | Where the level is. Finite |
| 16 | `phase` | u32 | 0 moving, 1 done (released), 2 cancelled (`price` is the one before the drag) |
| 20 | `reserved` | u32 | 0 |

`payload_len` is 24. Another `payload_len`, an `id` of 0, a `which` above 1, a `price` that is not finite, a `phase` above 2 or a non-zero `reserved` is invalid (`BadPayload`).

Example: the price of order 1 released at 101.25.

```
40 02  00 00  18 00 00 00    tag 0x0240, flags 0, payload_len 24
01 00 00 00                  id         1
00 00 00 00                  which      0, the price
00 00 00 00 00 50 59 40      price      101.25
01 00 00 00                  phase      1, done
00 00 00 00                  reserved   0
```

### `0x0241` OrderCancelClicked

The user pressed the cancel button of an order line.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `id` | u32 | The order line's id. Not 0 |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another `payload_len`, an `id` of 0 or a non-zero `reserved` is invalid (`BadPayload`). The line stays until the host removes it.

Example:

```
41 02  00 00  08 00 00 00    tag 0x0241, flags 0, payload_len 8
01 00 00 00                  id         1
00 00 00 00                  reserved   0
```

### `0x0242` PositionCloseClicked

The user pressed the close button of a position line. The same payload as [OrderCancelClicked](#0x0241-ordercancelclicked).

Example:

```
42 02  00 00  08 00 00 00    tag 0x0242, flags 0, payload_len 8
01 00 00 00                  id         1
00 00 00 00                  reserved   0
```

### `0x0243` PositionLevelDragged

The user dragged the stop-loss or the take-profit of a position line. The same payload as [OrderLineDragged](#0x0240-orderlinedragged), with `which` 0 for the stop-loss and 1 for the take-profit.

Example: the stop-loss of position 1 moving through 102.5.

```
43 02  00 00  18 00 00 00    tag 0x0243, flags 0, payload_len 24
01 00 00 00                  id         1
00 00 00 00                  which      0, the stop-loss
00 00 00 00 00 A0 59 40      price      102.5
00 00 00 00                  phase      0, moving
00 00 00 00                  reserved   0
```

### `0x0244` TradeClicked

The user pressed on a trade's entry triangle.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `index` | u32 | The trade's number, from 0, in the order the trades were sent since the last replace |
| 4 | `reserved` | u32 | 0 |

`payload_len` is 8. Another `payload_len` or a non-zero `reserved` is invalid (`BadPayload`).

Example:

```
44 02  00 00  08 00 00 00    tag 0x0244, flags 0, payload_len 8
00 00 00 00                  index      0
00 00 00 00                  reserved   0
```

### `0x0250` PanesChanged

The panes or their price scales changed: a pane was added or removed, a weight changed (also by the user's drag of a separator), a scale's mode changed, a scale became automatic or manual, or a manual scale's range changed (also by the user's drag of an axis). It is sent at most once per render, with every pane, top to bottom. An automatic scale's range follows the data and is not reported. A new engine has reported one pane, id 0, of weight 3, with both scales normal and automatic; it sends nothing until that changes.

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `count` | u32 | Number of panes |
| 4 | `reserved` | u32 | 0 |
| 8 | `panes` | 56 bytes each | See below |

Each pane:

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `pane_id` | u32 | |
| 4 | `weight` | f32 | Finite and more than 0 |
| 8 | `right` | 24 bytes | The right scale, see below |
| 32 | `left` | 24 bytes | The left scale |

Each scale:

| Offset | Field | Type | Notes |
|---|---|---|---|
| 0 | `mode` | u32 | 0 normal, 1 log, 2 percent, 3 indexed |
| 4 | `flags` | u32 | Bit 0 (1): automatic |
| 8 | `from` | f64 | The bottom of a manual scale, in the units of its labels; 0 when automatic |
| 16 | `to` | f64 | The top of a manual scale; 0 when automatic |

`payload_len` is 8 plus 56 per pane. Another, a `mode` out of range, other flag bits, or an automatic scale with a range that is not 0, is invalid (`BadPayload`).

Example: the main pane, and pane 1 below it with its right scale set from 20 to 80.

```
50 02  00 00  78 00 00 00    tag 0x0250, flags 0, payload_len 120
02 00 00 00                  count      2
00 00 00 00                  reserved   0
00 00 00 00                  pane_id    0
00 00 40 40                  weight     3
00 00 00 00                  mode       0, normal (right)
01 00 00 00                  flags      1, automatic
00 00 00 00 00 00 00 00      from       0
00 00 00 00 00 00 00 00      to         0
00 00 00 00                  mode       0, normal (left)
01 00 00 00                  flags      1, automatic
00 00 00 00 00 00 00 00      from       0
00 00 00 00 00 00 00 00      to         0
01 00 00 00                  pane_id    1
00 00 80 3F                  weight     1
00 00 00 00                  mode       0, normal (right)
00 00 00 00                  flags      0, manual
00 00 00 00 00 00 34 40      from       20
00 00 00 00 00 00 54 40      to         80
00 00 00 00                  mode       0, normal (left)
01 00 00 00                  flags      1, automatic
00 00 00 00 00 00 00 00      from       0
00 00 00 00 00 00 00 00      to         0
```

## Decoding and errors

A buffer is decoded in a single pass, in buffer order. The first invalid message decides the error; nothing after it is looked at.

Within one message the checks run in this order:

1. The header runs past the end of the buffer → `Truncated`.
2. `payload_len` is not a multiple of 8 → `BadPayload`.
3. The payload runs past the end of the buffer → `Truncated`.
4. The tag. In a command buffer, a tag the core does not know → `UnknownTag`. In a display list or an events buffer, a tag the host does not know is skipped and is not an error.
5. The flags (commands only) and the contents of the payload → `BadPayload`.

So a message with an unknown command tag and stray bytes after it is `UnknownTag`, and a message with a `payload_len` of 4 and no payload at all is `BadPayload`.

### A display list or an events buffer that fails a check

A host that paints checks each message when it reaches it: the framing (steps 1–3) and, for a tag it knows, the rules for that payload. At the first message that fails a check it stops and reports an error. It paints nothing from that message or after it. The messages before it may already be painted, so the frame on screen is incomplete. A host reads an events buffer the same way.

The reference decoders in `nxt-protocol` do not paint. `decode_display_list` returns the draw operations of a valid display list, and `decode_events` the events of a valid events buffer; each returns nothing at all when a message is invalid. They check each message on its own, not the order of the messages. `check_frame` checks both: every message as `decode_display_list` does, and the rules of [Frames and layers](#frames-and-layers). It is the reference for what a host must refuse to paint.

For tests, `dump_display_list` and `dump_events` turn a buffer into text, one line per message, and end the text of an invalid buffer with the error and the offset of the message that caused it.

## Status codes

`nxt_input_submit` and `nxt_render` return one of these.

| Value | Name | Meaning |
|---|---|---|
| 0 | Ok | The call did what it was asked to do: every command was applied, or the frame was built |
| 1 | Truncated | A header or payload runs past the end of the submitted bytes, or `nxt_input_submit` was given a `len` greater than what was reserved |
| 2 | UnknownTag | An unknown **command** tag: one this core does not know, including tag 0 |
| 3 | BadPayload | `payload_len` is not a multiple of 8 or is wrong for the tag, a command has a flag it does not define or a non-zero reserved field, a value breaks a rule of its message, or a command does not fit the engine's data (see [Checks against the data](#checks-against-the-data)) |
| 4 | BadEngine | The engine handle is invalid: it is 0, it was freed, or it was never issued |
| 5 | TooLarge | The frame or the events buffer is too long for its length to be reported as a `uint32_t` |

Any non-zero value is a failure. New codes may be added without a change of the version number, so a host treats a value it does not know as a failure.

`UnknownTag` is only about commands. A host does not raise an error for a draw tag or an event tag it does not know; it skips the message.

## Rules

1. **Commands are all-or-nothing.** If any message in a submitted buffer is invalid, or any command does not fit the engine's data, no command in that buffer is applied.
2. **The core rejects unknown command tags.** A host must not send what the core does not understand.
3. **A host skips unknown draw tags and unknown event tags.** After the framing checks (steps 1–3 above) it jumps `payload_len` bytes and continues. An older painter therefore keeps working when the core gains a new primitive. The reference decoders in `nxt-protocol` skip every tag they do not know, whatever its range.
4. **A pointer is valid for a stated time.** The address returned by `nxt_input_reserve` is valid until the next `nxt_input_reserve` or `nxt_engine_free` on that engine. The addresses returned by `nxt_display_ptr` and `nxt_events_ptr`, and the lengths returned by `nxt_display_len` and `nxt_events_len`, are valid until the next `nxt_render` or `nxt_engine_free` on that engine. See [Buffers](#buffers).
5. **In WebAssembly, never keep a view of memory across a call.** Any call may grow memory, which detaches every existing `ArrayBuffer` view. Create the view after the last call you make before you read or write.
6. **A frame names every layer, and a host clears only what a frame tells it to.** See [Frames and layers](#frames-and-layers).
7. **Events are read after every render.** Each is delivered once. See [Events](#events-core-to-host).

## C ABI

```c
uint32_t nxt_abi_version(void);

/* Creates an engine and returns its handle, or 0 if no engine could be created. */
uint32_t nxt_engine_new(void);
/* Destroys an engine and its buffers. */
void     nxt_engine_free(uint32_t engine);

/* Returns a zero-filled buffer of `len` bytes to write commands into, or null. */
uint8_t *nxt_input_reserve(uint32_t engine, uint32_t len);
/* Applies the first `len` bytes of that buffer. Returns a status code. */
uint32_t nxt_input_submit(uint32_t engine, uint32_t len);

/* Builds a frame. Returns a status code. */
uint32_t nxt_render(uint32_t engine);
/* Length in bytes of the frame built by the last nxt_render. */
uint32_t nxt_display_len(uint32_t engine);
/* Address of the frame built by the last nxt_render. */
const uint8_t *nxt_display_ptr(uint32_t engine);

/* Length in bytes of the events buffer closed by the last nxt_render. */
uint32_t nxt_events_len(uint32_t engine);
/* Address of the events buffer closed by the last nxt_render. */
const uint8_t *nxt_events_ptr(uint32_t engine);
```

No function takes a pointer. No argument value makes a function crash: a wrong handle or a length that is too long is reported through the return value.

| Function | With an invalid handle |
|---|---|
| `nxt_engine_free` | Does nothing |
| `nxt_input_reserve` | Returns null |
| `nxt_input_submit` | Returns `BadEngine` |
| `nxt_render` | Returns `BadEngine` |
| `nxt_display_len` | Returns 0 |
| `nxt_display_ptr` | Returns null |
| `nxt_events_len` | Returns 0 |
| `nxt_events_ptr` | Returns null |

## Handles

A host names an engine by a **handle**: the `uint32_t` that `nxt_engine_new` returned. A handle is a number, not an address. A host stores it and passes it back, and does no arithmetic on it.

- The low 16 bits of a handle are the index of a slot in the core's table of engines. The high 16 bits are the **generation** of that slot at the time the handle was issued. Generations start at 1 and skip 0 when they wrap.
- `0` is never a valid handle. `nxt_engine_new` returns 0 when it could not create an engine.
- Freeing an engine moves its slot on to the next generation, so the freed handle no longer matches the slot.
- A handle is **invalid** if it is 0, if it was freed, or if it was never issued. The core detects an invalid handle and does not use it to reach any memory. A function that returns a status returns `BadEngine`, a function that returns a pointer returns null, `nxt_display_len` and `nxt_events_len` return 0, and `nxt_engine_free` does nothing. Freeing a handle twice is therefore harmless.
- At most 65,536 engines can be alive at once. `nxt_engine_new` returns 0 when that many are. The slot of a freed engine is used again.
- A generation has 16 bits. A freed handle that a host keeps becomes valid again, for a different engine, at the 65,535th reuse of its slot. A host should forget a handle when it frees it.

## Threading

- **Calls are serialized.** The core takes one lock for the length of each call, so calls into the core never overlap and may be made from any thread. The lock is the same for every engine: two calls on different engines do not run at the same time either.
- **The buffers are not protected.** A host reads and writes them outside of any call, where the lock does not reach. A host must not read or write a buffer while another thread makes a call that invalidates it (see [Buffers](#buffers)). For example, it must not paint a frame or read events on one thread while another thread calls `nxt_render` on the same engine.
- **No call from inside a call.** A host must never call the core from inside a call into the core. Version 0 has no callbacks, so this cannot happen yet.

## Buffers

Each engine owns three buffers. The **input buffer** is where the host writes commands. The **display buffer** holds the frame built by the last `nxt_render`. The **events buffer** holds the events produced since the `nxt_render` before that one, up to and including the last.

### How long a pointer is valid

- The address returned by `nxt_input_reserve` is valid until the next `nxt_input_reserve` or `nxt_engine_free` on that engine.
- The address returned by `nxt_display_ptr` and the length returned by `nxt_display_len` are valid until the next `nxt_render` or `nxt_engine_free` on that engine.
- The same holds for `nxt_events_ptr` and `nxt_events_len`: valid until the next `nxt_render` or `nxt_engine_free` on that engine. `nxt_input_reserve` and `nxt_input_submit` do not invalidate them, so a host can answer a MeasureText while it still reads the events. Events that a submit produces are not added to the buffer the host is reading; they appear after the next `nxt_render`.
- No other call invalidates them. Calls on other engines do not, and neither does creating or freeing another engine.

### In WebAssembly

- An address stays valid under the rules above. A view does not: any call into the core may grow memory, and that detaches every existing `ArrayBuffer` view. Create the view after the last call you make before you read or write (rule 5).
- Handles, pointers, lengths and status codes are unsigned 32-bit numbers, but they arrive in JavaScript as signed ones. Apply `>>> 0` to a pointer or a length before using it. A handle can be passed back as it arrived.

### A length of 0

- When a length is 0, the pointer that goes with it is unspecified. It must not be read, written or kept.
- `nxt_input_reserve(engine, 0)` succeeds on a valid engine. Its result is not null, so that null still means failure, but it points at nothing.
- A frame of length 0 is a valid frame. It has no Layer message, so it means "nothing to paint: clear nothing, draw nothing". The core writes it while the drawing area has no width or no height. See [Frames and layers](#frames-and-layers).
- `nxt_display_len` is also 0 before the first `nxt_render`.
- An events buffer of length 0 means "no events". `nxt_events_len` is also 0 before the first `nxt_render`.
- After an `nxt_render` that returned `TooLarge`, the buffer that was too long reports a length of 0. The host uses neither buffer of that render.

### Writing commands

`nxt_input_reserve(engine, len)` returns a buffer of exactly `len` bytes, all zero. It replaces the buffer of an earlier call: a second, shorter reserve gives a shorter buffer, and no byte written before survives.

`len` can be at most `MAX_INPUT_LEN`, which is 16,777,216 (16 MiB). A buffer may hold any number of commands, of any kinds, in any order; they are applied in buffer order.

It returns null when the handle is invalid, when `len` is greater than `MAX_INPUT_LEN`, or when the memory cannot be allocated. **A host must check for null before it writes.** After it returned null for a valid engine, that engine has no input buffer: there is nothing to submit until the next successful reserve.

The input buffer is the one allocation whose size the host chooses, so this is where running out of memory is reported. If the core runs out of memory anywhere else, it may abort instead of returning; in WebAssembly that is a trap.

`nxt_input_submit(engine, len)` applies the first `len` bytes of the input buffer.

- A `len` greater than what was reserved is `Truncated`, and nothing is applied.
- A buffer of at most 65,536 bytes (64 KiB) is not consumed: submitting again applies the same bytes again.
- After a submit of more than 64 KiB, applied or rejected, the core releases the buffer's memory, and the engine has no input buffer until the next reserve. A large buffer is usually a SetBars or a PrependBars that is sent once; its bars are in the series by then, and the core does not keep a second copy. Submitting again is `Truncated`.
- `nxt_input_submit(engine, 0)` is `Ok` and applies nothing. It needs no reserve.

## A frame, step by step

A host does this once per display refresh at most, and only when it has something to send: new input, new data, a new size, or answers it owes the core.

1. **Send commands.** Gather the commands waiting to be sent (Resize, SetTheme, SetStyle, SetSymbol, SetTimeZone, SetBars, UpdateBars, PrependBars, Tick, SetInterval, SetFeedState, SetChartType, the pane and source commands, the drawing, signal, alert, Detect, replay and trading commands, Pointer, Wheel, Fit, TextMetrics, Invalidate) into one buffer of `n` bytes, in the order they happened. If `n` is 0, skip to step 2.
   1. `ptr = nxt_input_reserve(engine, n)`; stop if it is null.
   2. Write the commands at `ptr`.
   3. `status = nxt_input_submit(engine, n)`; stop if it is not 0. Nothing was applied: the host drops those commands, and sends an Invalidate with its next frame. If the dropped commands held an Invalidate with bit 0 set (text metrics changed), the Invalidate it sends has bit 0 set too, so that the widths are measured again. If they held data, see [Checks against the data](#checks-against-the-data).
2. **Render.** `status = nxt_render(engine)`; stop if it is not 0.
3. **Read the events.** `len = nxt_events_len(engine)`, `ptr = nxt_events_ptr(engine)`. Walk the messages in `[ptr, ptr + len)`. Skip any tag you do not know.
   - Cursor: set the cursor of the chart.
   - MeasureText: measure the string and keep a TextMetrics command for it.
   - NeedHistory: start loading older bars, and send them in a PrependBars when they arrive.
   - RangeChanged: note the bars in view.
   - SourceError: report that the indicator was refused.
   - DrawingCreated, DrawingChanged, DrawingRemoved, SelectionChanged, ToolChanged: keep the host's own list of drawings, selection and armed tool up to date.
   - Exported: keep the JSON; it answers an ExportDrawings.
   - DrawingRejected: report that a drawing, signal or alert command was refused.
   - AlertFired: deliver the alert (sound, notification, webhook: the application's choice).
   - Detected: offer the patterns found; add the ones the user keeps with AddDrawing.
   - SignalClicked: show the signal's details.
   - OrderLineDragged, PositionLevelDragged: follow the drag (phase 0), modify the order or the position on release (phase 1) and send the line again, or forget the drag (phase 2).
   - OrderCancelClicked, PositionCloseClicked: cancel the order or close the position, and send the lines again.
   - TradeClicked: show the trade's details.
4. **Measure and render again, at most twice.** If step 3 found a MeasureText and `nxt_render` has been called fewer than three times for this frame: do step 1 with the TextMetrics commands, then go back to step 2. The frame of the earlier render is not painted.
5. **Paint.** `len = nxt_display_len(engine)`, `ptr = nxt_display_ptr(engine)`. Walk the messages in `[ptr, ptr + len)`. If `len` is 0 there is nothing to do.
   - Layer with flag bit 0 set: make this layer the target, clear its surface, drop any clip.
   - Layer with flag bit 0 clear: leave this layer alone.
   - RectBatch, Lines, Text, Polyline, Polygon, Path: paint on the target layer.
   - ClipSet, ClipClear: set or drop the clip of the target layer.
   - Skip any tag you do not know. Stop at the first invalid message and report an error. Paint nothing of a frame that breaks the rules of [Frames and layers](#frames-and-layers).
6. **If the third render still asked for measurements**, the host has painted a frame with some estimated widths. It keeps the TextMetrics commands for those requests and runs this procedure again on the next display refresh.

So `nxt_render` runs at most three times per frame, and the last display list is the one that is painted. Two renders are the usual case when new text appears: one that finds out what must be measured, one that lays out with the real widths. A third is needed when the real widths change the layout enough to bring in a new string, for example a wider price axis that leaves room for one tick label fewer or more.

The first frame of a chart sends Resize, and SetTheme if the theme is not the dark one, in step 1. SetBars is sent when the host has data, with the first frame after it arrives; until then the chart runs frames with no bars.

In WebAssembly, create the view for step 1.2 after step 1.1, the view for step 3 after the `nxt_events_ptr` call, and the view for step 5 after the `nxt_display_ptr` call. A view made in step 3 does not survive the `nxt_input_reserve` of step 4.
