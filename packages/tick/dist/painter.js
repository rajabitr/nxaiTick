import { DRAW_CLIP_CLEAR, DRAW_CLIP_SET, DRAW_LAYER, DRAW_LINES, DRAW_POLYGON, DRAW_POLYLINE, DRAW_RECT_BATCH, DRAW_TEXT, HEADER_LEN, LAYER_REPAINT, framing, malformed, stringAt, } from './protocol.js';
export const extraOps = {};
export const DEFAULT_FONT_FAMILY = 'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';
const DEFAULT_FONTS = [DEFAULT_FONT_FAMILY];
export function fontString(fonts, role, size) {
    return `${size}px ${fonts[role] ?? fonts[0]}`;
}
export function setFont(surface, fonts, role, size) {
    surface.font = fontString(fonts, role, size);
    if ('fontKerning' in surface)
        surface.fontKerning = 'none';
}
const DASHES = [[], [4, 4], [1, 3]];
const ALIGNS = ['left', 'center', 'right'];
const BASELINES = ['alphabetic', 'middle', 'top', 'bottom'];
const cssColor = (rgba) => '#' + rgba.toString(16).padStart(8, '0');
function clear(surface) {
    surface.save();
    try {
        surface.setTransform(1, 0, 0, 1, 0, 0);
        surface.clearRect(0, 0, surface.canvas.width, surface.canvas.height);
    }
    finally {
        surface.restore();
    }
}
export function paint(surfaces, memory, ptr, len, fonts = DEFAULT_FONTS) {
    if (len === 0)
        return 0;
    if (ptr + len > memory.byteLength) {
        throw new Error(`nxaiTick: display list at ${ptr} of ${len} bytes is outside memory (${memory.byteLength} bytes)`);
    }
    const view = new DataView(memory, ptr, len);
    const layers = surfaces.length;
    let at = 0;
    let ops = 0;
    let target;
    let next = 0;
    let clipped = false;
    try {
        while (at < len) {
            const payloadLen = framing(view, at, len, 'display list');
            const tag = view.getUint16(at, true);
            const payload = at + HEADER_LEN;
            if (tag === DRAW_LAYER) {
                if (payloadLen !== 8)
                    throw malformed('display list', at, 'bad payload');
                const layer = view.getUint32(payload, true);
                const flags = view.getUint32(payload + 4, true);
                if (flags > LAYER_REPAINT)
                    throw malformed('display list', at, 'bad payload');
                if (layer !== next)
                    throw malformed('display list', at, 'layer out of order');
                if (layer >= layers)
                    throw malformed('display list', at, 'unknown layer');
                if (clipped) {
                    clipped = false;
                    target.restore();
                }
                next = layer + 1;
                target = undefined;
                if (flags === LAYER_REPAINT) {
                    clear(surfaces[layer]);
                    target = surfaces[layer];
                }
            }
            else if ((tag >= DRAW_RECT_BATCH && tag <= DRAW_POLYGON) || extraOps[tag]) {
                if (!target) {
                    throw malformed('display list', at, next === 0 ? 'operation before the first Layer' : 'operation in a kept layer');
                }
                if (tag === DRAW_RECT_BATCH) {
                    if (payloadLen < 8)
                        throw malformed('display list', at, 'bad payload');
                    const count = view.getUint32(payload + 4, true);
                    if (payloadLen !== 8 + 16 * count)
                        throw malformed('display list', at, 'bad payload');
                    target.fillStyle = cssColor(view.getUint32(payload, true));
                    for (let i = 0, o = payload + 8; i < count; i++, o += 16) {
                        target.fillRect(view.getFloat32(o, true), view.getFloat32(o + 4, true), view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
                    }
                }
                else if (tag === DRAW_LINES) {
                    if (payloadLen < 16)
                        throw malformed('display list', at, 'bad payload');
                    const count = view.getUint32(payload + 4, true);
                    const dash = view.getUint32(payload + 12, true);
                    if (payloadLen !== 16 + 16 * count || dash >= DASHES.length)
                        throw malformed('display list', at, 'bad payload');
                    target.strokeStyle = cssColor(view.getUint32(payload, true));
                    target.lineWidth = view.getFloat32(payload + 8, true);
                    target.lineCap = 'butt';
                    target.setLineDash(DASHES[dash]);
                    target.lineDashOffset = 0;
                    target.beginPath();
                    for (let i = 0, o = payload + 16; i < count; i++, o += 16) {
                        target.moveTo(view.getFloat32(o, true), view.getFloat32(o + 4, true));
                        target.lineTo(view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
                    }
                    target.stroke();
                }
                else if (tag === DRAW_TEXT) {
                    if (payloadLen < 24)
                        throw malformed('display list', at, 'bad payload');
                    const align = view.getUint8(payload + 5);
                    const baseline = view.getUint8(payload + 6);
                    if (align >= ALIGNS.length || baseline >= BASELINES.length || view.getUint8(payload + 7) !== 0) {
                        throw malformed('display list', at, 'bad payload');
                    }
                    const text = stringAt(view, payload, payloadLen, 24, view.getUint32(payload + 20, true));
                    if (text === undefined)
                        throw malformed('display list', at, 'bad payload');
                    target.fillStyle = cssColor(view.getUint32(payload, true));
                    setFont(target, fonts, view.getUint8(payload + 4), view.getFloat32(payload + 16, true));
                    target.textAlign = ALIGNS[align];
                    target.textBaseline = BASELINES[baseline];
                    target.fillText(text, view.getFloat32(payload + 8, true), view.getFloat32(payload + 12, true));
                }
                else if (tag === DRAW_POLYLINE || tag === DRAW_POLYGON) {
                    const line = tag === DRAW_POLYLINE;
                    const fixed = line ? 16 : 8;
                    if (payloadLen < fixed)
                        throw malformed('display list', at, 'bad payload');
                    const count = view.getUint32(payload + 4, true);
                    const dash = line ? view.getUint32(payload + 12, true) : 0;
                    if (payloadLen !== fixed + 8 * count || dash >= DASHES.length)
                        throw malformed('display list', at, 'bad payload');
                    const color = cssColor(view.getUint32(payload, true));
                    if (count >= (line ? 2 : 3)) {
                        target.beginPath();
                        for (let i = 0, o = payload + fixed; i < count; i++, o += 8) {
                            const x = view.getFloat32(o, true);
                            const y = view.getFloat32(o + 4, true);
                            if (i === 0)
                                target.moveTo(x, y);
                            else
                                target.lineTo(x, y);
                        }
                        if (line) {
                            target.strokeStyle = color;
                            target.lineWidth = view.getFloat32(payload + 8, true);
                            target.lineCap = 'butt';
                            target.lineJoin = 'round';
                            target.setLineDash(DASHES[dash]);
                            target.lineDashOffset = 0;
                            target.stroke();
                        }
                        else {
                            target.fillStyle = color;
                            target.closePath();
                            target.fill('nonzero');
                        }
                    }
                }
                else if (tag === DRAW_CLIP_SET) {
                    if (payloadLen !== 16)
                        throw malformed('display list', at, 'bad payload');
                    if (clipped) {
                        clipped = false;
                        target.restore();
                    }
                    target.save();
                    clipped = true;
                    target.beginPath();
                    target.rect(view.getFloat32(payload, true), view.getFloat32(payload + 4, true), view.getFloat32(payload + 8, true), view.getFloat32(payload + 12, true));
                    target.clip();
                }
                else if (tag === DRAW_CLIP_CLEAR) {
                    if (payloadLen !== 0)
                        throw malformed('display list', at, 'bad payload');
                    if (clipped) {
                        clipped = false;
                        target.restore();
                    }
                }
                else
                    extraOps[tag](target, view, payload, payloadLen, at);
            }
            at = payload + payloadLen;
            ops++;
        }
        if (next !== layers)
            throw malformed('display list', at, `layer ${next} missing`);
    }
    finally {
        if (clipped)
            target.restore();
    }
    return ops;
}
