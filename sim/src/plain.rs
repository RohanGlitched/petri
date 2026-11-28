//! The control: a plain memecoin, the kind most memecoins are.
//!
//! No Life, no tides, no burn, no vault: a fixed supply of tokens sits in a constant-product bonding curve with virtual
//! reserves (`x * y = K`, the pump.fun shape), buys and sells both trade on the curve, and every trade pays a 1% fee to
//! the launch platform. The curve starts at PETRI's own launch price (0.0002 NEAR) with PETRI's depth (the full supply
//! at that price, 200 NEAR, as virtual NEAR), so both coins start from the same price.
//!
//! The players are the Petri run's own: every outside player with NEAR of its own (sponsored guests have none) puts the
//! same NEAR into the coin on the same days it paid NEAR into the dish, from the hour it joined (`schedule`). The house
//! strains' NEAR becomes the creator's launch buys. Then each player behaves the way memecoin holders do (`Style`):
//! holders take profit, cut losses or lose interest; flippers sell an hour after they buy; the creator sells into the
//! hype. Everything is integer yoctoNEAR and token units; the curve keeps every rounding.

use crate::model::*;
use crate::world::{Kind, Rng};
use petri_core::wide_mul_div;

/// The launch platform's fee on every buy and sell.
pub const FEE_BPS: u16 = 100;
/// A buy or a sell: one function call on the token (a transfer receipt and three storage writes), on NEAR's fee
/// schedule: about 2.9 TGas.
pub const G_TRADE: f64 = G_CALL + 6.0 * G_SOP + 300.0 * G_WB;
/// A day's NEAR smaller than this is carried into the next day's buy.
pub const MIN_BUY: u128 = NEAR / 200;

pub fn trade_gas() -> u128 {
    (G_TRADE * YOCTO_PER_GGAS) as u128
}

/// NEP-145 registration for the token account, paid once with the first buy.
pub fn registration() -> u128 {
    ACCOUNT_STORAGE * BYTE
}

/// A constant-product curve with virtual NEAR: `v * tokens = v0 * supply` at all times.
#[derive(Clone, Debug)]
pub struct Curve {
    pub v0: u128,
    pub supply: u128,
    /// Virtual NEAR now (v0 plus the real NEAR the curve holds).
    pub v: u128,
    /// Token units still in the curve.
    pub tokens: u128,
    pub fee_bps: u16,
    /// Fees paid to the platform.
    pub fees: u128,
}

impl Curve {
    pub fn new(v0: u128, supply: u128, fee_bps: u16) -> Self {
        Curve { v0, supply, v: v0, tokens: supply, fee_bps, fees: 0 }
    }

    /// The curve PETRI launches on: its launch price and its full supply.
    pub fn like_petri(r: &Rules) -> Self {
        Curve::new(r.k(), r.max_supply, FEE_BPS)
    }

    /// Real NEAR held by the curve.
    pub fn reserve(&self) -> u128 {
        self.v - self.v0
    }

    /// NEAR per whole token (10^6 units).
    pub fn price(&self) -> f64 {
        nf(self.v) / pf(self.tokens)
    }

    fn fee(&self, near: u128) -> u128 {
        near * self.fee_bps as u128 / 10_000
    }

    /// Token units `near` buys (the fee included in `near`), without trading.
    pub fn units_for(&self, near: u128) -> u128 {
        let net = near - self.fee(near);
        // The tokens left in the curve round up, so the curve keeps the remainder.
        let left = wide_mul_div(self.v0, self.supply, self.v + net) + 1;
        self.tokens.saturating_sub(left)
    }

    /// Buy with `near` yoctoNEAR (fee included). Returns the units bought.
    pub fn buy(&mut self, near: u128) -> u128 {
        let fee = self.fee(near);
        let units = self.units_for(near);
        self.fees += fee;
        self.v += near - fee;
        self.tokens -= units;
        units
    }

