// BTCUSDT from Binance's public market data in a chart on the phone. The feed runs here, in
// React Native (fetch and WebSocket); the chart runs in the WebView and asks for bars through
// the bridge. The buttons change props; the props are diffed and only the changes cross.
import { useMemo, useRef, useState } from 'react';
import { Button, SafeAreaView, StyleSheet, Text, View } from 'react-native';
import { binance } from '@nxai/tick/feeds/binance';
import { NxaiChartView } from '@nxai/tick-react-native';

const INTERVALS = ['1m', '15m', '1h', '4h', '1d'];

export default function App() {
  const feed = useMemo(() => binance(), []);
  const chart = useRef(null);
  const [interval, setIntervalName] = useState('15m');
  const [theme, setTheme] = useState('dark');
  const [rsi, setRsi] = useState(false);
  const [status, setStatus] = useState('loading…');

  const indicators = useMemo(
    () => [{ id: 'ema', name: 'ema', params: { length: 50 } }, ...(rsi ? [{ id: 'rsi', name: 'rsi', params: { length: 14 } }] : [])],
    [rsi],
  );

  return (
    <SafeAreaView style={[styles.screen, theme === 'light' && styles.light]}>
      <View style={styles.bar}>
        {INTERVALS.map((name) => (
          <Button key={name} title={name === interval ? `[${name}]` : name} onPress={() => setIntervalName(name)} />
        ))}
      </View>
      <NxaiChartView
        ref={chart}
        style={styles.chart}
        feed={feed}
        symbol="BTCUSDT"
        interval={interval}
        theme={theme}
        indicators={indicators}
        onReady={() => setStatus('ready')}
        onFeedState={(state) => setStatus(state)}
        onError={(error) => setStatus(`error: ${error.message}`)}
      />
      <View style={styles.bar}>
        <Button title="theme" onPress={() => setTheme(theme === 'dark' ? 'light' : 'dark')} />
        <Button title={rsi ? 'RSI off' : 'RSI on'} onPress={() => setRsi(!rsi)} />
        <Button title="fit" onPress={() => chart.current?.fit()} />
        <Text style={styles.status}>{status}</Text>
      </View>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: '#0f1115' },
  light: { backgroundColor: '#ffffff' },
  bar: { flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 4, padding: 6 },
  chart: { flex: 1, backgroundColor: 'transparent' },
  status: { color: '#8a93a6', marginLeft: 8 },
});
