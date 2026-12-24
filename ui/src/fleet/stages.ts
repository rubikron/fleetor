// A task's stage strip (D-201): claimed, receipt, integration, trunk.
// Derived from the chain and from git ancestry of the latest receipt commit;
// a step with no evidence is unlit, never guessed.

import { useEffect, useMemo, useState } from "react";
import { fetchStageGit } from "./api";
import type { TaskRecord } from "./board";
import type { StageFact } from "./types";

export type StepKey = "claimed" | "receipt" | "integration" | "trunk";
export type StepState = "off" | "reached" | "failed";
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
  const receipt = chain.reduce<string | null>((status, e) => (e.entry.entry === "receipt" ? e.entry.status : status), null);
  const commit = receiptCommit(record);
  const fact = commit ? git.get(commit) : undefined;
  const lit: Record<StepKey, boolean> = {
    claimed: receipt !== null || chain.some((e) => e.entry.entry === "taken-up"),
    receipt: receipt !== null,
    integration: fact?.in_integration === true,
    trunk: fact?.in_trunk === true,
  };
  const keys: StepKey[] = ["claimed", "receipt", "integration", "trunk"];
  const current = keys.filter((k) => lit[k]).pop();
  return keys.map((key) => {
    const failed = key === "receipt" && receipt !== null && receipt !== "exit 0";
    return {
      key,
      label: failed ? `receipt: ${receipt}` : key,
      state: !lit[key] ? "off" : failed ? "failed" : "reached",
      cur: key === current,
    };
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
