// Home's card (D-445): the running fleet's row while one is up, else the newest
// archived lineage's card.

import { useEffect, useState } from "react";
import { runCard } from "./api";
import type { RunCard, RunRecord } from "./types";

function runningCard(run: RunRecord): RunCard {
  return {
    id: run.id,
    label: run.label,
    started_ms: run.started_ms,
    reopened: run.reopened,
    counts: { done: 0, open: 0, dropped: 0, receipts_passed: 0 },
    open_tasks: [],
    seats: [],
    findings: [],
  };
}

export function useLastRunCard(runs: RunRecord[]): RunCard | null {
  const running = runs.find((r) => r.state === "running");
  const newest = runs.find((r) => r.state === "archived");
  const [card, setCard] = useState<RunCard | null>(null);
  // A reopened fleet keeps its lineage's card; a fresh one has only its own row.
  const id = running ? running.parent : newest?.id;
  useEffect(() => {
    if (!id) return setCard(null);
    let live = true;
    runCard(id).then(
      (c) => live && setCard(c),
      () => live && setCard(null),
    );
    return () => {
      live = false;
    };
  }, [id]);
  if (running) return running.parent && card?.id === running.parent ? card : runningCard(running);
  return card;
}
