// @nxai/tick-ui: chart chrome as web components, with no framework. Importing this entry
// defines <nxt-toolbar> and <nxt-top-bar>; the dialogs, the drawing properties, the object
// tree and the Persian catalog load when first used.

import type { IndicatorEntry, Session } from './session.js';
import type { NxtDialog } from './dialog.js';

export { NxtToolbar, toolLabel } from './toolbar.js';
export { NxtTopBar, CHART_TYPES, DEFAULT_INTERVALS, LAYOUTS, intervalLabel, parseIntervalName, type SymbolResult } from './top-bar.js';
export {
  Session,
  indicatorTitle,
  type ChangeKind,
  type ChartState,
  type CustomIndicator,
  type IndicatorEntry,
  type Linker,
  type Placement,
  type SessionEvents,
  type SessionOptions,
  type UiSettings,
} from './session.js';
export { mountLayout, GRIDS, type Layout, type LayoutName, type LayoutOptions, type LinkOptions } from './layout.js';
export { mountTerminal, type Terminal, type TerminalOptions } from './terminal.js';
export { installShortcuts } from './keyboard.js';
export { digits, en, getLocale, isRtl, nativeDigits, onLocaleChange, registerLocale, setLocale, t, type Messages } from './i18n.js';
export { composeScreenshot, download, type ComposeOptions, type ShotCell } from './screenshot.js';
export { TOOL_GROUPS, TOOL_KEYS, groupOf, keyOfTool, type ToolGroup } from './tools.js';
export { ICONS, icon } from './icons.js';

/** Opens the indicator dialog (loaded on first use); with `entry`, at its settings. */
export const openIndicatorDialog = (session: Session, entry?: IndicatorEntry): Promise<NxtDialog> =>
  import('./indicator-dialog.js').then((m) => m.openIndicatorDialog(session, entry));

/** Opens the settings dialog (loaded on first use). */
export const openSettingsDialog = (session: Session): Promise<NxtDialog> => import('./settings-dialog.js').then((m) => m.openSettingsDialog(session));
