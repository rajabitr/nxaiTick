import { readFile } from 'node:fs/promises';

const file = new URL('./target/wasm32-unknown-unknown/release/spike_zero_copy.wasm', import.meta.url);
const { instance } = await WebAssembly.instantiate(await readFile(file), {});
const { memory, fill } = instance.exports;

const readers = {
  'DataView, in place': (ptr, n) => {
    const view = new DataView(memory.buffer, ptr, n * 16);
    let sum = 0;
    for (let i = 0, o = 0; i < n; i++, o += 16) sum += view.getFloat32(o, true) + view.getFloat32(o + 12, true);
    return sum;
  },
  'Float32Array, in place': (ptr, n) => {
    const view = new Float32Array(memory.buffer, ptr, n * 4);
    let sum = 0;
    for (let i = 0; i < n * 4; i += 4) sum += view[i] + view[i + 3];
    return sum;
  },
  'Float32Array, copied out': (ptr, n) => {
    const view = new Float32Array(memory.buffer.slice(ptr, ptr + n * 16));
    let sum = 0;
    for (let i = 0; i < n * 4; i += 4) sum += view[i] + view[i + 3];
    return sum;
  },
};

for (const n of [1_000, 10_000, 100_000]) {
  const ptr = fill(n) >>> 0;
  for (const [label, read] of Object.entries(readers)) {
    for (let i = 0; i < 50; i++) read(ptr, n);
    const rounds = 300;
    const start = performance.now();
    let sum = 0;
    for (let i = 0; i < rounds; i++) sum += read(ptr, n);
    const ns = ((performance.now() - start) * 1e6) / (rounds * n);
    console.log(`n=${String(n).padStart(6)}  ${label.padEnd(26)} ${ns.toFixed(2)} ns per rectangle  (checksum ${sum})`);
  }
}

const stale = new Float32Array(memory.buffer, 0, 4);
fill(4_000_000);
console.log(`a view created before memory grew now has length ${stale.length} (0 means detached)`);
