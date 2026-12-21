// The drawing tools of the core, grouped for the toolbar. The names are the ones
// `chart.drawings.setTool` takes; the test checks this list against the core's table.

export interface ToolGroup {
  id: string;
  tools: readonly string[];
}

const split = (text: string): string[] => text.split(' ');

/** The 91 tools in ten groups, in toolbar order. */
export const TOOL_GROUPS: readonly ToolGroup[] = [
  { id: 'cursors', tools: split('cursor dot arrow_cursor eraser zoom') },
  { id: 'lines', tools: split('trend_line ray extended horizontal_line horizontal_ray vertical_line cross_line info_line trend_angle arrow') },
  { id: 'channels', tools: split('parallel_channel regression_trend flat_bottom disjoint_angle') },
  { id: 'pitchforks', tools: split('pitchfork schiff_pitchfork schiff_pitchfork_modified inside_pitchfork pitchfan') },
  {
    id: 'gannfib',
    tools: split(
      'fib_retracement fib_trend_ext fib_channel fib_timezone fib_trend_time fib_speed_resist_fan fib_speed_resist_arcs ' +
        'fib_circles fib_spiral fib_wedge gannbox gannbox_square gannbox_fixed gannbox_fan',
    ),
  },
  { id: 'patterns', tools: split('xabcd_pattern cypher_pattern abcd_pattern triangle_pattern 3divers_pattern head_and_shoulders') },
  {
    id: 'elliott',
    tools: split('elliott_impulse_wave elliott_correction elliott_triangle_wave elliott_double_combo elliott_triple_combo cyclic_lines time_cycles sine_line'),
  },
  { id: 'shapes', tools: split('rectangle rotated_rectangle circle ellipse triangle polyline path curve double_curve arc brush highlighter') },
  {
    id: 'text',
    tools: split(
      'text anchored_text note anchored_note signpost callout balloon price_label price_note arrow_marker arrow_up arrow_down arrow_left arrow_right flag icon',
    ),
  },
  {
    id: 'measure',
    tools: split(
      'long_position short_position measure price_range date_range date_and_price_range forecast projection bars_pattern ghost_feed fixed_range_volume_profile',
    ),
  },
];

/** The group of each tool. */
export const groupOf = (tool: string): ToolGroup | undefined => TOOL_GROUPS.find((group) => group.tools.includes(tool));

/** Alt + the key (by `event.code`) arms the tool. */
export const TOOL_KEYS: Readonly<Record<string, string>> = {
  KeyT: 'trend_line',
  KeyH: 'horizontal_line',
  KeyJ: 'horizontal_ray',
  KeyV: 'vertical_line',
  KeyC: 'cross_line',
  KeyF: 'fib_retracement',
  KeyR: 'rectangle',
  KeyP: 'pitchfork',
  KeyN: 'text',
  KeyM: 'measure',
};

/** The shortcut of a tool, as written in its tooltip: `Alt+T`. */
export const keyOfTool = (tool: string): string | undefined => {
  const code = Object.keys(TOOL_KEYS).find((key) => TOOL_KEYS[key] === tool);
  return code && `Alt+${code.slice(3)}`;
};
