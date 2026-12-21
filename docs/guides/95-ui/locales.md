# Show the chrome in another language

Switch the top bar, toolbar, dialogs and menus between English and Persian, add your own language, and get right-to-left and Persian digits.

## Example

<!-- example: examples/guides/locales.tsx -->
```tsx
import { mountTerminal, registerLocale, setLocale, t } from '@nxai/tick-ui';

const bars = Array.from({ length: 500 }, (_, i) => {
  const open = 100 + 10 * Math.sin(i / 40), close = open + 3 * Math.sin(i * 1.7);
  return { time: Date.UTC(2026, 0, 1) + i * 3_600_000, open, high: Math.max(open, close) + 1, low: Math.min(open, close) - 1, close, volume: 1000 };
});

// A catalog is a flat object of message keys. Keys it lacks fall back to English.
registerLocale('de', { 'ui.undo': 'Rückgängig', 'ui.redo': 'Wiederholen', 'ui.settings': 'Einstellungen', 'ui.screenshot': 'Bildschirmfoto' });
const terminal = mountTerminal(document.getElementById('app')!, { data: bars, locale: 'de' });

console.log(t('ui.undo'));                              // Rückgängig
setLocale('fa', { digits: 'native' }).then(() => console.log(t('ui.undo'))); // Persian, right to left, Persian digits
terminal.setLocale('en');                               // every element of every terminal on the page follows
```

**This example is checked for API names only.** The checker does not look at the `@nxai/tick-ui` import. I ran the file in a scratch script (not part of the checker) against a stand-in DOM and a recording chart. It printed `Rückgängig`, then, after `setLocale('fa', …)`, the Persian word for undo, and `terminal.setLocale('en')` put the terminal back to `dir="ltr"`. I also ran the built-in Persian catalog against the English one: it has all 231 English keys (and more of its own), `dir="rtl"` was set on the terminal, the top bar and the toolbar, and the interval button read `۱ ساعت` with native digits.

## Result

The terminal opens in German where the catalog has a message (undo, redo, settings, screenshot) and in English for the others. After `setLocale('fa', { digits: 'native' })` all of it is Persian, laid out right to left, and numbers such as `1h`, `500` or a toast count use `۰۱۲۳۴۵۶۷۸۹`. `terminal.setLocale('en')` returns it.

## What a locale is

A locale is a name, a flat catalog of message keys, and two flags. `en` and `fa` come with the package; `fa` is loaded the first time you ask for it, so it adds nothing to a page that does not use it.

| Call | Does |
|---|---|
| `setLocale(name, { digits? })` | Switches **every** element on the page, in every terminal. Returns a promise that resolves when they show it. `digits: 'native'` writes the locale's digits, `'latin'` keeps 0–9; left out, the choice stays as it was (a locale without digits of its own goes back to 0–9). An unknown name rejects: `nxaiTick UI: no locale "xx"; registerLocale it first`. |
| `registerLocale(name, messages, { rtl?, digits? })` | Adds or replaces a catalog. `rtl: true` lays the chrome out right to left. `digits` is a string of ten characters, for 0 to 9. |
| `t(key, vars?)` | The message of the current locale, with `{name}` placeholders filled in. A key the catalog lacks falls back to English; one English lacks too gives the key's last part, capitalized. |
| `getLocale()`, `isRtl()`, `nativeDigits()` | The current name, direction and digit choice. |
| `onLocaleChange(fn)` | Calls `fn` after each switch; returns a function that stops it. |
| `digits(text)` | Writes the digits of a string in the current digits. For your own text in the chrome's style. |

`mountTerminal` takes `locale` and `digits` at the start, and `terminal.setLocale(name, options)` is the same as `setLocale`.

**Your own language.** Copy the keys you want to translate from the English catalog (`en`, exported by the package) and register the result. Keys left out show in English, so a catalog can start small. Keys of the kinds `ui.*` (buttons and dialogs), `tool.*` (tool names), `group.*`, `type.*`, `layout.*`, `param.*` and so on are in `packages/tick-ui/src/i18n.ts`. A message may contain `{name}`-style placeholders (`ui.added`: `{name} added`); keep them.

```ts
registerLocale('ar', { 'ui.undo': 'تراجع', 'ui.redo': 'إعادة' }, { rtl: true, digits: '٠١٢٣٤٥٦٧٨٩' });
await setLocale('ar', { digits: 'native' });
```

## Right to left

With `rtl`, the terminal, the top bar, the toolbar, menus and dialogs get `dir="rtl"`: the toolbar moves to the right, the top bar's order flips, a menu opens to the other side, and ArrowLeft opens a group of tools instead of ArrowRight ([Use the keyboard](keyboard.md)). **The charts keep `dir="ltr"`**: time runs left to right on a chart whatever the language, as in a financial terminal.

## Events

`onLocaleChange(fn)`, above. Nothing on the chart.

## Pitfalls

- **Expecting `fa` to make the chart Persian.** The locale changes the chrome. The Jalali calendar, the left price axis and the precision are options of the chart, and the chart's own numbers are always written with Latin digits ([Show Persian dates, a left price axis and a Persian right-to-left screen](../20-chart/calendar-and-rtl.md)). Set them yourself (`calendar: 'jalali'`, `priceAxis: 'left'`), or pass `persianChart: true` to `mountTerminal`, which sets both. The chart's digits stay Latin either way: the chart has no option for other digits in this release.
- **Switching before the page has the elements.** `setLocale` is global: call it when you like; elements made later start in the current locale.
- **A catalog that misses a key.** The message falls back to English with no warning. Compare your catalog with `en` in a test to see the gaps.
- **A custom `rtl` locale with Latin text.** The chrome is mirrored; the text is yours. Mixed text in a menu follows the browser's bidi rules.
- **Persian digits in input fields.** The interval field and the search box take what is typed. Digits written as `۱۵` are not an interval; type `15m`.
- **Tool names.** Names of drawing tools in the object tree and the toolbar come from the catalog (`tool.*` keys); a language that does not name a tool shows its English name.

## Related

- [Show Persian dates, a left price axis and a Persian right-to-left screen](../20-chart/calendar-and-rtl.md)
- [Show the whole terminal in one call](terminal.md)
- [Use the keyboard](keyboard.md)
- [Change the colors of the chrome](theming.md)
