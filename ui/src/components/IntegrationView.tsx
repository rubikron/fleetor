// The Integration view: how each worker branch stands against trunk and the
// integration branch (WP-36). Read-only: it reads git and the task chain and
// writes nothing; orch does the merging.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { fetchIntegration } from "../fleet/api";
import { replayBoard } from "../fleet/board";
import { integrationRows, receiptRefs, type IntegrationRow, type Landing } from "../fleet/integration";
import {
  WORKER_SLOTS,
  workerPane,
  type ChainEvent,
  type IntegrationPrediction,
  type IntegrationRead,
  type PaneIdentityMap,
} from "../fleet/types";
import type { TaskStoreInfo } from "../fleet/useFleet";

export const REFRESH_MS = 10_000;

export type ReadState =
  | { kind: "loading" }
  | { kind: "idle" }
  | { kind: "error"; message: string; at: number }
  | { kind: "ready"; read: IntegrationRead; at: number; predicting: boolean };

const short = (sha: string) => sha.slice(0, 7);
const counts = (c: { ahead: number; behind: number } | null) => (c ? `+${c.ahead} −${c.behind}` : "");

function ago(now: number, at: number): string {
  const s = Math.max(0, Math.floor((now - at) / 1000));
  return s < 2 ? "just now" : `${s} s ago`;
}

const Skeleton = ({ width }: { width?: string }) => <span className="ig-sk" style={width ? { width } : undefined} />;

function seatLabel(panes: PaneIdentityMap, slot: number): string {
  const id = panes[workerPane(slot)];
  return [workerPane(slot), id?.harness, id?.model].filter(Boolean).join(" · ");
}

function LandingCell({ row }: { row: IntegrationRow }) {
  const l: Landing = row.landing;
  switch (l.kind) {
    case "blank":
      return <span className="ig-cell" />;
    case "nothing":
      return <span className="ig-cell none">nothing ahead of trunk</span>;
    case "merged":
      return (
        <span className="ig-cell">
          merged
          {row.flag && (
            <small>
              <span className="ig-flag">{row.flag}</span>
            </small>
          )}
        </span>
      );
    case "in-integration":
      return (
        <span className="ig-cell">
          in integration<small>trunk unknown</small>
        </span>
      );
    case "merged-at-receipt":
      return (
        <span className="ig-cell">
          merged at receipt<small className="gold">newer commits not merged</small>
        </span>
      );
    case "clean":
      return <span className="ig-cell">predicted clean</span>;
    case "conflict":
      return (
        <span className="ig-cell">
          <span className="coral">predicted conflict</span>
          <small>
            {l.paths.length} file{l.paths.length === 1 ? "" : "s"}
          </small>
        </span>
      );
    case "pending":
      return (
        <span className="ig-cell">
          <span className="ig-pend">checking&hellip;</span>
        </span>
      );
    case "unmeasured":
      return (
        <span className="ig-cell none">
          not measured<small>{l.why}</small>
        </span>
      );
  }
}

function ReceiptCell({ row }: { row: IntegrationRow }) {
  const r = row.git.receipt;
  if (!r) return <span className="ig-cell none">no receipt</span>;
  const note = !row.git.exists ? (
    <small className="gold">branch gone</small>
  ) : !r.known ? (
    <small className="gold">commit not found</small>
  ) : r.at_tip ? (
    <small>at the tip</small>
  ) : row.git.tip ? (
    <small className="gold">moved since: tip is {short(row.git.tip)}</small>
  ) : null;
  return (
    <span className="ig-cell">
      {short(r.commit)}
      {note}
    </span>
  );
}

function detailOf(row: IntegrationRow, read: IntegrationRead) {
  const { git, landing } = row;
  const r = git.receipt;
  const moved = !!r && r.known && git.exists && r.at_tip === false && !!git.tip;
  if (landing.kind !== "conflict" && landing.kind !== "unmeasured" && !moved) return null;
  return (
    <div className="ig-detail">
      {landing.kind === "conflict" && read.integration && (
        <>
          <div>
            <b>
              Would conflict with {read.integration.name} @ {short(read.integration.tip)}
            </b>
          </div>
          <div className="paths">
            {landing.paths.map((p) => (
              <span key={p}>{p}</span>
            ))}
          </div>
        </>
      )}
      {landing.kind === "unmeasured" && <div>No prediction: {landing.why}.</div>}
      {moved && r && git.tip && (
        <div>
          Receipt {short(r.commit)} is no longer the tip of <code>{git.branch}</code>. The tip is {short(git.tip)}.
        </div>
      )}
      {(landing.kind === "conflict" || landing.kind === "unmeasured") && (
        <div className="why">
          Predicted by git merge-tree in a throwaway object store. Your repository, branches and worktrees were not touched.
        </div>
      )}
    </div>
  );
}

const READ_ONLY = "Read-only. This view reads your repository and writes nothing to it. Orch does the merging.";

