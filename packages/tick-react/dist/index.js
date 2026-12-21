import { createElement, forwardRef, useCallback, useEffect, useImperativeHandle, useRef, useState, } from 'react';
import { createChart } from '@nxai/tick';
import { createOptions, createSync, disposeSync, sync } from './sync.js';
export function useNxaiChart(props = {}) {
    const [element, setElement] = useState(null);
    const [chart, setChart] = useState(null);
    const latest = useRef(props);
    const state = useRef(null);
    useEffect(() => {
        latest.current = props;
        if (state.current)
            sync(state.current, props);
    });
    useEffect(() => {
        if (!element)
            return;
        const props = latest.current;
        let made;
        try {
            made = createChart(element, createOptions(props));
        }
        catch (error) {
            const err = error instanceof Error ? error : new Error(String(error));
            if (props.onError)
                props.onError(err);
            else
                console.error(err);
            return;
        }
        const current = createSync(made, props);
        sync(current, props);
        state.current = current;
        setChart(made);
        return () => {
            disposeSync(current);
            made.destroy();
            if (state.current === current)
                state.current = null;
            setChart((shown) => (shown === made ? null : shown));
        };
    }, [element]);
    const ref = useCallback((next) => setElement(next), []);
    return { ref, chart };
}
export const NxaiChart = forwardRef(function NxaiChart(props, forwarded) {
    const { className, style, ...rest } = props;
    const { ref, chart } = useNxaiChart(rest);
    useImperativeHandle(forwarded, () => chart, [chart]);
    return createElement('div', { ref, className, style });
});
