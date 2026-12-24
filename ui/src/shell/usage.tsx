// Plan usage and the fleet's totals (D-304), in the sidebar's foot since the status
// bar went (D-307). Grey normally, aware near a limit, needs-you at one.

import { useEffect, useState } from "react";
import { fetchPlanUsage, type PlanUsage } from "../fleet/api";

const POLL_MS = 30_000;
/// A window this full turns aware.
export const AWARE_AT = 80;

export function usePlanUsage(active: boolean): PlanUsage[] {
  const [usage, setUsage] = useState<PlanUsage[]>([]);
  useEffect(() => {
    // The backend reads usage from live seats (D-304); with none, the last reading stays.
    if (!active) return;
    let live = true;
    const read = () =>
      fetchPlanUsage()
        .then((u) => live && setUsage(u))
        .catch(() => {});
    void read();
    const timer = window.setInterval(read, POLL_MS);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, [active]);
  return usage;
}

const hhmm = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

function elapsed(ms: number): string {
  const minutes = Math.max(0, Math.floor(ms / 60_000));
  return minutes < 60 ? `${minutes} m` : `${Math.floor(minutes / 60)} h ${minutes % 60} m`;
}

/// One harness's plan, as a sidebar foot row: name, track, then the percent or its reset (D-307).
export function UsageRow({ u }: { u: PlanUsage }) {
  const top = [...u.windows].sort((a, b) => b.used_percent - a.used_percent)[0];
  const name = u.plan ?? u.harness;
  const used = top ? Math.round(top.used_percent) : 0;
  const tone = u.reached ? " usage--reached" : used >= AWARE_AT ? " usage--aware" : "";
  const word = !top ? "" : u.reached ? (top.resets_at_ms ? hhmm(top.resets_at_ms) : "at limit") : `${used}%`;
  return (
    <div className={`usage${tone}`} title={top ? `${u.harness}: ${used}% of its ${top.label} window used` : u.harness}>
      <span className="usage__name">{name}</span>
      <span className="usage__track">
        <i style={{ width: `${u.reached ? 100 : Math.min(100, used)}%` }} />
      </span>
      <span className="usage__word">{word}</span>
    </div>
  );
}

/// The foot's totals line: "orch + 3 live · 2 of 5 accepted · 50 m".
export function totalsLine(
  workers: number,
  accepted: number,
  tasks: number,
  startedMs: number | undefined,
  now: number,
  suspended = 0,
): string {
  const live = `orch + ${workers - suspended} live${suspended ? ` · ${suspended} suspended` : ""}`;
  return `${live} · ${accepted} of ${tasks} accepted${startedMs ? ` · ${elapsed(now - startedMs)}` : ""}`;
}