function Banner({ tone, title, children }: { tone: "info" | "err"; title: string; children: ReactNode }) {
  return (
    <div className={`ig-banner ig-banner--${tone}`}>
      <b>{title}</b>
      <span>{children}</span>
    </div>
  );
}

function Head({ when }: { when: string }) {
  return (
    <div className="ig-title">
      <h3>Integration</h3>
      <span className="when">{when}</span>
    </div>
  );
}

/// The screen for one read state. The container below feeds it; the render
/// probe feeds it directly.
export function IntegrationScreen({
  state,
  chain,
  store,
  panes,
  now,
  predictions,
  initialOpen = null,
}: {
  state: ReadState;
  chain: ChainEvent[];
  store: TaskStoreInfo | null;
  panes: PaneIdentityMap;
  now: number;
  predictions?: Map<string, IntegrationPrediction>;
  initialOpen?: number | null;
}) {
  const board = useMemo(() => replayBoard(chain), [chain]);
  const [open, setOpen] = useState<number | null>(initialOpen);
  const wrap = (children: ReactNode) => <div className="events-view tasks-view ig-view">{children}</div>;

  if (state.kind === "idle") {
    return wrap(
      <>
        <Head when="" />
        <Banner tone="info" title="No fleet running">
          Start a fleet to see how its worker branches stand.
        </Banner>
      </>,
    );
  }

  if (state.kind === "error") {
    return wrap(
      <>
        <Head when={`read failed ${ago(now, state.at)} · retrying every ${REFRESH_MS / 1000} s`} />
        <Banner tone="err" title="Could not read">
          {state.message}
        </Banner>
        <div className="ig-empty">
          <strong>Nothing to show.</strong>
          <span className="ig-note">The branches, counts and predictions are blank until a read succeeds.</span>
        </div>
      </>,
    );
  }

  if (state.kind === "loading") {
    return wrap(
      <>
        <Head when="reading…" />
        <div className="ig-refs">
          <span className="k">Trunk</span>
          <span>
            <Skeleton />
          </span>
          <span className="k">Integration</span>
          <span>
            <Skeleton />
          </span>
        </div>
        <p className="ig-ro">{READ_ONLY}</p>
        <div className="ig-grid">
          <HeadRow />
          {WORKER_SLOTS.map((slot) => (
            <div className="ig-row" key={slot}>
              <span className="ig-seat">
                {seatLabel(panes, slot)}
                <small>
                  <Skeleton width="80%" />
                </small>
              </span>
              <span className="ig-cell"><Skeleton /></span>
              <span className="ig-cell"><Skeleton width="50%" /></span>
              <span className="ig-cell"><Skeleton width="50%" /></span>
              <span className="ig-cell"><Skeleton /></span>
              <span className="ig-cell"><Skeleton width="50%" /></span>
              <span className="ig-cell"><Skeleton /></span>
            </div>
          ))}
        </div>
      </>,
    );
  }

  const { read } = state;
  if (!read.git) {
    return wrap(
      <>
        <Head when="" />
        <Banner tone="info" title="Review has no meaning here">
          The workers share one checkout at {store?.target ?? "the target"} and have no branches of their own, so there is
          nothing to compare or merge. Receipts still report honestly. Treat a reviewed <code>done</code> as unreviewed
          until the target is a git repository.
        </Banner>
      </>,
    );
  }

  const rows = integrationRows(read, board, store?.lineage ?? null, state.predicting, predictions);
  const trunkNote = read.trunk_fallback
    ? `(${read.trunk?.name}, because the target's HEAD names no commit)`
    : "(the target's checked-out branch)";
  return wrap(
    <>
      <Head when={`read ${ago(now, state.at)} · ${state.predicting ? "predicting conflicts…" : `refreshes every ${REFRESH_MS / 1000} s`}`} />
      {!read.trunk && (
        <Banner tone="info" title="Trunk unknown">
          {read.detached
            ? "The target's HEAD is detached, so there is no trunk to count against. The \"vs trunk\" column is blank."
            : "The target has no main or master branch to count against. The \"vs trunk\" column is blank."}
        </Banner>
      )}
      <div className="ig-refs">
        <span className="k">Trunk</span>
        {read.trunk ? (
          <span>
            <b>{read.trunk.name}</b> @ {short(read.trunk.tip)} <span className="none">{trunkNote}</span>
          </span>
        ) : (
          <span>
            <span className="none">trunk unknown</span>
          </span>
        )}
        <span className="k">Integration</span>
        {read.integration ? (
          <span>
            <b>{read.integration.name}</b> @ {short(read.integration.tip)}{" "}
            <span className="none">&middot; worktree {read.worktree}</span>
          </span>
        ) : (
          <span>
            <span className="none">fleet/integration does not exist yet. Orch creates it with its first merge.</span>
          </span>
        )}
        <span className="k">Session</span>
        <span>{read.session}</span>
      </div>
      <p className="ig-ro">{READ_ONLY}</p>
      {rows.length === 0 ? (
        <div className="ig-empty">
          <strong>No worker branches in this run yet.</strong>
          <span className="ig-note">Each worker gets a branch of its own when it starts. They appear here as soon as they exist.</span>
        </div>
      ) : (
        <div className="ig-grid">
          <HeadRow />
          {rows.map((row) => {
            const detail = detailOf(row, read);
            const shown = detail && open === row.git.slot;
            const cells = (
              <>
                <span className="ig-seat">
                  {seatLabel(panes, row.git.slot)}
                  <small>{row.git.exists ? row.git.branch : <span className="none">branch not found</span>}</small>
                </span>
                {row.task ? (
                  <span className="ig-task">
                    <span className="id">#{row.task.number}</span> {row.task.block.outcome}
                  </span>
                ) : (
                  <span className="ig-task none">no task claimed</span>
                )}
                <span className="ig-cell">{counts(row.git.vs_trunk)}</span>
                <span className="ig-cell">{counts(row.git.vs_integration)}</span>
                <ReceiptCell row={row} />
                <span className="ig-cell">
                  {row.verdict === "met" ? <b>met</b> : row.verdict ?? <span className="none">no verdict</span>}
                </span>
                <LandingCell row={row} />
              </>
            );
            return (
              <div key={row.git.slot}>
                {detail ? (
                  <button
                    type="button"
                    className={`ig-row ig-row--btn ${shown ? "open" : ""}`}
                    aria-expanded={!!shown}
                    onClick={() => setOpen(shown ? null : row.git.slot)}
                  >
                    {cells}
                  </button>
                ) : (
                  <div className="ig-row">{cells}</div>
                )}
                {shown && detail}
              </div>
            );
          })}
        </div>
      )}
    </>,
  );
}

