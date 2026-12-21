import { DEFAULT_FONT_FAMILY, fontString } from './painter.js';
import { DRAW_CLIP_CLEAR, DRAW_CLIP_SET, DRAW_LAYER, DRAW_LINES, DRAW_POLYGON, DRAW_POLYLINE, DRAW_RECT_BATCH, DRAW_TEXT, HEADER_LEN, LAYER_COUNT, LAYER_REPAINT, framing, malformed, pad8, stringAt, } from './protocol.js';
const DRAW_PATH = 0x0109;
const DASHES = [
    [0, 0],
    [4, 8],
    [1, 4],
];
const VERB_POINTS = [1, 1, 2, 3, 0];
export const INSTANCE_FLOATS = 9;
export const GL_ATTRIBUTES = { antialias: false, depth: false, preserveDrawingBuffer: true };
export class Floats {
    f = new Float32Array(4096);
    u = new Uint32Array(this.f.buffer);
    n = 0;
    room(k) {
        if (this.n + k <= this.f.length)
            return;
        let size = this.f.length * 2;
        while (size < this.n + k)
            size *= 2;
        const next = new Float32Array(size);
        next.set(this.f.subarray(0, this.n));
        this.f = next;
        this.u = new Uint32Array(next.buffer);
    }
    v(x, y, along, off) {
        this.room(4);
        const f = this.f;
        const n = this.n;
        f[n] = x;
        f[n + 1] = y;
        f[n + 2] = along;
        f[n + 3] = off;
        this.n = n + 4;
    }
}
export const VERTEX_FLOATS = 4;
const circles = new Map();
function circle(k) {
    let c = circles.get(k);
    if (!c) {
        c = new Float32Array(2 * k + 2);
        for (let i = 0; i <= k; i++) {
            c[2 * i] = Math.cos((2 * Math.PI * i) / k);
            c[2 * i + 1] = Math.sin((2 * Math.PI * i) / k);
        }
        circles.set(k, c);
    }
    return c;
}
export const joinSegments = (r, dpr) => (r * dpr < 1 ? 0 : Math.min(48, Math.max(8, Math.ceil(r * dpr * 2.5))));
export function stroke(out, xy, closed, width, round, fringe = 0) {
    const n = xy.length >> 1;
    const h = width / 2 + fringe;
    const last = closed ? n : n - 1;
    const ring = round ? circle(round) : undefined;
    let d = 0;
    for (let i = 0; i < last; i++) {
        const j = (i + 1) % n;
        const x0 = xy[2 * i];
        const y0 = xy[2 * i + 1];
        const x1 = xy[2 * j];
        const y1 = xy[2 * j + 1];
        const len = Math.hypot(x1 - x0, y1 - y0);
        const e = d + len;
        if (len > 0) {
            const nx = (-(y1 - y0) / len) * h;
            const ny = ((x1 - x0) / len) * h;
            out.v(x0 + nx, y0 + ny, d, h);
            out.v(x0 - nx, y0 - ny, d, -h);
            out.v(x1 + nx, y1 + ny, e, h);
            out.v(x1 + nx, y1 + ny, e, h);
            out.v(x0 - nx, y0 - ny, d, -h);
            out.v(x1 - nx, y1 - ny, e, -h);
        }
        if (ring && (closed || i < last - 1)) {
            for (let k = 0; k < round; k++) {
                out.v(x1, y1, e, 0);
                out.v(x1 + h * ring[2 * k], y1 + h * ring[2 * k + 1], e, h);
                out.v(x1 + h * ring[2 * k + 2], y1 + h * ring[2 * k + 3], e, h);
            }
        }
        d = e;
    }
}
export function fan(out, xy, box) {
    const n = xy.length >> 1;
    for (let i = 0; i < n; i++) {
        const x = xy[2 * i];
        const y = xy[2 * i + 1];
        if (x < box[0])
            box[0] = x;
        if (y < box[1])
            box[1] = y;
        if (x > box[2])
            box[2] = x;
        if (y > box[3])
            box[3] = y;
        if (i >= 2) {
            out.v(xy[0], xy[1], 0, 0);
            out.v(xy[2 * i - 2], xy[2 * i - 1], 0, 0);
            out.v(x, y, 0, 0);
        }
    }
}
export function figures(view, verbs, count, points, dpr) {
    const out = [];
    let fig;
    let p = points;
    let sx = 0;
    let sy = 0;
    const pt = (k) => view.getFloat32(p + 4 * k, true);
    for (let i = 0; i < count; i++) {
        const verb = view.getUint8(verbs + i);
        if (verb === 4) {
            if (fig)
                fig.closed = true;
            fig = undefined;
        }
        else {
            if (verb === 0 || !fig)
                out.push((fig = { xy: verb === 0 ? [pt(0), pt(1)] : [sx, sy], closed: false }));
            const xy = fig.xy;
            if (verb === 0) {
                sx = xy[0];
                sy = xy[1];
            }
            else if (verb === 1)
                xy.push(pt(0), pt(1));
            else {
                const c = [xy[xy.length - 2], xy[xy.length - 1]];
                for (let k = 0; k < 2 * VERB_POINTS[verb]; k++)
                    c.push(pt(k));
                let reach = 0;
                for (let k = 2; k < c.length; k += 2)
                    reach += Math.hypot(c[k] - c[k - 2], c[k + 1] - c[k - 1]);
                const steps = Math.min(128, Math.max(1, Math.ceil(Math.sqrt(2 * reach * dpr))));
                for (let s = 1; s <= steps; s++) {
                    const t = s / steps;
                    const u = 1 - t;
                    const w = verb === 2 ? [u * u, 2 * u * t, t * t] : [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
                    let x = 0;
                    let y = 0;
                    for (let k = 0; k < w.length; k++) {
                        x += w[k] * c[2 * k];
                        y += w[k] * c[2 * k + 1];
                    }
                    xy.push(x, y);
                }
            }
        }
        p += 8 * VERB_POINTS[verb];
    }
    return out;
}
export function premultiplied(rgba) {
    const a = (rgba & 0xff) / 255;
    return [((rgba >>> 24) / 255) * a, (((rgba >>> 16) & 0xff) / 255) * a, (((rgba >>> 8) & 0xff) / 255) * a, a];
}
const ALIGN_SHARE = [0, 0.5, 1];
const SHAPED = /[\u0300-\u036f\u0590-\u08ff\u0e00-\u0fff\u1000-\u109f\u1780-\u17ff\u200c-\u200f\ufb1d-\ufeff\u{1f000}-\u{1faff}]/u;
export class Painter {
    gpu;
    atlas;
    quadData = new Floats();
    quadCount = 0;
    tris = new Floats();
    dpr = 1;
    constructor(gpu, atlas) {
        this.gpu = gpu;
        this.atlas = atlas;
    }
    flush() {
        if (this.quadCount)
            this.gpu.quads(this.quadData, this.quadCount);
        this.quadData.n = this.quadCount = 0;
    }
    quad(x, y, w, h, uv, rgba) {
        const q = this.quadData;
        q.room(INSTANCE_FLOATS);
        const f = q.f;
        const n = q.n;
        f[n] = x;
        f[n + 1] = y;
        f[n + 2] = w;
        f[n + 3] = h;
        f[n + 4] = uv ? uv[0] : -1;
        f[n + 5] = uv ? uv[1] : -1;
        f[n + 6] = uv ? uv[2] : -1;
        f[n + 7] = uv ? uv[3] : -1;
        q.u[n + 8] = rgba;
        q.n = n + INSTANCE_FLOATS;
        this.quadCount++;
    }
    text(rgba, role, align, baseline, x, y, size, text, fonts) {
        if (!(size > 0) || !text || !(rgba & 0xff))
            return;
        const dpr = this.dpr;
        const parts = SHAPED.test(text) ? [text] : [...text];
        const glyphs = [];
        let width = 0;
        for (const part of parts) {
            let g = this.atlas.glyph(fonts, role, size, dpr, baseline, part);
            if (!g) {
                this.flush();
                this.atlas.reset();
                glyphs.length = 0;
                width = 0;
                for (const again of parts) {
                    g = this.atlas.glyph(fonts, role, size, dpr, baseline, again);
                    glyphs.push(g);
                    width += g?.advance ?? 0;
                }
                break;
            }
            glyphs.push(g);
            width += g.advance;
        }
        let pen = x - width * ALIGN_SHARE[align];
        const top = Math.round(y * dpr);
        for (const g of glyphs) {
            if (g && g.w > 0)
                this.quad((Math.round(pen * dpr) - g.ox) / dpr, (top - g.oy) / dpr, g.w / dpr, g.h / dpr, g.uv, rgba);
            pen += g?.advance ?? 0;
        }
    }
    strokeFigures(figs, rgba, width, dash, joins) {
        if (!(rgba & 0xff))
            return;
        this.flush();
        const t = this.tris;
        t.n = 0;
        const round = joins ? joinSegments(width / 2, this.dpr) : 0;
        for (const fig of figs)
            stroke(t, fig.xy, fig.closed, width, round, 1 / this.dpr);
        if (t.n)
            this.gpu.stroke(t, rgba, dash, width);
    }
    fillFigures(figs, rgba) {
        if (!(rgba & 0xff))
            return;
        this.flush();
        const t = this.tris;
        t.n = 0;
        const box = [Infinity, Infinity, -Infinity, -Infinity];
        for (const fig of figs)
            fan(t, fig.xy, box);
        if (t.n && box[0] <= box[2] && box[1] <= box[3])
            this.gpu.fill(t, box, rgba);
    }
    paint(memory, ptr, len, fonts = [DEFAULT_FONT_FAMILY]) {
        if (len === 0)
            return 0;
        if (ptr + len > memory.byteLength) {
            throw new Error(`nxaiTick: display list at ${ptr} of ${len} bytes is outside memory (${memory.byteLength} bytes)`);
        }
        const view = new DataView(memory, ptr, len);
        const gpu = this.gpu;
        const f32 = (at) => view.getFloat32(at, true);
        const u32 = (at) => view.getUint32(at, true);
        let at = 0;
        let ops = 0;
        let next = 0;
        let open = -1;
        let drawn = false;
        const close = () => {
            if (open < 0)
                return;
            this.flush();
            gpu.end(open);
            open = -1;
            drawn = true;
        };
        try {
            while (at < len) {
                const payloadLen = framing(view, at, len, 'display list');
                const tag = view.getUint16(at, true);
                const p = at + HEADER_LEN;
                const bad = () => {
                    throw malformed('display list', at, 'bad payload');
                };
                if (tag === DRAW_LAYER) {
                    if (payloadLen !== 8)
                        bad();
                    const layer = u32(p);
                    const flags = u32(p + 4);
                    if (flags > LAYER_REPAINT)
                        bad();
                    if (layer !== next)
                        throw malformed('display list', at, 'layer out of order');
                    if (layer >= LAYER_COUNT)
                        throw malformed('display list', at, 'unknown layer');
                    close();
                    next = layer + 1;
                    if (flags === LAYER_REPAINT) {
                        gpu.begin(layer);
                        open = layer;
                    }
                }
                else if (tag >= DRAW_RECT_BATCH && tag <= DRAW_PATH) {
                    if (open < 0)
                        throw malformed('display list', at, next === 0 ? 'operation before the first Layer' : 'operation in a kept layer');
                    if (tag === DRAW_RECT_BATCH) {
                        if (payloadLen < 8)
                            bad();
                        const count = u32(p + 4);
                        if (payloadLen !== 8 + 16 * count)
                            bad();
                        const rgba = u32(p);
                        if (rgba & 0xff)
                            for (let i = 0, o = p + 8; i < count; i++, o += 16)
                                this.quad(f32(o), f32(o + 4), f32(o + 8), f32(o + 12), undefined, rgba);
                    }
                    else if (tag === DRAW_LINES) {
                        if (payloadLen < 16)
                            bad();
                        const count = u32(p + 4);
                        const dash = u32(p + 12);
                        if (payloadLen !== 16 + 16 * count || dash > 2)
                            bad();
                        const figs = [];
                        for (let i = 0, o = p + 16; i < count; i++, o += 16)
                            figs.push({ xy: [f32(o), f32(o + 4), f32(o + 8), f32(o + 12)], closed: false });
                        this.strokeFigures(figs, u32(p), f32(p + 8), dash, false);
                    }
                    else if (tag === DRAW_TEXT) {
                        if (payloadLen < 24)
                            bad();
                        const align = view.getUint8(p + 5);
                        const baseline = view.getUint8(p + 6);
                        if (align > 2 || baseline > 3 || view.getUint8(p + 7) !== 0)
                            bad();
                        const text = stringAt(view, p, payloadLen, 24, u32(p + 20));
                        if (text === undefined)
                            bad();
                        this.text(u32(p), view.getUint8(p + 4), align, baseline, f32(p + 8), f32(p + 12), f32(p + 16), text, fonts);
                    }
                    else if (tag === DRAW_POLYLINE || tag === DRAW_POLYGON) {
                        const line = tag === DRAW_POLYLINE;
                        const fixed = line ? 16 : 8;
                        if (payloadLen < fixed)
                            bad();
                        const count = u32(p + 4);
                        const dash = line ? u32(p + 12) : 0;
                        if (payloadLen !== fixed + 8 * count || dash > 2)
                            bad();
                        if (count >= (line ? 2 : 3)) {
                            const xy = [];
                            for (let i = 0, o = p + fixed; i < count; i++, o += 8)
                                xy.push(f32(o), f32(o + 4));
                            if (line)
                                this.strokeFigures([{ xy, closed: false }], u32(p), f32(p + 8), dash, true);
                            else
                                this.fillFigures([{ xy, closed: true }], u32(p));
                        }
                    }
                    else if (tag === DRAW_CLIP_SET) {
                        if (payloadLen !== 16)
                            bad();
                        this.flush();
                        gpu.clip([f32(p), f32(p + 4), f32(p + 8), f32(p + 12)]);
                    }
                    else if (tag === DRAW_CLIP_CLEAR) {
                        if (payloadLen !== 0)
                            bad();
                        this.flush();
                        gpu.clip(undefined);
                    }
                    else {
                        if (payloadLen < 24)
                            bad();
                        const verbs = u32(p + 16);
                        const points = u32(p + 20);
                        const dash = u32(p + 12);
                        const room = pad8(verbs);
                        if (verbs > 65536 || dash > 2 || payloadLen !== 24 + room + 8 * points)
                            bad();
                        let taken = 0;
                        for (let i = 0; i < room; i++) {
                            const verb = view.getUint8(p + 24 + i);
                            if (i < verbs ? verb > 4 || (i === 0 && verb !== 0) : verb !== 0)
                                bad();
                            if (i < verbs)
                                taken += VERB_POINTS[verb];
                        }
                        if (taken !== points)
                            bad();
                        if (verbs) {
                            const figs = figures(view, p + 24, verbs, p + 24 + room, this.dpr);
                            this.fillFigures(figs, u32(p));
                            this.strokeFigures(figs, u32(p + 4), f32(p + 8), dash, true);
                        }
                    }
                }
                at = p + payloadLen;
                ops++;
            }
            if (next !== LAYER_COUNT)
                throw malformed('display list', at, `layer ${next} missing`);
        }
        finally {
            close();
            if (drawn)
                gpu.compose();
        }
        return ops;
    }
}
const PRELUDE = '#version 300 es\nprecision highp float;\n';
const QUAD_VS = `uniform vec2 s;layout(location=0)in vec2 c;layout(location=1)in vec4 r;layout(location=2)in vec4 t;layout(location=3)in vec4 k;
out vec4 v;out vec2 w;void main(){vec2 p=r.xy+c*r.zw;gl_Position=vec4(p.x*s.x-1.,1.-p.y*s.y,0.,1.);v=vec4(k.wzy*k.x,k.x);w=t.x<0.?vec2(-1.):mix(t.xy,t.zw,c);}`;
const QUAD_FS = `uniform sampler2D a;in vec4 v;in vec2 w;out vec4 o;void main(){o=w.x<0.?v:v*texture(a,w).a;}`;
const LINE_VS = `uniform vec2 s;layout(location=0)in vec4 a;out float d;out float e;void main(){gl_Position=vec4(a.x*s.x-1.,1.-a.y*s.y,0.,1.);d=a.z;e=a.w;}`;
const LINE_FS = `uniform vec4 k;uniform vec2 h;uniform vec2 w;in float d;in float e;out vec4 o;void main(){if(h.y>0.&&mod(d,h.y)>=h.x)discard;float a=abs(e)*w.y,q=w.x*w.y;o=k*clamp(min(q,a+.5)-max(-q,a-.5),0.,1.);}`;
const COPY_VS = `out vec2 u;void main(){u=vec2(gl_VertexID&1,gl_VertexID>>1)*2.;gl_Position=vec4(u*2.-1.,0.,1.);}`;
const COPY_FS = `uniform sampler2D a;in vec2 u;out vec4 o;void main(){o=texture(a,u);}`;
const ATLAS = 1024;
let SAMPLES = 8;
export const setSamples = (n) => {
    SAMPLES = n;
};
const PAD = 1;
const BASELINES = ['alphabetic', 'middle', 'top', 'bottom'];
class Atlas {
    canvas;
    ctx;
    map = new Map();
    x = 0;
    y = 0;
    row = 0;
    dirty = true;
    constructor() {
        this.canvas = typeof OffscreenCanvas === 'function' ? new OffscreenCanvas(ATLAS, ATLAS) : Object.assign(document.createElement('canvas'), { width: ATLAS, height: ATLAS });
        this.ctx = this.canvas.getContext('2d');
        if ('fontKerning' in this.ctx)
            this.ctx.fontKerning = 'none';
    }
    reset() {
        this.map.clear();
        this.x = this.y = this.row = 0;
        this.ctx.clearRect(0, 0, ATLAS, ATLAS);
        this.dirty = true;
    }
    glyph(fonts, role, size, dpr, baseline, text) {
        const key = `${fontString(fonts, role, size)} ${dpr} ${baseline} ${text}`;
        let g = this.map.get(key);
        if (g)
            return g;
        const ctx = this.ctx;
        ctx.font = fontString(fonts, role, size);
        const advance = ctx.measureText(text).width;
        ctx.font = fontString(fonts, role, size * dpr);
        ctx.textBaseline = BASELINES[baseline];
        ctx.textAlign = 'left';
        const m = ctx.measureText(text);
        const left = Math.ceil(m.actualBoundingBoxLeft);
        const top = Math.ceil(m.actualBoundingBoxAscent);
        let w = left + Math.ceil(m.actualBoundingBoxRight);
        let h = top + Math.ceil(m.actualBoundingBoxDescent);
        if (w > 0 && h > 0) {
            w += 2 * PAD;
            h += 2 * PAD;
            if (w > ATLAS || h > ATLAS) {
                w = h = 0;
            }
            else {
                if (this.x + w > ATLAS) {
                    this.x = 0;
                    this.y += this.row;
                    this.row = 0;
                }
                if (this.y + h > ATLAS)
                    return undefined;
                ctx.fillStyle = '#fff';
                ctx.fillText(text, this.x + PAD + left, this.y + PAD + top);
                this.dirty = true;
            }
        }
        else
            w = h = 0;
        g = { uv: [this.x / ATLAS, this.y / ATLAS, (this.x + w) / ATLAS, (this.y + h) / ATLAS], w, h, ox: PAD + left, oy: PAD + top, advance };
        this.x += w;
        this.row = Math.max(this.row, h);
        this.map.set(key, g);
        return g;
    }
}
class GlGpu {
    canvas;
    atlas;
    gl;
    quadProgram;
    lineProgram;
    copyProgram;
    quadVao;
    lineVao;
    quadBuffer;
    lineBuffer;
    atlasTexture;
    fbo = null;
    renderbuffers = [];
    textures = [];
    targets = [];
    u = {};
    ref = 0;
    w = 0;
    h = 0;
    dpr = 1;
    constructor(canvas, atlas) {
        this.canvas = canvas;
        this.atlas = atlas;
    }
    init() {
        const gl = this.canvas.getContext('webgl2', GL_ATTRIBUTES);
        if (!gl)
            throw new Error('nxaiTick: WebGL2 is not available');
        this.gl = gl;
        const program = (id, vs, fs, names) => {
            const p = gl.createProgram();
            for (const [type, source] of [
                [gl.VERTEX_SHADER, vs],
                [gl.FRAGMENT_SHADER, fs],
            ]) {
                const shader = gl.createShader(type);
                gl.shaderSource(shader, PRELUDE + source);
                gl.compileShader(shader);
                gl.attachShader(p, shader);
            }
            gl.linkProgram(p);
            if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost())
                throw new Error(`nxaiTick: a WebGL program failed (${gl.getProgramInfoLog(p)})`);
            for (const name of names)
                this.u[id + name] = gl.getUniformLocation(p, name);
            return p;
        };
        this.u = {};
        this.quadProgram = program('q', QUAD_VS, QUAD_FS, 's');
        this.lineProgram = program('l', LINE_VS, LINE_FS, 'skhw');
        this.copyProgram = program('c', COPY_VS, COPY_FS, '');
        this.quadVao = gl.createVertexArray();
        gl.bindVertexArray(this.quadVao);
        gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
        gl.enableVertexAttribArray(0);
        gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
        this.quadBuffer = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, this.quadBuffer);
        const stride = 4 * INSTANCE_FLOATS;
        for (const [loc, size, type, offset] of [
            [1, 4, gl.FLOAT, 0],
            [2, 4, gl.FLOAT, 16],
            [3, 4, gl.UNSIGNED_BYTE, 32],
        ]) {
            gl.enableVertexAttribArray(loc);
            gl.vertexAttribPointer(loc, size, type, type !== gl.FLOAT, stride, offset);
            gl.vertexAttribDivisor(loc, 1);
        }
        this.lineVao = gl.createVertexArray();
        gl.bindVertexArray(this.lineVao);
        this.lineBuffer = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, this.lineBuffer);
        gl.enableVertexAttribArray(0);
        gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, 0);
        gl.bindVertexArray(null);
        this.atlasTexture = this.texture(ATLAS, ATLAS);
        this.atlas.dirty = true;
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.enable(gl.BLEND);
        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
        this.fbo = null;
        this.textures = [];
        this.targets = [];
        this.renderbuffers = [];
        const [w, h] = [this.w, this.h];
        this.w = this.h = -1;
        if (w > 0 || h > 0)
            this.size(w, h, this.dpr);
    }
    texture(w, h) {
        const gl = this.gl;
        const t = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
        for (const p of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
            gl.texParameteri(gl.TEXTURE_2D, p, gl.NEAREST);
        for (const p of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
            gl.texParameteri(gl.TEXTURE_2D, p, gl.CLAMP_TO_EDGE);
        return t;
    }
    size(w, h, dpr) {
        this.dpr = dpr;
        const gl = this.gl;
        if (this.canvas.width !== w)
            this.canvas.width = w;
        if (this.canvas.height !== h)
            this.canvas.height = h;
        if (w === this.w && h === this.h)
            return false;
        this.w = w;
        this.h = h;
        for (const t of this.textures)
            gl.deleteTexture(t);
        for (const f of this.targets)
            gl.deleteFramebuffer(f);
        for (const r of this.renderbuffers)
            gl.deleteRenderbuffer(r);
        gl.deleteFramebuffer(this.fbo);
        this.textures = [];
        this.targets = [];
        this.renderbuffers = [];
        this.fbo = null;
        if (w > 0 && h > 0) {
            const samples = Math.min(SAMPLES, gl.getParameter(gl.MAX_SAMPLES));
            this.fbo = gl.createFramebuffer();
            gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
            for (const [format, attachment] of [
                [gl.RGBA8, gl.COLOR_ATTACHMENT0],
                [gl.DEPTH24_STENCIL8, gl.DEPTH_STENCIL_ATTACHMENT],
            ]) {
                const rb = gl.createRenderbuffer();
                gl.bindRenderbuffer(gl.RENDERBUFFER, rb);
                gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, format, w, h);
                gl.framebufferRenderbuffer(gl.FRAMEBUFFER, attachment, gl.RENDERBUFFER, rb);
                this.renderbuffers.push(rb);
            }
            for (let i = 0; i < LAYER_COUNT; i++) {
                const t = this.texture(w, h);
                const f = gl.createFramebuffer();
                gl.bindFramebuffer(gl.FRAMEBUFFER, f);
                gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0);
                this.textures.push(t);
                this.targets.push(f);
            }
        }
        return true;
    }
    begin() {
        const gl = this.gl;
        gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
        gl.viewport(0, 0, this.w, this.h);
        gl.disable(gl.SCISSOR_TEST);
        gl.clearColor(0, 0, 0, 0);
        gl.clearStencil(0);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.STENCIL_BUFFER_BIT);
        this.ref = 0;
    }
    end(layer) {
        const gl = this.gl;
        gl.disable(gl.SCISSOR_TEST);
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER, this.fbo);
        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.targets[layer] ?? null);
        if (this.targets[layer])
            gl.blitFramebuffer(0, 0, this.w, this.h, 0, 0, this.w, this.h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    }
    compose() {
        const gl = this.gl;
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, this.w, this.h);
        gl.disable(gl.SCISSOR_TEST);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.useProgram(this.copyProgram);
        gl.bindVertexArray(null);
        gl.activeTexture(gl.TEXTURE0);
        for (const t of this.textures) {
            gl.bindTexture(gl.TEXTURE_2D, t);
            gl.drawArrays(gl.TRIANGLES, 0, 3);
        }
    }
    clip(rect) {
        const gl = this.gl;
        if (!rect)
            return gl.disable(gl.SCISSOR_TEST);
        const d = this.dpr;
        const x0 = Math.round(Math.min(rect[0], rect[0] + rect[2]) * d);
        const x1 = Math.round(Math.max(rect[0], rect[0] + rect[2]) * d);
        const y0 = Math.round(Math.min(rect[1], rect[1] + rect[3]) * d);
        const y1 = Math.round(Math.max(rect[1], rect[1] + rect[3]) * d);
        gl.enable(gl.SCISSOR_TEST);
        gl.scissor(x0, this.h - y1, Math.max(0, x1 - x0), Math.max(0, y1 - y0));
    }
    scale(program, uniform) {
        const gl = this.gl;
        gl.useProgram(program);
        gl.uniform2f(uniform, (2 * this.dpr) / this.w, (2 * this.dpr) / this.h);
    }
    quads(data, count) {
        const gl = this.gl;
        this.scale(this.quadProgram, this.u.qs);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
        if (this.atlas.dirty) {
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, this.atlas.canvas);
            this.atlas.dirty = false;
        }
        gl.bindVertexArray(this.quadVao);
        gl.bindBuffer(gl.ARRAY_BUFFER, this.quadBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, data.f.subarray(0, data.n), gl.STREAM_DRAW);
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
    }
    triangles(data, rgba, dash, width = 1e6) {
        const gl = this.gl;
        this.scale(this.lineProgram, this.u.ls);
        gl.uniform4fv(this.u.lk, premultiplied(rgba));
        gl.uniform2fv(this.u.lh, DASHES[dash]);
        gl.uniform2f(this.u.lw, width / 2, this.dpr);
        gl.bindVertexArray(this.lineVao);
        gl.bindBuffer(gl.ARRAY_BUFFER, this.lineBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, data.f.subarray(0, data.n), gl.STREAM_DRAW);
        gl.drawArrays(gl.TRIANGLES, 0, data.n / VERTEX_FLOATS);
    }
    clearStencil() {
        const gl = this.gl;
        const scissor = gl.isEnabled(gl.SCISSOR_TEST);
        gl.disable(gl.SCISSOR_TEST);
        gl.clear(gl.STENCIL_BUFFER_BIT);
        if (scissor)
            gl.enable(gl.SCISSOR_TEST);
        this.ref = 0;
    }
    stroke(data, rgba, dash, width) {
        const gl = this.gl;
        if ((rgba & 0xff) === 0xff)
            return this.triangles(data, rgba, dash, width);
        if (this.ref === 255)
            this.clearStencil();
        const ref = ++this.ref;
        gl.enable(gl.STENCIL_TEST);
        gl.stencilFunc(gl.NOTEQUAL, ref, 0xff);
        gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE);
        this.triangles(data, rgba, dash, width);
        gl.disable(gl.STENCIL_TEST);
    }
    fill(data, box, rgba) {
        const gl = this.gl;
        if (this.ref)
            this.clearStencil();
        gl.enable(gl.STENCIL_TEST);
        gl.colorMask(false, false, false, false);
        gl.stencilFunc(gl.ALWAYS, 0, 0xff);
        gl.stencilOpSeparate(gl.FRONT, gl.KEEP, gl.KEEP, gl.INCR_WRAP);
        gl.stencilOpSeparate(gl.BACK, gl.KEEP, gl.KEEP, gl.DECR_WRAP);
        this.triangles(data, rgba, 0);
        gl.colorMask(true, true, true, true);
        gl.stencilFunc(gl.NOTEQUAL, 0, 0xff);
        gl.stencilOp(gl.KEEP, gl.KEEP, gl.ZERO);
        const [x0, y0, x1, y1] = box;
        data.n = 0;
        for (const [x, y] of [[x0, y0], [x1, y0], [x0, y1], [x1, y0], [x1, y1], [x0, y1]])
            data.v(x, y, 0, 0);
        this.triangles(data, rgba, 0);
        gl.disable(gl.STENCIL_TEST);
    }
}
export class GlPainter {
    gpu;
    painter;
    lost = false;
    constructor(gpu) {
        this.gpu = gpu;
        this.painter = new Painter(gpu, gpu.atlas);
    }
    static create(canvas, onLost, onRestored) {
        const gpu = new GlGpu(canvas, new Atlas());
        try {
            gpu.init();
        }
        catch {
            return undefined;
        }
        const painter = new GlPainter(gpu);
        canvas.addEventListener('webglcontextlost', (event) => {
            event.preventDefault();
            painter.lost = true;
            onLost?.();
        });
        canvas.addEventListener('webglcontextrestored', () => {
            try {
                gpu.init();
                painter.lost = false;
                onRestored?.();
            }
            catch {
            }
        });
        return painter;
    }
    get canvas() {
        return this.gpu.canvas;
    }
    size(width, height, dpr) {
        this.painter.dpr = dpr;
        return this.gpu.size(width, height, dpr);
    }
    paint(memory, ptr, len, fonts) {
        if (this.lost || this.gpu.w <= 0 || this.gpu.h <= 0)
            return 0;
        return this.painter.paint(memory, ptr, len, fonts);
    }
}
