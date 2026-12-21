import { SimCore, loadSide } from './wasm-module.js';
const scope = globalThis;
let core;
scope.onmessage = ({ data }) => {
    if (data.op === 'init') {
        core = loadSide(data.module, 'nxs', 'nxt-sim.wasm').then((side) => new SimCore(side));
        return;
    }
    core.then((sim) => {
        if (data.op === 'open')
            return scope.postMessage({ id: data.id, value: sim.open() });
        if (data.op === 'close')
            return sim.close(data.engine);
        const events = sim.run(data.engine, data.bytes, data.step);
        scope.postMessage({ id: data.id, value: events }, [events.buffer]);
    }, (error) => scope.postMessage({ id: data.id, error: error.message })).catch((error) => scope.postMessage({ id: data.id, error: error.message }));
};
