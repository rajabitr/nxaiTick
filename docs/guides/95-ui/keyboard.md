# Use the keyboard

Every shortcut of the chrome and of the chart in one place, and how to install the chrome's shortcuts on your own page.

## Example

<!-- example: examples/guides/keyboard.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { Session, installShortcuts } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const c = 100 + 10 * Math.sin(i / 40);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open: c - 1, high: c + 2, low: c - 2, close: c + 1, volume: 1000 };
});
const chart = createChart(document.getElementById('chart')!);
chart.setData(bars, { interval: '1h' });
const session = new Session(chart);
// What mountTerminal does for you: Alt+T arms the trend line, Cmd/Ctrl+Z undoes, Delete removes the selection.
const stop = installShortcuts(document.getElementById('app')!, session, { document: true });
window.addEventListener('pagehide', stop);   // later, when the screen goes away
```

**This example is checked for API names only.** The checker confirms that `createChart` is an export of `@nxai/tick` and that `chart.setData` is a method of a chart; it does not look at the `@nxai/tick-ui` import. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart, and it installed and removed the listeners without error. The key handling is the code in `packages/tick-ui/src/keyboard.ts` as read for this guide; the package's own tests cover the same keys.

`mountTerminal` does this for you. Use `installShortcuts` when you build the page from a `Session` and the elements ([Add the drawing toolbar to your own page](toolbar.md)).

## Result

On the page, **Alt+T** arms the trend line, **Escape** goes back to the cursor, **Cmd+Z** (Ctrl+Z on Windows and Linux) undoes the last drawing change. `stop()` removes the listeners.

## The shortcuts

**Tools** (the chrome; keys are matched by the physical key, so Alt+T is the T key on any layout, and Alt must be the only modifier):

| Keys | Tool |
|---|---|
| Alt+T | Trend line |
| Alt+H | Horizontal line |
| Alt+J | Horizontal ray |
| Alt+V | Vertical line |
| Alt+C | Cross line |
| Alt+F | Fibonacci retracement |
| Alt+R | Rectangle |
| Alt+P | Pitchfork |
| Alt+N | Text |
| Alt+M | Measure |

The toolbar menus and the buttons' tooltips show these (`Trend line (Alt+T)`). On a Mac, Alt is Option.

**Editing** (the chrome, from anywhere in the terminal and, in a terminal, on the page when nothing has the focus):

| Keys | Does |
|---|---|
| Escape | Disarms the tool (back to the cursor). Does nothing when the cursor is already armed. |
| Delete or Backspace | Removes the selected drawing. Does nothing when nothing is selected. |
| Cmd/Ctrl+Z | Undo. |
| Cmd/Ctrl+Y, Cmd/Ctrl+Shift+Z | Redo. |

Keys typed in an `<input>`, `<textarea>`, `<select>` or a content-editable element are ignored, so typing a symbol never arms a tool. A key whose default was already prevented is ignored too.

**The chart's own keys**, while the chart has the focus (see [Edit, move and delete drawings](../40-drawings/edit-move-delete.md)): Delete and Backspace remove the selection; Escape cancels the drawing in progress, then disarms the tool, then clears the selection; Cmd/Ctrl+Z and Shift+Z undo and redo; Cmd/Ctrl+D clones the selected drawing.

**Moving around the chrome:**

| Where | Keys |
|---|---|
| Top bar | Left and right arrows move between the buttons (Home and End jump to the first and last); Enter or Space presses. |
| Symbol field | ArrowUp and ArrowDown choose a result, Enter takes it, Escape closes the list. |
| Menus | Arrows move, Enter chooses, Escape closes and returns the focus to the button. |
| Toolbar | Arrows move between buttons; ArrowRight (ArrowLeft on a right-to-left screen) opens the menu of a group. |
| Dialogs | Tab and Shift+Tab stay inside; Escape closes. |
| Replay bar | Space plays or pauses; arrows step (Shift: ten); Escape stops ([Add a replay bar](../60-replay/bar.md)). |

## Options

`installShortcuts(scope, session, options?)`:

| Argument | Meaning |
|---|---|
| `scope` | The element that listens for `keydown`. Keys pressed while a control inside has the focus reach it. |
| `session` | The session whose active chart is acted on. |
| `options.document` | `true`: also take keys pressed while **nothing** has the focus (the page body is the target). Default `false`. |

It returns a function that removes the listeners.

## Events

None. The effects show as the session's `change` and the chart's own events.

## Pitfalls

- **A scope that cannot take the focus.** `keydown` goes to the focused element. With `document` left out, a click on a plain `<div>` that is not focusable does not reach `scope`. Pass `{ document: true }` for a page of one screen, or give the container `tabindex="-1"` and focus it on a click.
- **Two terminals with `document: true`.** Both react to a key pressed with no focus. Use it for one.
- **Browser shortcuts.** The chrome calls `preventDefault` on the keys it uses. A browser or system that reserves a key (some Alt+letter combinations open menus) may still take it; I did not test the combinations in each browser.
- **Remapping.** The table is fixed. To change keys, do not call `installShortcuts`; write your own `keydown` handler and call `session.setTool(tool)` and `session.undo()`.
- **Backspace in a field.** Ignored in fields, so it cannot delete a drawing while you type. Outside fields, Backspace deletes the selection: confirm that your page has no other use for it.

## Related

- [Show the whole terminal in one call](terminal.md)
- [Add the drawing toolbar to your own page](toolbar.md)
- [Edit, move and delete drawings](../40-drawings/edit-move-delete.md)
- [Undo and redo](../40-drawings/undo-redo.md)
