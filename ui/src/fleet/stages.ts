// A task's stage strip (D-201): claimed, receipt, review, integration, trunk.
// Derived from the chain and from git ancestry of the latest receipt commit;
// a step with no evidence is unlit, never guessed.

import { useEffect, useMemo, useState } from "react";
import { fetchStageGit } from "./api";
import type { TaskRecord } from "./board";
import type { StageFact } from "./types";

export type StepKey = "claimed" | "receipt" | "review" | "integration" | "trunk";
export type StepState = "off" | "reached" | "done" | "bad";
export interface Step {
  key: StepKey;
  label: string;
  state: StepState;
  cur: boolean;
}

export type StageGit = Map<string, StageFact>;

const POLL_MS = 15_000;
const HEX = /^[0-9a-f]{4,40}$/i;

/// The latest receipt's commit, when it names one.
export function receiptCommit(record: TaskRecord): string | null {
  for (let i = record.chain.length - 1; i >= 0; i--) {
    const { entry } = record.chain[i];
    if (entry.entry === "receipt") return entry.commit && HEX.test(entry.commit) ? entry.commit : null;
  }
  return null;
}

export function stageSteps(record: TaskRecord, git: StageGit): Step[] {
  const { chain } = record;
  const lastReceipt = chain.map((e) => e.entry.entry).lastIndexOf("receipt");
  const verdict = chain.slice(lastReceipt + 1).reduce<boolean | null>((v, e) => (e.entry.entry === "reviewed" ? e.entry.met : v), null);
  const commit = receiptCommit(record);
  const fact = commit ? git.get(commit) : undefined;
  const lit: Record<StepKey, boolean> = {
    claimed: lastReceipt >= 0 || chain.some((e) => e.entry.entry === "taken-up"),
    receipt: lastReceipt >= 0,
    review: lastReceipt >= 0 && verdict !== null,
    integration: fact?.in_integration === true,
    trunk: fact?.in_trunk === true,
  };
  const keys: StepKey[] = ["claimed", "receipt", "review", "integration", "trunk"];
  const current = keys.filter((k) => lit[k]).pop();
  return keys.map((key) => {
    const bad = key === "review" && lit.review && verdict === false;
    const state: StepState = !lit[key] ? "off" : bad ? "bad" : verdict === true ? "done" : "reached";
    return { key, label: bad ? "review: not met" : key, state, cur: lit[key] && key === current };
  });
}

/// The receipt commits on a board, read once per change and on a slow poll.
/// `given` stands in for the read (the render probe passes it).
export function useStageGit(board: TaskRecord[], given?: StageFact[], active = true): StageGit {
  const commits = useMemo(() => [...new Set(board.flatMap((r) => receiptCommit(r) ?? []))].sort(), [board]);
  const key = commits.join(",");
  const [facts, setFacts] = useState<StageFact[]>([]);
  useEffect(() => {
    if (given || commits.length === 0 || !active) return;
    let live = true;
    let busy = false;
    const read = () => {
      if (busy) return;
      busy = true;
      fetchStageGit(commits)
        .then((f) => live && setFacts(f))
        .catch(() => live && setFacts([]))
        .finally(() => (busy = false));
    };
    read();
    const timer = setInterval(read, POLL_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [key, given, active]);
  return useMemo(() => new Map((given ?? facts).map((f) => [f.commit, f])), [given, facts]);
}
