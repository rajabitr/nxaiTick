//! Property tests over random sequences of bars and orders.
//!
//! A small xorshift generator makes the sequences, so every case is reproducible from its
//! seed. For each of many seeds the test draws a fill policy, costs, leverage, a random
//! walk of bars and random orders and cancels, and after every bar checks:
//!
//! 1. balance = initial balance + realized results − fees, exactly;
//! 2. free margin at the close is not negative, unless the bar liquidated the position or
//!    an earlier liquidation through a gap left the flat account below zero;
//! 3. the position equals the signed sum of all fills;
//! 4. closed trades plus the open trade add up to realized results minus fees.

use nxt_sim::{
    Broker, Costs, FillPolicy, Fixed, Instrument, OrderId, OrderRequest, Side, SimBar, SimConfig,
    Slippage, PRESET_NAMES,
};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

fn units(n: i64) -> Fixed {
    Fixed::from_units(n)
}

fn random_config(rng: &mut Rng) -> SimConfig {
    let name = PRESET_NAMES[rng.below(PRESET_NAMES.len() as u64) as usize];
    let mut cfg = SimConfig::new(Fixed::from_int(500 + rng.below(5_000) as i64).unwrap());
    cfg.policy = FillPolicy::preset(name).unwrap();
    let leverage = [1, 2, 5, 10, 25, 100][rng.below(6) as usize];
    cfg.leverage = Fixed::from_int(leverage).unwrap();
    // Maintenance between 0 and half the initial rate.
    let initial_rate = Fixed::ONE.units() / leverage;
    cfg.maintenance_rate = units(rng.below((initial_rate / 2) as u64 + 1) as i64);
    cfg.instrument = Instrument {
        tick_size: [Fixed::ZERO, units(1_000_000), units(1)][rng.below(3) as usize],
        qty_step: [Fixed::ZERO, units(100_000)][rng.below(2) as usize],
    };
    let slippage = match rng.below(3) {
        0 => Slippage::None,
        1 if cfg.instrument.tick_size.is_positive() => Slippage::Ticks(rng.below(4) as u32),
        1 => Slippage::None,
        _ => Slippage::Atr {
            mult: units(rng.below(20_000_000) as i64),
            length: 1 + rng.below(20) as u32,
        },
    };
    cfg.costs = Costs {
        maker_fee_rate: units(rng.below(50_000) as i64),
        taker_fee_rate: units(rng.below(100_000) as i64),
        fixed_fee: units(rng.below(1_000_000) as i64),
        spread: units(rng.below(20_000_000) as i64),
        slippage,
    };
    cfg
}

/// A random walk around 100 with occasional gaps.
fn next_bar(rng: &mut Rng, t: i64, prev_close: i64) -> SimBar {
    let step = |rng: &mut Rng, size: i64| rng.below(2 * size as u64 + 1) as i64 - size;
    let gap = if rng.chance(10) { 5 } else { 1 };
    let open = (prev_close + step(rng, 50_000_000 * gap)).max(1_000_000_000);
    let close = (open + step(rng, 200_000_000)).max(1_000_000_000);
    let high = open.max(close) + rng.below(150_000_000) as i64;
    let low = (open.min(close) - rng.below(150_000_000) as i64).max(500_000_000);
    SimBar {
        time: t,
        open: units(open),
        high: units(high),
        low: units(low),
        close: units(close),
        volume: Fixed::ONE,
    }
}

fn random_order(rng: &mut Rng, close: i64) -> OrderRequest {
    let side = if rng.chance(50) {
        Side::Buy
    } else {
        Side::Sell
    };
    let qty = units(1 + rng.below(300 * Fixed::ONE.units() as u64) as i64);
    let off = |rng: &mut Rng| units(close + rng.below(1_000_000_000) as i64 - 500_000_000);
    let mut r = match rng.below(4) {
        0 => OrderRequest::market(side, qty),
        1 => OrderRequest::limit(side, qty, off(rng)),
        2 => OrderRequest::stop(side, qty, off(rng)),
        _ => OrderRequest::stop_limit(side, qty, off(rng), off(rng)),
    };
    if rng.chance(40) {
        r = r.with_stop_loss(off(rng));
    }
    if rng.chance(40) {
        r = r.with_take_profit(off(rng));
    }
    if rng.chance(15) {
        r = r.reduce_only();
    }
    if rng.chance(10) {
        r = r.with_oco(rng.below(3) as u32);
    }
    r
}

fn check(b: &Broker, close: Fixed, liquidated_now: bool, seed: u64) {
    let cfg = b.config();
    let expect = cfg
        .initial_balance
        .checked_add(b.realized())
        .and_then(|x| x.checked_sub(b.fees_paid()))
        .unwrap();
    assert_eq!(b.balance(), expect, "seed {seed}: ledger");
    let free = b.free_margin(close).unwrap();
    // A liquidation through a gap can leave a flat account below zero; nothing else can.
    let bankrupt = b.position().is_flat() && b.liquidations() > 0;
    assert!(
        !free.is_negative() || liquidated_now || bankrupt,
        "seed {seed}: free margin {free} without liquidation"
    );
    let mut q = Fixed::ZERO;
    for f in b.fills() {
        q = match f.side {
            Side::Buy => q.checked_add(f.qty).unwrap(),
            Side::Sell => q.checked_sub(f.qty).unwrap(),
        };
    }
    assert_eq!(b.position().qty, q, "seed {seed}: position");
    let mut sum = Fixed::ZERO;
    for t in b.trades().closed() {
        sum = sum.checked_add(t.net).unwrap();
    }
    if let Some(t) = b.trades().open() {
        sum = sum
            .checked_add(t.gross)
            .and_then(|x| x.checked_sub(t.fees))
            .unwrap();
    }
    let booked = b.realized().checked_sub(b.fees_paid()).unwrap();
    assert_eq!(sum, booked, "seed {seed}: trades");
}

#[test]
fn ledger_and_margin_hold_for_random_sequences() {
    let mut liquidations = 0;
    let mut fills = 0;
    for seed in 1..=400_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut b = Broker::new(random_config(&mut rng)).unwrap();
        let mut close = 10_000_000_000_i64;
        let mut ids: Vec<OrderId> = Vec::new();
        for t in 0..150 {
            for _ in 0..rng.below(3) {
                if let Ok(id) = b.place(random_order(&mut rng, close)) {
                    ids.push(id);
                }
            }
            if !ids.is_empty() && rng.chance(20) {
                let id = ids[rng.below(ids.len() as u64) as usize];
                b.cancel(id);
            }
            if rng.chance(5) {
                b.close_position().unwrap();
            }
            let bar = next_bar(&mut rng, t, close);
            close = bar.close.units();
            let before = b.liquidations();
            b.on_bar(&bar).unwrap();
            check(&b, bar.close, b.liquidations() > before, seed);
        }
        b.close_at_last_close().unwrap();
        check(&b, units(close), true, seed);
        assert!(b.position().is_flat());
        liquidations += b.liquidations();
        fills += b.fills().len();
    }
    // The sequences must exercise the interesting paths.
    println!("fills {fills}, liquidations {liquidations}");
    assert!(fills > 5_000, "fills {fills}");
    assert!(liquidations > 10, "liquidations {liquidations}");
}
