// React bindings of @nxai/tick: the <NxaiChart> component and the useNxaiChart hook.
// No JSX, so that the build needs no JSX transform and the output no `react/jsx-runtime`.

import {
  createElement,
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type CSSProperties,
  type ForwardRefExoticComponent,
  type RefAttributes,
} from 'react';
import { createChart, type Chart } from '@nxai/tick';
import { createOptions, createSync, disposeSync, sync, type ChartProps, type SyncState } from './sync.js';

export type {
  ChartEventProps,
  ChartProps,
  CreateOptions,
  DrawingsJson,
  IndicatorSpec,
  TradingProps,
  TypeProp,
} from './sync.js';

/** The props of `useNxaiChart`: those of `<NxaiChart>` without the element's. */
export type NxaiChartOptions = ChartProps<Chart>;

export interface NxaiChartProps extends NxaiChartOptions {
  /** The class of the container `<div>`. The chart fills it: give it a height. */
  className?: string;
  /** The style of the container `<div>`. The chart fills it: give it a height. */
  style?: CSSProperties;
}

export interface UseNxaiChart {
  /** Put this on the element the chart fills: `<div ref={ref} style={{ height: 400 }} />`. */
  ref: (element: HTMLElement | null) => void;
  /** The chart, from the effect that made it until it is destroyed; null on the server and before. */
  chart: Chart | null;
}

/**
 * Creates a chart in the element given to `ref`, once per mount, and applies `props` to it
 * on every render with the fewest calls. The chart is destroyed when the component unmounts
 * or the element changes. Nothing is created on the server.
 */
export function useNxaiChart(props: NxaiChartOptions = {}): UseNxaiChart {
  const [element, setElement] = useState<HTMLElement | null>(null);
  const [chart, setChart] = useState<Chart | null>(null);
  const latest = useRef(props);
  const state = useRef<SyncState<Chart> | null>(null);

  // First, so that the effect below sees the props of this render.
  useEffect(() => {
    latest.current = props;
    if (state.current) sync(state.current, props);
  });

  useEffect(() => {
    if (!element) return;
    const props = latest.current;
    let made: Chart;
    try {
      made = createChart(element, createOptions(props));
    } catch (error) {
      const err = error instanceof Error ? error : new Error(String(error));
      if (props.onError) props.onError(err);
      else console.error(err);
      return;
    }
    const current = createSync(made, props);
    sync(current, props);
    state.current = current;
    setChart(made);
    return () => {
      disposeSync(current);
      made.destroy();
      if (state.current === current) state.current = null;
      setChart((shown) => (shown === made ? null : shown));
    };
  }, [element]);

  const ref = useCallback((next: HTMLElement | null) => setElement(next), []);
  return { ref, chart };
}

/**
 * A chart. Its `ref` is the chart of `@nxai/tick` (null before the effect that creates it,
 * and on the server), for everything the props do not cover.
 */
export const NxaiChart: ForwardRefExoticComponent<NxaiChartProps & RefAttributes<Chart | null>> = forwardRef<
  Chart | null,
  NxaiChartProps
>(function NxaiChart(props, forwarded) {
  const { className, style, ...rest } = props;
  const { ref, chart } = useNxaiChart(rest);
  useImperativeHandle(forwarded, () => chart as Chart, [chart]);
  return createElement('div', { ref, className, style });
});
