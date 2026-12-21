//! The simulator a host drives: a paper broker fed live bars and ticks, and backtests over
//! a bar history, run a slice at a time.

use nxt_backtest::{to_json, BacktestError, RunConfig, Runner, Strategy, StrategyKind};
use nxt_sim::{
    Broker, CancelReason, Costs, FillPolicy, Fixed, Instrument, Liquidity, Order, OrderId,
    OrderRequest, OrderStatus, OrderType, Role, Side, SimBar, SimConfig, SimError, Slippage,
};

use crate::commands::{
    decode_commands, kind_number, Action, Actions, Command, Configure, OrderSpec, ALL_ORDERS,
};
use crate::events::{
    encode_account_update, encode_backtest_progress, encode_backtest_result, encode_call_order,
    encode_fill, encode_order_update, encode_position_update, encode_sim_rejected,
    encode_strategy_call_head, order_status, reject, result_status, AccountUpdate, CallHead,
    CallOrder, FillEvent, OrderUpdate, PositionUpdate, NO_ORDER,
};
use crate::json::{self, Value};
use crate::wire::{tag, Status};

/// A refusal: the SimRejected code and message.
type Refusal = (u32, String);

fn sim_refusal(e: SimError) -> Refusal {
    match e {
        SimError::Overflow => (reject::OVERFLOW, "a number does not fit in 64 bits".into()),
        SimError::BadConfig(why) => (reject::BAD_CONFIG, why.into()),
        SimError::BadOrder(why) => (reject::BAD_ORDER, why.into()),
        SimError::BadBar(why) => (reject::BAD_BAR, why.into()),
    }
}

fn backtest_refusal(e: BacktestError) -> Refusal {
    match e {
        BacktestError::Sim(e) => sim_refusal(e),
        other => (reject::BAD_PARAMS, other.to_string()),
    }
}

fn side_number(side: Side) -> u32 {
    match side {
        Side::Buy => 0,
        Side::Sell => 1,
    }
}

fn role_number(role: Role) -> u32 {
    match role {
        Role::Entry => 0,
        Role::StopLoss => 1,
        Role::TakeProfit => 2,
        Role::Liquidation => 3,
        Role::EndOfData => 4,
    }
}

/// `(price, trigger)` of an order as the wire carries them: a stop's trigger is its price.
fn prices(kind: OrderType) -> (i64, i64) {
    match kind {
        OrderType::Market => (0, 0),
        OrderType::Limit(p) | OrderType::Stop(p) => (p.units(), 0),
        OrderType::StopLimit { trigger, limit } => (limit.units(), trigger.units()),
    }
}

fn order_update(o: &Order, client_id: u32) -> OrderUpdate {
    let (status, cancel_reason) = match o.status {
        OrderStatus::Working => (order_status::WORKING, 0),
        OrderStatus::Filled => (order_status::FILLED, 0),
        OrderStatus::Cancelled(why) => (
            order_status::CANCELLED,
            match why {
                CancelReason::User => 1,
                CancelReason::Oco => 2,
                CancelReason::Flat => 3,
                CancelReason::Margin => 4,
            },
        ),
    };
    let r = &o.request;
    let (price, trigger) = prices(r.kind);
    OrderUpdate {
        order_id: o.id.0,
        client_id,
        status,
        cancel_reason,
        role: role_number(o.role),
        side: side_number(r.side),
        kind: kind_number(r.kind),
        qty: r.qty.units(),
        price,
        trigger,
        stop_loss: r.stop_loss.map_or(0, Fixed::units),
        take_profit: r.take_profit.map_or(0, Fixed::units),
        flags: u32::from(r.reduce_only) | (u32::from(o.triggered) << 1),
        tag: r.tag,
    }
}

fn client_id(ids: &[u32], id: OrderId) -> u32 {
    usize::try_from(id.0)
        .ok()
        .and_then(|k| ids.get(k))
        .copied()
        .unwrap_or(0)
}

fn set_client_id(ids: &mut Vec<u32>, id: OrderId, client_id: u32) {
    if let Ok(k) = usize::try_from(id.0) {
        if ids.len() <= k {
            ids.resize(k + 1, 0);
        }
        ids[k] = client_id;
    }
}