function HeadRow() {
  return (
    <div className="ig-head">
      <span>Seat &middot; branch</span>
      <span>Task</span>
      <span>vs trunk</span>
      <span>vs integration</span>
      <span>Receipt</span>
      <span>Verdict</span>
      <span>Landing</span>
    </div>
  );
}

/// Reads on open and every `REFRESH_MS` while shown; no watcher. The counts
/// arrive first, the conflict predictions after them.
export function IntegrationView({
  active,
  chain,
  store,
  panes,
}: {
  active: boolean;
  chain: ChainEvent[];
  store: TaskStoreInfo | null;
  panes: PaneIdentityMap;
}) {
  const [state, setState] = useState<ReadState>({ kind: "loading" });
  const [now, setNow] = useState(() => Date.now());
  const [predictions, setPredictions] = useState<Map<string, IntegrationPrediction>>(new Map());
  const board = useMemo(() => replayBoard(chain), [chain]);
  const receipts = useRef(receiptRefs(board));
  receipts.current = receiptRefs(board);
  const keys = useRef(new Map<string, string>());

  useEffect(() => {
    if (!active) return;
    let live = true;
    let busy = false;
    const read = async () => {
      if (busy) return;
      busy = true;
      try {
        const fast = await fetchIntegration(receipts.current, false);
        if (!live) return;
        if (!fast) return setState({ kind: "idle" });
        setNow(Date.now());
        setState({ kind: "ready", read: fast, at: Date.now(), predicting: fast.integration !== null });
        if (!fast.integration) return;
        const full = await fetchIntegration(receipts.current, true);
        if (!live || !full) return;
        const next = new Map<string, IntegrationPrediction>();
        for (const row of full.rows) {
          if (row.prediction && row.tip && full.integration) {
            next.set(row.branch, row.prediction);
            keys.current.set(row.branch, `${row.tip}:${full.integration.tip}`);
          }
        }
        setPredictions(next);
        setState({ kind: "ready", read: full, at: Date.now(), predicting: false });
      } catch (e) {
        if (live) setState({ kind: "error", message: String(e), at: Date.now() });
      } finally {
        busy = false;
      }
    };
    void read();
    const refresh = setInterval(() => void read(), REFRESH_MS);
    const tick = setInterval(() => setNow(Date.now()), 1000);
    return () => {
      live = false;
      clearInterval(refresh);
      clearInterval(tick);
    };
  }, [active]);

  // A prediction held over a refresh counts only while neither tip has moved.
  const held = useMemo(() => {
    const out = new Map<string, IntegrationPrediction>();
    if (state.kind !== "ready" || !state.read.integration) return out;
    for (const row of state.read.rows) {
      const cached = predictions.get(row.branch);
      if (cached && row.tip && keys.current.get(row.branch) === `${row.tip}:${state.read.integration.tip}`) {
        out.set(row.branch, cached);
      }
    }
    return out;
  }, [state, predictions]);

  return <IntegrationScreen state={state} chain={chain} store={store} panes={panes} now={now} predictions={held} />;
}
