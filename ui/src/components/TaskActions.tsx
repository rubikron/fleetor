// The owner's tool calls in one stretch of the task timeline (WP-38, D-202).
// Collapsed to one summary line; clicking lists each call in place.

import { useState } from "react";
import type { ActionCall, PaneId } from "../fleet/types";
import { clock } from "./taskKit";

const distinct = (items: string[]) => [...new Set(items)];

/// `git commit` and `fleet done` stand for what a stretch achieved; other commands are plumbing.
const headOf = (command: string) => {
  const words = command.trim().split(/\s+/);
  return /^(git|fleet)$/.test(words[0]) ? words.slice(0, 2).join(" ") : words[0];
};
const decisive = (head: string) => /^(git commit|fleet)/.test(head);

/// Up to two notable segments: files edited, then commands run.
export function summarize(calls: ActionCall[]): string[] {
  const edited = distinct(calls.filter((c) => c.tool === "edited").map((c) => c.what)).slice(0, 2);
  const heads = distinct(calls.filter((c) => c.tool === "ran" && c.what.trim()).map((c) => headOf(c.what)));
  const ran = [...heads.filter(decisive), ...heads.filter((h) => !decisive(h))].slice(0, 2);
  return [edited.length ? `edited ${edited.join(", ")}` : "", ran.length ? `ran ${ran.join(", ")}` : ""].filter(Boolean);
}

const SHOWN = 6;

const shownHarness = (harness: string) => harness.replace(/-code$/, "");

export function Actions({ by, harness, calls, defaultOpen = false, defaultAll = false }: { by: PaneId; harness: string; calls: ActionCall[] | null; defaultOpen?: boolean; defaultAll?: boolean }) {
  const [open, setOpen] = useState(defaultOpen);
  const [all, setAll] = useState(defaultAll);
  if (!calls) {
    return (
      <li className="chain__entry chain__entry--actions">
        <span className="chain__acts-line chain__acts-line--mute">
          <span aria-hidden="true">▸</span> <span className="chain__from">{by}</span> · actions not available for {shownHarness(harness)}
        </span>
      </li>
    );
  }
  const count = `${calls.length} action${calls.length === 1 ? "" : "s"}`;
  return (
    <li className={`chain__entry chain__entry--actions${open ? " is-open" : ""}`}>
      <button type="button" className="chain__acts-line" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span aria-hidden="true">{open ? "▾" : "▸"}</span> <span className="chain__from">{by}</span> · {count}
        {!open && summarize(calls).map((part) => ` · ${part}`)}{" "}
        <em className="chain__approx">by time window, approximate</em>
      </button>
      {open && (
        <div className="chain__calls">
          {(all ? calls : calls.slice(0, SHOWN)).map((c, i) => (
            <CallRow key={i} call={c} />
          ))}
          {!all && calls.length > SHOWN && (
            <button type="button" className="chain__more" onClick={() => setAll(true)}>
              <span>…</span>
              <span>{calls.length - SHOWN} more</span>
              <span>{distinct(calls.slice(SHOWN).map((c) => c.tool)).join(", ")}</span>
            </button>
          )}
        </div>
      )}
    </li>
  );
}

function CallRow({ call }: { call: ActionCall }) {
  return (
    <>
      <span className="chain__call-at">{clock(call.at)}</span>
      <span className="chain__call-tool">{call.tool}</span>
      <span className="chain__call-what">{call.what}</span>
    </>
  );
}
