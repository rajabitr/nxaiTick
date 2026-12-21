// Colors as the core takes them, and the way error messages show values. Shared by the chart
// and the parts it loads later.

/** A value as an error message shows it: a string in quotes, so that "5" is not taken for 5. */
export const show = (value: unknown): string => (typeof value === 'string' ? JSON.stringify(value) : String(value));

/**
 * A color as the number `0xRRGGBBAA`: from `'#rgb'`, `'#rgba'`, `'#rrggbb'`, `'#rrggbbaa'`,
 * `'rgb(r, g, b)'`, `'rgba(r, g, b, a)'` (a from 0 to 1), or such a number. Throws a TypeError
 * that names `what` for anything else.
 */
export function parseColor(color: unknown, what: string): number {
  if (typeof color === 'number' && Number.isInteger(color) && color >= 0 && color <= 0xffffffff) return color;
  if (typeof color === 'string') {
    const hex = color.match(/^#([\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i)?.[1];
    if (hex) {
      const full = hex.length < 6 ? hex.replace(/./g, '$&$&') : hex;
      return parseInt(full.length === 6 ? full + 'ff' : full, 16) >>> 0;
    }
    const rgb = color.match(/^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*(?:,\s*(\d*\.?\d+)\s*)?\)$/i);
    if (rgb && +rgb[1] < 256 && +rgb[2] < 256 && +rgb[3] < 256 && !(+rgb[4] > 1)) {
      return ((+rgb[1] << 24) | (+rgb[2] << 16) | (+rgb[3] << 8) | Math.round(+(rgb[4] ?? 1) * 255)) >>> 0;
    }
  }
  throw new TypeError(`nxaiTick: ${what} ${show(color)} is not a color such as '#f59e0b', '#f59e0b80' or 'rgba(245, 158, 11, 0.5)'`);
}
