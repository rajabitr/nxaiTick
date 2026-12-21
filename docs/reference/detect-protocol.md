# nxaiTick detector protocol, version 0

The pattern detector can run in a WebAssembly module of its own, `nxt-detect-wasm` (`nxt-detect.wasm`), next to the chart core. The web host builds the chart core without its `detect` feature, which keeps the core inside its size budget, and loads this module the first time `chart.detect()` is called. The host sends the bars it holds and the request; the module answers with the chart's own [Detected](protocol.md#0x0221-detected) event, byte for byte what the chart's [Detect](protocol.md#0x0035-detect) answers for the same bars and request.

A host and the module exchange byte buffers in the format of the chart core: the same 8-byte headers, little-endian fields, 8-byte alignment and status codes. Read [protocol.md](protocol.md), sections "Encoding" and "Alignment", first.

| Buffer | Direction | Holds |
|---|---|---|
| Input | host to module | DetectRun commands |
| Events | module to host | One Detected event per DetectRun |

## C functions

The functions have the shape of the chart core's, with the prefix `nxd_`. Detectors are named by `u32` handles from one table; a handle that is 0, freed or made up is refused, never dereferenced. Calls are safe from any thread.

```c
uint32_t nxd_abi_version(void);                     // 0
uint32_t nxd_engine_new(void);                      // 0 when no detector can be made
void     nxd_engine_free(uint32_t engine);
uint8_t *nxd_input_reserve(uint32_t engine, uint32_t len);
uint32_t nxd_input_submit(uint32_t engine, uint32_t len);   // a status
uint32_t nxd_events_len(uint32_t engine);
const uint8_t *nxd_events_ptr(uint32_t engine);
```

- `nxd_input_reserve` follows the chart core's rules, with one difference: the largest buffer is 128 MiB (2²⁷ bytes).
- `nxd_input_submit` checks the whole buffer before it runs anything. A buffer with an error in any message runs nothing, leaves the events buffer empty and returns that error's status. Otherwise it runs the detections in order and **closes the events buffer**: `nxd_events_len` and `nxd_events_ptr` then give one Detected per DetectRun, in the order of the commands. The buffer stays valid until the next `nxd_input_submit` or `nxd_engine_free`.

Status codes are those of the chart core: `Ok` 0, `Truncated` 1, `UnknownTag` 2, `BadPayload` 3, `BadEngine` 4, `TooLarge` 5 (when the events do not fit in a `u32` length).

## `0x0070` DetectRun

Runs the detector over the bars of the command whose times are from `from_ms` to `to_ms`, at most the newest 20,000 of them, as the chart's Detect does over its displayed series.

| Offset | Field | Type | Rule |
|---|---|---|---|
| 0 | `request_id` | u32 | Chosen by the host; the answer carries it |
| 4 | `kinds` | u32 | Not 0. Bits: 1 trend lines, 2 channels, 4 wedges and triangles, 8 Fibonacci swings, 16 horizontal levels. Every other bit must be 0 |
| 8 | `from_ms` | i64 | |
| 16 | `to_ms` | i64 | Not before `from_ms` |
| 24 | `sensitivity` | f64 | 0 to 1; sets the lowest score kept (0.65 − 0.3 × sensitivity), so higher keeps weaker candidates too. 0.5 is the detector's default |
| 32 | `count` | u32 | Number of bars. May be 0 |
| 36 | reserved | u32 | 0 |
| 40 + 48·i | bar `i` | 48 bytes | `time_ms` i64, then `open`, `high`, `low`, `close`, `volume` as f64: the bars of the chart's [SetBars](protocol.md#0x0002-setbars) |

`payload_len` is `40 + 48 × count`. Times strictly increase and every price and volume is finite, as in SetBars. The header's `flags` are 0. A command that breaks a rule is `BadPayload`; a tag other than `0x0070` is `UnknownTag`.

The first 32 bytes of the payload are those of the chart's Detect. The answer is an event with the chart's tag `0x0221` and its payload: see [Detected](protocol.md#0x0221-detected). A range without bars is answered with no candidates.

Example: request 5, every kind, over every time, at the default sensitivity, with two one-minute bars.

```
70 00  00 00  88 00 00 00    tag 0x0070, flags 0, payload_len 136
05 00 00 00                  request_id   5
1F 00 00 00                  kinds        0x1F, every kind
00 00 00 00 00 00 00 80      from_ms      the earliest
FF FF FF FF FF FF FF 7F      to_ms        the latest
00 00 00 00 00 00 E0 3F      sensitivity  0.5
02 00 00 00                  count        2
00 00 00 00                  reserved
00 A8 DA 76 9B 01 00 00      time_ms      1767225600000
00 00 00 00 00 00 59 40      open         100.0
00 00 00 00 00 A0 5B 40      high         110.5
00 00 00 00 00 E0 58 40      low          99.5
00 00 00 00 00 50 5A 40      close        105.25
00 00 00 00 00 C0 92 40      volume       1200.0
60 92 DB 76 9B 01 00 00      time_ms      1767225660000
00 00 00 00 00 50 5A 40      open         105.25
00 00 00 00 00 80 5A 40      high         106.0
00 00 00 00 00 00 5A 40      low          104.0
00 00 00 00 00 20 5A 40      close        104.5
00 00 00 00 00 00 89 40      volume       800.0
```

Two bars are too few for a pattern, so the answer has no candidates:

```
21 02  00 00  08 00 00 00    tag 0x0221 (Detected), flags 0, payload_len 8
05 00 00 00                  request_id  5
00 00 00 00                  count       0
```
