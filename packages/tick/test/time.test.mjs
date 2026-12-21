import test from 'node:test';
import assert from 'node:assert/strict';

import { chooseBase, divides, interval, intervalMs, intervalName, parseInterval } from '../dist/interval.js';
import { offsetAt, resolveTimeZone, zoneTable } from '../dist/timezone.js';

// ---- Intervals ----

test('interval names parse to a unit and a count, and back', () => {
  const cases = [
    ['1s', 1, 1],
    ['15m', 2, 15],
    ['4h', 3, 4],
    ['1d', 4, 1],
    ['1D', 4, 1],
    ['1w', 5, 1],
    ['1W', 5, 1],
    ['3M', 6, 3],
    ['86400s', 1, 86_400],
    ['1440m', 2, 1440],
    ['24h', 3, 24],
  ];
  for (const [name, unit, count] of cases) {
    assert.deepEqual(parseInterval(name), { unit, count }, name);
    assert.deepEqual(parseInterval(intervalName({ unit, count })), { unit, count });
  }
  assert.equal(intervalName({ unit: 6, count: 1 }), '1M');
  assert.equal(intervalName({ unit: 4, count: 1 }), '1d');
});

test('a name that is not an interval, or more than a day of seconds, minutes or hours, is refused', () => {
  for (const name of ['', 'm', '0m', '01m', '1.5h', '1y', '25h', '1441m', '86401s', ' 1m', 15, null, undefined]) {
    assert.equal(parseInterval(name), undefined, String(name));
  }
  assert.throws(() => interval('1y'), { message: `nxaiTick: interval "1y" is not a count and a unit (s, m, h, d, w, M) such as '1s', '15m', '4h', '1d', '1w' or '1M'` });
});

test('nominal lengths', () => {
  assert.equal(intervalMs(interval('15m')), 900_000);
  assert.equal(intervalMs(interval('1w')), 604_800_000);
  assert.equal(intervalMs(interval('1M')), 30 * 86_400_000);
});

test('what can be built from what', () => {
  const yes = [
    ['1m', '15m'],
    ['15m', '1h'],
    ['1h', '4h'],
    ['1h', '1d'],
    ['1d', '1w'],
    ['4h', '1w'],
    ['1d', '1M'],
    ['1h', '1M'],
    ['1w', '2w'],
    ['1M', '3M'],
    ['1s', '1m'],
  ];
  const no = [
    ['7m', '1h'],
    ['1h', '15m'],
    ['1w', '1M'],
    ['1M', '1w'],
    ['2d', '1M'],
    ['5d', '1w'],
    ['2w', '3w'],
    ['7d', '1w'],
    ['7d', '1M'],
  ];
  for (const [base, target] of yes) assert.equal(divides(interval(base), interval(target)), true, `${base} → ${target}`);
  for (const [base, target] of no) assert.equal(divides(interval(base), interval(target)), false, `${base} → ${target}`);
});

test('the base is the shown interval when listed, else the largest listed divisor', () => {
  const listed = ['1m', '5m', '15m', '1h', '1d', 'junk'];
  assert.equal(intervalName(chooseBase(interval('15m'), listed)), '15m');
  assert.equal(intervalName(chooseBase(interval('30m'), listed)), '15m');
  assert.equal(intervalName(chooseBase(interval('4h'), listed)), '1h');
  assert.equal(intervalName(chooseBase(interval('1w'), listed)), '1d');
  assert.equal(intervalName(chooseBase(interval('1M'), listed)), '1d');
  assert.equal(intervalName(chooseBase(interval('7m'), listed)), '1m');
  assert.equal(chooseBase(interval('1s'), listed), undefined);
  assert.equal(chooseBase(interval('1m'), []), undefined);
});

// ---- Time zones ----

test('time-zone names are checked', () => {
  assert.equal(resolveTimeZone('UTC'), 'UTC');
  assert.equal(resolveTimeZone(undefined), 'UTC');
  assert.equal(resolveTimeZone('Europe/Berlin'), 'Europe/Berlin');
  assert.equal(resolveTimeZone('local'), new Intl.DateTimeFormat().resolvedOptions().timeZone);
  for (const name of ['Mars/Olympus', '', 5]) {
    assert.throws(() => resolveTimeZone(name), /^(Type|Range)Error: nxaiTick: time zone .* is not 'UTC', 'local' or an IANA name/);
  }
});

test('offsets come from Intl, in seconds', () => {
  assert.equal(offsetAt('Europe/Berlin', Date.UTC(2026, 0, 15)), 3600);
  assert.equal(offsetAt('Europe/Berlin', Date.UTC(2026, 6, 15)), 7200);
  assert.equal(offsetAt('America/New_York', Date.UTC(2026, 0, 15)), -18_000);
  assert.equal(offsetAt('Asia/Kolkata', Date.UTC(2026, 0, 15)), 19_800);
  assert.equal(offsetAt('Asia/Kathmandu', Date.UTC(2026, 0, 15)), 20_700);
});

test('the table holds the offset at its start and each change, found to the second', () => {
  const from = Date.UTC(2026, 0, 1);
  const to = Date.UTC(2027, 0, 1);
  assert.deepEqual(zoneTable('Europe/Berlin', from, to), [from, 3600, Date.UTC(2026, 2, 29, 1), 7200, Date.UTC(2026, 9, 25, 1), 3600]);
  assert.deepEqual(zoneTable('America/New_York', from, to), [from, -18_000, Date.UTC(2026, 2, 8, 7), -14_400, Date.UTC(2026, 10, 1, 6), -18_000]);
  // Southern hemisphere: summer time at the start of the year.
  const sydney = zoneTable('Australia/Sydney', from, to);
  assert.deepEqual(sydney.slice(0, 2), [from, 39_600]);
  assert.equal(sydney.length, 6);
  // A zone without changes, and UTC, which the core takes as an empty table.
  assert.deepEqual(zoneTable('Asia/Tokyo', from, to), [from, 32_400]);
  assert.deepEqual(zoneTable('UTC', from, to), []);
});

test('the table of a range shorter than a day, or inside one, still has its start', () => {
  const at = Date.UTC(2026, 2, 29, 0, 30);
  assert.deepEqual(zoneTable('Europe/Berlin', at, at + 3_600_000), [at, 3600, Date.UTC(2026, 2, 29, 1), 7200]);
  assert.deepEqual(zoneTable('Europe/Berlin', at, at), [at, 3600]);
});
