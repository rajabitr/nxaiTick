import { malformed, pad8 } from './protocol.js';
export const DRAW_PATH = 0x0109;
const VERB_POINTS = [1, 1, 2, 3, 0];
const DASHES = [[], [4, 4], [1, 3]];
const cssColor = (rgba) => '#' + rgba.toString(16).padStart(8, '0');
export function paintPath(target, view, payload, payloadLen, at) {
    const bad = () => {
        throw malformed('display list', at, 'bad payload');
    };
    if (payloadLen < 24)
        bad();
    const fill = view.getUint32(payload, true);
    const stroke = view.getUint32(payload + 4, true);
    const dash = view.getUint32(payload + 12, true);
    const verbs = view.getUint32(payload + 16, true);
    const points = view.getUint32(payload + 20, true);
    const room = pad8(verbs);
    if (verbs > 65536 || dash > 2 || payloadLen !== 24 + room + 8 * points)
        bad();
    let taken = 0;
    for (let i = 0; i < room; i++) {
        const verb = view.getUint8(payload + 24 + i);
        if (i < verbs ? verb > 4 || (i === 0 && verb !== 0) : verb !== 0)
            bad();
        if (i < verbs)
            taken += VERB_POINTS[verb];
    }
    if (taken !== points)
        bad();
    if (verbs === 0)
        return;
    target.beginPath();
    let p = payload + 24 + room;
    const x = (k) => view.getFloat32(p + 8 * k, true);
    const y = (k) => view.getFloat32(p + 8 * k + 4, true);
    for (let i = 0; i < verbs; i++) {
        const verb = view.getUint8(payload + 24 + i);
        if (verb === 0)
            target.moveTo(x(0), y(0));
        else if (verb === 1)
            target.lineTo(x(0), y(0));
        else if (verb === 2)
            target.quadraticCurveTo(x(0), y(0), x(1), y(1));
        else if (verb === 3)
            target.bezierCurveTo(x(0), y(0), x(1), y(1), x(2), y(2));
        else
            target.closePath();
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
