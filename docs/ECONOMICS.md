# Who wins, and who pays

## The headline: Petri against a plain memecoin

Same players, same NEAR, same days. On a plain bonding-curve memecoin, **the first quarter of buyers ends ahead in
40 of 40 runs**, taking +4.3 to +23.6 NEAR a run (median by scenario) out of the other buyers' NEAR. **On Petri: 0 of
40.** And on Petri, **an R-pentomino player gets back 1.45x to 2.38x as much per NEAR as a 3-NEAR whale**; on the plain
memecoin, with the same players and the same NEAR, 0.64x to 0.96x.

| Scenario | First quarter of arrivals ends ahead, Petri / plain memecoin | NEAR the plain coin's first quarter takes from later buyers, per run | R-pentomino player's back per NEAR over a whale's, Petri / plain memecoin |
|---|---|---|---|
| boom | 0 / 10 of 10 runs | +23.64 | **1.61x** / 0.72x |
| steady | 0 / 10 of 10 runs | +4.34 | **2.38x** / 0.96x |
| decline | 0 / 10 of 10 runs | +4.78 | **1.45x** / 0.64x |
| whale siege | 0 / 10 of 10 runs | +5.83 | **1.45x** / 0.79x |

On a coin a tenth as deep (the thin curve below), the plain coin's first quarter takes +11.9 to +40.6 NEAR a run, again
in 40 of 40 runs, and its R-pentomino players get 0.84x to 1.06x what its whales get. Every figure is reproducible with
one command:

```text
cd sim
cargo run --release -- out-econ2 econ2 --seeds 10    # about 5 minutes on 12 threads
```

It writes [`sim/out-econ2`](../sim/out-econ2): `headline.md`, `results.json`, and per player, run, cohort and control
CSVs.

### Goals and verdicts

Each goal has a pass mark. "Run" is one seed of one sixty-day scenario: 50 runs on Petri (five
scenarios x ten seeds), 40 with outside players.

| # | Goal | Pass mark | Petri | Plain memecoin, same players | Verdict |
|---|---|---|---|---|---|
| 1 | The house only pays in | In every run the house strains take no NEAR back, and under 2% of what the vault paid players was theirs | 50 of 50 runs: the strains put in 2.16 to 2.50 NEAR and take none back; 0.74% to 1.76% of payouts was their NEAR | The creator, buying with the same NEAR at the same hours, ends ahead in 18 of 40 runs (thin curve: 40 of 40) | **PASS** |
| 2 | Owning the dish does not pay | No whale, split whale or lattice locker ends ahead in any run | 40 of 40 runs | A whale, split whale or locker ends ahead in 40 of 40 runs | **PASS** |
| 3 | The vault never pays out more than it took in | On every day of every run, NEAR paid to players is at most the NEAR that entered the vault | 50 of 50 runs | n/a: a curve pays only from its reserve | **PASS** |
| 4 | Late money does not pay early money | In every run the first quarter of arrivals does not end ahead as a group | 40 of 40 runs | The first quarter ends ahead in 40 of 40 runs, +2.93 to +26.12 NEAR | **PASS** |
| 5 | Skill beats size | In every scenario the median R-pentomino player (0.5 NEAR) gets back more per NEAR than the median whale (3 NEAR) | 4 of 4 scenarios: 0.80 vs 0.50, 0.75 vs 0.32, 0.72 vs 0.50, 0.69 vs 0.48 | 0 of 4 (thin curve: 2 of 4) | **PASS** |
| 6 | The dish stays alive | At least 164 living cells (1% of the board) at day 60 in every run, the house-only dish included | 50 of 50 runs: 341 to 1,364 living cells | n/a | **PASS** |
| 7 | Every NEAR in the vault is accounted for | NEAR in = NEAR paid to players + NEAR's storage for the tide and sale records + NEAR still in the vault, to the yoctoNEAR, in every run | 50 of 50 runs exact: 90.5% to 97.8% of what entered was paid to players, 2.2% to 5.0% paid for records, the rest is still in the vault | n/a | **PASS** |
| 8 | Supply only falls | No PETRI minted after launch, and some burned in every run with players | 40 of 40 runs: 74,642 to 158,663 PETRI burned | Supply fixed, nothing burned | **PASS** |