const NO_POSITION: &str = "there is no position to close";

/// Whether closing `qty` (0 for all) closes the whole of `position`.
fn closes_all(position: nxt_sim::Position, qty: i64) -> bool {
    qty == 0
        || position
            .qty
            .checked_abs()
            .is_none_or(|size| Fixed::from_units(qty) >= size)
}

/// The market order that reduces `position` by `qty`.
fn reduce(position: nxt_sim::Position, qty: i64) -> OrderRequest {
    let side = if position.qty.is_positive() {
        Side::Sell
    } else {
        Side::Buy
    };
    OrderRequest::market(side, Fixed::from_units(qty)).reduce_only()
}

/// Closes `qty` of the paper position, all of it for 0, with a market order.
fn close_paper(b: &mut Broker, qty: i64) -> Result<OrderId, Refusal> {
    let position = b.position();
    if position.is_flat() {
        return Err((reject::BAD_ORDER, NO_POSITION.into()));
    }
    if closes_all(position, qty) {
        b.close_position()
            .map_err(sim_refusal)?
            .ok_or_else(|| (reject::BAD_ORDER, NO_POSITION.into()))
    } else {
        b.place(reduce(position, qty)).map_err(sim_refusal)
    }
}

/// The paper broker and what the host has been told about it.
struct Paper {
    broker: Broker,
    client_ids: Vec<u32>,
    /// The last OrderUpdate sent for each order.
    sent: Vec<OrderUpdate>,
    /// Orders before this one are filled or cancelled and their last update was sent.
    first_open: usize,
    fills_sent: usize,
    position: Option<PositionUpdate>,
    account: Option<[i64; 7]>,
    /// Time of the last bar or tick.
    last_time: Option<i64>,
}

impl Paper {
    fn new(config: SimConfig) -> Result<Paper, SimError> {
        Ok(Paper {
            broker: Broker::new(config)?,
            client_ids: Vec::new(),
            sent: Vec::new(),
            first_open: 0,
            fills_sent: 0,
            position: None,
            account: None,
            last_time: None,
        })
    }

    fn mark(&self) -> Price {
        self.broker.last_bar().map_or(Fixed::ZERO, |b| b.close)
    }

    /// Sends what changed: new fills, then order updates, the position and the account.
    fn report(&mut self, out: &mut Vec<u8>, currency: &str) -> Result<(), SimError> {
        let b = &self.broker;
        for f in &b.fills()[self.fills_sent..] {
            encode_fill(
                out,
                &FillEvent {
                    order_id: f.order.map_or(NO_ORDER, |id| id.0),
                    time_ms: f.time,
                    side: side_number(f.side),
                    role: role_number(f.role),
                    liquidity: match f.liquidity {
                        Liquidity::Maker => 0,
                        Liquidity::Taker => 1,
                    },
                    tag: f.tag,
                    qty: f.qty.units(),
                    price: f.price.units(),
                    fee: f.fee.units(),
                    realized: f.realized.units(),
                },
            );
        }
        self.fills_sent = b.fills().len();
        let orders = b.orders();
        for (k, o) in orders.iter().enumerate().skip(self.first_open) {
            let update = order_update(o, client_id(&self.client_ids, o.id));
            if self.sent.get(k) != Some(&update) {
                encode_order_update(out, &update);
                if k < self.sent.len() {
                    self.sent[k] = update;
                } else {
                    self.sent.push(update);
                }
            }
        }
        while orders
            .get(self.first_open)
            .is_some_and(|o| o.status != OrderStatus::Working)
        {
            self.first_open += 1;
        }
        let mark = self.mark();
        let p = b.position();
        let exit = |role: Role| {
            b.working_orders()
                .find(|o| o.role == role)
                .map_or((NO_ORDER, 0), |o| (o.id.0, prices(o.request.kind).0))
        };
        let (stop_loss_order, stop_loss) = exit(Role::StopLoss);
        let (take_profit_order, take_profit) = exit(Role::TakeProfit);
        let position = PositionUpdate {
            qty: p.qty.units(),
            avg_price: if p.is_flat() {
                0
            } else {
                p.avg_price().map_or(0, Fixed::units)
            },
            unrealized: p.unrealized(mark)?.units(),
            mark: mark.units(),
            stop_loss_order,
            stop_loss,
            take_profit_order,
            take_profit,
        };
        if self.position != Some(position) {
            encode_position_update(out, &position);
            self.position = Some(position);
        }
        let account = [
            b.balance().units(),
            b.equity(mark)?.units(),
            b.realized().units(),
            b.fees_paid().units(),
            b.initial_margin()?.units(),
            b.free_margin(mark)?.units(),
            b.available(mark)?.units(),
        ];
        if self.account != Some(account) {
            let [balance, equity, realized, fees, initial_margin, free_margin, available] = account;
            encode_account_update(
                out,
                &AccountUpdate {
                    balance,
                    equity,
                    realized,
                    fees,
                    initial_margin,
                    free_margin,
                    available,
                    currency,
                },
            );
            self.account = Some(account);
        }
        Ok(())
    }
}

