import { useRef } from 'react';
import { Button, View } from 'react-native';
import { NxaiChartView, type RemoteChart } from '@nxai/tick-react-native';
import { type Bar } from '@nxai/tick';

export function LevelsChart({ bars }: { bars: Bar[] }) {
  const chart = useRef<RemoteChart>(null);
  const addLine = async () => {
    const last = bars[bars.length - 1];
    const id = await chart.current?.drawings.add('horizontal_line', [{ time: last.time, price: last.close }]);
    console.log('drawing', id, await chart.current?.drawings.export());
  };
  return (
    <View style={{ flex: 1 }}>
      <Button title="line at the last close" onPress={addLine} />
      <NxaiChartView ref={chart} style={{ flex: 1 }} data={bars} onAlert={(alert) => console.log(alert)} />
    </View>
  );
}
