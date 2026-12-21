// The script of the chart page. scripts/build-page.mjs bundles it with @nxai/tick into one
// file and puts it in the page after `NXT_WASM`, the core as base64.

import { createChart } from '@nxai/tick';
import { startPage } from './page-runtime.js';

declare const NXT_WASM: string;
declare global {
  interface Window {
    ReactNativeWebView?: { postMessage(message: string): void };
    __nxaiTick?: { receive(json: string): void };
  }
}

const bytes = Uint8Array.from(atob(NXT_WASM), (c) => c.charCodeAt(0));
const post = (json: string): void => {
  if (window.ReactNativeWebView) window.ReactNativeWebView.postMessage(json);
  // In an iframe (a test page in a browser), the parent plays React Native.
  else if (window.parent !== window) window.parent.postMessage(json, '*');
};
const runtime = startPage({ createChart, container: document.getElementById('chart')!, post, wasm: bytes });
window.__nxaiTick = runtime;
// React Native's postMessage arrives on window (iOS) or document (Android); the iframe's parent's on window.
const listen = (event: Event): void => {
  const data = (event as MessageEvent).data;
  if (typeof data === 'string') runtime.receive(data);
};
window.addEventListener('message', listen);
document.addEventListener('message', listen);
