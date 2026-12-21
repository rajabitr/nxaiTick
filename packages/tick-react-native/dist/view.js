import { createElement, forwardRef, useCallback, useEffect, useImperativeHandle, useRef, useState, } from 'react';
import { createOptions, createSync, disposeSync, sync } from '@nxai/tick-react/sync';
import { PROTOCOL_VERSION } from './protocol.js';
import { RemoteChart } from './remote.js';
export const injection = (json) => `window.__nxaiTick&&window.__nxaiTick.receive(${JSON.stringify(json)});true;`;
export function createNxaiChartView(WebView, html) {
    return forwardRef(function NxaiChartView(props, forwarded) {
        const { style, webViewProps, ...rest } = props;
        const chartProps = rest;
        const web = useRef(null);
        const latest = useRef(chartProps);
        const state = useRef(null);
        const [chart, setChart] = useState(null);
        const start = useCallback(() => {
            const props = latest.current;
            const remote = new RemoteChart({
                send: (json) => web.current?.injectJavaScript(injection(json)),
                onReload: () => {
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
        const stop = useCallback(() => {
            const current = state.current;
            if (!current)
                return;
            disposeSync(current);
            current.chart.abandon();
            state.current = null;
        }, []);
        useEffect(() => {
            latest.current = chartProps;
            if (state.current)
                sync(state.current, chartProps);
        });
        useEffect(() => {
            start();
            return () => {
                stop();
                setChart(null);
            };
        }, []);
        useImperativeHandle(forwarded, () => chart, [chart]);
        const onMessage = useCallback((event) => {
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
const helloBatch = JSON.stringify({ nxt: PROTOCOL_VERSION, m: [{ t: 'hello', version: PROTOCOL_VERSION }] });
