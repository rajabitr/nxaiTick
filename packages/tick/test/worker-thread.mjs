// A Node worker thread that runs the chart's worker (dist/chart-worker.js) with the scope of a
// Web Worker: messages from the parent go to `onmessage`, `postMessage` answers the parent.
import { parentPort } from 'node:worker_threads';
import { serve } from '../dist/chart-worker.js';

const scope = {
  onmessage: null,
  postMessage: (message, transfer) => parentPort.postMessage(message, transfer),
};
serve(scope);
parentPort.on('message', (data) => scope.onmessage({ data }));
