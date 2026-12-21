// Draws a broker's orders and position on a chart and sends the user's edits back to it.
// The broker keeps the truth; the chart only shows it, so every change comes back through
// `subscribe` and is drawn from there.
export function connectBroker(chart, broker, { onError = console.error } = {}) {
  const trading = chart.trading;
  const chartId = new Map(), brokerId = new Map(); // broker ids can be any text; lines need 1, 2, 3, …
  const lineId = (id) => {
    if (!chartId.has(id)) {
      const line = chartId.size + 1;
      chartId.set(id, line);
      brokerId.set(line, id);
    }
    return chartId.get(id);
  };
  let state = { orders: [], position: null };
  let drawn = new Set();

  const draw = (next) => {
    state = next;
    const now = new Set(next.orders.map((order) => lineId(order.id)));
    for (const id of drawn) if (!now.has(id)) trading.removeOrder(id);
    for (const o of next.orders) {
      trading.setOrder({ id: lineId(o.id), side: o.side, kind: o.type, price: o.price, qty: o.qty, label: o.type, confirmDrag: true });
    }
    drawn = now;
    const p = next.position;
    if (p) trading.setPosition({ id: 1, side: p.side, price: p.entry, qty: p.qty, pnl: p.pnl, stop: p.stop, target: p.target });
    else trading.removePosition(1);
  };

  // A dropped order line stays where it was dropped until the broker has answered.
  const settle = (promise, id) => promise.then(
    () => trading.acceptDrag(id),
    (error) => { trading.rejectDrag(id); onError(error); },
  );
  const stops = [
    broker.subscribe(draw),
    chart.on('order:drag', ({ id, which, price, phase }) => {
      if (phase === 'done' && which === 'price') settle(broker.modifyOrder(brokerId.get(id), { price }), id);
    }),
    chart.on('order:cancel', ({ id }) => broker.cancelOrder(brokerId.get(id)).catch(onError)),
    chart.on('position:close', () => broker.closePosition().catch(onError)),
    chart.on('position:drag', ({ which, price, phase }) => {
      if (phase === 'done') broker.setProtection({ [which]: price }).catch((error) => { onError(error); draw(state); });
    }),
  ];
  return () => stops.forEach((stop) => stop());
}
