import {
  DRAW_CLIP_CLEAR,
  DRAW_CLIP_SET,
  DRAW_LAYER,
  DRAW_LINES,
  DRAW_POLYGON,
  DRAW_POLYLINE,
  DRAW_RECT_BATCH,
  DRAW_TEXT,
  HEADER_LEN,
  LAYER_REPAINT,
  framing,
  malformed,
  stringAt,
} from './protocol.js';

/** The part of a 2D canvas context the painter needs. A real context satisfies it. */
export interface Surface {
  /** The backing store, in device pixels. Clearing a layer clears all of it. */
  readonly canvas: { readonly width: number; readonly height: number };
  fillStyle: unknown;
  strokeStyle: unknown;
  lineWidth: number;
  lineCap: string;
  lineJoin: string;
  lineDashOffset: number;
  font: string;
  textAlign: string;
  textBaseline: string;
  /** Absent where the browser does not have it. */
  fontKerning?: string;
  save(): void;
  restore(): void;
  setTransform(a: number, b: number, c: number, d: number, e: number, f: number): void;
  clearRect(x: number, y: number, width: number, height: number): void;
  fillRect(x: number, y: number, width: number, height: number): void;
  beginPath(): void;
  rect(x: number, y: number, width: number, height: number): void;
  clip(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  quadraticCurveTo(cx: number, cy: number, x: number, y: number): void;
  bezierCurveTo(c1x: number, c1y: number, c2x: number, c2y: number, x: number, y: number): void;
  closePath(): void;
  stroke(): void;
  fill(rule?: 'nonzero' | 'evenodd'): void;
  setLineDash(segments: number[]): void;
  fillText(text: string, x: number, y: number): void;
}

/** Painters of draw operations that a module loaded later adds, by tag (Path). They check as `paint` does. */
export const extraOps: Record<number, (target: Surface, view: DataView, payload: number, payloadLen: number, at: number) => void> = {};

/** The font family used for a font role that the host gave no family for. */
export const DEFAULT_FONT_FAMILY =
  'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';

const DEFAULT_FONTS: readonly string[] = [DEFAULT_FONT_FAMILY];

/**
 * The CSS font of font role `role` at `size` CSS pixels. `fonts` holds one family per role;
 * a role without one uses the family of role 0. The painter draws Text with this string, so
 * a host that measures with it for TextMetrics measures what is drawn.
 */
export function fontString(fonts: readonly string[], role: number, size: number): string {
  return `${size}px ${fonts[role] ?? fonts[0]}`;
}

/**
 * Sets the font of font role `role` at `size` CSS pixels on `surface`, with kerning off.
 *
 * The core works out the width of a number as the sum of the widths of its characters, and
 * asks for those one at a time. Kerning would make a drawn string narrower or wider than
 * that sum, so it is turned off where the context lets it be (`fontKerning`). The painter
 * draws with this and the chart measures with it, so what is measured is what is drawn.
 */
export function setFont(surface: Surface, fonts: readonly string[], role: number, size: number): void {
  surface.font = fontString(fonts, role, size);
  if ('fontKerning' in surface) surface.fontKerning = 'none';
}

// Indexed by the `dash`, `align` and `baseline` fields. Dash lengths are CSS pixels.
const DASHES: readonly number[][] = [[], [4, 4], [1, 3]];
const ALIGNS = ['left', 'center', 'right'] as const;
const BASELINES = ['alphabetic', 'middle', 'top', 'bottom'] as const;

/** 0xRRGGBBAA written as eight hex digits is the CSS color #rrggbbaa. */
const cssColor = (rgba: number): string => '#' + rgba.toString(16).padStart(8, '0');

/** Clears the whole backing store to transparent, whatever transform and clip are set. */
function clear(surface: Surface): void {
  surface.save();
  try {
    surface.setTransform(1, 0, 0, 1, 0, 0);
    surface.clearRect(0, 0, surface.canvas.width, surface.canvas.height);
  } finally {
    surface.restore();
  }
}

/**
 * Paints the frame stored in `memory` at `[ptr, ptr + len)`, reading it in place, on
 * `surfaces`: one per layer, indexed by layer number. `fonts` holds the font family of each
 * font role (see `fontString`). Returns the number of messages in the frame; those with a
 * tag this painter does not know are counted and skipped.
 *
 * A surface is expected to carry the transform from CSS pixels to its backing store. The
 * painter clears a surface only where a Layer message says so, and leaves every surface
 * with the saved states it had.
 *
 * Each message is checked when it is reached, in the order the specification gives, and so
 * are the rules of "Frames and layers". At the first message that fails a check this
 * throws, with the offset of that message from the start of the frame. Nothing of that
 * message or after it is painted; the messages before it already are.
 */
export function paint(
  surfaces: readonly Surface[],
  memory: ArrayBuffer,
  ptr: number,
  len: number,
  fonts: readonly string[] = DEFAULT_FONTS,
): number {
  // With a length of 0 the pointer is unspecified and must not be used. An empty frame
  // clears nothing and paints nothing.
  if (len === 0) return 0;
  if (ptr + len > memory.byteLength) {
    throw new Error(`nxaiTick: display list at ${ptr} of ${len} bytes is outside memory (${memory.byteLength} bytes)`);
  }
  // A DataView, not a typed array: the address may be odd. See "Alignment" in the specification.
  const view = new DataView(memory, ptr, len);
  const layers = surfaces.length;
  let at = 0;
  let ops = 0;
  /** The surface of the layer being repainted. None before the first Layer and in a kept layer. */
  let target: Surface | undefined;
  /** The number the next Layer message must carry. */
  let next = 0;
  /** Whether `target` holds a saved state that a ClipSet made. */
  let clipped = false;

  try {
    while (at < len) {
      const payloadLen = framing(view, at, len, 'display list');
      const tag = view.getUint16(at, true);
      const payload = at + HEADER_LEN;

      if (tag === DRAW_LAYER) {
        if (payloadLen !== 8) throw malformed('display list', at, 'bad payload');
        const layer = view.getUint32(payload, true);
        const flags = view.getUint32(payload + 4, true);
        if (flags > LAYER_REPAINT) throw malformed('display list', at, 'bad payload');
        if (layer !== next) throw malformed('display list', at, 'layer out of order');
        if (layer >= layers) throw malformed('display list', at, 'unknown layer');
        // A new layer ends the clip of the one before it.
        if (clipped) {
          clipped = false;
          target!.restore();
        }
        next = layer + 1;
        target = undefined;
        if (flags === LAYER_REPAINT) {
          clear(surfaces[layer]);
          target = surfaces[layer];
        }
      } else if ((tag >= DRAW_RECT_BATCH && tag <= DRAW_POLYGON) || extraOps[tag]) {
        if (!target) {
          throw malformed('display list', at, next === 0 ? 'operation before the first Layer' : 'operation in a kept layer');
        }
        if (tag === DRAW_RECT_BATCH) {
          if (payloadLen < 8) throw malformed('display list', at, 'bad payload');
          const count = view.getUint32(payload + 4, true);
          // JavaScript numbers are doubles, so 16 * count is exact where 32 bits would wrap.
          if (payloadLen !== 8 + 16 * count) throw malformed('display list', at, 'bad payload');
          target.fillStyle = cssColor(view.getUint32(payload, true));
          for (let i = 0, o = payload + 8; i < count; i++, o += 16) {
            target.fillRect(
              view.getFloat32(o, true),
              view.getFloat32(o + 4, true),
              view.getFloat32(o + 8, true),
              view.getFloat32(o + 12, true),
            );
          }
        } else if (tag === DRAW_LINES) {
          if (payloadLen < 16) throw malformed('display list', at, 'bad payload');
          const count = view.getUint32(payload + 4, true);
          const dash = view.getUint32(payload + 12, true);
          if (payloadLen !== 16 + 16 * count || dash >= DASHES.length) throw malformed('display list', at, 'bad payload');
          target.strokeStyle = cssColor(view.getUint32(payload, true));
          target.lineWidth = view.getFloat32(payload + 8, true);
          target.lineCap = 'butt';
          target.setLineDash(DASHES[dash]);
          target.lineDashOffset = 0;
          // One path for the batch. Each segment is its own subpath, so the segments are not
          // joined and the dash pattern starts again at the first point of each.
          target.beginPath();
          for (let i = 0, o = payload + 16; i < count; i++, o += 16) {
            target.moveTo(view.getFloat32(o, true), view.getFloat32(o + 4, true));
            target.lineTo(view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          }
          target.stroke();
        } else if (tag === DRAW_TEXT) {
          if (payloadLen < 24) throw malformed('display list', at, 'bad payload');
          const align = view.getUint8(payload + 5);
          const baseline = view.getUint8(payload + 6);
          if (align >= ALIGNS.length || baseline >= BASELINES.length || view.getUint8(payload + 7) !== 0) {
            throw malformed('display list', at, 'bad payload');
          }
          const text = stringAt(view, payload, payloadLen, 24, view.getUint32(payload + 20, true));
          if (text === undefined) throw malformed('display list', at, 'bad payload');
          target.fillStyle = cssColor(view.getUint32(payload, true));
          setFont(target, fonts, view.getUint8(payload + 4), view.getFloat32(payload + 16, true));
          target.textAlign = ALIGNS[align];
          target.textBaseline = BASELINES[baseline];
          target.fillText(text, view.getFloat32(payload + 8, true), view.getFloat32(payload + 12, true));
        } else if (tag === DRAW_POLYLINE || tag === DRAW_POLYGON) {
          // A Polyline has `rgba, count, width, dash` before its points, a Polygon `rgba, count`.
          const line = tag === DRAW_POLYLINE;
          const fixed = line ? 16 : 8;
          if (payloadLen < fixed) throw malformed('display list', at, 'bad payload');
          const count = view.getUint32(payload + 4, true);
          const dash = line ? view.getUint32(payload + 12, true) : 0;
          if (payloadLen !== fixed + 8 * count || dash >= DASHES.length) throw malformed('display list', at, 'bad payload');
          const color = cssColor(view.getUint32(payload, true));
          // A line needs two points and an area three; fewer paint nothing.
          if (count >= (line ? 2 : 3)) {
            target.beginPath();
            for (let i = 0, o = payload + fixed; i < count; i++, o += 8) {
              const x = view.getFloat32(o, true);
              const y = view.getFloat32(o + 4, true);
              if (i === 0) target.moveTo(x, y);
              else target.lineTo(x, y);
            }
            if (line) {
              // One stroke for the whole line, so the dash pattern runs on from point to point.
              target.strokeStyle = color;
              target.lineWidth = view.getFloat32(payload + 8, true);
              target.lineCap = 'butt';
              target.lineJoin = 'round';
              target.setLineDash(DASHES[dash]);
              target.lineDashOffset = 0;
              target.stroke();
            } else {
              target.fillStyle = color;
              target.closePath();
              target.fill('nonzero');
            }
          }
        } else if (tag === DRAW_CLIP_SET) {
          if (payloadLen !== 16) throw malformed('display list', at, 'bad payload');
          // A ClipSet replaces the clip before it: the two do not intersect.
          if (clipped) {
            clipped = false;
            target.restore();
          }
          target.save();
          clipped = true;
          target.beginPath();
          target.rect(
            view.getFloat32(payload, true),
            view.getFloat32(payload + 4, true),
            view.getFloat32(payload + 8, true),
            view.getFloat32(payload + 12, true),
          );
          target.clip();
        } else if (tag === DRAW_CLIP_CLEAR) {
          // With no clip set it does nothing.
          if (payloadLen !== 0) throw malformed('display list', at, 'bad payload');
          if (clipped) {
            clipped = false;
            target.restore();
          }
        } else extraOps[tag](target, view, payload, payloadLen, at);
      }
      // Any other tag is skipped. The header flags of a draw operation are ignored.
      at = payload + payloadLen;
      ops++;
    }
    // "Every frame lists every layer once."
    if (next !== layers) throw malformed('display list', at, `layer ${next} missing`);
  } finally {
    // A frame that ends, or fails, while clipped leaves no saved state behind.
    if (clipped) target!.restore();
  }
  return ops;
}
