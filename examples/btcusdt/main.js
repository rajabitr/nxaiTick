// The BTCUSDT showcase: a terminal of @nxai/tick-ui on Binance data (or the recordings beside
// this page), the pattern detector's best channel, trend line, compression, Fibonacci swing
// and levels drawn on it, the reasons in a side panel, EMAs, volume and RSI, a replay, an EMA
// cross backtest, theme, language and a screenshot.
//
//   ?offline         the recordings in data/ instead of Binance (also the fallback)
//   ?interval=4h     15m, 1h (default), 4h or 1d
//   ?lang=fa         Persian, right to left, Jalali dates
//   ?theme=light     the light theme
//   ?sensitivity=0.6 the detector's sensitivity (default 0.75); ?window=200 the bars it reads
//   ?backtest        runs the EMA cross backtest after the first detection
import { binance } from '@nxai/tick/feeds/binance';
import { mountReplayBar } from '@nxai/tick/replay';
import { mountTerminal } from '@nxai/tick-ui';
import { INTERVALS, INTERVAL_MS, binanceReachable, recordedFeed, tap } from './data.js';
import { PALETTE, analyse, drawObject, eraseObject, markPivots, restyleObject, showObject } from './patterns.js';
import { entriesOf, labelOf, renderPanel } from './panel.js';
import { language, num, rtl, setLanguage, t, when } from './i18n.js';
import { runBacktest } from './backtest.js';

const query = new URLSearchParams(location.search);
const $ = (id) => document.getElementById(id);
const SYMBOL = 'BTCUSDT';
const frame = () => new Promise((resolve) => requestAnimationFrame(() => resolve()));
const clamp = (v, lo, hi, fallback) => (Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : fallback);

let theme = query.get('theme') === 'light' ? 'light' : 'dark';
setLanguage(query.get('lang') === 'fa' ? 'fa' : 'en');
const state = {
  interval: INTERVALS.includes(query.get('interval')) ? query.get('interval') : '1h',
  sensitivity: clamp(parseFloat(query.get('sensitivity')), 0, 1, 0.75),
  window: [200, 400, 1000].includes(+query.get('window')) ? +query.get('window') : 400,
  analysis: null,
  weak: new Map(), // kind → probe object drawn on request
  gone: new Set(), // ids of drawings the user removed
  logByPage: false,
  busy: false,
  source: 'offline',
  report: null,
  marks: [], // the arrows on the pivots of the object in focus
  marked: null,
};
window.page = state;

// ---- Chrome: direction, theme, words ----

function applyChrome() {
  document.documentElement.lang = language();
  document.documentElement.dir = rtl() ? 'rtl' : 'ltr';
  document.body.dataset.theme = theme;
  document.title = `nxaiTick · ${t('title')}`;
  $('title').textContent = t('title');
  $('detect').textContent = t('detect');
  $('replay').textContent = t('replay');
  $('backtest').textContent = t('backtest');
  $('theme').textContent = theme === 'dark' ? t('light') : t('dark');
  $('lang').textContent = t('language');
  $('shot').textContent = t('screenshot');
  $('why').textContent = t('why');
  $('windowLabel').textContent = t('window');
  $('sensitivityLabel').textContent = t('sensitivity');
  $('sensitivityValue').textContent = num(state.sensitivity, 2);
  for (const button of $('intervals').children) button.textContent = digitsOf(button.dataset.interval);
  showSource();
}
const digitsOf = (text) => (language() === 'fa' ? text.replace(/\d/g, (d) => '۰۱۲۳۴۵۶۷۸۹'[d]) : text);

function showSource(reason) {
  const badge = $('source');
  badge.className = `badge ${state.source}`;
  badge.textContent = state.source === 'live' ? t('live') : t('offline');
  if (reason !== undefined) state.fallbackReason = reason;
  $('notice').hidden = !state.fallbackReason;
  $('notice').textContent = state.fallbackReason ? t('fallback', { reason: state.fallbackReason }) : '';
}

for (const interval of INTERVALS) {
  const button = document.createElement('button');
  button.type = 'button';
  button.dataset.interval = interval;
  button.onclick = () => switchInterval(interval);
  $('intervals').append(button);
}
for (const n of [200, 400, 1000]) $('window').append(new Option(String(n), String(n), n === state.window, n === state.window));
$('sensitivity').value = String(state.sensitivity);
applyChrome();

