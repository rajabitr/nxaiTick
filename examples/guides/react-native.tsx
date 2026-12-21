import { useMemo } from 'react';
import { binance } from '@nxai/tick/feeds/binance';
import { NxaiChartView } from '@nxai/tick-react-native';

export default function ChartScreen() {
  const feed = useMemo(() => binance(), []);
  const ema = useMemo(() => [{ id: 'ema', name: 'ema', params: { length: 50 } }], []);
  return (
    <NxaiChartView style={{ flex: 1 }} feed={feed} symbol="BTCUSDT" interval="15m" theme="dark" indicators={ema} />
  );
}
