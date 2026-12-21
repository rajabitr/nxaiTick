// The simulator's Web Worker: `nxt-sim.wasm` off the page's thread. The page sends the compiled
// module once, then opens engines, runs commands on them and closes them; each answer carries
// the events of one run. The page keeps every other piece of the simulator (see sim.ts).

import { SimCore, loadSide } from './wasm-module.js';

interface Request {
  id?: number;
  op: 'init' | 'open' | 'run' | 'close';
  module?: WebAssembly.Module;
  engine?: number;
  bytes?: Uint8Array;
  step?: number;
}

const scope = globalThis as unknown as { onmessage: ((event: { data: Request }) => void) | null; postMessage(message: unknown, transfer?: Transferable[]): void };
let core: Promise<SimCore> | undefined;

scope.onmessage = ({ data }) => {
  if (data.op === 'init') {
    core = loadSide(data.module!, 'nxs', 'nxt-sim.wasm').then((side) => new SimCore(side));
    return;
  }
  // Each message waits on the same promise, so the answers keep the order of the requests.
  core!.then(
    (sim) => {
      if (data.op === 'open') return scope.postMessage({ id: data.id, value: sim.open() });
      if (data.op === 'close') return sim.close(data.engine!);
      const events = sim.run(data.engine!, data.bytes!, data.step!);
      scope.postMessage({ id: data.id, value: events }, [events.buffer]);
    },
    (error: Error) => scope.postMessage({ id: data.id, error: error.message }),
  ).catch((error: Error) => scope.postMessage({ id: data.id, error: error.message }));
};