type Price = Fixed;

/// A strategy whose decisions come from the host, one StrategyReply per bar. In the report
/// it has the name and parameters the BacktestRun gave.
struct HostStrategy {
    name: String,
    params: Vec<(String, String)>,
}

impl Strategy for HostStrategy {
    fn name(&self) -> &str {
        &self.name
    }

    fn params(&self) -> Vec<(String, String)> {
        self.params.clone()
    }

    fn on_bar(&mut self, _ctx: &mut nxt_backtest::Context<'_>) -> Result<(), BacktestError> {
        Ok(())
    }
}

enum RunStrategy {
    Builtin(Box<dyn Strategy + Send>),
    Host(HostStrategy),
}

impl RunStrategy {
    fn as_dyn(&mut self) -> &mut dyn Strategy {
        match self {
            RunStrategy::Builtin(s) => s.as_mut(),
            RunStrategy::Host(h) => h,
        }
    }
}

/// A backtest in progress.
struct Run {
    request_id: u32,
    runner: Runner<Vec<SimBar>>,
    strategy: RunStrategy,
    /// The bar a StrategyCall waits on.
    waiting: Option<usize>,
    client_ids: Vec<u32>,
}

/// Builds the strategy a BacktestRun names.
fn build_strategy(name: &str, params: &str) -> Result<RunStrategy, Refusal> {
    let bad = |message: String| (reject::BAD_PARAMS, message);
    let value = if params.trim().is_empty() {
        Value::Object(Vec::new())
    } else {
        json::parse(params).map_err(bad)?
    };
    let Value::Object(members) = value else {
        return Err(bad("the parameters must be a JSON object".into()));
    };
    if name == "host" {
        let mut strategy = HostStrategy {
            name: String::new(),
            params: Vec::new(),
        };
        for (key, value) in members {
            match (key.as_str(), value) {
                ("name", Value::String(s)) if !s.is_empty() => strategy.name = s,
                ("params", Value::Object(list)) => {
                    for (k, v) in list {
                        let Value::String(v) = v else {
                            return Err(bad(format!("parameter {k} must be a string")));
                        };
                        strategy.params.push((k, v));
                    }
                }
                (key, _) => {
                    return Err(bad(format!(
                        "unexpected member {key:?}; a host strategy takes a name (a non-empty string) and params (an object of strings)"
                    )))
                }
            }
        }
        if strategy.name.is_empty() {
            return Err(bad("a host strategy needs a name".into()));
        }
        return Ok(RunStrategy::Host(strategy));
    }
    let kind = match StrategyKind::parse(name) {
        Ok(kind) if kind != StrategyKind::Signals => kind,
        _ => {
            return Err((
                reject::UNKNOWN_STRATEGY,
                format!(
                    "unknown strategy {name:?}; use sma-cross, rsi-reversion, donchian or host"
                ),
            ))
        }
    };
    let mut values: Vec<(String, f64)> = Vec::new();
    for (key, value) in members {
        if !kind.defaults().iter().any(|(n, _)| *n == key) {
            return Err(bad(kind.unknown_param(&key)));
        }
        let Value::Number(x) = value else {
            return Err(bad(format!("parameter {key} must be a number")));
        };
        values.push((key, x));
    }
    let value = |name: &str| -> f64 {
        values
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| *v)
            .or_else(|| {
                kind.defaults()
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| *v)
            })
            .unwrap_or(f64::NAN)
    };
    kind.build(&value, &[])
        .map(RunStrategy::Builtin)
        .map_err(bad)
}

