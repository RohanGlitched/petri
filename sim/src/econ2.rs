//! Goals, controls and a headline: the sixty-day scenarios of `days60` and `econ` (the same societies, rules and seed
//! streams, so seeds 0-4 are the very runs in sim/out-60d and seeds 0-9 the runs in sim/out-econ), set against
//!
//! - a **plain memecoin** (sim/src/plain.rs): the same players putting the same NEAR in on the same days, into a coin
//!   with no Life, no tides and no burn, that trades on a bonding curve starting at PETRI's launch price; and
//! - **one-rule-off controls**: the same dish with one of its rules switched off (no tides, no burn, no payback pricing,
//!   no house strains), the same arrivals and budgets.
//!
//! ```text
//! cargo run --release -- out-econ2 econ2 [--seeds 10]
//! ```
//!
//! Every Petri number comes from `World` stepping petri-core through every generation; every plain-coin number from
//! `plain::run` replaying the same players' NEAR. Net NEAR is the definition in docs/ECONOMICS.md: NEAR taken out, plus
//! NEAR still owed, plus tokens still held valued at what selling them would pay at the end, minus everything put in
//! (NEAR attached and gas; for the plain coin, the buys, the token account's registration and the gas).

use super::*;
use crate::plain;
use serde_json::{json, Value};

/// A one-rule-off control on the Petri dish.
struct Control {
    key: &'static str,
    name: &'static str,
    what: &'static str,
    sets: &'static [(&'static str, &'static str)],
    house_off: bool,
}

const CONTROLS: [Control; 4] = [
    Control { key: "no-tides", name: "No tides", what: "tide_bps = 0: no tide pays; the vault's NEAR leaves only through the sell-back", sets: &[("tide_bps", "0")], house_off: false },
    Control { key: "no-burn", name: "No burn", what: "burn_bps = 0: all of a planting's PETRI goes back to the agar, none is burned", sets: &[("burn_bps", "0")], house_off: false },
    Control { key: "no-payback", name: "No payback pricing", what: "payback = 0: every cell costs the 0.5 PETRI floor, whatever the feed", sets: &[("payback", "0")], house_off: false },
    Control { key: "no-house", name: "No house strains", what: "the five strains hold no NEAR and never join", sets: &[], house_off: true },
];

/// The plain-memecoin controls: the curve's virtual NEAR (its depth) as a multiple of PETRI's (200 NEAR).
const PLAIN: [(&str, &str, u128, u128); 2] = [
    ("plain", "Plain memecoin", 1, 1),
    ("plain-thin", "Plain memecoin, thin curve", 1, 10),
];

/// 1% of the 128 x 128 board.
const ALIVE_CELLS: u32 = 164;

fn r(x: f64, d: i32) -> f64 {
    let m = 10f64.powi(d);
    (x * m).round() / m
}

fn q(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let h = p * (v.len() - 1) as f64;
    let (i, f) = (h.floor() as usize, h - h.floor());
    if i + 1 < v.len() {
        v[i] + f * (v[i + 1] - v[i])
    } else {
        v[i]
    }
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(|a, b| a.total_cmp(b));
    v
}

fn med(v: &[f64]) -> f64 {
    q(&sorted(v.to_vec()), 0.5)
}

