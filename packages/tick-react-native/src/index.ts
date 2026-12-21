// @nxai/tick-react-native: the chart in a WebView.

import { WebView } from 'react-native-webview';
import { CHART_PAGE_HTML } from './page.js';
import { createNxaiChartView } from './view.js';

export { createNxaiChartView, injection, type NxaiChartViewProps } from './view.js';
export { RemoteChart, RemoteHandle, type RemoteChartOptions } from './remote.js';
export { PROTOCOL_VERSION } from './protocol.js';
export type { ChartProps, DrawingsJson, IndicatorSpec, TradingProps } from '@nxai/tick-react/sync';
export { CHART_PAGE_HTML };

/** The chart in a WebView. Its `ref` is the `RemoteChart`, whose methods send messages to the page. */
export const NxaiChartView = createNxaiChartView(WebView, CHART_PAGE_HTML);
