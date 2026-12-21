// A quick backtest of an EMA cross on the bars of the chart, with the simulator of
// @nxai/tick/sim. The strategy is written here, in JavaScript: the simulator calls it on
// every bar and fills its market orders at the next bar's open.
import { createSim } from '@nxai/tick/sim';

/** An exponential moving average of `n`, seeded with the simple average of the first `n` values, as the chart's EMA. */
function ema(n) {
  const k = 2 / (n + 1);
  let count = 0;
  let sum = 0;
  let value = NaN;
  return (x) => {
    count++;
    if (count < n) sum += x;
    else if (count === n) value = (sum + x) / n;
    else value = x * k + value * (1 - k);
    return value;
  };
}

/** Long when the fast EMA crosses above the slow one, short when it crosses below; always in the market after the first cross. */
export function emaCross(ctx) {
  const s = ctx.state;
  s.fast ??= ema(Number(ctx.params.fast));
  s.slow ??= ema(Number(ctx.params.slow));
  const fast = s.fast(ctx.close);
  const slow = s.slow(ctx.close);
  const prev = s.prev;
  s.prev = [fast, slow];
  if (!prev || [fast, slow, ...prev].some(Number.isNaN)) return [];
  const qty = (Number(ctx.params.qty) + Math.abs(ctx.position.qty)).toFixed(8);
  if (prev[0] <= prev[1] && fast > slow && ctx.position.qty <= 0) return [{ action: 'place', side: 'buy', qty }];
  if (prev[0] >= prev[1] && fast < slow && ctx.position.qty >= 0) return [{ action: 'place', side: 'sell', qty }];
  return [];
}

let sim;
/** Runs the backtest over `bars`; resolves with the report and the parameters. */
export async function runBacktest(bars, params = { fast: 20, slow: 50, qty: 1 }) {
  sim ??= createSim({ workers: 0 });
  const report = await sim.backtest({
    strategy: emaCross,
    name: 'ema_cross',
    params,
    bars,
    config: { balance: 100000, takerFee: 0.0004, makerFee: 0.0002, currency: 'USDT', closeAtEnd: true },
  });
  return { report, params };
}
