import { createChart } from '@nxai/tick';
import { composeScreenshot, download } from '@nxai/tick-ui';

const grid = document.getElementById('grid')!;          // a container that holds both chart elements
const left = document.getElementById('left')!, right = document.getElementById('right')!;
const a = createChart(left), b = createChart(right, { worker: true });
// ... a.setData(...) and b.setData(...) here ...

// One PNG of the whole grid: each chart drawn where its element is, the gaps in `background`.
const blob = await composeScreenshot(grid, [{ chart: a, element: left }, { chart: b, element: right }], { scale: 2, background: '#10131a' });
download(blob, 'layout');                                // saves layout-20261221-093000.png