### What each rule buys: one rule off at a time

The same dish, seeds and players (so the same arrivals and budgets) with one rule switched off. Medians per scenario,
boom / steady / decline / whale siege.

| Dish | What changes | What happens |
|---|---|---|
| **Petri as launched** | every rule on | Players get back 53.0 / 47.7 / 53.6 / 52.1% of their NEAR; the vault pays players 133.4 / 76.4 / 65.1 / 59.0 NEAR and holds 0 to 0.31 at day 60; R-pentomino players get back 0.80 / 0.75 / 0.72 / 0.69 per NEAR, whales 0.50 / 0.32 / 0.50 / 0.48 |
| **No tides** | `tide_bps` = 0: the vault's NEAR leaves only through the sell-back | Tides are what return a boom's NEAR: without them a boom's players get back 41.0% instead of 53.0%, 32.2 NEAR is still in the vault at day 60, and the boom's R-pentomino players get back 0.33 per NEAR instead of 0.80 |
| **No burn** | `burn_bps` = 0: a planting's PETRI all goes back to the agar | Players' NEAR is the same to within 0.3 points in every scenario, and supply stops falling (20 to 168 PETRI burned instead of 77,353 to 153,119): the burn costs players nothing in NEAR |
| **No payback pricing** | `payback` = 0: every cell costs the 0.5 PETRI floor | Fewer players end ahead (2.3 / 0.7 / 0.8 / 0.1% instead of 3.6 / 1.2 / 2.5 / 0.1%), players get back up to 2.0 points less, and 27% to 43% less PETRI is burned: pricing a cell at what it earns is what lets good play pull ahead |
| **No house strains** | the strains hold no NEAR and never join | Players' NEAR moves by at most 0.8 points (52.7 / 47.0 / 53.0 / 51.3%) and still no whale or locker ends ahead: the house is not what pays players |

No control lets a whale, split whale or locker end ahead in any run, and in every one the R-pentomino players get back
more per NEAR than the whales.

### Method

- **The runs.** The five sixty-day scenarios of [`sim/out-60d`](../sim/out-60d) on the mainnet launch rules, ten seeds
  each, with the seeds of [`sim/out-econ`](../sim/out-econ): every generation stepped with petri-core, the contract's
  own Rust core. The bookkeeping this adds only reads the run: `days60 --seeds 5` still reproduces `out-60d` byte for
  byte.
- **The plain memecoin** (`sim/src/plain.rs`). What most memecoins are: a fixed supply on a constant-product bonding
  curve with virtual NEAR (`x * y = K`, the pump.fun shape), buys and sells both on the curve, a 1% fee on every trade
  to the launch platform, and no Life, tides, burn or vault. It launches at PETRI's own price, 0.0002 NEAR, with
  PETRI's depth (200 NEAR of virtual NEAR); the thin curve has 20. Each trade pays 0.00029 NEAR of gas and the first
  pays the token account's 0.00125 NEAR registration.
- **The same players, the same NEAR.** Every outside player with NEAR of its own (sponsored guests have none) puts into
  the coin the NEAR it paid into the dish in that run (attached and gas), on the same days, from the hour it joined;
  a day's NEAR under 0.005 waits for the next day's. The five house strains' NEAR becomes the creator's buys, at the
  hours they paid it.
- **How the coin's players behave.** The typical memecoin pattern of early buyers selling into late buyers. A holder
  sells everything once its bag is worth its take-profit multiple of what it put in (drawn from 1.5x to 3x), or once,
  a day after its last buy, it is worth less than its stop-loss share (0.5x to 0.8x), or 3 to 21 days after its last
  buy whatever the price. Tide snipers and buy-and-sell-back players flip: they sell an hour after each buy. The
  creator sells at 2x, or 14 days after its last buy. In every scenario the coin's median price rises and falls back: a
  boom's coin peaked at 2.71x its launch price (thin curve 12.8x) and stood at 1.00x on day 60.
- **Net NEAR** is the definition below, for both: NEAR taken out, owed, and tokens still held at what selling them
  would pay at day 60, minus everything put in. "First quarter" is the first 25% of a run's outside players by the
  time they joined; the whole-run figures and every cohort by arrival quarter and by week are in `cohorts.csv`.