// ---- Data: Binance, or the recordings ----

let feed;
if (query.has('offline')) feed = recordedFeed();
else {
  const reachable = await binanceReachable();
  if (reachable === true) {
    feed = binance();
    state.source = 'live';
  } else {
    feed = recordedFeed();
    showSource(reachable);
  }
}
showSource();
const tapped = tap(feed);

// ---- The terminal ----

const terminal = mountTerminal($('terminal'), {
  feed: tapped.feed,
  symbol: SYMBOL,
  interval: state.interval,
  theme,
  locale: language(),
  digits: language() === 'fa' ? 'native' : 'latin',
  intervals: INTERVALS,
  calendar: language() === 'fa' ? 'jalali' : 'gregorian',
});
const { session } = terminal;
const chart = terminal.charts[0];
window.terminal = terminal;
window.chart = chart;
if (language() === 'fa') session.settings.calendar = 'jalali';

chart.on('error', (error) => {
  console.error(error);
  session.toast(t('error', { message: error.message }));
});
chart.on('drawing:removed', ({ id }) => state.gone.add(id));
chart.on('feedState', (s) => {
  $('source').dataset.state = s;
});

// One chart on this page: the layout menu is not offered, and the interval and symbol go
// through the page so that the detector runs again.
terminal.topBar.addEventListener('nxt-action', (event) => {
  const { action, value } = event.detail;
  if (action === 'layout') event.preventDefault();
  if (action === 'interval') {
    event.preventDefault();
    void switchInterval(value);
  }
  if (action === 'symbol') {
    event.preventDefault();
    if (state.source !== 'live') session.toast(t('offline'));
    else void switchSymbol(value);
  }
});

// The replay bar, mounted before the data comes so that its Start sees the first visible range.
const replayBar = mountReplayBar($('replaybar'), chart, { speed: 5, formatTime: (time) => when(time) });
window.replayBar = replayBar;

// ---- Indicators: EMA 20, 50, 200 on the price, volume and RSI 14 in panes ----

const EMA_STYLE = {
  dark: [{ color: '#e2e8f0', width: 1 }, { color: '#94a3b8', width: 1.5 }, { color: '#64748b', width: 2 }],
  light: [{ color: '#1e293b', width: 1 }, { color: '#64748b', width: 1.5 }, { color: '#94a3b8', width: 2 }],
};
const emas = [20, 50, 200].map((length) => session.addIndicator('ema', { length }, 'overlay'));
const volume = session.addIndicator('volume', { ma_length: 20 }, 'new');
const rsi = session.addIndicator('rsi', { length: 14 }, 'new');
function styleIndicators() {
  emas.forEach((entry, n) => entry && session.updateIndicator(entry, { styles: { ema: EMA_STYLE[theme][n] } }));
}
styleIndicators();
if (volume?.ownPane !== undefined && rsi?.ownPane !== undefined) chart.setPaneWeights({ 0: 5, [volume.ownPane]: 1, [rsi.ownPane]: 1.4 });

// ---- Loading and detection ----

/** Resolves when the chart shows every bar the feed has given it for the current series. */
async function shown() {
  await tapped.loaded(chart.symbol() ?? SYMBOL, chart.interval());
  for (let i = 0; i < 120; i++) {
    const n = tapped.bars(chart.symbol() ?? SYMBOL, chart.interval()).length;
    const values = await chart.values({ from: n - 1, count: 2 });
    if (n > 0 && values[0]?.length === 1) return;
    await frame();
  }
}

async function switchInterval(interval) {
  if (!INTERVALS.includes(interval) || state.busy) return;
  state.interval = interval;
  markInterval();
  if (chart.replay.state?.mode && chart.replay.state.mode !== 'off') chart.replay.stop();
  clearObjects();
  tapped.forget(chart.symbol() ?? SYMBOL, interval);
  await session.setInterval(interval);
  await shown();
  await detect({ fitWindow: true });
}

async function switchSymbol(symbol) {
  clearObjects();
  tapped.forget(symbol.toUpperCase(), chart.interval());
  await session.setSymbol(symbol.toUpperCase());
  await shown();
  await detect({ fitWindow: true });
}

