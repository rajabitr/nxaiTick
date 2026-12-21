'use client';
import { NxaiChart } from '@nxai/tick-react';
import { type Bar } from '@nxai/tick';

export default function PriceChart({ bars }: { bars: Bar[] }) {
  return (
    <NxaiChart
      style={{ height: 400 }}
      data={bars}
      dataOptions={{ interval: '1m' }}
      options={{ wasm: '/nxt.wasm' }}
    />
  );
}
