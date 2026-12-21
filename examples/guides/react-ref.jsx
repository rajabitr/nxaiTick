import { useRef, useState } from 'react';
import { NxaiChart } from '@nxai/tick-react';

export function TradingChart({ feed }) {
  const chartRef = useRef(null);
  const [interval, setIntervalName] = useState('15m');
  const [limit, setLimit] = useState(64_000);
  return (
    <>
      <button onClick={() => setIntervalName(interval === '15m' ? '1h' : '15m')}>{interval}</button>
      <button onClick={() => chartRef.current.fit()}>fit</button>
      <NxaiChart
        ref={chartRef}
        style={{ height: 500 }}
        feed={feed}
        symbol="BTCUSDT"
        interval={interval}
        trading={{ orders: [{ id: 1, side: 'buy', kind: 'limit', price: limit, qty: 0.1 }] }}
        onOrderDrag={(drag) => drag.phase === 'done' && setLimit(drag.price)}
        onReady={(chart) => chart.drawings.setMagnet('weak')}
      />
    </>
  );
}