fn sim_config(c: &Configure<'_>) -> Result<SimConfig, Refusal> {
    if c.position_mode == 1 {
        return Err((
            reject::NOT_SUPPORTED,
            "hedged positions are not supported; use netting (0)".into(),
        ));
    }
    let policy = if c.policy.is_empty() {
        FillPolicy::CONSERVATIVE
    } else {
        FillPolicy::preset(c.policy).ok_or_else(|| {
            (
                reject::BAD_CONFIG,
                format!("unknown fill policy {:?}", c.policy),
            )
        })?
    };
    let fx = Fixed::from_units;
    let slippage = match c.slippage_kind {
        1 => Slippage::Ticks(c.slippage_n),
        2 => Slippage::Atr {
            mult: fx(c.atr_mult),
            length: c.slippage_n,
        },
        _ => Slippage::None,
    };
    let config = SimConfig {
        initial_balance: fx(c.balance),
        leverage: fx(c.leverage),
        maintenance_rate: fx(c.maintenance_rate),
        policy,
        costs: Costs {
            maker_fee_rate: fx(c.maker_fee_rate),
            taker_fee_rate: fx(c.taker_fee_rate),
            fixed_fee: fx(c.fixed_fee),
            spread: fx(c.spread),
            slippage,
        },
        instrument: Instrument {
            tick_size: fx(c.tick_size),
            qty_step: fx(c.qty_step),
        },
    };
    config.validate().map_err(sim_refusal)?;
    Ok(config)
}

/// One simulator: a paper broker, a bar history, and at most one backtest in progress.
pub struct Engine {
    config: SimConfig,
    currency: String,
    paper: Paper,
    history: Vec<SimBar>,
    run: Option<Run>,
    /// Events since the last step.
    pending: Vec<u8>,
    /// Events of the last step: what the host reads.
    closed: Vec<u8>,
}

impl Default for Engine {
    fn default() -> Engine {
        Engine::new()
    }
}

impl Engine {
    /// A simulator with the settings of `SimConfig::new(10000)` and no bars.
    pub fn new() -> Engine {
        let config = SimConfig::new(Fixed::from_units(10_000 * 100_000_000));
        Engine {
            config,
            currency: String::new(),
            paper: Paper::new(config)
                .unwrap_or_else(|_| unreachable!("the default settings are valid")),
            history: Vec::new(),
            run: None,
            pending: Vec::new(),
            closed: Vec::new(),
        }
    }

    /// The paper broker.
    pub fn paper(&self) -> &Broker {
        &self.paper.broker
    }

    /// The bars backtests run on.
    pub fn history(&self) -> &[SimBar] {
        &self.history
    }

    /// Applies a command buffer. A buffer that fails to decode changes nothing; once it
    /// decodes, each command is applied in order, and a command the simulator refuses sends
    /// a SimRejected and does not stop the ones after it.
    pub fn submit(&mut self, buf: &[u8]) -> Status {
        let commands = match decode_commands(buf) {
            Ok(commands) => commands,
            Err(e) => return e.into(),
        };
        for command in commands {
            self.apply(command);
        }
        Status::Ok
    }

    /// Runs the backtest in progress for at most `max_bars` bars (0: until it ends or waits
    /// for a StrategyReply), then closes the events buffer: [`Engine::events_bytes`] is
    /// everything since the previous step.
    pub fn step(&mut self, max_bars: u32) -> Status {
        self.advance(max_bars);
        std::mem::swap(&mut self.pending, &mut self.closed);
        self.pending.clear();
        if u32::try_from(self.closed.len()).is_err() {
            return Status::TooLarge;
        }
        Status::Ok
    }