function markInterval() {
  for (const button of $('intervals').children) button.classList.toggle('on', button.dataset.interval === state.interval);
}

/** Every object the page drew, probes included. */
const allObjects = () => [...(state.analysis?.objects ?? []), ...state.weak.values()];

/** Removes the arrows on the pivots of the object in focus. */
function clearMarks() {
  for (const handle of state.marks) handle.remove();
  state.marks = [];
  state.marked = null;
}

function clearObjects() {
  clearMarks();
  for (const object of allObjects()) eraseObject(object, state.gone);
  state.weak.clear();
  state.analysis = null;
}

async function detect({ fitWindow = false } = {}) {
  if (state.busy) return;
  state.busy = true;
  $('detect').disabled = true;
  $('summary').textContent = t('running');
  try {
    clearObjects();
    const symbol = chart.symbol() ?? SYMBOL;
    const interval = chart.interval();
    const bars = tapped.bars(symbol, interval);
    const replaying = chart.replay.state && chart.replay.state.mode !== 'off';
    const analysis = await analyse(chart, bars, {
      window: state.window,
      sensitivity: state.sensitivity,
      to: replaying ? chart.replay.state.cursor : undefined,
      intervalMs: INTERVAL_MS[interval],
    });
    analysis.interval = interval;
    analysis.replaying = replaying;
    state.analysis = analysis;
    // The detector fitted in log price above a doubling: show the price in log so that its
    // straight lines are straight on the chart. The page puts it back when it set it.
    const scale = chart.scale('right', 0);
    if (analysis.log && !state.logByPage) {
      scale.setMode('log');
      state.logByPage = true;
    } else if (!analysis.log && state.logByPage) {
      scale.setMode('normal');
      state.logByPage = false;
    }
    for (const object of analysis.objects) drawObject(chart, object, theme, labelOf(object));
    if (fitWindow) {
      // The window the detector read, with room on the left for the Fibonacci labels and on
      // the right for the lines that go on past the last bar.
      const bar = INTERVAL_MS[interval];
      chart.setVisibleRange({ from: analysis.from - Math.round(analysis.count * 0.12) * bar, to: analysis.to + Math.round(analysis.count * 0.08) * bar });
    }
    window.analysis = analysis;
    render();
  } catch (error) {
    console.error(error);
    $('summary').textContent = t('error', { message: error.message });
  } finally {
    state.busy = false;
    $('detect').disabled = false;
  }
}

function render() {
  const a = state.analysis;
  if (!a) return;
  $('summary').textContent = t('summary', {
    count: num(a.count, 0),
    from: when(a.from),
    to: when(a.to),
    s: num(a.sensitivity, 2),
    n: num(a.found.length, 0),
    min: num(a.threshold, 2),
  });
  $('notes').replaceChildren(
    ...[a.log ? t('logNote', { ratio: num(a.ratio, 2) }) : null, a.replaying ? t('replayNote') : null]
      .filter(Boolean)
      .map((text) => Object.assign(document.createElement('p'), { textContent: text })),
  );
  const entries = entriesOf(a, digitsOf(a.interval));
  window.entries = entries;
  renderPanel($('entries'), a, entries, {
    color: (kind) => PALETTE[theme][kind],
    visible: (key) => objectOf(key)?.visible ?? false,
    toggle: (key) => {
      const object = objectOf(key);
      if (!object) return;
      showObject(object, !object.visible, state.gone);
      if (state.marked === key) clearMarks();
      render();
    },
    focus: (key) => {
      const object = objectOf(key);
      if (!object) return;
      if (!object.visible) showObject(object, true, state.gone);
      chart.setVisibleRange(object.focus);
      clearMarks();
      state.marks = markPivots(chart, object, theme);
      state.marked = key;
      render();
    },
    drawWeak: (kind) => {
      const probe = a.missing.find((m) => m.kind === kind)?.probe;
      if (!probe) return;
      if (state.weak.has(kind)) {
        if (state.marked === `${kind}-probe`) clearMarks();
        eraseObject(state.weak.get(kind), state.gone);
        state.weak.delete(kind);
      } else {
        drawObject(chart, probe, theme, `${labelOf(probe)} · s=1`);
        state.weak.set(kind, probe);
      }
      render();
    },
  });
}
const objectOf = (key) => state.analysis?.objects.find((o) => o.key === key) ?? [...state.weak.values()].find((o) => o.key === key);

