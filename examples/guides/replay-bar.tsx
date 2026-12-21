import { createChart, type Bar } from '@nxai/tick';
import { mountReplayBar } from '@nxai/tick/replay';

declare const candles: Bar[];                                       // your history
declare function fiveMinute(from: number, to: number): Promise<Bar[]>; // your 5-minute bars

const chart = createChart(document.getElementById('chart')!);
chart.setData(candles, { interval: '1h' });
const bar = mountReplayBar(document.getElementById('replay-bar')!, chart, {
  subInterval: '5m',                                                // adds the sub-bars toggle
  subBars: (from, to) => fiveMinute(from, to),                      // no feed: you supply them
  speeds: [1, 5, 25],                                               // bars per second
});
// bar.destroy() removes the bar; the replay goes on.