fn lo(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

fn hi(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

/// One outside player with NEAR of its own, in one model.
#[derive(Clone)]
struct Pl {
    seed: usize,
    idx: usize,
    kind: Kind,
    join_day: f64,
    /// 0..3: the quarter of the run's arrivals it joined in.
    quarter: usize,
    paid: f64,
    back: f64,
    /// Plain coin: how its bag ended.
    exit: &'static str,
}

impl Pl {
    fn net(&self) -> f64 {
        self.back - self.paid
    }
    fn ratio(&self) -> f64 {
        if self.paid > 0.0 {
            self.back / self.paid
        } else {
            0.0
        }
    }
}

/// One run of one model.
#[derive(Clone, Default)]
struct RunM {
    players: usize,
    paid: f64,
    back: f64,
    ahead: usize,
    early_net: f64,
    house_paid: f64,
    house_net: f64,
    house_share: f64,
    whales: usize,
    whales_ahead: usize,
    // Petri only.
    vault_in: f64,
    out_players: f64,
    vault_end: f64,
    /// Most the vault had paid players beyond what had entered it, on any day (never above 0 when it is solvent).
    worst_overdraw: f64,
    /// NEAR's storage for the ledger's tide and sale records, paid from the vault.
    records: f64,
    /// vault_in - (vault now + paid to players + records), in yoctoNEAR: 0 when every NEAR is accounted for.
    residual: i128,
    live_end: u32,
    burned: f64,
    supply_end: f64,
    // Plain coin only.
    peak_x: f64,
    end_x: f64,
    peak_day: u64,
    fees: f64,
}

fn exit_name(e: plain::Exit) -> &'static str {
    match e {
        plain::Exit::Held => "held to day 60",
        plain::Exit::TakeProfit => "took profit",
        plain::Exit::StopLoss => "stop loss",
        plain::Exit::Bored => "lost interest",
        plain::Exit::Flipped => "flipped",
    }
}

fn quarters(ps: &mut [Pl]) {
    let mut by: Vec<usize> = (0..ps.len()).collect();
    by.sort_by(|&a, &b| ps[a].join_day.total_cmp(&ps[b].join_day).then(ps[a].idx.cmp(&ps[b].idx)));
    let n = ps.len().max(1);
    for (rank, &i) in by.iter().enumerate() {
        ps[i].quarter = (4 * rank / n).min(3);
    }
}

fn wallet(g: &GroupOut) -> bool {
    !matches!(g.kind, Kind::House | Kind::Bench | Kind::Guest)
}

fn is_whale(k: Kind) -> bool {
    matches!(k, Kind::Whale | Kind::SplitWhale | Kind::Locker)
}

/// The Petri run's players and books.
fn petri_run(seed: usize, run: &RunOut, gpd: u64, max_supply: u128) -> (Vec<Pl>, RunM) {
    let mut ps: Vec<Pl> = run
        .groups
        .iter()
        .enumerate()
        .filter(|(_, g)| wallet(g))
        .map(|(idx, g)| Pl { seed, idx, kind: g.kind, join_day: g.first_join as f64 / gpd as f64, quarter: 0, paid: g.paid(), back: g.withdrawn() + nf(g.owed + g.held), exit: "" })
        .collect();
    quarters(&mut ps);
    let w = &run.world;
    let house: Vec<&GroupOut> = run.groups.iter().filter(|g| g.kind == Kind::House).collect();
    // The house never sells, is never paid a tide share and never takes a bounty: what it holds cannot leave the dish.
    let house_paid: f64 = house.iter().map(|g| g.paid()).sum();
    let house_back: f64 = house.iter().map(|g| g.withdrawn() + nf(g.owed)).sum();
    let worst = run.days.iter().map(|d| nf(d.out_players) - nf(d.vault_in)).fold(nf(w.out_players) - nf(w.vault_in), f64::max);
    let m = RunM {
        players: ps.len(),
        paid: ps.iter().map(|p| p.paid).sum(),
        back: ps.iter().map(|p| p.back).sum(),
        ahead: ps.iter().filter(|p| p.net() > 0.0).count(),
        early_net: ps.iter().filter(|p| p.quarter == 0).map(|p| p.net()).sum(),
        house_paid,
        house_net: house_back - house_paid,
        house_share: if w.out_players > 0 { w.out_house as f64 / w.out_players as f64 } else { 0.0 },
        whales: ps.iter().filter(|p| is_whale(p.kind)).count(),
        whales_ahead: ps.iter().filter(|p| is_whale(p.kind) && p.net() > 0.0).count(),
        vault_in: nf(w.vault_in),
        out_players: nf(w.out_players),
        vault_end: nf(w.vault),
        worst_overdraw: worst,
        records: nf(w.storage_vault + w.sale_storage),
        residual: w.vault_in as i128 - (w.vault + w.out_players + w.storage_vault + w.sale_storage) as i128,
        live_end: run.days.last().map(|d| d.live).unwrap_or(w.live),
        burned: pf(w.burned),
        supply_end: pf(max_supply - w.burned),
        ..Default::default()
    };
    (ps, m)
}

/// The same players in a plain memecoin.
fn plain_run(seed: usize, run: &RunOut, petri: &[Pl], curve: plain::Curve, hours: u64, run_seed: u64) -> (Vec<Pl>, RunM, plain::PlainRun) {
    let mut rng = Rng::new(run_seed ^ 0x5354_594C_4553);
    let mut traders = Vec::new();
    let mut idxs = Vec::new();
    for (idx, g) in run.groups.iter().enumerate() {
        if wallet(g) {
            traders.push(plain::Trader { kind: g.kind, style: plain::Style::for_kind(g.kind, &mut rng), buys: plain::schedule(&g.paid_hours) });
            idxs.push(idx);
        }
    }
    // The creator: the five strains' NEAR, on the hours they paid it.
    let mut house_hours: Vec<(u64, u128)> = run.groups.iter().filter(|g| g.kind == Kind::House).flat_map(|g| g.paid_hours.iter().copied()).collect();
    house_hours.sort_unstable_by_key(|x| x.0);
    let creator = traders.len();
    if !house_hours.is_empty() {
        traders.push(plain::Trader { kind: Kind::House, style: plain::Style::Creator, buys: plain::schedule(&house_hours) });
    }
    let launch = curve.price();
    let pr = plain::run(curve, &traders, hours, run_seed);
    let mut ps: Vec<Pl> = Vec::new();
    for (j, &idx) in idxs.iter().enumerate() {
        let t = &pr.traders[j];
        let p0 = petri.iter().find(|p| p.idx == idx).expect("the same player");
        ps.push(Pl { seed, idx, kind: t.kind, join_day: p0.join_day, quarter: p0.quarter, paid: nf(t.paid), back: nf(t.back()), exit: exit_name(t.exit) });
    }
    let (house_paid, house_net) = if creator < pr.traders.len() { (nf(pr.traders[creator].paid), pr.traders[creator].net()) } else { (0.0, 0.0) };
    let m = RunM {
        players: ps.len(),
        paid: ps.iter().map(|p| p.paid).sum(),
        back: ps.iter().map(|p| p.back).sum(),
        ahead: ps.iter().filter(|p| p.net() > 0.0).count(),
        early_net: ps.iter().filter(|p| p.quarter == 0).map(|p| p.net()).sum(),
        house_paid,
        house_net,
        whales: ps.iter().filter(|p| is_whale(p.kind)).count(),
        whales_ahead: ps.iter().filter(|p| is_whale(p.kind) && p.net() > 0.0).count(),
        peak_x: pr.peak_price / launch,
        end_x: pr.curve.price() / launch,
        peak_day: pr.peak_day,
        fees: nf(pr.curve.fees),
        ..Default::default()
    };
    (ps, m, pr)
}

/// One model over one scenario's seeds.
struct Model {
    key: String,
    name: String,
    petri: bool,
    scenario: String,
    players: Vec<Pl>,
    runs: Vec<RunM>,
}

impl Model {
    fn rv(&self, f: &dyn Fn(&RunM) -> f64) -> Vec<f64> {
        self.runs.iter().map(f).collect()
    }
    fn kind_ratio(&self, k: Kind) -> f64 {
        med(&self.players.iter().filter(|p| p.kind == k).map(|p| p.ratio()).collect::<Vec<_>>())
    }
    fn quarter_ratio(&self, qt: usize) -> f64 {
        med(&self.players.iter().filter(|p| p.quarter == qt).map(|p| p.ratio()).collect::<Vec<_>>())
    }
    fn quarter_ahead(&self, qt: usize) -> f64 {
        let v: Vec<&Pl> = self.players.iter().filter(|p| p.quarter == qt).collect();
        v.iter().filter(|p| p.net() > 0.0).count() as f64 / v.len().max(1) as f64
    }
    fn share_ahead(&self) -> f64 {
        self.players.iter().filter(|p| p.net() > 0.0).count() as f64 / self.players.len().max(1) as f64
    }
    fn back_share(&self) -> f64 {
        med(&self.rv(&|m| if m.paid > 0.0 { m.back / m.paid } else { 0.0 }))
    }
}

const WEEKS: [(f64, f64, &str); 5] = [(0.0, 7.0, "week 1"), (7.0, 14.0, "week 2"), (14.0, 21.0, "week 3"), (21.0, 28.0, "week 4"), (28.0, 61.0, "weeks 5-9")];

pub fn econ2(out_dir: &str, rm: &Rules, seeds: u64) {
    let t0 = Instant::now();
    let gpd = rm.gens_per_day();
    let hours = 60 * gpd / rm.tide_every;
    let names = sixty::SCENARIOS;
    let mut models: Vec<Model> = Vec::new();
    let mut players_csv = String::from("model,scenario,seed,player,kind,join_day,arrival_quarter,paid_near,back_near,net_near,back_per_near,plain_coin_exit\n");
    let mut coin_csv = String::from("model,scenario,seed,day,price_near,price_vs_launch,reserve_near,holders,fees_near\n");
    let push_players = |csv: &mut String, key: &str, sc: &str, ps: &[Pl]| {
        for p in ps {
            let _ = writeln!(csv, "{},\"{}\",{},{},{:?},{:.3},{},{:.6},{:.6},{:.6},{:.4},{}", key, sc, p.seed, p.idx, p.kind, p.join_day, p.quarter + 1, p.paid, p.back, p.net(), p.ratio(), p.exit);
        }
    };

    // The dish as it launched, with the plain coins replaying its players.
    let scen: Vec<Scenario> = names.iter().enumerate().map(|(i, (name, _))| sc(name, rm, mainnet(60), sixty::society_of(name), seeds, 600 + i as u64)).collect();
    let runs = run_all(&scen);
    for (si, s) in scen.iter().enumerate() {
        let mut base = Model { key: "petri".into(), name: "Petri".into(), petri: true, scenario: s.name.clone(), players: Vec::new(), runs: Vec::new() };
        let mut plains: Vec<Model> = PLAIN.iter().map(|(k, n, _, _)| Model { key: k.to_string(), name: n.to_string(), petri: false, scenario: s.name.clone(), players: Vec::new(), runs: Vec::new() }).collect();
        for (k, run) in runs[si].iter().enumerate() {
            let (ps, m) = petri_run(k, run, gpd, rm.max_supply);
            for (pi, (key, _, mul, div)) in PLAIN.iter().enumerate() {
                let curve = plain::Curve::new(plain::Curve::like_petri(rm).v0 * mul / div, rm.max_supply, plain::FEE_BPS);
                let launch = curve.price();
                let (pp, pm, pr) = plain_run(k, run, &ps, curve, hours, s.stream * 1_000 + k as u64);
                if !pp.is_empty() || pm.house_paid > 0.0 {
                    for d in &pr.days {
                        let _ = writeln!(coin_csv, "{},\"{}\",{},{},{:.9},{:.4},{:.6},{},{:.6}", key, s.name, k, d.day, d.price, d.price / launch, nf(d.reserve), d.holders, nf(d.fees));
                    }
                }
                plains[pi].players.extend(pp);
                plains[pi].runs.push(pm);
            }
            base.players.extend(ps);
            base.runs.push(m);
        }
        push_players(&mut players_csv, "petri", &s.name, &base.players);
        models.push(base);
        for p in plains {
            push_players(&mut players_csv, &p.key, &s.name, &p.players);
            models.push(p);
        }
    }
    drop(runs);

    // One rule off at a time, on the four scenarios with outside players: the same seeds, so the same arrivals and
    // budgets (World::new draws them before the first generation).
    for c in CONTROLS.iter() {
        let rules = rm.with(c.sets);
        let scen: Vec<Scenario> = names
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| *name != "strains only")
            .map(|(i, (name, _))| {
                let mut setup = mainnet(60);
                if c.house_off {
                    setup.house_budget = 0;
                }
                sc(name, &rules, setup, sixty::society_of(name), seeds, 600 + i as u64)
            })
            .collect();
        eprintln!("econ2: control {}", c.key);
        let runs = run_all(&scen);
        for (si, s) in scen.iter().enumerate() {
            let mut m = Model { key: c.key.into(), name: c.name.into(), petri: true, scenario: s.name.clone(), players: Vec::new(), runs: Vec::new() };
            for (k, run) in runs[si].iter().enumerate() {
                let (ps, rmm) = petri_run(k, run, gpd, rules.max_supply);
                m.players.extend(ps);
                m.runs.push(rmm);
            }
            models.push(m);
        }
    }

    let get = |key: &str, scen: &str| models.iter().find(|m| m.key == key && m.scenario == scen);
    let with_players: Vec<&str> = names.iter().map(|(n, _)| *n).filter(|n| *n != "strains only").collect();

    // ---------- runs.csv, cohorts.csv ----------
    let mut runs_csv = String::from("model,scenario,seed,players,paid_near,back_near,players_back_share,share_ahead,first_quarter_net_near,house_paid_near,house_net_near,house_share_of_payouts,whales,whales_ahead,vault_in_near,paid_to_players_near,vault_end_near,worst_overdraw_near,live_day60,petri_burned,petri_supply_day60,coin_peak_vs_launch,coin_peak_day,coin_day60_vs_launch,platform_fees_near\n");
    for m in &models {
        for (k, x) in m.runs.iter().enumerate() {
            let _ = writeln!(
                runs_csv,
                "{},\"{}\",{},{},{:.6},{:.6},{:.4},{:.4},{:.6},{:.6},{:.6},{:.5},{},{},{:.6},{:.6},{:.6},{:.6},{},{:.0},{:.0},{:.4},{},{:.4},{:.6}",
                m.key, m.scenario, k, x.players, x.paid, x.back, if x.paid > 0.0 { x.back / x.paid } else { 0.0 }, x.ahead as f64 / x.players.max(1) as f64, x.early_net, x.house_paid, x.house_net, x.house_share, x.whales, x.whales_ahead, x.vault_in, x.out_players, x.vault_end, x.worst_overdraw, x.live_end, x.burned, x.supply_end, x.peak_x, x.peak_day, x.end_x, x.fees
            );
        }
    }
    let mut cohorts_csv = String::from("model,scenario,cohort,players,back_per_near_p10,back_per_near_median,back_per_near_p90,share_ahead,net_per_run_near\n");
    let mut cohort_json = Vec::new();
    for m in &models {
        let seeds_n = m.runs.len().max(1) as f64;
        let mut rows = Vec::new();
        let mut add = |label: String, v: Vec<&Pl>| {
            if v.is_empty() {
                return;
            }
            let rs = sorted(v.iter().map(|p| p.ratio()).collect());
            let ahead = v.iter().filter(|p| p.net() > 0.0).count() as f64 / v.len() as f64;
            let net = v.iter().map(|p| p.net()).sum::<f64>() / seeds_n;
            let _ = writeln!(cohorts_csv, "{},\"{}\",{},{},{:.4},{:.4},{:.4},{:.4},{:.6}", m.key, m.scenario, label, v.len(), q(&rs, 0.1), q(&rs, 0.5), q(&rs, 0.9), ahead, net);
            rows.push(json!({"cohort": label, "players": v.len(), "back_per_near": [r(q(&rs, 0.1), 4), r(q(&rs, 0.5), 4), r(q(&rs, 0.9), 4)], "share_ahead": r(ahead, 4), "net_per_run": r(net, 4)}));
        };
        for qt in 0..4 {
            add(format!("arrivals quarter {}", qt + 1), m.players.iter().filter(|p| p.quarter == qt).collect());
        }
        for (a, b, label) in WEEKS {
            add(label.to_string(), m.players.iter().filter(|p| p.join_day >= a && p.join_day < b).collect());
        }
        cohort_json.push(json!({"model": m.key, "scenario": m.scenario, "cohorts": rows}));
    }

    // ---------- goals ----------
    let petri_all = |s: &str| get("petri", s).unwrap();
    let all_petri_runs: Vec<&RunM> = names.iter().flat_map(|(n, _)| petri_all(n).runs.iter()).collect();
    let player_petri_runs: Vec<&RunM> = with_players.iter().flat_map(|n| petri_all(n).runs.iter()).collect();
    let plain_runs: Vec<&RunM> = with_players.iter().flat_map(|n| get("plain", n).unwrap().runs.iter()).collect();
    let thin_runs: Vec<&RunM> = with_players.iter().flat_map(|n| get("plain-thin", n).unwrap().runs.iter()).collect();
    let count = |v: &[&RunM], f: &dyn Fn(&RunM) -> bool| v.iter().filter(|m| f(m)).count();
    let skill = |key: &str| -> (usize, usize, Vec<(String, f64, f64)>) {
        let mut rows = Vec::new();
        let mut ok = 0;
        for n in &with_players {
            let m = get(key, n).unwrap();
            let (a, b) = (m.kind_ratio(Kind::Methuselah), m.kind_ratio(Kind::Whale));
            if a > b {
                ok += 1;
            }
            rows.push((n.to_string(), a, b));
        }
        (ok, with_players.len(), rows)
    };
    let (sk_ok, sk_n, sk_rows) = skill("petri");
    let (psk_ok, _, psk_rows) = skill("plain");
    let (tsk_ok, _, _) = skill("plain-thin");
    let n_all = all_petri_runs.len();
    let n_pl = player_petri_runs.len();
    let house_ok = count(&all_petri_runs, &|m| m.house_net <= 0.0 && m.house_share < 0.02);
    let whale_ok = count(&player_petri_runs, &|m| m.whales_ahead == 0);
    let whale_runs = count(&player_petri_runs, &|m| m.whales > 0);
    let solvent = count(&all_petri_runs, &|m| m.worst_overdraw <= 0.0);
    let pyramid_ok = count(&player_petri_runs, &|m| m.early_net <= 0.0);
    let alive_ok = count(&all_petri_runs, &|m| m.live_end >= ALIVE_CELLS);
    let exact_ok = count(&all_petri_runs, &|m| m.residual == 0);
    let share_of_in = |m: &RunM, x: f64| if m.vault_in > 0.0 { x / m.vault_in } else { 0.0 };
    let to_players: Vec<f64> = player_petri_runs.iter().map(|m| share_of_in(m, m.out_players)).collect();
    let to_records: Vec<f64> = player_petri_runs.iter().map(|m| share_of_in(m, m.records)).collect();
    let in_vault: Vec<f64> = player_petri_runs.iter().map(|m| share_of_in(m, m.vault_end)).collect();
    let both = |a: usize, b: usize, n: usize| format!("{} of {} runs (thin curve {} of {})", a, n, b, n);
    let supply_ok = count(&player_petri_runs, &|m| m.burned > 0.0 && m.supply_end < pf(rm.max_supply));
    let lv: Vec<f64> = all_petri_runs.iter().map(|m| m.live_end as f64).collect();
    let hs: Vec<f64> = player_petri_runs.iter().map(|m| m.house_share).collect();
    let hn: Vec<f64> = all_petri_runs.iter().map(|m| m.house_net).collect();
    let en: Vec<f64> = player_petri_runs.iter().map(|m| m.early_net).collect();
    let pen: Vec<f64> = plain_runs.iter().map(|m| m.early_net).collect();
    let phn: Vec<f64> = plain_runs.iter().map(|m| m.house_net).collect();
    let burned: Vec<f64> = player_petri_runs.iter().map(|m| m.burned).collect();
    let od: Vec<f64> = all_petri_runs.iter().map(|m| m.worst_overdraw).collect();
    let pass = |ok: usize, n: usize| if ok == n { "PASS" } else { "MISS" };
    let goals = vec![
        json!({"id": 1, "goal": "The house only pays in", "pass_mark": "In every run the house strains end with no NEAR back (net <= 0) and less than 2% of the NEAR the vault paid players was theirs",
               "petri": format!("{} of {} runs; house net {:+.2} to {:+.2} NEAR, its part of payouts {:.2}% to {:.2}%", house_ok, n_all, lo(&hn), hi(&hn), 100.0 * lo(&hs), 100.0 * hi(&hs)),
               "plain": format!("the creator, buying the same NEAR at the same hours, ends ahead in {} ({:+.2} to {:+.2} NEAR)", both(count(&plain_runs, &|m| m.house_net > 0.0), count(&thin_runs, &|m| m.house_net > 0.0), plain_runs.len()), lo(&phn), hi(&phn)),
               "verdict": pass(house_ok, n_all)}),
        json!({"id": 2, "goal": "Owning the dish does not pay", "pass_mark": "No whale, split whale or lattice locker ends ahead in any run",
               "petri": format!("{} of {} runs with no such player ahead ({} runs had them)", whale_ok, n_pl, whale_runs),
               "plain": format!("a whale, split whale or locker ends ahead in {}", both(count(&plain_runs, &|m| m.whales_ahead > 0), count(&thin_runs, &|m| m.whales_ahead > 0), plain_runs.len())),
               "verdict": pass(whale_ok, n_pl)}),
        json!({"id": 3, "goal": "The vault never pays out more than it took in", "pass_mark": "On every day of every run, the NEAR the vault has paid players is at most the NEAR that has entered it",
               "petri": format!("{} of {} runs; the closest any day came: {:.2} NEAR under", solvent, n_all, -hi(&od)),
               "plain": "n/a (a curve pays only from its reserve)",
               "verdict": pass(solvent, n_all)}),
        json!({"id": 4, "goal": "Late money does not pay early money", "pass_mark": "In every run, the first quarter of arrivals does not end ahead as a group (their total net NEAR <= 0)",
               "petri": format!("{} of {} runs; first quarter's net {:+.2} to {:+.2} NEAR", pyramid_ok, n_pl, lo(&en), hi(&en)),
               "plain": format!("the first quarter ends ahead in {} ({:+.2} to {:+.2} NEAR)", both(count(&plain_runs, &|m| m.early_net > 0.0), count(&thin_runs, &|m| m.early_net > 0.0), plain_runs.len()), lo(&pen), hi(&pen)),
               "verdict": pass(pyramid_ok, n_pl)}),
        json!({"id": 5, "goal": "Skill beats size", "pass_mark": "In every scenario, the median R-pentomino player (0.5 NEAR) gets back more per NEAR than the median whale (3 NEAR)",
               "petri": format!("{} of {} scenarios; {}", sk_ok, sk_n, sk_rows.iter().map(|(n, a, b)| format!("{} {:.2} vs {:.2}", n, a, b)).collect::<Vec<_>>().join(", ")),
               "plain": format!("{} of {} scenarios (thin curve {} of {}); {}", psk_ok, sk_n, tsk_ok, sk_n, psk_rows.iter().map(|(n, a, b)| format!("{} {:.2} vs {:.2}", n, a, b)).collect::<Vec<_>>().join(", ")),
               "verdict": pass(sk_ok, sk_n)}),
        json!({"id": 6, "goal": "The dish stays alive", "pass_mark": format!("At least {} living cells (1% of the board) at day 60 in every run, the house-only dish included", ALIVE_CELLS),
               "petri": format!("{} of {} runs; {:.0} to {:.0} living cells", alive_ok, n_all, lo(&lv), hi(&lv)),
               "plain": "n/a",
               "verdict": pass(alive_ok, n_all)}),
        json!({"id": 7, "goal": "Every NEAR in the vault is accounted for", "pass_mark": "In every run, the NEAR that entered the vault equals, to the yoctoNEAR, what it paid players plus NEAR's storage for its tide and sale records plus what it still holds",
               "petri": format!("{} of {} runs exact; of what entered: {:.1}% to {:.1}% paid to players, {:.1}% to {:.1}% records, {:.1}% to {:.1}% still in the vault", exact_ok, n_all, 100.0 * lo(&to_players), 100.0 * hi(&to_players), 100.0 * lo(&to_records), 100.0 * hi(&to_records), 100.0 * lo(&in_vault), 100.0 * hi(&in_vault)),
               "plain": "n/a",
               "verdict": pass(exact_ok, n_all)}),
        json!({"id": 8, "goal": "Supply only falls", "pass_mark": "No PETRI is minted after launch and some is burned in every run with players",
               "petri": format!("{} of {} runs; {:.0} to {:.0} PETRI burned", supply_ok, n_pl, lo(&burned), hi(&burned)),
               "plain": "supply fixed, nothing burned",
               "verdict": pass(supply_ok, n_pl)}),
    ];

    // ---------- comparisons, every scenario ----------
    let mut compare = Vec::new();
    for n in &with_players {
        let p = get("petri", n).unwrap();
        let c = get("plain", n).unwrap();
        let t = get("plain-thin", n).unwrap();
        let row = |m: &Model| {
            json!({
                "players_back_share": r(m.back_share(), 4),
                "share_ahead": r(m.share_ahead(), 4),
                "first_quarter_back_per_near": r(m.quarter_ratio(0), 4),
                "last_quarter_back_per_near": r(m.quarter_ratio(3), 4),
                "first_quarter_ahead": r(m.quarter_ahead(0), 4),
                "last_quarter_ahead": r(m.quarter_ahead(3), 4),
                "first_quarter_net_per_run": r(med(&m.rv(&|x| x.early_net)), 4),
                "house_net_per_run": r(med(&m.rv(&|x| x.house_net)), 4),
                "house_paid_per_run": r(med(&m.rv(&|x| x.house_paid)), 4),
                "whales_ahead_runs": m.runs.iter().filter(|x| x.whales_ahead > 0).count(),
                "whale_back_per_near": r(m.kind_ratio(Kind::Whale), 4),
                "rpentomino_back_per_near": r(m.kind_ratio(Kind::Methuselah), 4),
                "skill_over_size": r(m.kind_ratio(Kind::Methuselah) / m.kind_ratio(Kind::Whale), 3),
                "first_quarter_ahead_runs": m.runs.iter().filter(|x| x.early_net > 0.0).count(),
                "runs": m.runs.len(),
                "coin_peak_vs_launch": r(med(&m.rv(&|x| x.peak_x)), 3),
                "coin_day60_vs_launch": r(med(&m.rv(&|x| x.end_x)), 3),
                "platform_fees_per_run": r(med(&m.rv(&|x| x.fees)), 4),
            })
        };
        compare.push(json!({"scenario": n, "petri": row(p), "plain": row(c), "plain_thin": row(t)}));
    }

    // ---------- controls ----------
    let mut controls_csv = String::from("model,scenario,runs,players_back_share,share_ahead,vault_paid_players_near,vault_day60_near,house_share_of_payouts,rpentomino_back_per_near,whale_back_per_near,whales_ahead_runs,first_quarter_net_near,live_day60,petri_burned\n");
    let mut controls_json = Vec::new();
    let mut keys: Vec<(&str, &str, &str)> = vec![("petri", "Petri as launched", "every rule on (contract/launch-rules-mainnet.json)")];
    for c in CONTROLS.iter() {
        keys.push((c.key, c.name, c.what));
    }
    keys.push(("plain", "Plain memecoin", "the same players and NEAR in a bonding-curve coin with no Life, tides or burn"));
    keys.push(("plain-thin", "Plain memecoin, thin curve", "the same, on a curve a tenth as deep (20 NEAR virtual)"));
    for (key, name, what) in &keys {
        let mut per = Vec::new();
        for n in &with_players {
            let Some(m) = get(key, n) else { continue };
            let row = (
                m.back_share(),
                m.share_ahead(),
                med(&m.rv(&|x| x.out_players)),
                med(&m.rv(&|x| x.vault_end)),
                med(&m.rv(&|x| x.house_share)),
                m.kind_ratio(Kind::Methuselah),
                m.kind_ratio(Kind::Whale),
                m.runs.iter().filter(|x| x.whales_ahead > 0).count(),
                med(&m.rv(&|x| x.early_net)),
                med(&m.rv(&|x| x.live_end as f64)),
                med(&m.rv(&|x| x.burned)),
            );
            let _ = writeln!(controls_csv, "{},\"{}\",{},{:.4},{:.4},{:.4},{:.4},{:.5},{:.4},{:.4},{},{:.4},{:.0},{:.0}", key, n, m.runs.len(), row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9, row.10);
            per.push(json!({"scenario": n, "runs": m.runs.len(), "players_back_share": r(row.0, 4), "share_ahead": r(row.1, 4), "vault_paid_players": r(row.2, 3), "vault_day60": r(row.3, 3), "house_share": r(row.4, 5), "rpentomino_back_per_near": r(row.5, 4), "whale_back_per_near": r(row.6, 4), "whales_ahead_runs": row.7, "first_quarter_net": r(row.8, 3), "live_day60": row.9, "burned": r(row.10, 0)}));
        }
        let petri = models.iter().find(|m| m.key == *key).map(|m| m.petri).unwrap_or(true);
        controls_json.push(json!({"key": key, "name": name, "what": what, "petri": petri, "scenarios": per}));
    }

    // ---------- headline.md ----------
    let f = |c: &Value, k: &str, x: &str| c[k][x].as_f64().unwrap_or(f64::NAN);
    let mut md = String::new();
    let _ = writeln!(md, "# Goals, controls and a plain memecoin: the run's own numbers\n");
    let _ = writeln!(md, "Generated by `cargo run --release -- {} econ2 --seeds {}` from sim/: {} seeds of each sixty-day scenario on the mainnet launch rules (seeds 0-{} of the streams behind sim/out-60d and sim/out-econ). Net NEAR and back per NEAR: what a player took out, is owed and still holds (valued at what selling it would pay at day 60), against everything it put in. The plain memecoin replays the same players' NEAR on the same days (sim/src/plain.rs). Medians over players pooled across seeds unless a range is given; every player, cohort and run is in players.csv, cohorts.csv, runs.csv and results.json.\n", out_dir, seeds, seeds, seeds - 1);
    let _ = writeln!(md, "## Headline, every scenario\n\n| Scenario | First quarter of arrivals ends ahead (runs), Petri / plain / thin | First quarter's net NEAR per run, Petri / plain / thin | R-pentomino player's back per NEAR over a whale's, Petri / plain / thin |\n|---|---|---|---|");
    for c in &compare {
        let _ = writeln!(
            md,
            "| {} | {} / {} / {} of {} | {:+.2} / {:+.2} / {:+.2} | {:.2}x / {:.2}x / {:.2}x |",
            c["scenario"].as_str().unwrap(),
            c["petri"]["first_quarter_ahead_runs"],
            c["plain"]["first_quarter_ahead_runs"],
            c["plain_thin"]["first_quarter_ahead_runs"],
            c["petri"]["runs"],
            f(c, "petri", "first_quarter_net_per_run"),
            f(c, "plain", "first_quarter_net_per_run"),
            f(c, "plain_thin", "first_quarter_net_per_run"),
            f(c, "petri", "skill_over_size"),
            f(c, "plain", "skill_over_size"),
            f(c, "plain_thin", "skill_over_size"),
        );
    }
    let _ = writeln!(md, "\n## Goals\n\n| # | Goal | Pass mark | Petri | Plain memecoin | Verdict |\n|---|---|---|---|---|---|");
    for g in &goals {
        let _ = writeln!(md, "| {} | {} | {} | {} | {} | {} |", g["id"], g["goal"].as_str().unwrap(), g["pass_mark"].as_str().unwrap(), g["petri"].as_str().unwrap(), g["plain"].as_str().unwrap(), g["verdict"].as_str().unwrap());
    }
    let _ = writeln!(md, "\n## Who is paid by whom, every scenario\n\n| Scenario | Model | First quarter of arrivals: net NEAR per run | House strains or creator: net NEAR per run (put in) | Whale back per NEAR | R-pentomino back per NEAR | Runs a whale, split whale or locker ended ahead |\n|---|---|---|---|---|---|---|");
    for c in &compare {
        for (label, k) in [("Petri", "petri"), ("Plain memecoin", "plain"), ("Plain, thin curve", "plain_thin")] {
            let _ = writeln!(
                md,
                "| {} | {} | {:+.2} | {:+.3} ({:.3}) | {:.3} | {:.3} | {} of {} |",
                c["scenario"].as_str().unwrap(),
                label,
                f(c, k, "first_quarter_net_per_run"),
                f(c, k, "house_net_per_run"),
                f(c, k, "house_paid_per_run"),
                f(c, k, "whale_back_per_near"),
                f(c, k, "rpentomino_back_per_near"),
                c[k]["whales_ahead_runs"],
                c[k]["runs"]
            );
        }
    }
    let _ = writeln!(
        md,
        "\nThe plain coin's price, median of seeds: {}.",
        compare
            .iter()
            .map(|c| format!("{} peaks at {:.2}x launch and stands at {:.2}x on day 60 (thin curve {:.2}x, {:.2}x)", c["scenario"].as_str().unwrap(), f(c, "plain", "coin_peak_vs_launch"), f(c, "plain", "coin_day60_vs_launch"), f(c, "plain_thin", "coin_peak_vs_launch"), f(c, "plain_thin", "coin_day60_vs_launch")))
            .collect::<Vec<_>>()
            .join("; ")
    );
    let _ = writeln!(md, "\n## One rule off at a time\n\nThe same seeds, so the same arrivals and budgets. Scenario medians, boom / steady / decline / whale siege.\n\n| Dish | What changes | Players' NEAR back | Players ahead | NEAR the vault paid players | NEAR left in the vault, day 60 | House part of payouts | R-pentomino vs whale back per NEAR | Runs a whale or locker ended ahead | Living cells, day 60 | PETRI burned |\n|---|---|---|---|---|---|---|---|---|---|---|");
    for c in controls_json.iter().filter(|c| c["petri"].as_bool().unwrap()) {
        let sc = c["scenarios"].as_array().unwrap();
        let col = |g: &dyn Fn(&Value) -> String| sc.iter().map(g).collect::<Vec<_>>().join(" / ");
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            c["name"].as_str().unwrap(),
            c["what"].as_str().unwrap(),
            col(&|s| format!("{:.1}%", 100.0 * s["players_back_share"].as_f64().unwrap())),
            col(&|s| format!("{:.1}%", 100.0 * s["share_ahead"].as_f64().unwrap())),
            col(&|s| format!("{:.1}", s["vault_paid_players"].as_f64().unwrap())),
            col(&|s| format!("{:.2}", s["vault_day60"].as_f64().unwrap())),
            col(&|s| format!("{:.2}%", 100.0 * s["house_share"].as_f64().unwrap())),
            col(&|s| format!("{:.2} vs {:.2}", s["rpentomino_back_per_near"].as_f64().unwrap_or(f64::NAN), s["whale_back_per_near"].as_f64().unwrap_or(f64::NAN))),
            col(&|s| format!("{}", s["whales_ahead_runs"])),
            col(&|s| format!("{:.0}", s["live_day60"].as_f64().unwrap())),
            col(&|s| format!("{:.0}", s["burned"].as_f64().unwrap())),
        );
    }

    let results = json!({
        "generated": format!("sim/src/econ2.rs: cargo run --release -- {} econ2 --seeds {} (mainnet launch rules, 60 days, seeds 0-{} of each days60 scenario stream)", out_dir, seeds, seeds - 1),
        "seeds": seeds,
        "alive_cells": ALIVE_CELLS,
        "plain_coin": {
            "curve": "constant product with virtual NEAR (x * y = K)", "launch_price_near": r(plain::Curve::like_petri(rm).price(), 6),
            "virtual_near": nf(plain::Curve::like_petri(rm).v0), "thin_virtual_near": r(nf(plain::Curve::like_petri(rm).v0 / 10), 3),
            "fee_bps": plain::FEE_BPS, "trade_gas_near": r(nf(plain::trade_gas()), 6), "registration_near": r(nf(plain::registration()), 5), "min_buy_near": nf(plain::MIN_BUY),
            "holder": "take profit at 1.5x-3x of NEAR put in; stop loss at 0.5x-0.8x a day after its last buy; sells 3-21 days after its last buy regardless",
            "flipper": "tide snipers and buy-and-sell-back players sell at the first hourly check after each buy",
            "creator": "the house strains' NEAR, bought when they paid it; sells at 2x or 14 days after its last buy",
        },
        "goals": goals,
        "compare": compare,
        "controls": controls_json,
        "cohorts": cohort_json,
    });
    fs::write(format!("{}/results.json", out_dir), serde_json::to_string_pretty(&results).unwrap() + "\n").unwrap();
    fs::write(format!("{}/headline.md", out_dir), md).unwrap();
    fs::write(format!("{}/players.csv", out_dir), players_csv).unwrap();
    fs::write(format!("{}/runs.csv", out_dir), runs_csv).unwrap();
    fs::write(format!("{}/cohorts.csv", out_dir), cohorts_csv).unwrap();
    fs::write(format!("{}/controls.csv", out_dir), controls_csv).unwrap();
    fs::write(format!("{}/coin-days.csv", out_dir), coin_csv).unwrap();
    eprintln!("econ2: {} models x scenarios in {:.0} s", models.len(), t0.elapsed().as_secs_f64());
}