- **The controls** change one rule in `contract/launch-rules-mainnet.json` through the simulator's `Rules::with`
  (`tide_bps`, `burn_bps`, `payback`), or give the house strains no NEAR, and run the same seeds.
- **Tests.** `cd sim && cargo test`: the plain coin's launch price, that a round trip loses only the fees, that the
  curve never pays out more than it holds and its books balance to the yoctoNEAR, that early buyers are paid by late
  ones, the buy schedule, flippers and seed determinism.

## Who wins and who pays, player by player

Petri is an arcade game with a burn: **nobody extracts, and the house only pays in.** Every tide pays the vault's NEAR
to the colonies that earned that hour, so skill moves NEAR between players, and half of every planting's PETRI is
burned. This page shows, from the simulator's own runs, where players' NEAR goes, who pays the tides, and why owning
the dish does not pay.

- **The house only pays in.** The five house strains are never fed and never paid. 98.3% to 99.2% of everything the
  vault paid players was other players' NEAR; the rest was the house's own.
- **Owning the dish does not pay.** No whale, split whale or lattice locker came out ahead in any of the 40 runs, which
  matches the 1,000-season bench in [`sim/out-60d`](../sim/out-60d/README.md) (0 of 1,000 attacker seasons ahead).
- **The vault pays back what reaches it.** About 55% of every NEAR players put in reaches the vault, and the tides pay
  it back out to the colonies alive and earning: by day 60 the vault held 0 to 0.31 NEAR (medians).
- **Skill wins.** The players who come out ahead are the ones whose cells live long and wide at tide time, mostly
  R-pentomino players.

Every number from here on comes from one run, committed in [`sim/out-econ`](../sim/out-econ):

```text
cd sim
cargo run --release -- out-econ econ --seeds 10
```

## Method

- **The runs.** The five sixty-day scenarios of [`sim/out-60d`](../sim/out-60d) (boom, steady, decline, whale siege,
  strains only) on the mainnet launch rules, ten seeds each. Scenario *i* uses seeds `(600 + i) * 1000 + k`, k = 0..9;
  k = 0..4 are exactly the runs behind `out-60d` (re-running `days60 --seeds 5` with this code reproduces its CSV,
  JSON and headline byte for byte). Every one of the 345,600 generations is stepped with petri-core, the contract's own
  Rust core; every planting is priced, every tide split and every sale quoted by the same functions.
- **The players.** Scripted kinds with fixed budgets (`sim/src/world.rs`, `Kind`): penny players (0.01 NEAR join, 0.05
  in all), builders, defenders and raiders (0.05 join, 0.25 in all), R-pentomino players (0.1 / 0.5), tide snipers,
  buy-and-sell-back players (0.2 NEAR of PETRI, never plant), whales (2 / 3 NEAR), and in the whale siege a 10-colony
  split whale and lattice lockers; sponsored guests play on 0.05 NEAR of someone else's credit. The five house strains
  play on the budgets the simulator gives them on mainnet (0.55 NEAR each, `sim/src/main.rs`).
- **Net NEAR.** For each player: NEAR it took out (tide NEAR claimed, PETRI sold back, bounties), plus NEAR still owed
  to it, plus the PETRI it still holds at day 60 valued at the sell-back quote then, minus all the NEAR it attached and
  all its gas. "Ahead" means that is above zero.
- **Who paid the vault's payouts.** The vault is one pool. Every NEAR that leaves it (tide shares, bounties,
  sell-backs, a tide's storage) is drawn pro rata from what is in it, so the house's part of each payout is the house's
  part of the vault at that moment. Whatever the convention, the house cannot have paid more than it put in: about 1
  NEAR in every scenario, against 59 to 133 NEAR paid out.

## Scenario by scenario

Medians over ten seeds; outside players with their own NEAR (guests aside).

