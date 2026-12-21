// The icons: 20 × 20 line drawings, drawn for this package. Each is an SVG path (stroked),
// optionally `|` and a path that is filled. `O(x,y)` is a small circle (an anchor), `O(x,y,r)`
// a circle of radius r.

const I: Record<string, string> = {
  // Cursors
  cursor: 'M10 3v14M3 10h14',
  dot: 'M10 3v4.5M10 12.5V17M3 10h4.5M12.5 10H17|O(10,10,1.6)',
  arrow_cursor: 'M6 3l9.5 8.2-4.6.6 2.6 5-1.9 1-2.6-5.1L6 15.6z',
  eraser: 'M8.2 16.5 3.5 11.8l8.3-8.3 4.7 4.7zM7.3 8l4.7 4.7M8.2 16.5H17',
  zoom: 'O(8.5,8.5,5.5)M12.6 12.6 17 17M6 8.5h5M8.5 6v5',
  // Lines
  trend_line: 'M5.2 14.8l9.6-9.6O(4,16)O(16,4)',
  ray: 'M5.2 14.8 18 2O(4,16)O(10.5,9.5)',
  extended: 'M2 18 18 2O(7,13)O(13,7)',
  horizontal_line: 'M2 10h6.4M11.6 10H18O(10,10)',
  horizontal_ray: 'M6.6 10H18O(5,10)',
  vertical_line: 'M10 2v6.4M10 11.6V18O(10,10)',
  cross_line: 'M10 2v6.4M10 11.6V18M2 10h6.4M11.6 10H18O(10,10)',
  info_line: 'M4.2 13.8 13.8 4.2O(3,15)O(15,3)M9 17h9M12 14h6',
  trend_angle: 'M4.2 15.8 16 6O(3,17)M4.6 17H17M11 17a7 7 0 0 0-1.4-4.6',
  arrow: 'M4 16 16 4M9.5 4H16v6.5',
  // Channels
  parallel_channel: 'M2 12.5 13 3M7 17 18 7.5',
  regression_trend: 'M2 11l16-5M2 7.5l16-5M2 14.5l16-5',
  flat_bottom: 'M2 12.5 16 3.5M2 16.5h16',
  disjoint_angle: 'M3 9 17 3M3 11l14 6',
  // Pitchforks
  pitchfork: 'M4.6 10H9M9 4v12M9 4h9M9 10h9M9 16h9O(3,10)',
  schiff_pitchfork: 'M4.5 12.4 9 10M9 4v12M9 4l9-1.5M9 10l9-1.5M9 16l9-1.5O(3,13)',
  schiff_pitchfork_modified: 'M4.4 15.2 9 10M9 4v12M9 4l9-2.5M9 10l9-2.5M9 16l9-2.5O(3,16)',
  inside_pitchfork: 'M4.6 10H9M9 6v8M9 6l9-3M9 10h9M9 14l9 3O(3,10)',
  pitchfan: 'M4.5 9.3 18 3M4.6 10H18M4.5 10.7 18 17O(3,10)',
  // Gann and Fibonacci
  fib_retracement: 'M2 3.5h16M2 7.8h16M2 12.2h16M2 16.5h16M4 16.5 16 3.5',
  fib_trend_ext: 'M2 16l4-9 4 6M12 4h6M12 8h6M12 12h6M12 16h6',
  fib_channel: 'M2 9 12 2M2 13 16 3.2M2 17 18 5.8M7 18 18 10.3',
  fib_timezone: 'M2.5 3v14M4.5 3v14M7 3v14M10.5 3v14M16 3v14',
  fib_trend_time: 'M2 17l4-9 3 4M10 3v15M13.5 3v15M18 3v15',
  fib_speed_resist_fan: 'M3 17 17 3M3 17l14-6M3 17l14-1.5M3 17 9 3M3 17h14M3 17V3',
  fib_speed_resist_arcs: 'M5 17a12 12 0 0 1 12-12M9 17a8 8 0 0 1 8-8M12.5 17a4.5 4.5 0 0 1 4.5-4.5M17 17 5 6',
  fib_circles: 'O(10,10,2.5)O(10,10,5)O(10,10,8)',
  fib_spiral: 'M10 10a1.5 1.5 0 0 1 1.5 1.5 3 3 0 0 1-3 3 4.5 4.5 0 0 1-4.5-4.5 6 6 0 0 1 6-6 7.5 7.5 0 0 1 7.5 7.5',
  fib_wedge: 'M3 10 17 3M3 10l14 7M10.5 6.3a8 8 0 0 1 0 7.4M14 4.6a12 12 0 0 1 0 10.8',
  gannbox: 'M3 3h14v14H3zM3 3l14 14M3 17 17 3M10 3v14M3 10h14',
  gannbox_square: 'M3 3h14v14H3zM3 17 17 3M3 17l14-7M3 17l7-14',
  gannbox_fixed: 'M3 3h14v14H3zM3 3l14 14M3 17 17 3M7.7 3v14M12.3 3v14',
  gannbox_fan: 'M3 17 17 3M3 17l14-4.5M3 17l14-9M3 17l9-14M3 17l4.5-14M3 17h14',
  // Patterns
  xabcd_pattern: 'M2 15 5.5 5l4 7.5 3.5-8.5 5 11M2 15l7.5-2.5M5.5 5 13 4',
  cypher_pattern: 'M2 13l4-9 4 11 3-8 5 7M6 4l7 3',
  abcd_pattern: 'M3 16 7.5 5l4.5 7 5-8.5O(3,16,1.2)O(7.5,5,1.2)O(12,12,1.2)O(17,3.5,1.2)',
  triangle_pattern: 'M2 16l4-12 4 10 4-7 4 4M2 16l12-9M6 4l8 3',
  '3divers_pattern': 'M1.5 17l3-6 2 3 3.5-7 2 3 3.5-7 3 3',
  head_and_shoulders: 'M1 15l3-6 2.5 3.5L10 3l3.5 9.5L16 9l3 6M2.5 13.5h15',
  // Elliott and cycles
  elliott_impulse_wave: 'M2 17l3-7 2.5 3L12 4l2 3.5L18 3',
  elliott_correction: 'M2 4l5 10 4-5 6 8',
  elliott_triangle_wave: 'M2 3l4 13 3-10 3 8 3-5 3 3',
  elliott_double_combo: 'M2 4l4 6 3-3 4 6 3-3 2 6',
  elliott_triple_combo: 'M1 3l3 5 2-2 3 5 2-2 3 5 2-2 3 4',
  cyclic_lines: 'M3 3v13M7.5 3v13M12 3v13M16.5 3v13M2 17h16',
  time_cycles: 'M2 15a4 4 0 0 1 8 0 4 4 0 0 1 8 0M2 17h16',
  sine_line: 'M2 10c1.5-6 3.5-6 5 0s3.5 6 5 0 3.5-6 5 0',
  // Shapes
  rectangle: 'M3 5h14v10H3z',
  rotated_rectangle: 'M3 11.5 11 3.5l6 6-8 8z',
  circle: 'O(10,10,7)',
  ellipse: 'M2 10a8 5 0 1 0 16 0 8 5 0 1 0-16 0',
  triangle: 'M10 3l7.5 14h-15z',
  polyline: 'M2 16l4-9 5 4 3-7 4 3',
  path: 'M2 16l4-9 5 4 4-8M12.5 3.2 15 3l.8 2.6',
  curve: 'M3 16C5 3 15 3 17 16',
  double_curve: 'M2 12c2-9 6-9 8 0s6 9 8 0',
  arc: 'M3 15a7 7 0 0 1 14 0',
  brush: 'M3 17c3 0 4-1.5 4.5-3.5l7.8-9.8 2 2-9.4 8.2C7.3 15 5.6 16.8 3 17z',
  highlighter: 'M4 17.5h12M6.2 13.6l7.2-9.3 3 2.4-7.2 9.3H6.2z',
  // Text and notes
  text: 'M4.5 4.5h11M10 4.5V16M7.5 16h5',
  anchored_text: 'M5 3.5h10M10 3.5v9|O(10,16,1.8)',
  note: 'M3.5 3.5h13v9l-4 4h-9zM12.5 16.5v-4h4M6.5 7h7M6.5 10h4',
  anchored_note: 'M4 3h12v9H4zM7 6h6M7 9h4M10 12v3|O(10,17,1.6)',
  signpost: 'M10 2v16M10 4h6l2 2.5L16 9h-6',
  callout: 'M3 3.5h14v9H9.5L5.5 16.5v-4H3z',
  balloon: 'M10 3c4.4 0 7 2.4 7 5.5S14.4 14 10 14l-4 3v-3.6C4 12.8 3 11 3 8.5 3 5.4 5.6 3 10 3z',
  price_label: 'M2.5 6h10l5 4-5 4h-10z',
  price_note: 'M2 10h3M5 5.5h9l4 4.5-4 4.5H5zM8 10h6',
  arrow_marker: 'M3.5 16.5l6.3-6.3-2-2H16v8.2l-2-2-6.3 6.3z',
  arrow_up: 'M10 3l6 7h-3.5v7h-5v-7H4z',
  arrow_down: 'M10 17l6-7h-3.5V3h-5v7H4z',
  arrow_left: 'M3 10l7-6v3.5h7v5h-7V16z',
  arrow_right: 'M17 10l-7-6v3.5H3v5h7V16z',
  flag: 'M5 18V3M5 4h10l-2.5 3.5L15 11H5',
  icon: 'O(10,10,7)M7 12c1.6 2 4.4 2 6 0M7.5 8h0M12.5 8h0',
  // Measure and forecast
  long_position: 'M3 9h14v8H3zM3 3h14v6M10 15V5M7 8l3-3 3 3',
  short_position: 'M3 3h14v8H3zM3 11h14v6M10 5v10M7 12l3 3 3-3',
  measure: 'M2 13 13 2l5 5L7 18zM5 10l2 2M8 7l2 2M11 4l2 2',
  price_range: 'M3 3h14M3 17h14M10 3.5v13M7 6.5l3-3 3 3M7 13.5l3 3 3-3',
  date_range: 'M3 3v14M17 3v14M3.5 10h13M6.5 7l-3 3 3 3M13.5 7l3 3-3 3',
  date_and_price_range: 'M3 3h14v14H3zM10 6v8M6 10h8',
  forecast: 'M2 15l4-5 4 3M10 13l7-8M13 5h4v4',
  projection: 'M3 16 8 5l9 7M8 5a11 11 0 0 1 9 7',
  bars_pattern: 'M5 4v12M3 7h2M5 13h2M10 6v10M8 8h2M10 12h2M15 3v12M13 6h2M15 11h2',
  ghost_feed: 'M3 6h3v6H3zM9 9h3v6H9zM15 5h3v6h-3zM4.5 4v2M4.5 12v2M10.5 7v2M10.5 15v2M16.5 3v2M16.5 11v2',
  fixed_range_volume_profile: 'M3 3v14M17 3v14M3 5.5h8M3 8.5h12M3 11.5h6M3 14.5h10',
  // The chrome
  star: 'M10 2.8l2.2 4.6 5 .7-3.6 3.5.9 5-4.5-2.4-4.5 2.4.9-5L2.8 8.1l5-.7z',
  starred: '|M10 2.8l2.2 4.6 5 .7-3.6 3.5.9 5-4.5-2.4-4.5 2.4.9-5L2.8 8.1l5-.7z',
  magnet: 'M5 3v7a5 5 0 0 0 10 0V3h-3v7a2 2 0 0 1-4 0V3zM5 6.5h3M12 6.5h3',
  lock: 'M5 9h10v8H5zM7 9V6.5a3 3 0 0 1 6 0V9M10 12v2',
  unlock: 'M5 9h10v8H5zM7 9V6.5a3 3 0 0 1 5.8-1M10 12v2',
  eye: 'M2 10s3-5.5 8-5.5 8 5.5 8 5.5-3 5.5-8 5.5S2 10 2 10zO(10,10,2.5)',
  eyeOff: 'M2 10s3-5.5 8-5.5 8 5.5 8 5.5-3 5.5-8 5.5S2 10 2 10zO(10,10,2.5)M3.5 3.5l13 13',
  trash: 'M4 6h12M8 6V4h4v2M5.8 6l1 11h6.4l1-11M8.7 9v5M11.3 9v5',
  undo: 'M7 4.5 3 8.5l4 4M3.5 8.5h8.5a4.5 4.5 0 0 1 0 9H9',
  redo: 'M13 4.5l4 4-4 4M16.5 8.5H8a4.5 4.5 0 0 0 0 9h3',
  gear: 'O(10,10,2.6)M8.6 2.5h2.8l.5 2.2 1.6.9 2.1-.7 1.4 2.4-1.6 1.5v1.8l1.6 1.5-1.4 2.4-2.1-.7-1.6.9-.5 2.3H8.6l-.5-2.3-1.6-.9-2.1.7-1.4-2.4 1.6-1.5V9.2L3 7.7l1.4-2.4 2.1.7 1.6-.9z',
  camera: 'M2.5 6h3.2L7.3 4h5.4l1.6 2h3.2v10.5h-15zO(10,11,3.2)',
  fullscreen: 'M3 7.5V3h4.5M12.5 3H17v4.5M17 12.5V17h-4.5M7.5 17H3v-4.5',
  fx: 'M9 3.5c-2.2-.4-3 .8-3.3 2.8L4.2 16.5M2.8 8h5.4M10.5 8.5l6 8M16.5 8.5l-6 8',
  search: 'O(8.5,8.5,5.5)M12.6 12.6 17 17',
  close: 'M5 5l10 10M15 5 5 15',
  chevron: 'M6.5 8 10 11.5 13.5 8',
  plus: 'M10 4v12M4 10h12',
  // A pencil with a loop: the tool stays armed after each drawing.
  keep: 'M3 15.5 3.6 13 11 5.6l1.9 1.9L5.5 14.9zM9.6 7l1.9 1.9M13.2 12.4a2.9 2.9 0 1 1-1.2 3.6M12 13.2l1.2-.8.8 1.2',
  clone: 'M7 7h10v10H7zM4 13.5V4h9.5',
  tree: 'M10 2.5l7.5 4-7.5 4-7.5-4zM2.5 10l7.5 4 7.5-4M2.5 13.5l7.5 4 7.5-4',
  check: 'M4 10.5l4 4 8-9',
  layout1: 'M3 3.5h14v13H3z',
  layout2h: 'M3 3.5h14v13H3zM10 3.5v13',
  layout2v: 'M3 3.5h14v13H3zM3 10h14',
  layout3: 'M3 3.5h14v13H3zM10 3.5v13M10 10h7',
  layout4: 'M3 3.5h14v13H3zM10 3.5v13M3 10h14',
  layout6: 'M3 3.5h14v13H3zM7.7 3.5v13M12.3 3.5v13M3 10h14',
  layout8: 'M3 3.5h14v13H3zM6.5 3.5v13M10 3.5v13M13.5 3.5v13M3 10h14',
  // Chart types
  candles: 'M6 3v14M14 2.5v15|M4 6h4v8H4zM12 6h4v6h-4z',
  'hollow-candles': 'M6 3v3M6 14v3M4 6h4v8H4zM14 2.5V6M14 12v5.5M12 6h4v6h-4z',
  bars: 'M6 3v14M3 6h3M6 14h3M14 2.5v15M11 5h3M14 12h3',
  line: 'M2 15l5-6 4 3 7-8',
  'step-line': 'M2 15h4V9h5v3h3V5h4',
  area: 'M2 13l5-6 4 3 7-7|M2 13l5-6 4 3 7-7v14H2z',
  baseline: 'M2 10.5h16M2 14l4-7 4 5 4-9 4 7',
  'high-low': 'M5 4v11M10 7v9M15 3v9M3.5 4h3M3.5 15h3M8.5 7h3M8.5 16h3M13.5 3h3M13.5 12h3',
  columns: '|M3 12h3v6H3zM8.5 8h3v10h-3zM14 4h3v14h-3z',
  'heikin-ashi': 'M6 2.5v15M14 2.5v15M12 7h4v7h-4z|M4 5h4v10H4z',
  renko: 'M14 9h4v4h-4z|M2 13h4v4H2zM6 9h4v4H6zM10 5h4v4h-4z',
  kagi: 'M3 16V8h4v6h4V4h4v9h3',
  'line-break': 'M12 7h3v6h-3z|M3 12h3v5H3zM6 7h3v5H6zM9 3h3v4H9z',
  'point-figure': 'M3 4l3 3m0-3L3 7M3 9l3 3m0-3-3 3M14 2l3 3m0-3-3 3M14 6.5l3 3m0-3-3 3O(10,10,1.6)O(10,14,1.6)',
};

