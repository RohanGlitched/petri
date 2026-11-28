// The facts the site states in more than one place: the product's name, the contract version both dishes run, the
// build, the test counts and what /verify reports. Every page, the docs and llms.txt read them from here, so a version
// bump is one edit. `node scripts/check-facts.mjs` fails the build if an older figure is written out by hand anywhere.

/** The product. The coin is PETRI; the dish is where it lives. */
export const PRODUCT = "Petri Dish";
export const COIN = "PETRI";
export const TAGLINE = "a memecoin that is alive";
/** The tagline as a sentence, for headings and the title bar. */
export const TAGLINE_SENTENCE = "A memecoin that is alive.";

/** The contract version both dishes run (mainnet petri-dish.near, testnet petri-v6.testnet). */
export const CONTRACT_VERSION = "v6.5";
/** The commit both dishes were built from, as their NEP-330 metadata names it. */
export const BUILD_COMMIT = "27a59761af835f2278b7cf28676c3acf0fdda538";
export const BUILD_COMMIT_SHORT = BUILD_COMMIT.slice(0, 7);
/** `cargo near build reproducible-wasm` at BUILD_COMMIT; the code hash of both contract accounts. */
export const CODE_HASH = "CFSKarjkzmD6a3ryQy7ZWFjYXGK8tpAQa6ofKyt3MXRD";
/** Size of that wasm in bytes. */
export const WASM_BYTES = 617_238;
/** The day both dishes last started again from generation 0 (on v6.4); v6.5 was a code-only upgrade over that state, on UPGRADED. */
export const RELAUNCHED = "4 November 2026";
export const UPGRADED = "10 November 2026";

/** The `version` of the contract's own NEP-297 events. */
export const EVENT_VERSION = `${CONTRACT_VERSION.slice(1)}.0`;

/** `cargo test -p petri-contract` and `cargo test -p petri-core` at BUILD_COMMIT. */
export const TESTS = { contract: 152, core: 37, total: 152 + 37 };

/** What /verify shows (web/src/lib/replay.ts, counted on a live run): 43 checks, the code hash among them, plus one row
 * on the contract's full-access keys (mainnet: 0 since LOCKED; testnet: the one key the team keeps for fixes). */
export const VERIFY = { checks: 43, notes: 1 };
/** What `node scripts/verify.mjs` prints: the same ground with some rows split finer, plus the history chain, board hash
 * and code hash read again at the pinned block from FastNEAR and dRPC on their own: 46 checks, then the key row
 * (mainnet: "PASS Full-access keys 0"; testnet: a note on the key the team keeps). */
export const VERIFY_CLI_CHECKS = 46;
export const VERIFY_CLI_ROWS = VERIFY_CLI_CHECKS + 1;
/** What `node scripts/verify-tee.mjs latest --net mainnet` prints for a DeepSeek V4.1 Flash move (run on 28 November):
 * 48 PASS lines (the enclave's signature, the TDX quote of every replica, the pinned image and compose file), then VERIFIED. */
export const VERIFY_TEE_CHECKS = 48;

/** The living slides' purse (purse/): `cargo test` in purse/ runs the purse's, the factory's and the JSON kit's tests.
 * The v2 purse every factory-sealed slide runs is PURSE.bytes; the first purses (v1: mainnet slide 14, testnet slides
 * 1 and 2) keep their older, smaller code, PURSE.v1Bytes, since a purse's code is immutable. */
export const PURSE = { tests: { purse: 18, factory: 6, json: 2, total: 18 + 6 + 2 }, bytes: 30_879, v1Bytes: 29_404 };

/** The mainnet lock: petri-dish.near's only full-access key was deleted on this day, after a final verify (Everything
 * matches, 5,016 generations, 4 tides). The account has 0 access keys, so its code, rules and NEAR can never change. The
 * testnet dish keeps its key so a bug there can still be fixed. */
export const LOCKED = {
  date: "10 November 2026",
  short: "10 Nov",
  tx: "Dsn8BxvX1goYvUAKVpmNPJ98PsVa5mAXgSwA28WQpaeR",
  url: "https://nearblocks.io/txns/Dsn8BxvX1goYvUAKVpmNPJ98PsVa5mAXgSwA28WQpaeR",
} as const;

/** Petri against a plain bonding-curve memecoin with the same players, NEAR and days: `cargo run --release -- out-econ2
 * econ2 --seeds 10` from sim/ (sim/out-econ2/headline.md, docs/ECONOMICS.md). Four sixty-day scenarios (boom, steady,
 * decline, whale siege), ten seeds each. `runs` is how many of the 40 runs the first quarter of arrivals ended ahead as a
 * group; `skill` is the range over scenarios of the median R-pentomino player's NEAR back per NEAR over the median
 * 3-NEAR whale's. */
export const ECON = {
  runs: 40,
  scenarios: 4,
  seeds: 10,
  firstQuarterAhead: { petri: 0, plain: 40 },
  skill: { petri: [1.45, 2.38], plain: [0.64, 0.96] },
  command: "cargo run --release -- out-econ2 econ2 --seeds 10",
} as const;

/** The finalist film on YouTube. */
export const FILM = { url: "https://youtu.be/e0xljOFMOEw", seconds: 80 } as const;
