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
const Mono = ({ children }: { children: ReactNode }) => <span className="mono">{children}</span>;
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
    <small className="gold">moved since: tip is <Mono>{short(row.git.tip)}</Mono></small>
  ) : null;
  return (
    <span className="ig-cell">
      <Mono>{short(r.commit)}</Mono>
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
              Would conflict with <Mono>{read.integration.name}</Mono> @ <Mono>{short(read.integration.tip)}</Mono>
            </b>
          </div>
          <div className="paths">
            {landing.paths.map((p) => (
              <span key={p} className="mono">
                {p}
              </span>
            ))}
          </div>
        </>
      )}
      {landing.kind === "unmeasured" && <div>No prediction: {landing.why}.</div>}
      {moved && r && git.tip && (
        <div>
          Receipt <Mono>{short(r.commit)}</Mono> is no longer the tip of <Mono>{git.branch}</Mono>. The tip is{" "}
          <Mono>{short(git.tip)}</Mono>.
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

function Carried({ row }: { row: IntegrationRow }) {
  const who = workerPane(row.git.slot);
  const bad = row.verdict !== "met";
  const verdict =
    row.verdict === null ? "no verdict" : row.verdictBy ? `${row.verdict} by ${row.verdictBy}` : row.verdict;
  return (
    <span>
      {row.task ? (
        <>
          <b className="mono">#{row.task.number}</b> {row.task.block.outcome}
        </>
      ) : (
        <>
          <b>{who}</b> no task on the chain
        </>
      )}
      {" \u00b7 "}
      <span className={bad ? "ig-bad" : undefined}>{verdict}</span>
    </span>
  );
}

function Readiness({
  read,
  rows,
  predicting,
  target,
}: {
  read: IntegrationRead;
  rows: IntegrationRow[];
  predicting: boolean;
  target: string | null;
}) {
  const { trunk, integration } = read;
  const branch = integration ? <Mono>{integration.name}</Mono> : <Mono>fleet/integration</Mono>;
  const plain = (title: string, meta: ReactNode, detail?: ReactNode) => (
    <div className="ig-card ig-card--plain">
      <div className="ig-card__top">
        <strong className="ig-card__big">{title}</strong>
        <span className="ig-card__meta">{meta}</span>
      </div>
      {detail && <span className="ig-card__detail">{detail}</span>}
    </div>
  );

  if (!integration) {
    return plain(
      "no integration branch yet",
      branch,
      <>Orch creates {branch} with its first merge. Readiness shows here once it exists.</>,
    );
  }
  if (!trunk) {
    return plain(
      "trunk unknown",
      branch,
      read.detached ? (
        <>
          HEAD is detached in {target ? <Mono>{target}</Mono> : "the target"}, so there is no trunk to compare against.
          Check out a branch to see readiness.
        </>
      ) : (
        <>The target has no main or master branch to compare against. Check out a branch to see readiness.</>
      ),
    );
  }
  const ahead = read.integration_vs_trunk?.ahead ?? 0;
  if (read.integration_vs_trunk && ahead === 0) {
    return plain(
      `nothing ahead of ${trunk.name}`,
      branch,
      <>
        {branch} has no commits that {trunk.name} lacks, so there is nothing to merge.
      </>,
    );
  }

  const meta = (
    <>
      {branch} {"\u00b7"} {ahead} commit{ahead === 1 ? "" : "s"} ahead of {trunk.name}
    </>
  );
  const carried = rows.filter((r) => r.landing.kind === "merged");
  const merge = read.trunk_merge;
  const list = carried.length > 0 && (
    <div className="ig-card__landed">
      {carried.map((r) => (
        <Carried key={r.git.slot} row={r} />
      ))}
    </div>
  );
  if (merge?.state === "conflict") {
    const [first, ...more] = merge.paths;
    return (
      <div className="ig-card ig-card--bad">
        <div className="ig-card__top">
          <strong className="ig-card__big ig-card__big--bad">
            conflicts with {trunk.name}
            {first && (
              <>
                {" in "}
                <Mono>{first}</Mono>
                {more.length > 0 && ` and ${more.length} more`}
              </>
            )}
          </strong>
          <span className="ig-card__meta">{meta}</span>
        </div>
        {list}
      </div>
    );
  }
  if (merge?.state === "clean") {
    return (
      <div className="ig-card ig-card--ok">
        <div className="ig-card__top">
          <strong className="ig-card__big ig-card__big--ok">merges into {trunk.name} cleanly</strong>
          <span className="ig-card__meta">{meta}</span>
        </div>
        {list}
      </div>
    );
  }
  const note = merge?.state === "unmeasured" ? `not measured: ${merge.why}` : predicting ? "checking\u2026" : "not measured";
  return (
    <div className="ig-card ig-card--plain">
      <div className="ig-card__top">
        <strong className="ig-card__big">{`merge into ${trunk.name}: ${note}`}</strong>
        <span className="ig-card__meta">{meta}</span>
      </div>
      {list}
    </div>
  );
}

function Head({ when, trunk }: { when: string; trunk?: string }) {
  return (
    <div className="ig-title">
      <h3>Integration</h3>
      {trunk && <span className="when">{trunk}</span>}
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
      <Head
        trunk={read.trunk ? `trunk: ${read.trunk.name}` : "trunk unknown"}
        when={`read ${ago(now, state.at)} · ${state.predicting ? "predicting conflicts…" : `refreshes every ${REFRESH_MS / 1000} s`}`}
      />
      <Readiness read={read} rows={rows} predicting={state.predicting} target={store?.target ?? null} />
      <div className="ig-refs">
        <span className="k">Trunk</span>
        {read.trunk ? (
          <span>
            <b className="mono">{read.trunk.name}</b> @ <Mono>{short(read.trunk.tip)}</Mono> <span className="none">{trunkNote}</span>
          </span>
        ) : (
          <span>
            <span className="none">trunk unknown</span>
          </span>
        )}
        <span className="k">Integration</span>
        {read.integration ? (
          <span>
            <b className="mono">{read.integration.name}</b> @ <Mono>{short(read.integration.tip)}</Mono>{" "}
            <span className="none">
              &middot; worktree <Mono>{read.worktree}</Mono>
            </span>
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
                  <small>{row.git.exists ? <Mono>{row.git.branch}</Mono> : <span className="none">branch not found</span>}</small>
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
