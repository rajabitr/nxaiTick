// Screenshots: one chart (`chart.screenshot()`), or several composed into one PNG in the places
// they have on the page.

import type { Chart } from '@nxai/tick';

/** A chart and the element it fills. */
export interface ShotCell {
  chart: Chart;
  element: HTMLElement;
}

export interface ComposeOptions {
  /** Pixels per CSS pixel. Default the device pixel ratio. */
  scale?: number;
  /** The colour between the charts and behind them. Default `#000`. */
  background?: string;
}

/**
 * One PNG of every chart of `cells`, each drawn where its element is inside `root` (the gaps
 * between them filled with `background`).
 */
export async function composeScreenshot(root: HTMLElement, cells: readonly ShotCell[], options: ComposeOptions = {}): Promise<Blob> {
  const scale = options.scale ?? (globalThis.devicePixelRatio || 1);
  const box = root.getBoundingClientRect();
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(box.width * scale));
  canvas.height = Math.max(1, Math.round(box.height * scale));
  const context = canvas.getContext('2d');
  if (!context) throw new Error('nxaiTick UI: no 2D canvas for the screenshot');
  context.fillStyle = options.background ?? '#000';
  context.fillRect(0, 0, canvas.width, canvas.height);
  const shots = await Promise.all(cells.map((cell) => cell.chart.screenshot({ scale })));
  for (let i = 0; i < cells.length; i++) {
    const r = cells[i].element.getBoundingClientRect();
    const image = await createImageBitmap(shots[i]);
    context.drawImage(image, (r.left - box.left) * scale, (r.top - box.top) * scale, r.width * scale, r.height * scale);
    image.close?.();
  }
  return new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('nxaiTick UI: the browser could not encode the screenshot'))), 'image/png'));
}

/** Saves `blob` as a file: `<name>-<date>-<time>.png`. */
export function download(blob: Blob, name = 'chart'): void {
  const url = URL.createObjectURL(blob);
  const stamp = new Date().toISOString().slice(0, 19).replace(/[-:]/g, '').replace('T', '-');
  const a = document.createElement('a');
  a.href = url;
  a.download = `${name}-${stamp}.png`;
  a.style.display = 'none';
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