| Scenario | Players | NEAR the vault paid players | Of it, the house's | Players' NEAR went: vault / storage / gas |
|---|---|---|---|---|
| boom | 5,220 | 133.43 | 0.78% | 56% / 32% / 11% |
| steady | 2,610 | 76.42 | 1.33% | 51% / 36% / 13% |
| decline | 2,610 | 65.07 | 1.47% | 57% / 32% / 11% |
| whale siege | 1,370 | 59.04 | 1.71% | 55% / 33% / 12% |

In the fifth scenario, strains only, the house plays alone and is never paid: no tide pays a house strain, and its NEAR
stays in the vault.

### Who wins

Players whose cells live long and wide at tide time, mostly R-pentomino players; tide snipers, defenders, builders and
raiders come out ahead in some runs too. The top tenth of R-pentomino players in a boom ended about +0.39 NEAR or
better on 0.5 (p90).

Owning the dish does not pay: no whale, split whale or locker came out ahead in any of the 40 runs (whales ended 1.6 to
3.0 NEAR down, median), which matches the 1,000-season bench in `sim/out-60d`. Sponsored guests risk no NEAR of their
own and win credit that stays in the dish.

### Where players' NEAR goes

Of every NEAR outside players paid, about **55% reached the vault (51 to 57%), 32 to 36% paid the storage of their own
records and 11 to 13% was gas.** The vault hands back nearly all it takes in: by day 60 it held 0 to 0.31 NEAR
(medians), having paid 59 to 133 NEAR to the colonies alive at each tide. The storage is NEAR's price for the bytes a
player's own moves write (its colony record, every planting and purchase in the permanent ledger). The burn is in PETRI,
not NEAR: about 15% of all PETRI (153,119 of 1,000,000, median) is burned in sixty days of a boom.

### The house only pays in

The five strains bring 2.25 to 2.42 NEAR in all, of which about 1.0 reaches the vault, and they are never paid: **0.78%
to 1.71% of everything the vault paid players was the house's NEAR; 98.3% to 99.2% was other players'.** The tides do
not depend on the house either: once the strains stopped buying (day 6 or 7, median), the vault paid players 4.7
(decline) to 63.3 (steady) NEAR more, at least 99.8% of it players' NEAR.

### The storage share is the price of full replay

Every planting, purchase, sale, tide, claim, slide and pact is written into the contract's own ledger, and each colony's
numbers stay in its record, so that `scripts/verify.mjs` and `/verify` can rebuild every PETRI and every yoctoNEAR from
generation 0 with nothing but NEAR RPC: no indexer, no archive node and no trust in the team. NEAR prices that state at
1 NEAR per 100 KB, and the player whose move writes the bytes pays for them. A small planting stores about 150 to 400
bytes (its ledger entry of 103 bytes plus 2 a cell, its index, its cells on the board and its note;
`sim/src/model.rs`), 0.0015 to 0.004 NEAR.

### A run on the vault

The agar sells on a curve and buys back at `sell_bps` = 50% of the curve's price, never paying more than the vault's
pro-rata share for the PETRI outside the agar, and at most 10% of the vault between two tides. One exit cannot drain the
others, and the vault's NEAR keeps going to the colonies that earn it at the tides.

## Method notes

- **The simulator steps petri-core**, whose formulas for price, feed, burn, tides and the sell-back are the ones the
  live v6.5 contract uses. It mirrors the contract's v6.1 book-keeping; v6.2 to v6.5 changed when a colony counts as
  having attached NEAR (at least `min_join` net of storage in one call), which players who join with 0.05 NEAR or more
  already meet.
- **Gas is modelled** from NEAR's fee schedule plus an estimate of the wasm each call runs (`sim/src/model.rs`);
  storage is the exact byte count of the v6.1 layout.
- **PETRI held at the end is valued at the full sell-back quote**, without the 10% allowance per tide period. That can
  only flatter large holders, and still no whale, split whale or locker came out ahead.
- **The pro-rata split of payouts** is a convention for a fungible pool; the bound above (the house put about 1 NEAR
  into the vault) holds whatever the convention.
- **Sybil attacks are measured in their own run** (`sim/out-v6.1`, `cargo run --release -- out-v6.1 all --seeds 8`):
  with the kept-PETRI rule the vault paid 0.0000 NEAR for PETRI farmed before a first NEAR (see RULES.md, Kept PETRI).
