export const show = (value) => (typeof value === 'string' ? JSON.stringify(value) : String(value));
export function parseColor(color, what) {
    if (typeof color === 'number' && Number.isInteger(color) && color >= 0 && color <= 0xffffffff)
        return color;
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
