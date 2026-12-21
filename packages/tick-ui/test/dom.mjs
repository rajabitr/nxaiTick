// A DOM for the tests: linkedom (from npm), plus what it lacks and the elements need: focus and
// `activeElement` (also of shadow roots), KeyboardEvent and PointerEvent, and storage. Import it
// before the package. Its name does not match `*.test.mjs`, so it is never run as a test.

import { parseHTML } from 'linkedom';

const w = parseHTML('<!doctype html><html lang="en"><head></head><body></body></html>');
export const { document, window } = w;

class KeyboardEvent extends w.Event {
  constructor(type, init = {}) {
    super(type, init);
    for (const key of ['key', 'code', 'altKey', 'ctrlKey', 'metaKey', 'shiftKey']) this[key] = init[key] ?? (key.endsWith('Key') ? false : '');
  }
}
class PointerEvent extends w.Event {
  constructor(type, init = {}) {
    super(type, init);
    for (const key of ['clientX', 'clientY', 'pointerId', 'pointerType', 'buttons']) this[key] = init[key] ?? 0;
  }
}

// linkedom's <select> has no `value` setter: choose the option with that value.
const selectProto = Object.getPrototypeOf(document.createElement('select'));
const valueOf = Object.getOwnPropertyDescriptor(selectProto, 'value') ?? Object.getOwnPropertyDescriptor(Object.getPrototypeOf(selectProto), 'value');
Object.defineProperty(selectProto, 'value', {
  get() {
    return valueOf.get.call(this);
  },
  set(value) {
    for (const option of this.querySelectorAll('option')) option.toggleAttribute('selected', option.value === String(value));
  },
  configurable: true,
});

let focused = null;
const proto = w.HTMLElement.prototype;
proto.focus = function () {
  focused = this;
};
proto.blur = function () {
  if (focused === this) focused = null;
};
/** The focused element as `root` sees it: the element itself, or the host it is inside of. */
const activeIn = (root) => {
  let el = focused;
  while (el && el.isConnected !== false) {
    const r = el.getRootNode();
    if (r === root) return el;
    if (!r.host) return null;
    el = r.host;
  }
  return null;
};
const shadowProto = Object.getPrototypeOf(document.createElement('div').attachShadow({ mode: 'open' }));
Object.defineProperty(shadowProto, 'activeElement', { get() { return activeIn(this); }, configurable: true });
Object.defineProperty(Object.getPrototypeOf(document), 'activeElement', { get() { return activeIn(this) ?? this.body; }, configurable: true });

const store = new Map();
const localStorage = {
  getItem: (k) => (store.has(k) ? store.get(k) : null),
  setItem: (k, v) => store.set(k, String(v)),
  removeItem: (k) => store.delete(k),
  clear: () => store.clear(),
};

const globals = {
  window,
  document,
  HTMLElement: w.HTMLElement,
  customElements: w.customElements,
  Node: w.Node,
  Event: w.Event,
  CustomEvent: w.CustomEvent,
  KeyboardEvent,
  PointerEvent,
  localStorage,
  getComputedStyle: () => ({ backgroundColor: '#000' }),
};
for (const [name, value] of Object.entries(globals)) Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });

/** Lets promise callbacks and dynamic imports run. */
export const settle = async () => {
  for (let i = 0; i < 6; i++) await new Promise((resolve) => setTimeout(resolve, 0));
};

/** A key press on `target`. */
export const key = (target, init) => {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event;
};

/** A click on `target`. */
export const click = (target) => target.dispatchEvent(new w.Event('click', { bubbles: true, cancelable: true }));

/** The shadow root's element matching `selector`, or a failure that names it. */
export const $ = (el, selector) => {
  const found = (el.shadowRoot ?? el).querySelector(selector);
  if (!found) throw new Error(`no ${selector} in <${el.tagName?.toLowerCase()}>`);
  return found;
};
export const $$ = (el, selector) => [...(el.shadowRoot ?? el).querySelectorAll(selector)];

/** Sets a field's value and fires `input` and `change`. */
export const type = (field, value) => {
  field.value = value;
  field.dispatchEvent(new w.Event('input', { bubbles: true }));
  field.dispatchEvent(new w.Event('change', { bubbles: true }));
};

export const focusedElement = () => focused;
