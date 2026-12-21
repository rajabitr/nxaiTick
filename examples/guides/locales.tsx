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
