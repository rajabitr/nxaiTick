//! Fill policies: the rules that turn a bar's open, high, low and close into fills.
//!
//! A bar only tells four prices, not the order in which prices traded. A policy fixes the
//! missing facts: when a market order fills, how a limit must be touched, which extreme the
//! bar visits first, what price a gap gives, and whether exits may fill on the bar that
//! filled their entry. `docs/reference/fill-policies.md` describes every preset.

/// When a market order fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarketFill {
    /// At the open of the next bar. Decisions are made on closed bars, so this is the
    /// earliest price a real order could get.
    NextOpen,
    /// At the close of the bar on which the decision was made.
    DecisionClose,
}

/// How far price must go for a limit order to fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitTouch {
    /// Touching the limit price fills it.
    Inclusive,
    /// Price must trade beyond the limit; touching is not enough.
    Strict,
}

/// The order in which a bar visits its high and low.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathRule {
    /// The extreme that hurts the open position first: low first for a long, high first for
    /// a short. With no position, the nearer extreme first. A bar that touches both the stop
    /// and the target therefore fills the stop.
    AdverseFirst,
    /// The extreme that helps the open position first. With no position, the nearer extreme.
    FavorableFirst,
    /// Open, then the extreme nearer to the open, then the other extreme, then the close. On
    /// a tie the low comes first.
    NearestFirst,
}

/// The price a resting order gets when the bar opens beyond its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GapPrice {
    /// The open: worse than the level for a stop, better for a limit.
    Open,
    /// The order's own level, as if price had traded there.
    Level,
}

/// Which attached exits may fill on the bar on which a resting entry (limit or stop) filled.
/// Exits of an entry that filled at the open by a market order always may.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillBarExits {
    /// The stop-loss and the take-profit, along the rest of the bar's path.
    All,
    /// Only the stop-loss.
    StopOnly,
    /// Neither; exits start on the next bar.
    None,
}

/// A complete fill policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FillPolicy {
    /// The preset name, written into reports.
    pub name: &'static str,
    /// When market orders fill.
    pub market: MarketFill,
    /// The touch rule for limit orders that open or add to a position.
    pub entry_limit_touch: LimitTouch,
    /// The touch rule for reduce-only limit orders (take-profits).
    pub exit_limit_touch: LimitTouch,
    /// Which extreme a bar visits first.
    pub path: PathRule,
    /// The price of a stop crossed by a gap.
    pub gap_stop: GapPrice,
    /// The price of an entry limit crossed by a gap.
    pub gap_entry_limit: GapPrice,
    /// The price of a reduce-only limit crossed by a gap.
    pub gap_exit_limit: GapPrice,
    /// Exits on the fill bar of a resting entry.
    pub fill_bar_exits: FillBarExits,
}

/// The general presets and the names of the presets that reproduce the bergix engines.
pub const PRESET_NAMES: &[&str] = &[
    "conservative",
    "optimistic",
    "path",
    "next-open",
    "signal-close",
    "strict-trade-through",
    "bergix-production",
    "bergix-research",
    "bergix-ict",
];

impl FillPolicy {
    /// Market at the next open; the stop wins a bar that touches stop and target; a gapped
    /// stop fills at the open, a gapped limit at its own price (no improvement); a resting
    /// entry's stop may fill on its fill bar, its target may not.
    pub const CONSERVATIVE: FillPolicy = FillPolicy {
        name: "conservative",
        market: MarketFill::NextOpen,
        entry_limit_touch: LimitTouch::Inclusive,
        exit_limit_touch: LimitTouch::Inclusive,
        path: PathRule::AdverseFirst,
        gap_stop: GapPrice::Open,
        gap_entry_limit: GapPrice::Level,
        gap_exit_limit: GapPrice::Level,
        fill_bar_exits: FillBarExits::StopOnly,
    };

    /// Market at the next open; the target wins a bar that touches both; a gapped stop
    /// fills at its level and a gapped limit at the better open.
    pub const OPTIMISTIC: FillPolicy = FillPolicy {
        name: "optimistic",
        market: MarketFill::NextOpen,
        entry_limit_touch: LimitTouch::Inclusive,
        exit_limit_touch: LimitTouch::Inclusive,
        path: PathRule::FavorableFirst,
        gap_stop: GapPrice::Level,
        gap_entry_limit: GapPrice::Open,
        gap_exit_limit: GapPrice::Open,
        fill_bar_exits: FillBarExits::All,
    };

