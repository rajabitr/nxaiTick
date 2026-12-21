// The display-list operation Path (`0x0109`), which the core uses for drawings, signals and the
// trading overlay. It is not in painter.ts so that a page that draws none of them does not load
// it: a lazy module puts `paintPath` in `extraOps` when it loads.
import type { Surface } from './painter.js';
import { malformed, pad8 } from './protocol.js';

/** The tag of Path in the display list. */
export const DRAW_PATH = 0x0109;

/** Points taken by each verb: M, L, Q, C, Z. */
const VERB_POINTS = [1, 1, 2, 3, 0];
const DASHES: readonly number[][] = [[], [4, 4], [1, 3]];
const cssColor = (rgba: number): string => '#' + rgba.toString(16).padStart(8, '0');

/**
 * Paints a Path (`0x0109`) on `target`: filled by the non-zero rule, then stroked with round
 * joins and butt ends in the dash pattern of Lines. Checks it first, and throws with offset
 * `at` if it breaks a rule. `paint` calls it once a lazy module (drawings, trading) has put
 * it in `extraOps`.
 */
export function paintPath(target: Surface, view: DataView, payload: number, payloadLen: number, at: number): void {
  const bad = (): never => {
    throw malformed('display list', at, 'bad payload');
  };
  if (payloadLen < 24) bad();
  const fill = view.getUint32(payload, true);
  const stroke = view.getUint32(payload + 4, true);
  const dash = view.getUint32(payload + 12, true);
  const verbs = view.getUint32(payload + 16, true);
  const points = view.getUint32(payload + 20, true);
  const room = pad8(verbs);
  if (verbs > 65536 || dash > 2 || payloadLen !== 24 + room + 8 * points) bad();
  let taken = 0;
  for (let i = 0; i < room; i++) {
    const verb = view.getUint8(payload + 24 + i);
    if (i < verbs ? verb > 4 || (i === 0 && verb !== 0) : verb !== 0) bad();
    if (i < verbs) taken += VERB_POINTS[verb];
  }
  if (taken !== points) bad();
  if (verbs === 0) return;
  target.beginPath();
  let p = payload + 24 + room;
  const x = (k: number): number => view.getFloat32(p + 8 * k, true);
  const y = (k: number): number => view.getFloat32(p + 8 * k + 4, true);
  for (let i = 0; i < verbs; i++) {
    const verb = view.getUint8(payload + 24 + i);
    if (verb === 0) target.moveTo(x(0), y(0));
    else if (verb === 1) target.lineTo(x(0), y(0));
    else if (verb === 2) target.quadraticCurveTo(x(0), y(0), x(1), y(1));
    else if (verb === 3) target.bezierCurveTo(x(0), y(0), x(1), y(1), x(2), y(2));
    else target.closePath();
    p += 8 * VERB_POINTS[verb];
  }
  if (fill & 0xff) {
    target.fillStyle = cssColor(fill);
    target.fill('nonzero');
  }
  if (stroke & 0xff) {
    target.strokeStyle = cssColor(stroke);
    target.lineWidth = view.getFloat32(payload + 8, true);
    target.lineCap = 'butt';
    target.lineJoin = 'round';
    target.setLineDash(DASHES[dash]);
    target.lineDashOffset = 0;
    target.stroke();
  }
}