    /// NEAR (after the fee) that selling `units` would pay now.
    pub fn quote(&self, units: u128) -> u128 {
        if units == 0 {
            return 0;
        }
        let gross = self.gross(units);
        gross - self.fee(gross)
    }

    fn gross(&self, units: u128) -> u128 {
        // The virtual NEAR left rounds up, so the curve keeps the remainder; never below v0.
        let left = (wide_mul_div(self.v0, self.supply, self.tokens + units) + 1).max(self.v0);
        self.v.saturating_sub(left)
    }

    /// Sell `units`. Returns the NEAR paid (after the fee).
    pub fn sell(&mut self, units: u128) -> u128 {
        if units == 0 {
            return 0;
        }
        let gross = self.gross(units);
        let fee = self.fee(gross);
        self.fees += fee;
        self.v -= gross;
        self.tokens += units;
        gross - fee
    }
}

/// How a player trades the coin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// Sells everything once its bag would sell for `tp` times the NEAR it put in; or, once a day has passed since its
    /// last scheduled buy, once the bag is worth less than `sl` times that NEAR; or `patience` hours after its last
    /// scheduled buy, whatever the price. Then it is gone (later buys are not made).
    Holder { tp: f64, sl: f64, patience: u64 },
    /// Sells everything at the first hourly check after each buy (Petri's tide snipers and buy-and-sell-back players).
    Flipper,
    /// The coin's creator: sells everything once its bag is worth twice what it put in, otherwise 14 days after its
    /// last buy.
    Creator,
}

impl Style {
    /// A holder's thresholds, drawn uniformly: take profit 1.5x to 3x, stop loss 0.5x to 0.8x, patience 3 to 21 days.
    pub fn holder(rng: &mut Rng) -> Style {
        let u = |rng: &mut Rng| (rng.next() >> 11) as f64 / (1u64 << 53) as f64;
        Style::Holder { tp: 1.5 + 1.5 * u(rng), sl: 0.5 + 0.3 * u(rng), patience: 24 * (3 + rng.range(19)) }
    }

    pub fn for_kind(k: Kind, rng: &mut Rng) -> Style {
        match k {
            Kind::House => Style::Creator,
            Kind::Sniper | Kind::Seller => Style::Flipper,
            _ => Style::holder(rng),
        }
    }
}