    /// The events closed by the last step.
    pub fn events_bytes(&self) -> &[u8] {
        &self.closed
    }

    fn refuse(&mut self, command: u16, reference: u32, (code, message): Refusal) {
        encode_sim_rejected(&mut self.pending, command, code, reference, &message);
    }

    fn report(&mut self, command: u16) {
        if let Err(e) = self.paper.report(&mut self.pending, &self.currency) {
            self.refuse(command, 0, sim_refusal(e));
        }
    }

    fn apply(&mut self, command: Command<'_>) {
        match command {
            Command::SimConfigure(c) => {
                let t = tag::CMD_SIM_CONFIGURE;
                let paper = sim_config(&c)
                    .and_then(|config| Ok((config, Paper::new(config).map_err(sim_refusal)?)));
                match paper {
                    Ok((config, paper)) => {
                        self.config = config;
                        self.currency = c.currency.to_string();
                        self.paper = paper;
                        self.report(t);
                    }
                    Err(refusal) => self.refuse(t, 0, refusal),
                }
            }
            Command::SimBars { trade: false, bars } => {
                self.history.clear();
                self.history.extend(bars.iter());
            }
            Command::SimBars { trade: true, bars } => {
                let t = tag::CMD_SIM_BARS;
                let last = self
                    .paper
                    .last_time
                    .max(self.history.last().map(|b| b.time));
                if let (Some(first), Some(last)) = (bars.get(0), last) {
                    if first.time <= last {
                        let message =
                            "a traded bar must be later than the last bar, tick and history bar";
                        return self.refuse(t, 0, (reject::BAD_BAR, message.into()));
                    }
                }
                for bar in bars.iter() {
                    if let Err(e) = self.paper.broker.on_bar(&bar) {
                        return self.refuse(t, 0, sim_refusal(e));
                    }
                    self.paper.last_time = Some(bar.time);
                    self.history.push(bar);
                    self.report(t);
                }
            }
            Command::SimTick {
                time_ms,
                price,
                size,
            } => {
                let t = tag::CMD_SIM_TICK;
                if self.paper.last_time.is_some_and(|last| time_ms <= last) {
                    let message = "a tick must be later than the last bar or tick";
                    return self.refuse(t, 0, (reject::BAD_BAR, message.into()));
                }
                let p = Fixed::from_units(price);
                let bar = SimBar {
                    time: time_ms,
                    open: p,
                    high: p,
                    low: p,
                    close: p,
                    volume: Fixed::from_units(size),
                };
                if let Err(e) = self.paper.broker.on_bar(&bar) {
                    return self.refuse(t, 0, sim_refusal(e));
                }
                self.paper.last_time = Some(time_ms);
                self.report(t);
            }
            Command::OrderPlace(spec) => self.place(spec),
            Command::OrderModify(m) => {
                let t = tag::CMD_ORDER_MODIFY;
                let id = OrderId(m.order_id);
                let reference = client_id(&self.paper.client_ids, id);
                let working = self
                    .paper
                    .broker
                    .order(id)
                    .is_some_and(|o| o.status == OrderStatus::Working);
                if !working {
                    let message = format!("order {} is not working", m.order_id);
                    return self.refuse(t, reference, (reject::UNKNOWN_ORDER, message));
                }
                if let Err(e) = self.paper.broker.modify(id, m.change()) {
                    return self.refuse(t, reference, sim_refusal(e));
                }
                self.report(t);
            }
            Command::OrderCancel { order_id } => {
                let t = tag::CMD_ORDER_CANCEL;
                if order_id == ALL_ORDERS {
                    self.paper.broker.cancel_all();
                } else if !self.paper.broker.cancel(OrderId(order_id)) {
                    let message = format!("order {order_id} is not working");
                    return self.refuse(t, 0, (reject::UNKNOWN_ORDER, message));
                }
                self.report(t);
            }
            Command::PositionClose { qty, client_id } => {
                let t = tag::CMD_POSITION_CLOSE;
                let result = close_paper(&mut self.paper.broker, qty);
                match result {
                    Ok(id) => {
                        set_client_id(&mut self.paper.client_ids, id, client_id);
                        self.report(t);
                    }
                    Err(refusal) => self.refuse(t, client_id, refusal),
                }
            }
            Command::BacktestRun {
                request_id,
                close_at_end,
                from_ms,
                to_ms,
                periods_per_year,
                strategy,
                params,
            } => self.start_run(
                request_id,
                close_at_end,
                from_ms,
                to_ms,
                periods_per_year,
                strategy,
                params,
            ),
            Command::StrategyReply {
                request_id,
                bar_index,
                actions,
            } => self.reply(request_id, bar_index, actions),
        }
    }

