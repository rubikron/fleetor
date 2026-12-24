// The status bar (D-302, D-304): each harness's plan usage as its CLI reports it,
// then the fleet's totals. Grey normally, aware near a limit, needs-you at one.

import { useEffect, useState } from "react";
import { fetchPlanUsage, type PlanUsage } from "../fleet/api";

const POLL_MS = 30_000;
/// A window this full turns aware.
export const AWARE_AT = 80;

export function usePlanUsage(active: boolean): PlanUsage[] {
  const [usage, setUsage] = useState<PlanUsage[]>([]);
  useEffect(() => {
    if (!active) {
      setUsage([]);
      return;
    }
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

function Usage({ u }: { u: PlanUsage }) {
  const top = [...u.windows].sort((a, b) => b.used_percent - a.used_percent)[0];
  const name = u.plan ?? u.harness;
  if (!top) return <span className="statusbar__usage">{name}</span>;
  const used = Math.round(top.used_percent);
  const tone = u.reached ? " statusbar__usage--reached" : used >= AWARE_AT ? " statusbar__usage--aware" : "";
  const word = u.reached ? `at limit${top.resets_at_ms ? ` · ${hhmm(top.resets_at_ms)}` : ""}` : `${used}%`;
  return (
    <span className={`statusbar__usage${tone}`} title={`${u.harness}: ${used}% of its ${top.label} window used`}>
      {name}
      <span className="statusbar__bar">
        <i style={{ width: `${Math.min(100, used)}%` }} />
      </span>
      {word}
    </span>
  );
}

interface StatusBarProps {
  usage: PlanUsage[];
  workers: number;
  accepted: number;
  tasks: number;
  startedMs?: number;
  now: number;
}

export function StatusBar({ usage, workers, accepted, tasks, startedMs, now }: StatusBarProps) {
  return (
    <footer className="statusbar">
      {usage.map((u) => (
        <Usage key={u.harness} u={u} />
      ))}
      <span className="statusbar__totals">
        orch + {workers} · {accepted} of {tasks} accepted{startedMs ? ` · ${elapsed(now - startedMs)}` : ""}
      </span>
    </footer>
  );
}
