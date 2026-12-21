// Shared by the test files. Its name does not match `*.test.mjs`, so it is never run as a test.

// ---- A stand-in for a 2D context ----

/**
 * A stand-in for a 2D canvas context. It keeps the state a real one keeps (styles, line
 * settings, font, transform, clip, and the stack of `save`), and records what is drawn.
 *
 * `calls` holds every filled rectangle with its color. `log` holds every call in order;
 * an entry for something drawn while a clip is set also carries `clip`. With `layer`, every
 * entry carries it, so that several surfaces can share one `log`.
 *
 * It has `fontKerning`, as current browsers do, and every text it draws or measures is logged
 * with the kerning that was set. With `kerning: false` it has no such property, as an older
 * browser.
 */
export function fakeSurface({ width = 300, height = 150, log = [], layer, canvas, kerning = true } = {}) {
  const calls = [];
  const stack = [];
  let path = [];
  const entry = (fields) => (layer === undefined ? fields : { layer, ...fields });
  const note = (fields) => log.push(entry(fields));
  const draw = (fields) => log.push(surface.clipRect ? { ...entry(fields), clip: surface.clipRect } : entry(fields));
  const STATE = [
    'fillStyle',
    'strokeStyle',
    'lineWidth',
    'lineCap',
    'lineJoin',
    'lineDashOffset',
    'font',
    'textAlign',
    'textBaseline',
    'dash',
    'transform',
    'clipRect',
    ...(kerning ? ['fontKerning'] : []),
  ];
  const fresh = () => ({
    ...(kerning ? { fontKerning: 'auto' } : {}),
    fillStyle: '#000000',
    strokeStyle: '#000000',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    lineDashOffset: 0,
    font: '10px sans-serif',
    textAlign: 'start',
    textBaseline: 'alphabetic',
    dash: [],
    transform: [1, 0, 0, 1, 0, 0],
    clipRect: null,
  });
  const surface = {
    canvas: canvas ?? { width, height },
    calls,
    log,
    ...fresh(),
    saves: 0,
    restores: 0,
    /** Saved states that have not been restored. */
    get depth() {
      return stack.length;
    },
    /** What assigning the width or height of a real canvas does to its context. */
    reset() {
      stack.length = 0;
      path = [];
      Object.assign(this, fresh());
    },
    save() {
      this.saves++;
      stack.push(Object.fromEntries(STATE.map((key) => [key, this[key]])));
      note({ op: 'save' });
    },
    restore() {
      this.restores++;
      const saved = stack.pop();
      if (saved) Object.assign(this, saved);
      note({ op: 'restore' });
    },
    setTransform(...m) {
      this.transform = m;
      note({ op: 'setTransform', m });
    },
    clearRect(x, y, w, h) {
      draw({ op: 'clearRect', x, y, w, h });
    },
    fillRect(x, y, w, h) {
      calls.push({ fill: this.fillStyle, x, y, w, h });
      draw({ op: 'fillRect', fill: this.fillStyle, x, y, w, h });
    },
    beginPath() {
      path = [];
    },
    rect(x, y, w, h) {
      path.push({ rect: [x, y, w, h] });
    },
    clip() {
      this.clipRect = path.at(-1).rect;
      note({ op: 'clip', rect: this.clipRect });
    },
    moveTo(x, y) {
      path.push({ segment: [x, y] });
    },
    lineTo(x, y) {
      path.at(-1).segment.push(x, y);
    },
    /** A curve goes in the segment as a list: `['Q', cx, cy, x, y]`. */
    quadraticCurveTo(cx, cy, x, y) {
      path.at(-1).segment.push(['Q', cx, cy, x, y]);
    },
    /** `['C', c1x, c1y, c2x, c2y, x, y]`. */
    bezierCurveTo(c1x, c1y, c2x, c2y, x, y) {
      path.at(-1).segment.push(['C', c1x, c1y, c2x, c2y, x, y]);
    },
    stroke() {
      draw({
        op: 'stroke',
        stroke: this.strokeStyle,
        width: this.lineWidth,
        cap: this.lineCap,
        ...(this.lineJoin === 'miter' ? {} : { join: this.lineJoin }),
        dash: this.dash,
        dashOffset: this.lineDashOffset,
        segments: path.map((part) => part.segment),
      });
    },
    closePath() {
      path.at(-1).closed = true;
    },
    fill(rule = 'nonzero') {
      draw({ op: 'fill', fill: this.fillStyle, rule, closed: !!path.at(-1)?.closed, segments: path.map((part) => part.segment) });
      this.closedFigures = path.map((part) => !!part.closed);
    },
    setLineDash(segments) {
      this.dash = [...segments];
    },
    fillText(text, x, y) {
      draw({
        op: 'fillText',
        fill: this.fillStyle,
        font: this.font,
        align: this.textAlign,
        baseline: this.textBaseline,
        ...(kerning ? { kerning: this.fontKerning } : {}),
        text,
        x,
        y,
      });
    },
    /** Half the font size per UTF-16 code unit: easy to predict in a test. */
    measureText(text) {
      note({ op: 'measureText', font: this.font, ...(kerning ? { kerning: this.fontKerning } : {}), text });
      return { width: (text.length * Number.parseFloat(this.font)) / 2 };
    },
  };
  return surface;
}

