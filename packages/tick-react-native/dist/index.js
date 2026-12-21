import { WebView } from 'react-native-webview';
import { CHART_PAGE_HTML } from './page.js';
import { createNxaiChartView } from './view.js';
export { createNxaiChartView, injection } from './view.js';
export { RemoteChart, RemoteHandle } from './remote.js';
export { PROTOCOL_VERSION } from './protocol.js';
export { CHART_PAGE_HTML };
export const NxaiChartView = createNxaiChartView(WebView, CHART_PAGE_HTML);
