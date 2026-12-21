// The React example: <NxaiChart> driven by props and state. `node examples/react/build.mjs`
// bundles it (with React) into dist/app.js; @nxai/tick itself is loaded by the page's import map.

import { StrictMode, useMemo, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { NxaiChart } from '@nxai/tick-react';

/** `n` one-minute bars of a random walk, the same on every load. */
function walk(n) {
  let seed = 7;
  const random = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const start = Date.UTC(2026, 0, 5, 9);
  let close = 100;
  return Array.from({ length: n }, (_, i) => {
    const open = close;
    close = Math.max(1, open + (random() - 0.5) * 0.8);
    const high = Math.max(open, close) + random() * 0.3;
    const low = Math.min(open, close) - random() * 0.3;
    return { time: start + i * 60_000, open, high, low, close, volume: 50 + Math.round(random() * 100) };
  });
}

const SIGNAL_MAP = { breakout: [{ preset: 'levels' }] };
const SAVED = 'nxaitick-react-example-drawings';

function App() {
  const data = useMemo(() => walk(3000), []);
  const last = data.at(-1);
  const chart = useRef(null);
  const [theme, setTheme] = useState('dark');
  const [type, setType] = useState('candles');
  const [interval, setIntervalName] = useState('5m');
  const [ema, setEma] = useState(true);
  const [rsi, setRsi] = useState(true);
  const [signal, setSignal] = useState(true);
  const [limit, setLimit] = useState(Math.round((last.close - 1.5) * 100) / 100);
  const [hover, setHover] = useState(null);
  const [drawingCount, setDrawingCount] = useState(0);
  const [log, setLog] = useState([]);
  const note = (line) => setLog((lines) => [line, ...lines].slice(0, 6));

  const indicators = useMemo(
    () => [
      ...(ema ? [{ id: 'ema', name: 'ema', params: { length: 21 }, styles: { 0: { color: '#f59e0b', width: 2 } } }] : []),
      ...(rsi ? [{ id: 'rsi', name: 'rsi', params: { length: 14 } }] : []),
    ],
    [ema, rsi],
  );
  const signals = useMemo(
    () =>
      signal
        ? [{ id: 1, type: 'breakout', direction: 'long', points: [{ time: data[2850].time, price: data[2850].close }], entry: data[2850].close, stop: data[2850].close - 1, targets: [data[2850].close + 1.5, data[2850].close + 3] }]
        : [],
    [signal, data],
  );
  const trading = useMemo(() => ({ orders: [{ id: 1, side: 'buy', kind: 'limit', price: limit, qty: 2, label: 'Buy limit' }] }), [limit]);
  const initialDrawings = useMemo(() => localStorage.getItem(SAVED) ?? undefined, []);

  return (
    <div className="app">
      <div className="bar">
        <button onClick={() => setTheme(theme === 'dark' ? 'light' : 'dark')}>theme: {theme}</button>
        <select value={type} onChange={(e) => setType(e.target.value)}>
          {['candles', 'hollow-candles', 'bars', 'line', 'area', 'baseline', 'heikin-ashi'].map((t) => (
            <option key={t}>{t}</option>
          ))}
        </select>
        <select value={interval} onChange={(e) => setIntervalName(e.target.value)}>
          {['1m', '5m', '15m', '1h'].map((i) => (
            <option key={i}>{i}</option>
          ))}
        </select>
        <label><input type="checkbox" checked={ema} onChange={(e) => setEma(e.target.checked)} /> EMA 21</label>
        <label><input type="checkbox" checked={rsi} onChange={(e) => setRsi(e.target.checked)} /> RSI 14</label>
        <label><input type="checkbox" checked={signal} onChange={(e) => setSignal(e.target.checked)} /> signal</label>
        <button onClick={() => chart.current?.drawings.setTool('trend_line')}>draw a trend line</button>
        <button onClick={() => chart.current?.fit()}>fit</button>
      </div>
      <NxaiChart
        ref={chart}
        className="chart"
        data={data}
        dataOptions={{ interval: '1m', pricePrecision: 2 }}
        interval={interval}
        theme={theme}
        type={type}
        indicators={indicators}
        signalMap={SIGNAL_MAP}
        signals={signals}
        trading={trading}
        drawings={initialDrawings}
        onReady={() => note('ready')}
        onCrosshair={(bar) => setHover(bar.time === null ? null : bar)}
        onOrderDrag={(drag) => drag.phase === 'done' && setLimit(Math.round(drag.price * 100) / 100)}
        onOrderCancel={() => note('cancel pressed (the line stays: this example keeps it)')}
        onDrawingsChange={(json) => {
          localStorage.setItem(SAVED, JSON.stringify(json));
          setDrawingCount(json.drawings.length);
        }}
        onError={(error) => note(`error: ${error.message}`)}
      />
      <div className="status">
        <span>limit {limit.toFixed(2)} (drag the line)</span>
        <span>drawings saved: {drawingCount}</span>
        <span>{hover ? `bar ${hover.index} at ${new Date(hover.time).toISOString().slice(0, 16)} UTC` : 'move over the chart'}</span>
        <span id="log">{log.join(' · ')}</span>
      </div>
    </div>
  );
}

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