/** The four calls that clear a surface with a backing store of `w` by `h` device pixels. */
export function clearing(w, h, layer) {
  const entry = (fields) => (layer === undefined ? fields : { layer, ...fields });
  return [
    entry({ op: 'save' }),
    entry({ op: 'setTransform', m: [1, 0, 0, 1, 0, 0] }),
    entry({ op: 'clearRect', x: 0, y: 0, w, h }),
    entry({ op: 'restore' }),
  ];
}

// ---- Writing messages by hand ----

/** Writes an 8-byte message header at `at`. */
export function header(view, at, tag, flags, payloadLen) {
  view.setUint16(at, tag, true);
  view.setUint16(at + 2, flags, true);
  view.setUint32(at + 4, payloadLen, true);
}

/** Writes one message with flags 0 and returns the offset after it. */
export function message(view, at, tag, payload, flags = 0) {
  header(view, at, tag, flags, payload.byteLength);
  new Uint8Array(view.buffer, view.byteOffset + at + 8, payload.byteLength).set(new Uint8Array(payload));
  return at + 8 + payload.byteLength;
}

/** The payload of a RectBatch: a color and a list of `[x, y, width, height]`. */
export function rectBatch(rgba, rects) {
  const payload = new DataView(new ArrayBuffer(8 + rects.length * 16));
  payload.setUint32(0, rgba, true);
  payload.setUint32(4, rects.length, true);
  rects.forEach((r, i) => r.forEach((v, j) => payload.setFloat32(8 + i * 16 + j * 4, v, true)));
  return payload.buffer;
}

const asBytes = (data) =>
  data instanceof Uint8Array ? data : new Uint8Array(data.buffer ?? data, data.byteOffset ?? 0, data.byteLength);

