// The pattern detector of `chart.detect`: `nxt-detect.wasm`, loaded the first time `detect` is
// called. The chart core of the web build has no detector; this module runs the same one over
// the bars the host holds and answers with the bytes of the core's Detected event. The wire
// format is docs/reference/detect-protocol.md.

import { type Bar, HEADER_LEN, framing, writeBarsAt, writeHeader, writeInt64 } from './protocol.js';
import { readSignalEvent, type WireCandidate } from './signal-protocol.js';
import { loadSide, type ModuleSource, SideEngine } from './wasm-module.js';

export const CMD_DETECT_RUN = 0x0070;

/** The size of a DetectRun with `count` bars. */
export const detectRunLength = (count: number): number => HEADER_LEN + 40 + 48 * count;

/** Writes a DetectRun: `request_id, kinds, from_ms, to_ms, sensitivity, count, reserved`, then the bars as SetBars has them. */
export function writeDetectRun(
  view: DataView,
  offset: number,
  requestId: number,
  kinds: number,
  from: number,
  to: number,
  sensitivity: number,
  bars: readonly Bar[],
): number {
  const len = detectRunLength(bars.length);
  writeHeader(view, offset, CMD_DETECT_RUN, len - HEADER_LEN);
  view.setUint32(offset + 8, requestId, true);
  view.setUint32(offset + 12, kinds, true);
  writeInt64(view, offset + 16, from);
  writeInt64(view, offset + 24, to);
  view.setFloat64(offset + 32, sensitivity, true);
  view.setUint32(offset + 40, bars.length, true);
  view.setUint32(offset + 44, 0, true);
  writeBarsAt(view, offset + 48, bars, bars.length);
  return len;
}

/** One detector: a module instance and its engine. */
export class Detector {
  private constructor(private readonly engine: SideEngine) {}

  static async load(source: ModuleSource | Promise<ModuleSource>): Promise<Detector> {
    return new Detector(new SideEngine(await loadSide(source, 'nxd', 'nxt-detect.wasm'), 'nxt-detect.wasm'));
  }

  /** Runs the detector over `bars` (times in increasing order) and returns the candidates, best first. */
  run(bars: readonly Bar[], kinds: number, from: number, to: number, sensitivity: number): WireCandidate[] {
    const bytes = new Uint8Array(detectRunLength(bars.length));
    writeDetectRun(new DataView(bytes.buffer), 0, 1, kinds, from, to, sensitivity, bars);
    this.engine.submit(bytes);
    const events = this.engine.events();
    const view = new DataView(events.buffer);
    let found: WireCandidate[] = [];
    for (let at = 0; at < events.length; ) {
      const len = framing(view, at, events.length, 'events');
      readSignalEvent(view.getUint16(at, true), view, at + HEADER_LEN, len, at, {
        alert() {},
        clicked() {},
        detected: (_request, candidates) => {
          found = candidates;
        },
      });
      at += HEADER_LEN + len;
    }
    return found;
  }

  free(): void {
    this.engine.free();
  }
}
