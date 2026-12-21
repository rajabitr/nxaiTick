// <NxaiChartView>: a WebView that shows the chart page, driven by the same declarative props
// as <NxaiChart> on the web. The WebView component is a parameter, so that this file imports
// nothing from React Native and can be tested in Node.

import {
  createElement,
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type ComponentType,
  type ForwardRefExoticComponent,
  type RefAttributes,
} from 'react';
import { createOptions, createSync, disposeSync, sync, type ChartProps, type SyncState } from '@nxai/tick-react/sync';
import { PROTOCOL_VERSION } from './protocol.js';
import { RemoteChart } from './remote.js';

export interface NxaiChartViewProps extends Omit<ChartProps<RemoteChart>, 'options'> {
  /** The options of `createChart` that can cross the bridge, read once. */
  options?: { fontFamily?: string; initialBars?: number; pageBars?: number; staleAfterMs?: number };
  /** The style of the WebView. Give it a height, or `flex: 1` in a parent that has one. */
  style?: unknown;
  /** More props for the WebView, such as `onLoadEnd`. `source`, `onMessage` and `ref` are the view's own. */
  webViewProps?: Record<string, unknown>;
}

/** What the view needs of a WebView instance. */
interface WebViewLike {
  injectJavaScript(script: string): void;
}

/** The script that hands one batch to the page. */
export const injection = (json: string): string =>
  `window.__nxaiTick&&window.__nxaiTick.receive(${JSON.stringify(json)});true;`;

/**
 * Makes the view component around a WebView component (react-native-webview's `WebView`,
 * or one that behaves the same) and the HTML of the chart page.
 */
export function createNxaiChartView(
  WebView: ComponentType<any>,
  html: string,
): ForwardRefExoticComponent<NxaiChartViewProps & RefAttributes<RemoteChart | null>> {
  return forwardRef<RemoteChart | null, NxaiChartViewProps>(function NxaiChartView(props, forwarded) {
    const { style, webViewProps, ...rest } = props;
    const chartProps = rest as ChartProps<RemoteChart>;
    const web = useRef<WebViewLike | null>(null);
    const latest = useRef(chartProps);
    const state = useRef<SyncState<RemoteChart> | null>(null);
    const [chart, setChart] = useState<RemoteChart | null>(null);

    /** A remote chart for one load of the page, with the props applied (sent once the page says hello). */
    const start = useCallback((): RemoteChart => {
      const props = latest.current;
      const remote: RemoteChart = new RemoteChart({
        send: (json) => web.current?.injectJavaScript(injection(json)),
        onReload: () => {
          // The page was loaded again (the WebView's process was restarted, say): its chart
          // is gone. Start over with a new one, which waits for the hello that comes now.
          stop();
          const next = start();
          next.receive(helloBatch);
        },
        onError: (error) => (latest.current.onError ? latest.current.onError(error) : console.error(error)),
      });
      remote.create(createOptions(props));
      const current = createSync(remote, props);
      sync(current, props);
      state.current = current;
      setChart(remote);
      return remote;
    }, []);

    /**
     * Lets go of the chart: stops its feed subscriptions here and sends nothing. The page went
     * away (a reload), or goes away with the WebView (an unmount, when its ref is already gone).
     */
    const stop = useCallback((): void => {
      const current = state.current;
      if (!current) return;
      disposeSync(current);
      current.chart.abandon();
      state.current = null;
    }, []);

    useEffect(() => {
      latest.current = chartProps;
      if (state.current) sync(state.current, chartProps);
    });

    useEffect(() => {
      start();
      return () => {
        stop();
        setChart(null);
      };
    }, []);

    useImperativeHandle(forwarded, () => chart as RemoteChart, [chart]);

    const onMessage = useCallback((event: { nativeEvent: { data: string } }) => {
      state.current?.chart.receive(event.nativeEvent.data);
    }, []);

    return createElement(WebView, {
      originWhitelist: ['*'],
      javaScriptEnabled: true,
      scrollEnabled: false,
      bounces: false,
      overScrollMode: 'never',
      ...webViewProps,
      ref: web,
      style,
      source: { html, baseUrl: '' },
      onMessage,
    });
  });
}

/** A hello as the page sends it: replayed to a new remote chart after a reload. */
const helloBatch = JSON.stringify({ nxt: PROTOCOL_VERSION, m: [{ t: 'hello', version: PROTOCOL_VERSION }] });
