// Petri against a plain bonding-curve memecoin: the same simulated players, NEAR and days on both (sim/out-econ2). The
// figures live in lib/facts.ts (ECON); docs/ECONOMICS.md has the method and every number behind them.

import { ECON } from "@/lib/facts";
import { REPO } from "@/lib/config";
import { Command } from "@/components/site/Command";
import s from "./compare.module.css";

const WORDS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
const word = (n: number) => WORDS[n] ?? String(n);
const x = (v: number) => `${v.toFixed(2)}x`;
const range = ([a, b]: readonly number[]) => `${x(a)} to ${x(b)}`;

export function PlainCompare({ id }: { id?: string }) {
  const rows = [
    {
      ask: "The first quarter of buyers ends ahead",
      petri: `${ECON.firstQuarterAhead.petri} of ${ECON.runs}`,
      plain: `${ECON.firstQuarterAhead.plain} of ${ECON.runs}`,
      unit: "runs",
    },
    {
      ask: "Per NEAR put in, a skilled R-pentomino player gets back this many times what a 3‑NEAR whale gets",
      petri: range(ECON.skill.petri),
      plain: range(ECON.skill.plain),
      unit: "by scenario, medians",
    },
  ];
  return (
    <article className={s.card} id={id} aria-labelledby={id ? `${id}-title` : undefined}>
      <header className={s.head}>
        <p className={s.kicker}>Simulation results</p>
        <h3 className={s.title} id={id ? `${id}-title` : undefined}>Petri against a plain memecoin</h3>
        <p className={s.lede}>
          Same players, same NEAR, same days, from the simulation that runs the contract&rsquo;s own Rust core: {word(ECON.scenarios)} sixty-day
          scenarios (boom, steady, decline, whale siege), {word(ECON.seeds)} seeds each, replayed once on Petri and once on a plain bonding-curve coin.
        </p>
      </header>
      <dl className={s.rows}>
        <div className={s.colHead} aria-hidden="true">
          <span />
          <span>Petri</span>
          <span>Plain memecoin</span>
        </div>
        {rows.map((r) => (
          <div key={r.ask} className={s.row}>
            <dt>
              {r.ask} <span className={s.unit}>({r.unit})</span>
            </dt>
            <dd className={s.petri}>
              <span className={s.who}>Petri</span>
              <b className="num">{r.petri}</b>
            </dd>
            <dd className={s.plain}>
              <span className={s.who}>Plain memecoin</span>
              <b className="num">{r.plain}</b>
            </dd>
          </div>
        ))}
      </dl>
      <Command text={ECON.command} label="Run it again, in sim/ (about 5 minutes on 12 threads)" />
      <p className={s.foot}>
        <a href={`${REPO}/blob/main/docs/ECONOMICS.md`}>docs/ECONOMICS.md</a>: the method, eight goals with their pass marks, and every number,
        with each player&rsquo;s row in <a href={`${REPO}/tree/main/sim/out-econ2`}>sim/out-econ2</a>.
      </p>
    </article>
  );
}