const circles = (d: string): string =>
  d.replace(/O\(([\d.]+),([\d.]+)(?:,([\d.]+))?\)/g, (_, x, y, r = '1.6') => {
    const R = +r;
    return `M${+x - R} ${y}a${R} ${R} 0 1 0 ${2 * R} 0a${R} ${R} 0 1 0 ${-2 * R} 0`;
  });

/** The names of every icon. */
export const ICONS = Object.keys(I);

const NS = 'http://www.w3.org/2000/svg';

/** Icon `name` as an inline SVG element, hidden from assistive technology. Unknown names give an empty icon. */
export function icon(name: string, size = 20): SVGSVGElement {
  const [stroke, fill] = (I[name] ?? '').split('|');
  const svg = document.createElementNS(NS, 'svg');
  for (const [key, value] of [['width', size], ['height', size], ['viewBox', '0 0 20 20'], ['aria-hidden', 'true'], ['focusable', 'false']])
    svg.setAttribute(key as string, String(value));
  const path = (d: string, attributes: Record<string, string>) => {
    const p = document.createElementNS(NS, 'path');
    p.setAttribute('d', circles(d));
    for (const key in attributes) p.setAttribute(key, attributes[key]);
    svg.appendChild(p);
  };
  if (stroke) path(stroke, { fill: 'none', stroke: 'currentColor', 'stroke-width': '1.4', 'stroke-linecap': 'round', 'stroke-linejoin': 'round' });
  if (fill) path(fill, { fill: 'currentColor', ...(name === 'area' ? { opacity: '.3' } : {}) });
  return svg as SVGSVGElement;
}
