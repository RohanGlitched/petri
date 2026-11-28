"use client";
// A terminal command with a Copy button: the same dark well as the home page's replay command, so a judge on a phone can
// copy it in one tap instead of selecting monospace text.

import { useState } from "react";
import s from "./command.module.css";

export function Command({ text, label, note }: { text: string; label?: string; note?: string }) {
  const [state, setState] = useState<"idle" | "done" | "failed">("idle");
  const copy = () => {
    const done = (x: "done" | "failed") => {
      setState(x);
      setTimeout(() => setState("idle"), 1600);
    };
    if (!navigator.clipboard) return done("failed");
    navigator.clipboard.writeText(text).then(() => done("done"), () => done("failed"));
  };
  return (
    <figure className={s.cmd}>
      <figcaption className={s.head}>
        <span>{label ?? "In a terminal"}</span>
        <button type="button" className={s.copy} onClick={copy} aria-label={`Copy the command: ${text}`}>
          {state === "done" ? "Copied" : state === "failed" ? "Select and copy" : "Copy"}
        </button>
      </figcaption>
      <pre tabIndex={0}>
        {/* Each word unbroken, so a phone wraps the command only between words (never inside a --flag). */}
        <code>
          {text.split("\n").map((line, i) => (
            <span key={i}>
              {i > 0 && "\n"}
              {line.split(" ").map((w, j) => (
                <span key={j}>
                  {j > 0 && " "}
                  <span className={s.word}>{w}</span>
                </span>
              ))}
            </span>
          ))}
        </code>
      </pre>
      {note && <p className={s.note}>{note}</p>}
    </figure>
  );
}
