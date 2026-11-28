// The one-command TEE check, beside the live claims: scripts/verify-tee.mjs on the newest AI strain move on mainnet,
// from public data alone: VERIFY_TEE_CHECKS PASS lines (lib/facts.ts), ending VERIFIED.

import { REPO } from "@/lib/config";
import { VERIFY_TEE_CHECKS as TEE_CHECKS } from "@/lib/facts";
import { NEARAI_MODEL } from "@/lib/strains";
import { Command } from "@/components/site/Command";
import s from "./proof.module.css";

const COMMAND = `git clone ${REPO}
cd petri && npm ci --prefix agents && node scripts/verify-tee.mjs latest --net mainnet`;

export function TeeCheck() {
  return (
    <article className={s.teeCheck} id="tee-check" aria-labelledby="tee-check-title">
      <div className={s.teeText}>
        <p className={s.kicker} style={{ margin: 0 }}>One command</p>
        <h3 className="h3" id="tee-check-title">Check the newest AI strain move yourself</h3>
        <p>
          {TEE_CHECKS} checks on the newest AI strain move: the enclave&rsquo;s signature over the exact request and answer, Intel TDX quote of every
          replica, the pinned machine image and production compose file, ending <b>VERIFIED</b>.
        </p>
        <p className={s.teeModel}>
          The model: NEAR AI Cloud&rsquo;s DeepSeek V4.1 Flash (<code>{NEARAI_MODEL}</code>) since 28 November, GLM (<code>z-ai/glm-5.3-flash</code>)
          before.
        </p>
      </div>
      <div className={s.teeCmd}>
        <Command text={COMMAND} label="In a terminal, with Node 20 or later" />
        <p className={s.teeLinks}>
          <a href={`${REPO}/blob/main/docs/TEE.md`}>What it proves and what stays trusted</a> &middot;{" "}
          <a href={`${REPO}/blob/main/scripts/verify-tee.mjs`}>scripts/verify-tee.mjs</a>
        </p>
      </div>
    </article>
  );
}