/// A player's buys in the coin from the NEAR it paid into the dish, per hour: the NEAR it paid on each day since the
/// hour it first paid, bought at the start of that day (the join hour, then 24 hours on, and so on); a day's NEAR under
/// `MIN_BUY` waits for the next day's. Returns (hour, yoctoNEAR).
pub fn schedule(paid_hours: &[(u64, u128)]) -> Vec<(u64, u128)> {
    let Some(&(h0, _)) = paid_hours.first() else { return Vec::new() };
    let mut days: Vec<u128> = Vec::new();
    for &(h, y) in paid_hours {
        let d = ((h - h0) / 24) as usize;
        if days.len() <= d {
            days.resize(d + 1, 0);
        }
        days[d] += y;
    }
    let mut out = Vec::new();
    let mut carry = 0u128;
    for (d, y) in days.into_iter().enumerate() {
        carry += y;
        if carry >= MIN_BUY {
            out.push((h0 + 24 * d as u64, carry));
            carry = 0;
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Trader {
    pub kind: Kind,
    pub style: Style,
    pub buys: Vec<(u64, u128)>,
}

/// Why a player's bag was sold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Held,
    TakeProfit,
    StopLoss,
    Bored,
    Flipped,
}

#[derive(Clone, Debug)]
pub struct TraderOut {
    pub kind: Kind,
    pub first_hour: u64,
    /// Everything it spent: NEAR into its buys (fee, registration and buy gas included) and the gas of its sales.
    pub paid: u128,
    /// NEAR its sales paid it (after the fee).
    pub withdrawn: u128,
    /// The tokens it still holds at the end, at what selling them alone would pay (after the fee).
    pub held: u128,
    pub units: u128,
    pub exit: Exit,
    pub exit_hour: Option<u64>,
    /// NEAR it never put in because it had already sold out.
    pub skipped: u128,
}

impl TraderOut {
    pub fn back(&self) -> u128 {
        self.withdrawn + self.held
    }
    pub fn net(&self) -> f64 {
        nf(self.back()) - nf(self.paid)
    }
}

#[derive(Clone, Debug)]
pub struct CoinDay {
    pub day: u64,
    pub price: f64,
    pub reserve: u128,
    pub holders: usize,
    pub fees: u128,
}

#[derive(Clone, Debug)]
pub struct PlainRun {
    pub traders: Vec<TraderOut>,
    pub days: Vec<CoinDay>,
    pub curve: Curve,
    pub gas: u128,
    pub registrations: u128,
    pub peak_price: f64,
    pub peak_day: u64,
}

/// Run the coin for `hours` hours. Each hour: the buys scheduled for it (in a shuffled order), then every holder checks
/// its bag (in a shuffled order) and sells by its style. At the end, bags still held are valued at what selling each
/// alone would pay.
pub fn run(mut curve: Curve, traders: &[Trader], hours: u64, seed: u64) -> PlainRun {
    let mut rng = Rng::new(seed ^ 0x504C_4149_4E5F_434F);
    let n = traders.len();
    let gas = trade_gas();
    let reg = registration();
    let mut units = vec![0u128; n];
    let mut paid = vec![0u128; n];
    let mut basis = vec![0u128; n];
    let mut withdrawn = vec![0u128; n];
    let mut next = vec![0usize; n];
    let mut registered = vec![false; n];
    let mut out = vec![false; n];
    let mut last_bought = vec![0u64; n];
    let mut exit = vec![Exit::Held; n];
    let mut exit_hour = vec![None; n];
    let mut skipped = vec![0u128; n];
    let (mut gas_total, mut regs) = (0u128, 0u128);
    let last_sched: Vec<u64> = traders.iter().map(|t| t.buys.last().map(|b| b.0).unwrap_or(0)).collect();
    let mut days = Vec::new();
    let (mut peak_price, mut peak_day) = (curve.price(), 0u64);
    let mut order: Vec<usize> = (0..n).collect();
    for h in 0..hours {
        // Buys.
        let mut due: Vec<usize> = (0..n).filter(|&i| next[i] < traders[i].buys.len() && traders[i].buys[next[i]].0 <= h).collect();
        rng.shuffle(&mut due);
        for i in due {
            while next[i] < traders[i].buys.len() && traders[i].buys[next[i]].0 <= h {
                let amount = traders[i].buys[next[i]].1;
                next[i] += 1;
                if out[i] {
                    skipped[i] += amount;
                    continue;
                }
                let fixed = gas + if registered[i] { 0 } else { reg };
                if amount <= fixed {
                    skipped[i] += amount;
                    continue;
                }
                if !registered[i] {
                    registered[i] = true;
                    regs += reg;
                }
                gas_total += gas;
                units[i] += curve.buy(amount - fixed);
                paid[i] += amount;
                basis[i] += amount;
                last_bought[i] = h;
            }
        }
        // Checks.
        rng.shuffle(&mut order);
        for &i in &order {
            if units[i] == 0 || out[i] {
                continue;
            }
            let value = curve.quote(units[i]) as f64;
            let b = basis[i] as f64;
            let why = match traders[i].style {
                Style::Flipper => (h > last_bought[i]).then_some(Exit::Flipped),
                Style::Holder { tp, sl, patience } => {
                    if value >= tp * b {
                        Some(Exit::TakeProfit)
                    } else if h >= last_sched[i] + 24 && value <= sl * b {
                        Some(Exit::StopLoss)
                    } else if h >= last_sched[i] + patience {
                        Some(Exit::Bored)
                    } else {
                        None
                    }
                }
                Style::Creator => {
                    if value >= 2.0 * b {
                        Some(Exit::TakeProfit)
                    } else if h >= last_sched[i] + 14 * 24 {
                        Some(Exit::Bored)
                    } else {
                        None
                    }
                }
            };
            if let Some(why) = why {
                withdrawn[i] += curve.sell(units[i]);
                units[i] = 0;
                paid[i] += gas;
                gas_total += gas;
                exit[i] = why;
                exit_hour[i] = Some(h);
                if why != Exit::Flipped {
                    out[i] = true;
                }
            }
        }
        if curve.price() > peak_price {
            peak_price = curve.price();
            peak_day = h / 24;
        }
        if h % 24 == 23 {
            days.push(CoinDay { day: h / 24 + 1, price: curve.price(), reserve: curve.reserve(), holders: units.iter().filter(|&&u| u > 0).count(), fees: curve.fees });
        }
    }
    let outs = (0..n)
        .map(|i| TraderOut {
            kind: traders[i].kind,
            first_hour: traders[i].buys.first().map(|b| b.0).unwrap_or(0),
            paid: paid[i],
            withdrawn: withdrawn[i],
            held: curve.quote(units[i]),
            units: units[i],
            exit: if units[i] > 0 { Exit::Held } else { exit[i] },
            exit_hour: if units[i] > 0 { None } else { exit_hour[i] },
            skipped: skipped[i],
        })
        .collect();
    PlainRun { traders: outs, days, curve, gas: gas_total, registrations: regs, peak_price, peak_day }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve() -> Curve {
        // PETRI's launch: 0.0002 NEAR a token, 1,000,000 tokens.
        Curve::new(200 * NEAR, 1_000_000 * UNIT, FEE_BPS)
    }

    fn holder(buys: Vec<(u64, u128)>) -> Trader {
        Trader { kind: Kind::Builder, style: Style::Holder { tp: 2.0, sl: 0.5, patience: 24 * 7 }, buys }
    }

    #[test]
    fn launch_price_matches_petri() {
        let c = curve();
        assert!((c.price() - 0.0002).abs() < 1e-12);
        let r = Rules::load("../contract/launch-rules-mainnet.json", &[]);
        let p = Curve::like_petri(&r);
        assert!((p.price() - 0.0002).abs() < 1e-12);
        assert_eq!(p.reserve(), 0);
    }

    #[test]
    fn a_round_trip_loses_only_the_fees() {
        let mut c = curve();
        let units = c.buy(NEAR);
        let back = c.sell(units);
        // Two 1% fees, nothing else: 0.99 * 0.99 of the NEAR, less rounding.
        assert!(back <= NEAR * 9801 / 10_000);
        assert!(back + 1_000 >= NEAR * 9801 / 10_000, "back {}", back);
        assert!(c.fees > 0);
    }

    #[test]
    fn the_curve_never_pays_more_than_it_holds() {
        let mut c = curve();
        let mut rng = Rng::new(7);
        let mut bags: Vec<u128> = Vec::new();
        let (mut put, mut got) = (0u128, 0u128);
        for _ in 0..5_000 {
            if bags.is_empty() || rng.range(3) > 0 {
                let near = NEAR / 1000 * (1 + rng.range(2_000) as u128);
                put += near;
                bags.push(c.buy(near));
            } else {
                let j = rng.range(bags.len() as u64) as usize;
                got += c.sell(bags.swap_remove(j));
            }
        }
        for b in bags {
            got += c.sell(b);
        }
        // Everyone sold: what the players got plus the fees and what the curve still holds is what they put in.
        assert_eq!(c.tokens, c.supply);
        assert_eq!(put, got + c.fees + c.reserve());
        assert!(c.reserve() < NEAR / 1_000_000, "dust left {}", c.reserve());
    }

    #[test]
    fn early_buyers_are_paid_by_late_buyers() {
        // One holder buys at launch; ten patient holders buy a day later; the early one doubles and sells into them.
        let mut ts = vec![holder(vec![(0, 10 * NEAR)])];
        for _ in 0..10 {
            ts.push(Trader { kind: Kind::Builder, style: Style::Holder { tp: 100.0, sl: 0.0, patience: 24 * 20 }, buys: vec![(24, 30 * NEAR)] });
        }
        let run = run(curve(), &ts, 24 * 30, 1);
        let early = &run.traders[0];
        assert_eq!(early.exit, Exit::TakeProfit);
        assert_eq!(early.exit_hour, Some(24));
        assert!(early.net() > 9.0, "early {}", early.net());
        let late: f64 = run.traders[1..].iter().map(|t| t.net()).sum();
        assert!(late < -early.net(), "late {} early {}", late, early.net());
    }

    #[test]
    fn the_books_balance() {
        // Paid in = paid out + held + fees + gas + registrations + what is still in the curve beyond the held bags.
        let mut ts = Vec::new();
        let mut rng = Rng::new(3);
        for i in 0..200u64 {
            let k = if i % 10 == 0 { Kind::Seller } else { Kind::Builder };
            let style = Style::for_kind(k, &mut rng);
            ts.push(Trader { kind: k, style, buys: vec![(i / 4, NEAR / 20), (i / 4 + 24, NEAR / 10)] });
        }
        let run = run(curve(), &ts, 24 * 60, 9);
        let paid: u128 = run.traders.iter().map(|t| t.paid).sum();
        let withdrawn: u128 = run.traders.iter().map(|t| t.withdrawn).sum();
        assert_eq!(paid, withdrawn + run.curve.fees + run.gas + run.registrations + run.curve.reserve());
        assert!(run.traders.iter().any(|t| t.exit == Exit::Flipped));
    }

    #[test]
    fn schedule_buys_each_days_near_from_the_join_hour() {
        let paid = vec![(10, NEAR / 20), (11, NEAR / 1000), (34, NEAR / 1000), (40, NEAR / 10), (60, NEAR / 1000)];
        let s = schedule(&paid);
        assert_eq!(s, vec![(10, NEAR / 20 + NEAR / 1000), (34, NEAR / 1000 + NEAR / 10)]);
        // The last day's 0.001 NEAR is under MIN_BUY and is never bought.
        let carry = schedule(&[(0, NEAR / 1000), (24, NEAR / 1000), (48, NEAR / 200)]);
        assert_eq!(carry, vec![(48, NEAR / 1000 * 2 + NEAR / 200)]);
        assert!(schedule(&[]).is_empty());
    }

    #[test]
    fn flippers_sell_an_hour_after_buying() {
        let ts = vec![Trader { kind: Kind::Seller, style: Style::Flipper, buys: vec![(0, NEAR / 5), (48, NEAR / 5)] }];
        let run = run(curve(), &ts, 24 * 5, 2);
        let t = &run.traders[0];
        assert_eq!(t.units, 0);
        assert_eq!(t.exit, Exit::Flipped);
        assert_eq!(t.exit_hour, Some(49));
        // Two round trips: only the fees, gas and one registration lost.
        let lost = nf(t.paid) - nf(t.withdrawn);
        assert!(lost > 0.0 && lost < 0.4 * 0.0201 + 0.003, "lost {}", lost);
    }

    #[test]
    fn same_seed_same_run() {
        let mut rng = Rng::new(5);
        let ts: Vec<Trader> = (0..50u64).map(|i| Trader { kind: Kind::Raider, style: Style::holder(&mut rng), buys: vec![(i, NEAR / 10)] }).collect();
        let a = run(curve(), &ts, 24 * 20, 11);
        let b = run(curve(), &ts, 24 * 20, 11);
        assert_eq!(a.traders.iter().map(|t| t.back()).collect::<Vec<_>>(), b.traders.iter().map(|t| t.back()).collect::<Vec<_>>());
    }
}