    fn place(&mut self, spec: OrderSpec) {
        let t = tag::CMD_ORDER_PLACE;
        match self.paper.broker.place(spec.request()) {
            Ok(id) => {
                set_client_id(&mut self.paper.client_ids, id, spec.client_id);
                self.report(t);
            }
            Err(e) => {
                let update = OrderUpdate {
                    order_id: NO_ORDER,
                    client_id: spec.client_id,
                    status: order_status::REJECTED,
                    cancel_reason: 0,
                    role: 0,
                    side: spec.side,
                    kind: spec.kind,
                    qty: spec.qty,
                    price: spec.price,
                    trigger: spec.trigger,
                    stop_loss: spec.stop_loss,
                    take_profit: spec.take_profit,
                    flags: spec.flags & crate::commands::spec_flag::REDUCE_ONLY,
                    tag: spec.tag,
                };
                encode_order_update(&mut self.pending, &update);
                self.refuse(t, spec.client_id, sim_refusal(e));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start_run(
        &mut self,
        request_id: u32,
        close_at_end: bool,
        from_ms: i64,
        to_ms: i64,
        periods_per_year: u64,
        strategy: &str,
        params: &str,
    ) {
        if let Some(old) = self.run.take() {
            encode_backtest_result(
                &mut self.pending,
                old.request_id,
                result_status::CANCELLED,
                "cancelled by a later BacktestRun",
            );
        }
        let mut strategy = match build_strategy(strategy, params) {
            Ok(strategy) => strategy,
            Err((code, message)) => {
                self.refuse(tag::CMD_BACKTEST_RUN, request_id, (code, message.clone()));
                return self.fail(request_id, &message);
            }
        };
        let start = self.history.partition_point(|b| b.time < from_ms);
        let end = self.history.partition_point(|b| b.time <= to_ms);
        let bars = self.history[start..end.max(start)].to_vec();
        let mut config = RunConfig::new(self.config);
        config.close_at_end = close_at_end;
        config.periods_per_year = (periods_per_year != 0).then_some(periods_per_year);
        match Runner::new(bars, strategy.as_dyn(), &config) {
            Ok(runner) => {
                self.run = Some(Run {
                    request_id,
                    runner,
                    strategy,
                    waiting: None,
                    client_ids: Vec::new(),
                })
            }
            Err(e) => self.fail(request_id, &e.to_string()),
        }
    }

    fn fail(&mut self, request_id: u32, message: &str) {
        encode_backtest_result(&mut self.pending, request_id, result_status::ERROR, message);
    }

    fn reply(&mut self, request_id: u32, bar_index: u32, actions: Actions<'_>) {
        let t = tag::CMD_STRATEGY_REPLY;
        let Some(run) = self
            .run
            .as_mut()
            .filter(|run| run.request_id == request_id && run.waiting == Some(bar_index as usize))
        else {
            let message = format!("no StrategyCall of run {request_id} waits on bar {bar_index}");
            return self.refuse(t, request_id, (reject::UNEXPECTED_REPLY, message));
        };
        let mut refusals: Vec<Refusal> = Vec::new();
        {
            let mut ctx = run.runner.context();
            for action in actions.iter() {
                let result = match action {
                    Action::Place(spec) => ctx
                        .place(spec.request())
                        .map(|id| set_client_id(&mut run.client_ids, id, spec.client_id))
                        .map_err(backtest_refusal),
                    Action::Cancel(id) => {
                        if ctx.cancel(OrderId(id)) {
                            Ok(())
                        } else {
                            Err((reject::UNKNOWN_ORDER, format!("order {id} is not working")))
                        }
                    }
                    Action::CancelAll => {
                        ctx.cancel_all();
                        Ok(())
                    }
                    Action::Close(qty) => {
                        let position = ctx.position();
                        if position.is_flat() {
                            Err((reject::BAD_ORDER, NO_POSITION.into()))
                        } else if closes_all(position, qty) {
                            ctx.close_position().map(|_| ()).map_err(backtest_refusal)
                        } else {
                            ctx.place(reduce(position, qty))
                                .map(|_| ())
                                .map_err(backtest_refusal)
                        }
                    }
                };
                if let Err(refusal) = result {
                    refusals.push(refusal);
                }
            }
        }
        let ended = run.runner.end_bar();
        run.waiting = None;
        for refusal in refusals {
            self.refuse(t, request_id, refusal);
        }
        if let Err(e) = ended {
            self.run = None;
            self.fail(request_id, &e.to_string());
        }
    }

    fn advance(&mut self, max_bars: u32) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        let max = if max_bars == 0 {
            usize::MAX
        } else {
            max_bars as usize
        };
        let request_id = run.request_id;
        // A bar that began in this step, whose StrategyCall is sent below. A call that is
        // already waiting is not sent again.
        let mut began = None;
        let outcome: Result<bool, BacktestError> = match &mut run.strategy {
            RunStrategy::Builtin(s) => run.runner.step(s.as_mut(), max),
            RunStrategy::Host(_) if run.waiting.is_some() => Ok(false),
            RunStrategy::Host(_) => match run.runner.begin_bar() {
                Ok(Some(index)) => {
                    run.waiting = Some(index);
                    began = Some(index);
                    Ok(false)
                }
                Ok(None) => Ok(true),
                Err(e) => Err(e),
            },
        };
        let total = run.runner.len() as u64;
        let done = run.runner.done() as u64;
        encode_backtest_progress(&mut self.pending, request_id, done, total);
        match outcome {
            Ok(false) => {
                if let Some(index) = began {
                    if let Err(e) = self.call(&mut run, index) {
                        return self.fail(request_id, &e.to_string());
                    }
                }
                self.run = Some(run);
            }
            Ok(true) => {
                let Run {
                    runner,
                    mut strategy,
                    ..
                } = run;
                match runner.finish(strategy.as_dyn()) {
                    Ok(result) => encode_backtest_result(
                        &mut self.pending,
                        request_id,
                        result_status::OK,
                        &to_json(&result),
                    ),
                    Err(e) => self.fail(request_id, &e.to_string()),
                }
            }
            Err(e) => self.fail(request_id, &e.to_string()),
        }
    }

    /// Sends the StrategyCall for bar `index`, which has begun.
    fn call(&mut self, run: &mut Run, index: usize) -> Result<(), BacktestError> {
        let ctx = run.runner.context();
        let bar = *ctx.bar();
        let position = ctx.position();
        let head = CallHead {
            request_id: run.request_id,
            bar_index: index as u32,
            time_ms: bar.time,
            open: bar.open.units(),
            high: bar.high.units(),
            low: bar.low.units(),
            close: bar.close.units(),
            volume: bar.volume.units(),
            position_qty: position.qty.units(),
            avg_price: if position.is_flat() {
                0
            } else {
                position.avg_price().map_or(0, Fixed::units)
            },
            balance: ctx.balance().units(),
            equity: ctx.equity()?.units(),
        };
        encode_strategy_call_head(&mut self.pending, &head, ctx.working_orders().count());
        for o in ctx.working_orders() {
            let r = &o.request;
            encode_call_order(
                &mut self.pending,
                &CallOrder {
                    order_id: o.id.0,
                    client_id: client_id(&run.client_ids, o.id),
                    side: side_number(r.side),
                    kind: kind_number(r.kind),
                    role: role_number(o.role),
                    qty: r.qty.units(),
                    price: prices(r.kind).0,
                },
            );
        }
        Ok(())
    }
}
