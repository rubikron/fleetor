// All fleets (WP-11, WP-27, D-307): every goal with its sittings, in Home's row
// language. Opening a row is Continue: the vendor reopens its own sessions; fleetor
// reconstructs nothing (D-030). Delete is asked in place and says what it takes (R15).

import { useEffect, useState } from "react";
import { deletePlan, runCounts } from "../fleet/api";
import type { RunsView } from "../fleet/useRuns";
import type { DeletePlan, RunCounts, RunRecord } from "../fleet/types";
import { latestPerGoal } from "../lib/goals";
import { goalTitle } from "../lib/names";
import { rowClick } from "../lib/rowClick";
import { DeleteConfirm } from "./DeleteConfirm";

const hhmm = (ms: number) => new Date(ms).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });

/// The time of day only for today; a date otherwise.
function when(ms: number | undefined, now = Date.now()): string | null {
  if (!ms) return null;
  const d = new Date(ms);
  if (d.toDateString() === new Date(now).toDateString()) return `today ${hhmm(ms)}`;
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function span(run: RunRecord): string | null {
  if (!run.started_ms || !run.ended_ms) return null;
  const mins = Math.max(0, Math.round((run.ended_ms - run.started_ms) / 60_000));
  const h = Math.floor(mins / 60);
  return h > 0 ? `${h} h ${mins % 60} m` : `${mins} m`;
}

function size(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

function meta(run: RunRecord, counts: RunCounts | undefined, project?: string | null): string {
  const parts =
    run.state === "running"
      ? ["Running now", run.started_ms ? `started ${hhmm(run.started_ms)}` : null]
      : [
          run.state === "archiving" ? "Archiving…" : null,
          when(run.started_ms),
          span(run),
          run.reopened > 0 ? plural(run.reopened + 1, "sitting") : null,
          counts?.done ? `${counts.done} done` : null,
          counts?.open && !run.cannot_reopen ? `${counts.open} open` : null,
          run.landed ? "landed" : null,
        ];
  if (run.target && project && run.target !== project) parts.push(run.target);
  return parts.filter(Boolean).join(" · ");
}

function detail(run: RunRecord): string {
  const parts = [plural(run.messages, "message"), plural(run.transcripts, "transcript"), size(run.bytes)];
  if (run.reopened > 0) parts.unshift("counts span every sitting");
  return parts.join(" · ");
}

function GoalRow({
  run,
  counts,
  project,
  busy,
  intactSaidAbove,
  onOpen,
  onShowFleet,
  onRename,
  onAskDelete,
  onSave,
  onReview,
}: {
  run: RunRecord;
  counts?: RunCounts;
  project?: string | null;
  /// A launch is in flight, so a second click would queue another behind it.
  busy: boolean;
  /// The note above the list already said what survives, for every row at once.
  intactSaidAbove: boolean;
  onOpen: () => void;
  onShowFleet: () => void;
  onRename: (label: string) => void;
  onAskDelete: () => void;
  onSave: () => void;
  onReview: () => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const blocked = run.cannot_reopen;
  const archived = run.state === "archived";
  const title = goalTitle(run.label, run.target) || (run.state === "running" ? "The running fleet" : run.id);

  // The row itself opens the fleet, or goes to it while it runs (D-490).
  const go = run.state === "running" ? onShowFleet : archived && !blocked && !busy && draft === null ? onOpen : undefined;

  const commit = () => {
    const next = (draft ?? "").trim();
    if (next && next !== run.label) onRename(next);
    setDraft(null);
  };

  return (
    <li className={`run${blocked || run.state === "archiving" ? " run--closed" : ""}${go ? " row--go" : ""}`} onClick={rowClick(go)}>
      {draft === null ? (
        go ? (
          <button type="button" className="run__label row__title" title={title} onClick={go}>
            {title}
          </button>
        ) : (
          <span className="run__label" title={title}>
            {title}
          </span>
        )
      ) : (
        <input
          className="run__rename"
          value={draft}
          autoFocus
          aria-label="Fleet name"
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            if (e.key === "Escape") setDraft(null);
          }}
        />
      )}
      {run.state === "running" ? (
        <span className="run__go run__go--wide">
          <button className="btn" onClick={onShowFleet} title="Go to the running fleet">
            Go to the fleet
          </button>
        </span>
      ) : (
        <>
          {archived && draft === null && (
            <span className="run__quiet">
              <button onClick={onSave} title="Save this fleet's log as JSON">
                Export
              </button>
              <button onClick={() => setDraft(run.label)}>Rename</button>
              <button onClick={onAskDelete}>Delete</button>
            </span>
          )}
          <span className={blocked ? "run__links run__links--end" : "run__links"}>
            {archived && (
              <button className="btn-link" onClick={onReview}>
                Review
              </button>
            )}
          </span>
          <span className="run__go">
            {archived && !blocked && (
              <button className="btn" onClick={onOpen} disabled={busy} title="Open this fleet — the fleet you have now is archived first">
                Open
              </button>
            )}
          </span>
        </>
      )}
      <span className="run__meta" title={detail(run)}>
        {meta(run, counts, project)}
      </span>
      {blocked && (
        <span className="run__why">
          Can’t reopen: {blocked}.{!intactSaidAbove && " Its log and transcripts are intact and still export."}
        </span>
      )}
    </li>
  );
}

export function RunHistory({
  runs,
  launching,
  project,
  onOpen,
  onShowFleet,
  onReview,
  loadPlan = deletePlan,
  loadCounts = runCounts,
  initialCounts = {},
}: {
  runs: RunsView;
  launching: boolean;
  /// The open project's folder: a goal from another folder names its own.
  project?: string | null;
  onReview: (run: RunRecord) => void;
  /// Reopen this goal: a launch, which lands the operator in its panes (D-099).
  onOpen: (id: string) => void;
  onShowFleet: () => void;
  loadPlan?: (id: string) => Promise<DeletePlan>;
  loadCounts?: (ids: string[]) => Promise<Record<string, RunCounts>>;
  initialCounts?: Record<string, RunCounts>;
}) {
  const goals = latestPerGoal(runs.runs);
  const nothingOpens = goals.length > 0 && goals.every((r) => r.cannot_reopen);
  const [counts, setCounts] = useState<Record<string, RunCounts>>(initialCounts);
  const ids = goals.filter((r) => r.state === "archived").map((r) => r.id).join(",");
  useEffect(() => {
    if (ids) loadCounts(ids.split(",")).then(setCounts, () => {});
  }, [ids, loadCounts]);

  const [deleting, setDeleting] = useState<RunRecord | null>(null);
  const [plan, setPlan] = useState<DeletePlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const askDelete = (run: RunRecord) => {
    setDeleting(run);
    setPlan(null);
    setError(null);
    loadPlan(run.id).then(setPlan, (e) => setError(String(e)));
  };
  const confirm = async (take: boolean) => {
    if (!deleting) return;
    setBusy(true);
    try {
      await runs.remove(deleting.id, take);
      setDeleting(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="goals">
      <p className="goals__head">{plural(goals.length, "goal")} · newest first</p>
      {runs.error && <div className="run-note run-note--warn">{runs.error}</div>}
      {runs.saved && <div className="run-note run-note--ok">Exported to {runs.saved}</div>}
      {nothingOpens && (
        <div className="run-note">
          None of these can be reopened; each says why. Their logs and transcripts are intact and still export.
        </div>
      )}
      {goals.length === 0 && !runs.error ? (
        <div className="run-note">
          No past goals yet. The one you are in now appears here the next time you open the app — it is archived
          before anything new is written, so a crash never loses one.
        </div>
      ) : (
        <ul className="run-list">
          {goals.map((run) =>
            deleting?.id === run.id ? (
              <li key={run.id} className="run run--confirm">
                <DeleteConfirm
                  label={goalTitle(run.label, run.target) || run.id}
                  plan={plan}
                  error={error}
                  busy={busy}
                  onCancel={() => setDeleting(null)}
                  onConfirm={(take) => void confirm(take)}
                />
              </li>
            ) : (
              <GoalRow
                key={run.id}
                run={run}
                counts={counts[run.id]}
                project={project}
                busy={launching}
                intactSaidAbove={nothingOpens}
                onOpen={() => onOpen(run.id)}
                onShowFleet={onShowFleet}
                onRename={(label) => void runs.rename(run.id, label)}
                onAskDelete={() => askDelete(run)}
                onSave={() => void runs.save(run.id)}
                onReview={() => onReview(run)}
              />
            ),
          )}
        </ul>
      )}
    </div>
  );
}
