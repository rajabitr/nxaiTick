import { NxaiChart } from '@nxai/tick-react';

export function PriceChart({ bars, theme }) {
  return (
    <NxaiChart
      style={{ height: 400 }}
      data={bars}
      dataOptions={{ interval: '1m' }}
      theme={theme}
      indicators={[{ id: 'ema', name: 'ema', params: { length: 20 } }]}
      onError={(error) => console.error(error)}
    />
  );
}