/** Joins byte arrays into one. */
export function join(...parts) {
  const all = parts.map(asBytes);
  const out = new Uint8Array(all.reduce((sum, part) => sum + part.length, 0));
  let at = 0;
  for (const part of all) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

/** One whole message as bytes: the header, then `payload`. */
export function msg(tag, payload = new Uint8Array(0), flags = 0) {
  const body = asBytes(payload);
  const out = new Uint8Array(8 + body.length);
  header(new DataView(out.buffer), 0, tag, flags, body.length);
  out.set(body, 8);
  return out;
}

/** A string as UTF-8 followed by zero bytes up to a multiple of 8. */
export function padded(text) {
  const bytes = typeof text === 'string' ? new TextEncoder().encode(text) : text;
  const out = new Uint8Array(Math.ceil(bytes.length / 8) * 8);
  out.set(bytes);
  return out;
}

const u32s = (...values) => new Uint8Array(Uint32Array.from(values).buffer);
const f32s = (...values) => new Uint8Array(Float32Array.from(values).buffer);

/** A RectBatch message. */
export const rectsMsg = (rgba, rects) => msg(0x0101, rectBatch(rgba, rects));

/** A Lines message. `segments` is a list of `[x1, y1, x2, y2]`. */
export const linesMsg = (rgba, width, dash, segments) =>
  msg(0x0102, join(u32s(rgba, segments.length), f32s(width), u32s(dash), f32s(...segments.flat())));

/** A Layer message. `flags` is the field of the payload, 1 for clear and repaint. */
export const layerMsg = (layer, flags) => msg(0x0103, u32s(layer, flags));

/** A Text message. `text` is a string or its bytes. */
export function textMsg({ rgba = 0x000000ff, font = 0, align = 0, baseline = 0, x = 0, y = 0, size = 12, text = '' }) {
  const bytes = typeof text === 'string' ? new TextEncoder().encode(text) : text;
  return msg(
    0x0104,
    join(u32s(rgba), Uint8Array.of(font, align, baseline, 0), f32s(x, y, size), u32s(bytes.length), padded(bytes)),
  );
}

export const clipSetMsg = (x, y, w, h) => msg(0x0105, f32s(x, y, w, h));
export const clipClearMsg = () => msg(0x0106);

/** A MeasureText event. `text` is a string or its bytes. */
export function measureTextEvent(font, size, text) {
  const bytes = typeof text === 'string' ? new TextEncoder().encode(text) : text;
  return msg(0x0201, join(u32s(font), f32s(size), u32s(bytes.length, 0), padded(bytes)));
}

/** A Cursor event. */
export const cursorEvent = (cursor) => msg(0x0202, u32s(cursor, 0));

/**
 * A frame in which layer 0 is cleared and painted with `ops` and layers 1 and 2 are kept.
 * Layer 0's message takes the first 16 bytes, so the first of `ops` is at offset 16.
 */
export const baseFrame = (...ops) => join(layerMsg(0, 1), ...ops, layerMsg(1, 0), layerMsg(2, 0));

// ---- Reading commands back ----

/**
 * Decodes a buffer of commands into one object per command. It reads the bytes its own
 * way (64-bit integers as BigInt, strings with a decoder), not the way the writers wrote them.
 */
export function decodeCommands(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const out = [];
  let at = 0;
  while (at < bytes.length) {
    const tag = view.getUint16(at, true);
    const flags = view.getUint16(at + 2, true);
    const len = view.getUint32(at + 4, true);
    const p = at + 8;
    const u = (o) => view.getUint32(p + o, true);
    const f = (o) => view.getFloat32(p + o, true);
    let command;
    if (tag === 1) command = { name: 'Resize', width: f(0), height: f(4), dpr: f(8), reserved: u(12) };
    else if (tag === 2) {
      const count = u(0);
      const bars = [];
      for (let i = 0; i < count; i++) {
        const o = p + 16 + 48 * i;
        bars.push([
          Number(view.getBigInt64(o, true)),
          ...[8, 16, 24, 32, 40].map((field) => view.getFloat64(o + field, true)),
        ]);
      }
      command = { name: 'SetBars', count, precision: u(4), interval: Number(view.getBigInt64(p + 8, true)), bars };
    } else if (tag === 4) {
      command = {
        name: 'Pointer',
        kind: u(0),
        id: u(4),
        x: f(8),
        y: f(12),
        buttons: u(16),
        modifiers: u(20),
        type: u(24),
        reserved: u(28),
      };
    } else if (tag === 5) {
      command = { name: 'Wheel', x: f(0), y: f(4), dx: f(8), dy: f(12), modifiers: u(16), reserved: u(20) };
    } else if (tag === 6) command = { name: 'SetTheme', theme: u(0), reserved: u(4) };
    else if (tag === 7) command = { name: 'Fit' };
    else if (tag === 8) {
      const byteLen = u(12);
      command = {
        name: 'TextMetrics',
        font: u(0),
        size: f(4),
        width: f(8),
        text: new TextDecoder('utf-8', { ignoreBOM: true }).decode(bytes.subarray(p + 16, p + 16 + byteLen)),
      };
    } else if (tag === 9) command = { name: 'Invalidate' };
    else if (tag === 3 || tag === 10) {
      const count = u(0);
      const bars = [];
      for (let i = 0; i < count; i++) {
        const o = p + 8 + 48 * i;
        bars.push([
          Number(view.getBigInt64(o, true)),
          ...[8, 16, 24, 32, 40].map((field) => view.getFloat64(o + field, true)),
        ]);
      }
      command = tag === 3 ? { name: 'UpdateBars', count, reserved: u(4), bars } : { name: 'PrependBars', count, noMore: u(4), bars };
    } else if (tag === 11) {
      command = { name: 'Tick', time: Number(view.getBigInt64(p, true)), price: view.getFloat64(p + 8, true), size: view.getFloat64(p + 16, true) };
    } else if (tag === 12) command = { name: 'SetInterval', unit: u(0), count: u(4) };
    else if (tag === 13) {
      const entries = [];
      for (let i = 0; i < u(0); i++) {
        const o = p + 8 + 16 * i;
        entries.push([Number(view.getBigInt64(o, true)), view.getInt32(o + 8, true), view.getUint32(o + 12, true)]);
      }
      command = { name: 'SetTimeZone', reserved: u(4), entries };
    } else if (tag === 14) command = { name: 'SetFeedState', state: u(0), reserved: u(4) };
    else if (tag === 15) {
      const decoder = new TextDecoder('utf-8', { ignoreBOM: true });
      const nameLen = u(8);
      const descriptionAt = p + 16 + Math.ceil(nameLen / 8) * 8;
      command = {
        name: 'SetSymbol',
        precision: u(0),
        session: u(4),
        symbol: decoder.decode(bytes.subarray(p + 16, p + 16 + nameLen)),
        description: decoder.decode(bytes.subarray(descriptionAt, descriptionAt + u(12))),
      };
    } else if (tag >= 0x10 && tag <= 0x1c) command = decodeSourceCommand(tag, view, p, bytes);
    else if (tag >= 0x20 && tag <= 0x2c) command = decodeDrawingCommand(tag, view, p, len, bytes);
    else if (tag >= 0x30 && tag <= 0x35) command = decodeSignalCommand(tag, view, p, len, bytes);
    else command = { name: `tag ${tag}` };
    if (flags !== 0) command.flags = flags;
    command.len = 8 + len;
    out.push(command);
    at = p + len;
  }
  if (at !== bytes.length) throw new Error('the commands do not end where the buffer ends');
  return out;
}

/** The M3 commands, 0x0010 to 0x001C, field by field as docs/reference/protocol.md names them. */
function decodeSourceCommand(tag, view, p, bytes) {
  const u = (o) => view.getUint32(p + o, true);
  const f = (o) => view.getFloat32(p + o, true);
  const d = (o) => view.getFloat64(p + o, true);
  const text = (at, len) => new TextDecoder('utf-8', { ignoreBOM: true }).decode(bytes.subarray(at, at + len));
  const floats = (at, count) => Array.from({ length: count }, (_, i) => view.getFloat64(at + 8 * i, true));
  switch (tag) {
    case 0x10:
      // The 24-byte form of types 10 to 13 carries the parameters.
      return view.getUint32(p - 4, true) === 24
        ? { name: 'SetChartType', type: u(0), mode: u(4), value: d(8), count: u(16), flags: u(20) }
        : { name: 'SetChartType', type: u(0), reserved: u(4) };
    case 0x11:
      return { name: 'AddPane', pane: u(0), weight: f(4) };
    case 0x12:
      return { name: 'RemovePane', pane: u(0), reserved: u(4) };
    case 0x13:
      return { name: 'SetPaneWeights', weights: Array.from({ length: u(0) }, (_, i) => [u(8 + 8 * i), f(12 + 8 * i)]), reserved: u(4) };
    case 0x14:
      return { name: 'SetScaleMode', pane: u(0), side: u(4), mode: u(8), reserved: u(12) };
    case 0x15:
      return { name: 'AddIndicator', id: u(0), kind: u(4), pane: u(8), side: u(12), params: floats(p + 24, u(16)), reserved: u(20) };
    case 0x16:
      return { name: 'SetIndicatorParams', id: u(0), params: floats(p + 8, u(4)) };
    case 0x17:
      return { name: 'RemoveSource', id: u(0), reserved: u(4) };
    case 0x18:
      return { name: 'SetPlotStyle', id: u(0), plot: u(4), rgba: u(8), width: f(12), dash: u(16), flags: u(20) };
    case 0x19: {
      const count = u(12);
      const plots = Array.from({ length: count }, (_, i) => [u(24 + 8 * i), u(28 + 8 * i)]);
      return { name: 'AddCustomSource', id: u(0), pane: u(4), side: u(8), plots, title: text(p + 24 + 8 * count, u(16)), reserved: u(20) };
    }
    case 0x1a:
      return { name: 'SetPlotData', id: u(0), plot: u(4), start: view.getInt32(p + 8, true), values: floats(p + 16, u(12)) };
    case 0x1b: {
      const count = u(16);
      const bars = Array.from({ length: count }, (_, i) => {
        const o = p + 24 + 48 * i;
        return [Number(view.getBigInt64(o, true)), ...[8, 16, 24, 32, 40].map((field) => view.getFloat64(o + field, true))];
      });
      return { name: 'AddCompare', id: u(0), rgba: u(4), interval: Number(view.getBigInt64(p + 8, true)), bars, title: text(p + 24 + 48 * count, u(20)) };
    }
    default:
      return { name: 'SetStyle', key: u(0), rgba: u(4) };
  }
}

/** The M4 commands, 0x0020 to 0x002C. Property lists are decoded entry by entry, blocks as bytes. */
function decodeDrawingCommand(tag, view, p, len, bytes) {
  const u = (o) => view.getUint32(p + o, true);
  const anchors = (at, count) =>
    Array.from({ length: count }, (_, i) => [Number(view.getBigInt64(at + 16 * i, true)), view.getFloat64(at + 16 * i + 8, true)]);
  const text = (at, n) => new TextDecoder('utf-8', { ignoreBOM: true }).decode(bytes.subarray(at, at + n));
  const list = (at) => {
    const count = view.getUint32(at, true);
    const entries = Array.from({ length: count }, (_, i) => {
      const e = at + 8 + 16 * i;
      const kind = view.getUint32(e + 4, true);
      const value =
        kind === 2 ? view.getFloat64(e + 8, true) : kind === 3 ? Number(view.getBigInt64(e + 8, true)) : view.getUint32(e + 8, true);
      return [view.getUint32(e, true), kind, value];
    });
    const blocks = [];
    let b = at + 8 + 16 * count;
    for (let i = 0; i < view.getUint32(at + 4, true); i++) {
      const n = view.getUint32(b + 4, true);
      blocks.push([view.getUint32(b, true), view.getUint32(b, true) === 5 ? text(b + 8, n) : [...bytes.subarray(b + 8, b + 8 + n)]]);
      b += 8 + Math.ceil(n / 8) * 8;
    }
    return { entries, blocks };
  };
  switch (tag) {
    case 0x20:
      return { name: 'SetTool', tool: u(0), flags: u(4) };
    case 0x21:
      return {
        name: 'AddDrawing',
        id: u(0),
        tool: u(4),
        pane: u(8),
        drawingFlags: u(12),
        z: view.getInt32(p + 16, true),
        anchors: anchors(p + 24, u(20)),
        ...list(p + 24 + 16 * u(20)),
      };
    case 0x22:
      return { name: 'UpdateDrawing', id: u(0), pane: u(4), anchors: anchors(p + 16, u(8)), reserved: u(12), ...list(p + 16 + 16 * u(8)) };
    case 0x23:
      return { name: 'RemoveDrawing', id: u(0), reserved: u(4) };
    case 0x24:
      return { name: 'SetDrawingFlags', id: u(0), mask: u(4), values: u(8), reserved: u(12) };
    case 0x25:
      return { name: 'ReorderDrawing', id: u(0), op: u(4) };
    case 0x26:
      return { name: 'Key', key: u(0), modifiers: u(4) };
    case 0x27:
      return { name: 'SetMagnet', mode: u(0), reserved: u(4) };
    case 0x28:
      return { name: 'Undo' };
    case 0x29:
      return { name: 'Redo' };
    case 0x2a:
      return { name: 'ImportDrawings', importFlags: u(0), json: text(p + 8, u(4)) };
    case 0x2b:
      return { name: 'ExportDrawings', request: u(0), reserved: u(4) };
    default:
      return { name: 'SetToolDefaults', tool: u(0), reserved: u(4), ...list(p + 8) };
  }
}

/** The M5 commands, 0x0030 to 0x0035, field by field. Property lists as `decodeDrawingCommand` gives them. */
function decodeSignalCommand(tag, view, p, len, bytes) {
  const u = (o) => view.getUint32(p + o, true);
  const pad = (n) => Math.ceil(n / 8) * 8;
  const text = (at, n) => new TextDecoder('utf-8', { ignoreBOM: true }).decode(bytes.subarray(at, at + n));
  const list = (at) => {
    const { entries, blocks } = decodeDrawingCommand(0x2c, view, at - 8, 0, bytes);
    return { entries, blocks };
  };
  switch (tag) {
    case 0x30: {
      const type = text(p + 8, u(0));
      let at = p + 8 + pad(u(0));
      const templates = [];
      for (let i = 0; i < u(4); i++) {
        const t = (o) => view.getUint32(at + o, true);
        const anchors = Array.from({ length: t(4) }, (_, k) => {
          const a = at + 24 + 16 * k;
          return [view.getUint32(a, true), view.getUint32(a + 4, true), view.getInt32(a + 8, true), view.getUint32(a + 12, true)];
        });
        const listAt = at + 24 + 16 * t(4);
        templates.push({ tool: t(0), templateFlags: t(8), direction: t(12), propertiesLen: t(16), reserved: t(20), anchors, ...list(listAt) });
        at = listAt + t(16);
      }
      return { name: 'SetSignalMap', type, templates };
    }
    case 0x31: {
      const signals = [];
      let at = p + 8;
      for (let i = 0; i < u(4); i++) {
        const s = (o) => view.getUint32(at + o, true);
        const points = Array.from({ length: s(8) }, (_, k) => [Number(view.getBigInt64(at + 48 + 16 * k, true)), view.getFloat64(at + 56 + 16 * k, true)]);
        const targetsAt = at + 48 + 16 * s(8);
        const targets = Array.from({ length: s(12) }, (_, k) => view.getFloat64(targetsAt + 8 * k, true));
        const typeAt = targetsAt + 8 * s(12);
        const labelAt = typeAt + pad(s(20));
        signals.push({
          id: s(0),
          direction: s(4),
          signalFlags: s(16),
          reserved: s(28),
          entry: view.getFloat64(at + 32, true),
          stop: view.getFloat64(at + 40, true),
          points,
          targets,
          type: text(typeAt, s(20)),
          label: text(labelAt, s(24)),
        });
        at = labelAt + pad(s(24));
      }
      return { name: 'SetSignals', mode: u(0), signals };
    }
    case 0x32:
      return { name: 'ClearSignals', scope: u(0), id: u(4), type: text(p + 16, u(8)), reserved: u(12) };
    case 0x33:
      return { name: 'SetAlert', alert: u(0), drawing: u(4), edge: u(8), condition: u(12), repeat: u(16), label: text(p + 24, u(20)) };
    case 0x34:
      return { name: 'RemoveAlert', alert: u(0), reserved: u(4) };
    default:
      return {
        name: 'Detect',
        request: u(0),
        kinds: u(4),
        from: Number(view.getBigInt64(p + 8, true)),
        to: Number(view.getBigInt64(p + 16, true)),
        sensitivity: view.getFloat64(p + 24, true),
      };
  }
}

/** The names of the commands in a buffer, in order. */
export const commandNames = (bytes) => decodeCommands(bytes).map((command) => command.name);

// ---- A fake browser ----

/**
 * Installs the parts of a browser that `createChart` uses as globals: `document`,
 * `ResizeObserver`, `devicePixelRatio`, `matchMedia`, `requestAnimationFrame` and
 * `cancelAnimationFrame`. Returns the fakes and `restore()`.
 *
 * `width` and `height` are the layout size the container gives the chart, in CSS pixels,
 * and `left` and `top` where the chart is in the viewport. An element that does not carry
 * the CSS that ties it to its container is laid out with no size, as a real `div` is; a
 * canvas without it is laid out at its backing-store size, as a real canvas is.
 *
 * `document.fonts` is a stand-in for a FontFaceSet that only keeps listeners; `fontsLoaded()`
 * fires its `loadingdone`. With `fonts: false` the document has no `fonts`.
 */
export function fakeBrowser({ width = 800, height = 400, left = 0, top = 0, dpr = 1, context = true, fonts = true } = {}) {
  const env = { width, height, left, top, dpr, captureThrows: false };
  const log = [];

  const sizedByContainer = (element) => {
    const css = element.style.cssText.replaceAll(' ', '');
    return css.includes('width:100%') && css.includes('height:100%');
  };

  const elements = [];
  const createElement = (tag) => {
    const listeners = [];
    const element = {
      tagName: tag.toUpperCase(),
      style: { cssText: '' },
      parent: null,
      children: [],
      listeners,
      /** Pointer ids passed to `setPointerCapture`, in order. */
      captured: [],
      appendChild(child) {
        child.parent = this;
        this.children.push(child);
        return child;
      },
      remove() {
        if (this.parent) {
          this.parent.children.splice(this.parent.children.indexOf(this), 1);
          this.parent = null;
        }
      },
      addEventListener(type, listener, options) {
        listeners.push({ type, listener, options });
      },
      removeEventListener(type, listener) {
        const at = listeners.findIndex((entry) => entry.type === type && entry.listener === listener);
        if (at >= 0) listeners.splice(at, 1);
      },
      setPointerCapture(id) {
        if (env.captureThrows) throw new Error('InvalidPointerId');
        this.captured.push(id);
      },
      /** Sends an event to the listeners for `type`, as a browser would, and returns it. */
      dispatch(type, init = {}) {
        const event = {
          type,
          clientX: 0,
          clientY: 0,
          buttons: 0,
          shiftKey: false,
          ctrlKey: false,
          altKey: false,
          metaKey: false,
          defaultPrevented: false,
          preventDefault() {
            this.defaultPrevented = true;
          },
          ...init,
        };
        for (const entry of [...listeners]) if (entry.type === type) entry.listener(event);
        return event;
      },
      getBoundingClientRect() {
        return sizedByContainer(this)
          ? { left: env.left, top: env.top, width: env.width, height: env.height }
          : { left: env.left, top: env.top, width: 0, height: 0 };
      },
    };
    elements.push(element);
    return element;
  };

  const canvases = [];
  const createCanvas = () => {
    const canvas = createElement('canvas');
    const layer = canvases.length;
    let backingWidth = 300;
    let backingHeight = 150;
    const ctx = fakeSurface({ log, layer, canvas });
    // Assigning either attribute of a real canvas clears it and resets the context.
    const reset = (attribute) => {
      ctx.reset();
      log.push({ layer, op: 'reset', attribute });
    };
    Object.defineProperties(canvas, {
      width: {
        get: () => backingWidth,
        set(value) {
          backingWidth = value;
          reset('width');
        },
      },
      height: {
        get: () => backingHeight,
        set(value) {
          backingHeight = value;
          reset('height');
        },
      },
    });
    canvas.ctx = ctx;
    canvas.getContext = (kind) => {
      log.push({ layer, op: 'getContext', kind });
      return context && kind === '2d' ? ctx : null;
    };
    canvas.getBoundingClientRect = () =>
      sizedByContainer(canvas)
        ? { left: env.left, top: env.top, width: env.width, height: env.height }
        : { left: env.left, top: env.top, width: backingWidth, height: backingHeight };
    canvases.push(canvas);
    return canvas;
  };

  const container = createElement('section');

  const observers = [];
  class FakeResizeObserver {
    constructor(callback) {
      this.callback = callback;
      this.targets = [];
      this.disconnected = false;
      observers.push(this);
    }
    observe(target) {
      this.targets.push(target);
    }
    disconnect() {
      this.targets = [];
      this.disconnected = true;
    }
    /** What the browser does when an observed element may have changed size. */
    notify() {
      this.callback([], this);
    }
  }

  const queries = [];
  const matchMedia = (query) => {
    const listeners = new Set();
    const list = {
      media: query,
      listeners,
      addEventListener(type, listener) {
        if (type === 'change') listeners.add(listener);
      },
      removeEventListener(type, listener) {
        if (type === 'change') listeners.delete(listener);
      },
    };
    queries.push(list);
    return list;
  };

  // Animation frames: callbacks wait here until the test lets a display refresh happen.
  let waiting = [];
  let nextHandle = 1;
  const animation = { requests: 0, cancels: 0 };
  const requestAnimationFrame = (callback) => {
    animation.requests++;
    waiting.push({ handle: nextHandle, callback });
    return nextHandle++;
  };
  const cancelAnimationFrame = (handle) => {
    const before = waiting.length;
    waiting = waiting.filter((entry) => entry.handle !== handle);
    if (waiting.length !== before) animation.cancels++;
  };

  const names = [
    'document',
    'ResizeObserver',
    'devicePixelRatio',
    'matchMedia',
    'requestAnimationFrame',
    'cancelAnimationFrame',
  ];
  const saved = names.map((name) => Object.getOwnPropertyDescriptor(globalThis, name));
  const install = (name, value) =>
    Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
  const fontSet = {
    listeners: [],
    addEventListener(type, listener) {
      this.listeners.push({ type, listener });
    },
    removeEventListener(type, listener) {
      const at = this.listeners.findIndex((entry) => entry.type === type && entry.listener === listener);
      if (at >= 0) this.listeners.splice(at, 1);
    },
  };
  install('document', {
    ...(fonts ? { fonts: fontSet } : {}),
    createElement(tag) {
      if (tag === 'canvas') return createCanvas();
      if (tag === 'div') return createElement('div');
      throw new Error(`fake document cannot create <${tag}>`);
    },
  });
  install('ResizeObserver', FakeResizeObserver);
  install('matchMedia', matchMedia);
  install('requestAnimationFrame', requestAnimationFrame);
  install('cancelAnimationFrame', cancelAnimationFrame);
  Object.defineProperty(globalThis, 'devicePixelRatio', { get: () => env.dpr, configurable: true });

  return {
    env,
    log,
    container,
    canvases,
    observers,
    queries,
    animation,
    /** The element the chart put in the container. */
    get wrapper() {
      return elements.find((element) => element.tagName === 'DIV');
    },
    /** The canvas of layer 0, and its context. */
    get canvas() {
      return canvases[0];
    },
    get ctx() {
      return canvases[0].ctx;
    },
    /** Every media query list that still has a listener. */
    get armedQueries() {
      return queries.filter((list) => list.listeners.size > 0);
    },
    /** How many animation frames are asked for and have not run. */
    get waiting() {
      return waiting.length;
    },
    /** A display refresh: runs the callbacks that were waiting when it began. Returns how many. */
    refresh() {
      const due = waiting;
      waiting = [];
      for (const entry of due) entry.callback(0);
      return due.length;
    },
    /** Changes the device pixel ratio and tells whoever listens, as a browser would. */
    changeDpr(next) {
      env.dpr = next;
      for (const list of [...queries]) {
        for (const listener of [...list.listeners]) listener({ media: list.media, matches: false });
      }
    },
    /** The stand-in for `document.fonts`. */
    fonts: fontSet,
    /** What the browser does when fonts finished loading. */
    fontsLoaded() {
      for (const entry of [...fontSet.listeners]) if (entry.type === 'loadingdone') entry.listener({ type: 'loadingdone' });
    },
    /** Counts the log entries with this `op`. */
    count(op) {
      return log.filter((entry) => entry.op === op).length;
    },
    restore() {
      names.forEach((name, i) => {
        if (saved[i]) Object.defineProperty(globalThis, name, saved[i]);
        else delete globalThis[name];
      });
    },
  };
}

// ---- A tiny WebAssembly writer, for cores that misbehave in ways the real one cannot ----

const uleb = (value) => {
  const out = [];
  let rest = value >>> 0;
  do {
    const byte = rest & 0x7f;
    rest >>>= 7;
    out.push(rest ? byte | 0x80 : byte);
  } while (rest);
  return out;
};

const sleb = (value) => {
  const out = [];
  let rest = value | 0;
  for (;;) {
    const byte = rest & 0x7f;
    rest >>= 7;
    if ((rest === 0 && !(byte & 0x40)) || (rest === -1 && byte & 0x40)) {
      out.push(byte);
      return out;
    }
    out.push(byte | 0x80);
  }
};

const vec = (items) => [...uleb(items.length), ...items.flat()];
const name = (text) => vec([...text].map((c) => [c.charCodeAt(0)]));
const section = (id, body) => [id, ...uleb(body.length), ...body];
const I32 = 0x7f;

/** The ten functions of the C ABI: parameter count and whether there is a result. */
export const ABI_FUNCTIONS = {
  nxt_abi_version: [0, true],
  nxt_engine_new: [0, true],
  nxt_engine_free: [1, false],
  nxt_input_reserve: [2, true],
  nxt_input_submit: [2, true],
  nxt_render: [1, true],
  nxt_display_len: [1, true],
  nxt_display_ptr: [1, true],
  nxt_events_len: [1, true],
  nxt_events_ptr: [1, true],
};

/**
 * Builds a WebAssembly module with the shape of a core, in which every function ignores
 * its arguments and returns a constant. `returns` maps a function name to that constant.
 * The default is 0, except that `nxt_engine_new` returns handle 1 and `nxt_input_reserve`
 * returns address 16 of the module's one zero-filled page. `omit` lists exports to leave
 * out, `memory: false` leaves out the memory, and `imports: true` adds an imported function.
 */
export function stubCore({ returns = {}, omit = [], memory = true, imports = false } = {}) {
  const results = { nxt_engine_new: 1, nxt_input_reserve: 16, ...returns };
  const functions = Object.entries(ABI_FUNCTIONS).filter(([fn]) => !omit.includes(fn));
  const imported = imports ? 1 : 0;

  // One type per function, then one for the import.
  const types = functions.map(([, [params, result]]) => [
    0x60,
    ...vec(Array(params).fill([I32])),
    ...vec(result ? [[I32]] : []),
  ]);
  types.push([0x60, 0x00, 0x00]);

  const exports = functions.map(([fn], i) => [...name(fn), 0x00, ...uleb(i + imported)]);
  if (memory) exports.push([...name('memory'), 0x02, 0x00]);

  const bodies = functions.map(([fn, [, result]]) => {
    const code = [0x00, ...(result ? [0x41, ...sleb(results[fn] ?? 0)] : []), 0x0b];
    return [...uleb(code.length), ...code];
  });

  return Uint8Array.from([
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00,
    ...section(1, vec(types)),
    ...(imports ? section(2, vec([[...name('env'), ...name('host_call'), 0x00, ...uleb(types.length - 1)]])) : []),
    ...section(3, vec(functions.map((_, i) => uleb(i)))),
    ...(memory ? section(5, vec([[0x00, 0x01]])) : []),
    ...section(7, vec(exports)),
    ...section(10, vec(bodies)),
  ]);
}

// ---- Getting between an engine and its core ----
//
// Test-only access. `Engine` keeps the core's exports in a field that is private in
// TypeScript and an ordinary property at run time. These helpers swap it. Nothing in the
// package is exposed for it.

function coreOf(engine) {
  const real = engine.core;
  if (!(real?.memory instanceof WebAssembly.Memory)) throw new Error('Engine no longer keeps the exports in `core`');
  return real;
}

/**
 * Swaps the core's exports for a copy in which every function is passed through
 * `wrap(name, real)`, so a test can watch the calls or make something happen in the middle
 * of one. Returns the real exports.
 */
export function wrapCore(engine, wrap) {
  const real = coreOf(engine);
  const wrapped = { memory: real.memory };
  for (const fn of Object.keys(ABI_FUNCTIONS)) wrapped[fn] = wrap(fn, real[fn]);
  engine.core = wrapped;
  return real;
}

/** Records every call into the core as `[name, ...arguments]`. */
export function recordCalls(engine) {
  const calls = [];
  wrapCore(engine, (fn, real) => (...args) => {
    calls.push([fn, ...args]);
    return real(...args);
  });
  return calls;
}

/** Records the bytes of every submit, as the core receives them. Returns the list of them. */
export function recordSubmits(engine) {
  const submits = [];
  let ptr = 0;
  const real = wrapCore(engine, (fn, call) => (...args) => {
    if (fn === 'nxt_input_submit') submits.push(new Uint8Array(real.memory.buffer.slice(ptr, ptr + (args[1] >>> 0))));
    const result = call(...args);
    if (fn === 'nxt_input_reserve') ptr = result >>> 0;
    return result;
  });
  return submits;
}

/**
 * Replaces the core of `engine` with one written in JavaScript that does what `script`
 * says. It keeps the memory of the module the engine was loaded from, and grows it as it
 * needs room. Returns its state, which a test may read and change at any time:
 *
 * - `frames`: one `{ display, events, status }` per `nxt_render`, taken from the front. Each
 *   part may be left out: an empty frame, no events, status 0. When the list is empty every
 *   render gives an empty frame and no events.
 * - `submitStatus`: one status per `nxt_input_submit`, taken from the front. Default 0.
 * - `reserveNull`: `nxt_input_reserve` returns null.
 * - `calls`: the name of every call, in order. `submits`: the bytes of every submit.
 * - `renders`: how many times `nxt_render` ran.
 *
 * - `size`: the width and height of the last Resize the core accepted, or undefined.
 *
 * With `scene`, a render for which `frames` holds nothing draws `sceneFrame(size)`: a
 * picture that depends on the size, so that a test can see which size was painted. With
 * `odd`, every buffer is at an odd address. With `grow`, every call grows memory, which
 * detaches every view made before it. Each buffer is in memory never used before.
 */
export function scriptCore(engine, { frames = [], submitStatus = [], odd = false, grow = false, scene = false } = {}) {
  const { memory } = coreOf(engine);
  let top = 1024;
  const alloc = (len) => {
    const ptr = Math.ceil(top / 8) * 8 + (odd ? 3 : 0);
    top = ptr + len;
    const missing = top - memory.buffer.byteLength;
    if (missing > 0) memory.grow(Math.ceil(missing / 65536));
    return ptr;
  };
  const put = (bytes) => {
    // With a length of 0 the pointer is unspecified. This one is outside memory.
    if (bytes.length === 0) return { ptr: 0xfffffff0 | 0, len: 0 };
    const ptr = alloc(bytes.length);
    new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
    return { ptr, len: bytes.length };
  };
  const state = {
    frames,
    submitStatus,
    reserveNull: false,
    calls: [],
    submits: [],
    renders: 0,
    size: undefined,
    memory,
  };
  let input = 0;
  let display = { ptr: 0, len: 0 };
  let events = { ptr: 0, len: 0 };
  const NONE = new Uint8Array(0);
  const functions = {
    nxt_abi_version: () => 0,
    nxt_engine_new: () => 1,
    nxt_engine_free: () => undefined,
    nxt_input_reserve: (_handle, len) => {
      if (state.reserveNull) return 0;
      input = alloc(len >>> 0);
      return input;
    },
    nxt_input_submit: (_handle, len) => {
      const bytes = new Uint8Array(memory.buffer.slice(input, input + (len >>> 0)));
      state.submits.push(bytes);
      const status = state.submitStatus.shift() ?? 0;
      // Commands are all or nothing: a rejected submit changes no size.
      if (scene && status === 0) {
        for (const command of decodeCommands(bytes)) {
          if (command.name === 'Resize') state.size = [command.width, command.height];
        }
      }
      return status;
    },
    nxt_render: () => {
      const frame = state.frames.shift() ?? (scene ? { display: sceneFrame(state.size) } : {});
      state.renders++;
      display = put(frame.display ?? NONE);
      events = put(frame.events ?? NONE);
      return frame.status ?? 0;
    },
    nxt_display_len: () => display.len,
    nxt_display_ptr: () => display.ptr,
    nxt_events_len: () => events.len,
    nxt_events_ptr: () => events.ptr,
  };
  const core = { memory };
  for (const [fn, call] of Object.entries(functions)) {
    core[fn] = (...args) => {
      state.calls.push(fn);
      const result = call(...args);
      if (grow && fn !== 'nxt_engine_free') memory.grow(1);
      return result;
    };
  }
  engine.core = core;
  return state;
}

/** The color of the rectangle of `sceneFrame`. */
export const SCENE_FILL = '#3b82f6ff';

/**
 * The frame of a scripted core with `scene`, for a drawing area of `size` = [width, height]:
 * layer 0 repainted with one rectangle of half the size in its middle, layers 1 and 2 kept. With no
 * size, or a width or height of 0, the frame is empty, as the core's is.
 */
export function sceneFrame(size) {
  if (!size || size[0] === 0 || size[1] === 0) return new Uint8Array(0);
  const [width, height] = size;
  return baseFrame(rectsMsg(0x3b82f6ff, [[width / 4, height / 4, width / 2, height / 2]]));
}

/** What painting `sceneFrame` of [width, height] logs last: the rectangle, on layer 0. */
export const sceneRect = (width, height) => ({
  layer: 0,
  op: 'fillRect',
  fill: SCENE_FILL,
  x: width / 4,
  y: height / 4,
  w: width / 2,
  h: height / 2,
});

/**
 * For one test, makes `Engine.load` hand every new engine to `prepare(engine)` before the
 * caller gets it. Returns the list of engines loaded.
 */
export function interceptLoad(t, Engine, prepare) {
  // The `load` of the package, whatever earlier calls in this test put in its place. The
  // hooks of a test run in the order they were added, so each one restores the original:
  // restoring the one it found would leave an earlier test's stand-in behind.
  if (!ORIGINAL_LOAD.has(Engine)) ORIGINAL_LOAD.set(Engine, Engine.load);
  const original = ORIGINAL_LOAD.get(Engine);
  const load = Engine.load;
  const engines = [];
  Engine.load = async (...args) => {
    const engine = await load.apply(Engine, args);
    prepare(engine);
    engines.push(engine);
    return engine;
  };
  t.after(() => {
    Engine.load = original;
  });
  return engines;
}

const ORIGINAL_LOAD = new WeakMap();
