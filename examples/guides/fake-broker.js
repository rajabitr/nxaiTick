// A broker that lives in memory and has the calls a real one has. Each call answers after
// `latency` ms, and `modifyOrder` can refuse a price. No network, no keys.
export function fakeBroker(last, { latency = 20, band = 0.1 } = {}) {
  const orders = new Map([['A-1001', { id: 'A-1001', side: 'buy', type: 'limit', price: last - 3, qty: 0.5 }]]);
  let position = { side: 'long', entry: last - 6, qty: 1, stop: last - 10, target: last + 4 };
  const listeners = new Set();
  const snapshot = () => ({ orders: [...orders.values()].map((o) => ({ ...o })), position: position && { ...position, pnl: last - position.entry } });
  const publish = () => listeners.forEach((listener) => listener(snapshot()));
  const later = (work) => new Promise((resolve, reject) => setTimeout(() => { try { resolve(work()); publish(); } catch (error) { reject(error); } }, latency));
  return {
    subscribe(listener) { listeners.add(listener); listener(snapshot()); return () => listeners.delete(listener); },
    modifyOrder: (id, { price }) => later(() => {
      if (!orders.has(id)) throw new Error(`order ${id} is not open`);
      if (Math.abs(price - last) > last * band) throw new Error(`price ${price.toFixed(2)} is more than ${band * 100}% from the market`);
      orders.get(id).price = price;
    }),
    cancelOrder: (id) => later(() => { if (!orders.delete(id)) throw new Error(`order ${id} is not open`); }),
    closePosition: () => later(() => { position = null; }),
    setProtection: (changes) => later(() => { if (!position) throw new Error('no position'); Object.assign(position, changes); }),
  };
}
