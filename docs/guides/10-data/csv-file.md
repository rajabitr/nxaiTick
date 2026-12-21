# Load candles from a file

Turn the text of a CSV file into a feed: the chart pages through its history and treats it as a chart with no live data.

## Example

<!-- example: examples/guides/csv-file.html -->
```html
<div id="chart" style="height: 400px"></div>
<script type="module">
  import { createChart } from '../../packages/tick/dist/index.js';
  import { csv } from '../../packages/tick/dist/feeds/csv.js';
  const lines = Array.from({ length: 250 }, (_, i) => {
    const open = 100 + 10 * Math.sin(i / 20), close = open + 3 * Math.sin(i * 1.7);
    const date = new Date(Date.UTC(2025, 0, 1 + i)).toISOString().slice(0, 10);
    return [date, open, Math.max(open, close) + 1, Math.min(open, close) - 1, close, 1000 + i].map((v) => (typeof v === 'number' ? v.toFixed(2) : v)).join(',');
  });
  const text = ['date,open,high,low,close,volume', ...lines].join('\n');
  createChart(document.getElementById('chart'), { feed: csv(text, { symbol: 'DEMO' }), symbol: 'DEMO', interval: '1d' });
</script>
```

This page builds the CSV text in memory so that it runs anywhere. With a file on your server, read its text and pass that:

<!-- example: examples/guides/csv-file.tsx -->
```tsx
import { createChart } from '@nxai/tick';
import { csv } from '@nxai/tick/feeds/csv';

const text = await (await fetch('/data/btc-daily.csv')).text();
createChart(document.getElementById('chart')!, {
  feed: csv(text, { symbol: 'BTC' }),
  symbol: 'BTC',
  interval: '1d',
});
```

**That second example is checked for API names only. It is not run.** For a file the user picks, use `csv(await input.files[0].text())`.

## Result

250 daily candles with volume. Because a file has no live data, the word "Ended" shows at the top right.

## Options

`csv(source, options?)`. `source` is the CSV text, or rows already split into fields (an array of arrays).

| Option | Type | Default | Meaning |
|---|---|---|---|
| `symbol` | string | `'CSV'` | The symbol's name. The chart's `symbol` must be this name, or loading fails with `symbol X not found: this feed has only CSV`. |
| `description` | string | none | A description of the symbol. |
| `pricePrecision` | number | the chart chooses | Decimals of a price label, 0 to 12. |
| `interval` | string | guessed | The interval of the bars, such as `'1d'`. |
| `columns` | `{ time, open, high, low, close, volume? }` | from the header | Where each field is: a column number, or a header name. |
| `timeUnit` | `'auto'`, `'ms'`, `'s'` or `'iso'` | `'auto'` | How times are written. |
| `delimiter` | string | the first line's comma, semicolon or tab | The field separator. |

**The header.** If the first row has a `time` column (also named `date`, `datetime`, `timestamp` or `t`) and a `close` column, it is a header, and the other columns are found by name: `open`, `high`, `low`, `close` and `volume` (also `o`, `h`, `l`, `c`, `v`, `vol`), in any case. Without a header row, the columns are in the order time, open, high, low, close, volume. Name the columns with `columns` when yours are different.

**Times.** With `'auto'`, text that is not a number is read as a date (anything `Date.parse` takes: `2026-01-31`, `2026-01-31T14:30:00Z`), a number below 100,000,000,000 is seconds, and a larger one milliseconds. Dates without a zone are read in the browser's local time, except the date-only form `2026-01-31`, which JavaScript reads as UTC. Use `'ms'` or `'s'` to say it yourself when your numbers are near that limit.

**The interval.** Left out, it is guessed from the median gap between bars: a whole number of weeks, days, hours, minutes or seconds, or `'1M'` for gaps of 28 to 31 days. Anything else becomes `'1d'`. The chart can show any larger interval that this one divides ([Switch and resample timeframes](timeframes.md)).

**Quoting.** A field may be in double quotes, with `""` for a quote, and may hold the delimiter or a line break. Rows that are not a bar are skipped: a row with a value that is not a number, or too few fields. Two rows with the same time keep the last. Rows may be in any order; the feed sorts them.

**Several symbols.** One `csv` feed holds one symbol. For another file, make another feed and call `chart.setFeed(feed, { symbol })`.

## Events

`feedState` fires with `'ended'` once the history is shown. There is no gap to fill and nothing to reconnect.

## Pitfalls

- **Newest first.** That is fine: rows are sorted. A file in the wrong time unit is not: seconds mistaken for milliseconds (use `timeUnit`) put the chart in 1970.
- **A different `symbol` in the chart.** The feed knows only its own name.
- **Thousands separators and decimal commas.** `1,234.50` and `1234,5` are not numbers. Clean the file, or use `;` as the delimiter and a point for decimals.
- **Large files.** The whole file is parsed when you call `csv`. A few hundred thousand rows are fine; the chart then loads them 1,000 bars at a time.

## Related

- [Understand the four feed functions](feed-interface.md)
- [Show candles from an array](../00-start/static-data.md)
- [Switch and resample timeframes](timeframes.md)