// ---- Buttons ----

$('detect').onclick = () => detect();
$('window').onchange = () => {
  state.window = +$('window').value;
  void detect({ fitWindow: true });
};
$('sensitivity').oninput = () => {
  state.sensitivity = +$('sensitivity').value;
  $('sensitivityValue').textContent = num(state.sensitivity, 2);
};
$('sensitivity').onchange = () => detect();

$('replay').onclick = () => {
  const row = $('replayRow');
  row.hidden = !row.hidden;
  $('replay').classList.toggle('on', !row.hidden);
  if (row.hidden && chart.replay.state?.mode !== 'off') chart.replay.stop();
};
chart.on('replay', (s) => {
  // Leaving the replay: the patterns of all the bars again.
  if (s.mode === 'off' && state.analysis?.replaying) void detect();
});

async function backtest() {
  if (state.report) {
    chart.trading.clear({ trades: true });
    state.report = null;
    $('backtest').classList.remove('on');
    $('bt').hidden = true;
    return;
  }
  $('bt').hidden = false;
  $('btTitle').textContent = t('backtest');
  $('btBody').textContent = t('bt.running');
  $('panel').scrollTop = 0;
  try {
    const bars = tapped.bars(chart.symbol() ?? SYMBOL, chart.interval());
    const { report, params } = await runBacktest(bars);
    state.report = report;
    chart.trading.setTrades(report.trades);
    $('backtest').classList.add('on');
    showReport(report, params);
  } catch (error) {
    console.error(error);
    $('btBody').textContent = t('error', { message: error.message });
  }
}
$('backtest').onclick = backtest;
function showReport(report, params) {
  const m = report.metrics;
  const rows = [
    [t('bt.net'), `${num(+m.net_profit, 2)} USDT`, +m.net_profit],
    [t('bt.win'), `${num(+m.win_rate * (+m.win_rate <= 1 ? 100 : 1), 1)}%`, 0],
    [t('bt.dd'), `${num(+m.max_drawdown, 2)} (${num(+m.max_drawdown_pct, 2)}%)`, 0],
    [t('bt.trades'), num(+m.trades, 0), 0],
  ];
  const table = document.createElement('table');
  for (const [name, value, sign] of rows) {
    const tr = table.insertRow();
    tr.insertCell().textContent = name;
    const cell = tr.insertCell();
    cell.textContent = value;
    if (sign) cell.className = sign > 0 ? 'pos' : 'neg';
  }
  $('btTitle').textContent = t('bt.title', { fast: num(params.fast, 0), slow: num(params.slow, 0) });
  $('btBody').replaceChildren(table, Object.assign(document.createElement('p'), { className: 'mute', textContent: t('bt.note') }));
  state.lastParams = params;
}

$('theme').onclick = () => {
  theme = theme === 'dark' ? 'light' : 'dark';
  session.setTheme(theme);
  styleIndicators();
  for (const object of allObjects()) restyleObject(object, theme, labelOf(object), state.gone);
  if (state.marked) {
    const key = state.marked;
    clearMarks();
    state.marks = markPivots(chart, objectOf(key), theme);
    state.marked = key;
  }
  applyChrome();
  render();
};

$('lang').onclick = async () => {
  setLanguage(language() === 'fa' ? 'en' : 'fa');
  await terminal.setLocale(language(), { digits: language() === 'fa' ? 'native' : 'latin' });
  session.settings.calendar = language() === 'fa' ? 'jalali' : 'gregorian';
  session.applySettings(undefined, 'calendar');
  for (const object of allObjects()) restyleObject(object, theme, labelOf(object), state.gone);
  applyChrome();
  render();
  if (state.report) showReport(state.report, state.lastParams);
};

$('shot').onclick = () => terminal.topBar.action('screenshot');

// ---- First load ----

markInterval();
await shown();
await detect({ fitWindow: true });
if (query.has('backtest')) await backtest();
document.body.dataset.ready = 'true';