    /// Market at the next open; the bar goes open, nearer extreme, farther extreme, close;
    /// gaps fill at the open.
    pub const PATH: FillPolicy = FillPolicy {
        name: "path",
        market: MarketFill::NextOpen,
        entry_limit_touch: LimitTouch::Inclusive,
        exit_limit_touch: LimitTouch::Inclusive,
        path: PathRule::NearestFirst,
        gap_stop: GapPrice::Open,
        gap_entry_limit: GapPrice::Open,
        gap_exit_limit: GapPrice::Open,
        fill_bar_exits: FillBarExits::All,
    };

    /// Market at the next open; exits are tested from the entry bar on; the stop wins a bar
    /// that touches both; gaps fill at the level. Same rules as the bergix research engine.
    pub const NEXT_OPEN: FillPolicy = FillPolicy {
        name: "next-open",
        market: MarketFill::NextOpen,
        entry_limit_touch: LimitTouch::Inclusive,
        exit_limit_touch: LimitTouch::Inclusive,
        path: PathRule::AdverseFirst,
        gap_stop: GapPrice::Level,
        gap_entry_limit: GapPrice::Level,
        gap_exit_limit: GapPrice::Level,
        fill_bar_exits: FillBarExits::All,
    };

    /// Market at the close of the decision bar; exits from the next bar; the stop wins a bar
    /// that touches both; gaps fill at the level. Same rules as the bergix production engine.
    pub const SIGNAL_CLOSE: FillPolicy = FillPolicy {
        name: "signal-close",
        market: MarketFill::DecisionClose,
        entry_limit_touch: LimitTouch::Inclusive,
        exit_limit_touch: LimitTouch::Inclusive,
        path: PathRule::AdverseFirst,
        gap_stop: GapPrice::Level,
        gap_entry_limit: GapPrice::Level,
        gap_exit_limit: GapPrice::Level,
        fill_bar_exits: FillBarExits::All,
    };

    /// Entry limits fill only when price trades strictly through them, at the limit price,
    /// and their exits start on the next bar; market at the next open with exits from that
    /// bar; the stop wins a bar that touches both; a gapped stop or target fills at the open.
    /// Same rules as the bergix ICT engine.
    pub const STRICT_TRADE_THROUGH: FillPolicy = FillPolicy {
        name: "strict-trade-through",
        market: MarketFill::NextOpen,
        entry_limit_touch: LimitTouch::Strict,
        exit_limit_touch: LimitTouch::Inclusive,
        path: PathRule::AdverseFirst,
        gap_stop: GapPrice::Open,
        gap_entry_limit: GapPrice::Level,
        gap_exit_limit: GapPrice::Open,
        fill_bar_exits: FillBarExits::None,
    };

    /// The preset with this name, or `None`. The `bergix-*` names return the general preset
    /// with the same rules (`signal-close`, `next-open`, `strict-trade-through`).
    pub fn preset(name: &str) -> Option<FillPolicy> {
        Some(match name {
            "conservative" => Self::CONSERVATIVE,
            "optimistic" => Self::OPTIMISTIC,
            "path" => Self::PATH,
            "next-open" | "bergix-research" => Self::NEXT_OPEN,
            "signal-close" | "bergix-production" => Self::SIGNAL_CLOSE,
            "strict-trade-through" | "bergix-ict" => Self::STRICT_TRADE_THROUGH,
            _ => return None,
        })
    }
}

impl Default for FillPolicy {
    fn default() -> FillPolicy {
        FillPolicy::CONSERVATIVE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_resolves() {
        for name in PRESET_NAMES {
            assert!(FillPolicy::preset(name).is_some(), "{name}");
        }
        assert_eq!(FillPolicy::preset("nope"), None);
        assert_eq!(
            FillPolicy::preset("bergix-production"),
            Some(FillPolicy::SIGNAL_CLOSE)
        );
        assert_eq!(
            FillPolicy::preset("bergix-research"),
            Some(FillPolicy::NEXT_OPEN)
        );
        assert_eq!(
            FillPolicy::preset("bergix-ict"),
            Some(FillPolicy::STRICT_TRADE_THROUGH)
        );
        assert_eq!(FillPolicy::default().name, "conservative");
    }
}
