// The Integration view: how each worker branch stands against trunk and the
// integration branch (WP-36). Read-only: it reads git and the task chain and
// writes nothing; orch does the merging.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { fetchIntegration } from "../fleet/api";
import { replayBoard } from "../fleet/board";
import { integrationRows, receiptRefs, type IncomingState, type IntegrationRow } from "../fleet/integration";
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

function ago(now: number, at: number): string {
  const s = Math.max(0, Math.floor((now - at) / 1000));
  return s < 2 ? "just now" : `${s} s ago`;
}

const Skeleton = ({ width }: { width?: string }) => <span className="ig-sk" style={width ? { width } : undefined} />;

function seatLabel(panes: PaneIdentityMap, slot: number): string {
  const id = panes[workerPane(slot)];
  return [workerPane(slot), id?.harness, id?.model].filter(Boolean).join(" · ");
}

function verdictPhrase(row: IntegrationRow): string {
  const who = row.verdictBy ? ` by ${row.verdictBy}` : "";
  if (row.verdict === "not met") return row.verdictOlder ? `not met${who}, before the latest receipt` : `not met${who}`;
  if (row.verdict === "met") return row.verdictOlder ? `verdict${who} predates the receipt` : `met${who}`;
  const reviewer = row.task?.block.reviewer;
  return reviewer ? `no verdict from ${reviewer} yet` : "no verdict yet";
}

function Reason({ row, read }: { row: IntegrationRow; read: IntegrationRead }) {
  const { git, prediction, landing } = row;
  const verdict = verdictPhrase(row);
  const sep = " \u00b7 ";
  switch (row.state) {
    case "conflict": {
      const paths = prediction?.state === "conflict" ? prediction.paths : [];
      return (
        <>
          conflicts with integration
          {paths[0] && (
            <>
              {" in "}
              <Mono>{paths[0]}</Mono>
              {paths.length > 1 && ` and ${paths.length - 1} more`}
            </>
          )}
          {sep}
          {verdict}
        </>
      );
    }
    case "receipt stale":
      return (
        <>
          branch is at <Mono>{short(git.tip ?? "")}</Mono>, after the receipt{sep}
          {verdict}
        </>
      );
    case "merged":
      return (
        <>
          in {read.integration ? <Mono>{read.integration.name}</Mono> : "integration"} at <Mono>{short(git.tip ?? "")}</Mono>
          {sep}
          {verdict}
          {row.flag && (
            <>
              {sep}
              <span className="ig-flag">{row.flag}</span>
            </>
          )}
        </>
      );
    case "nothing to land":
      if (!git.exists) return <>branch not found</>;
      return <>0 ahead of {read.integration ? "integration" : "trunk"}</>;
    default: {
      const check =
        prediction?.state === "clean"
          ? "clean against integration"
          : prediction?.state === "unmeasured"
            ? `not measured: ${prediction.why}`
            : landing.kind === "pending"
              ? "checking\u2026"
              : null;
      return (
        <>
          {verdict}
          {check && sep + check}
        </>
      );
    }
  }
}

const PILL: Record<IncomingState, string> = {
  conflict: "pill pill--bad",
  "receipt stale": "pill pill--bad",
  "waiting on review": "pill pill--wait",
  ready: "pill pill--ok",
  merged: "pill pill--ok ig-pill--muted",
  "nothing to land": "pill ig-pill--quiet",
};

function aheadOf(row: IntegrationRow): number | null {
  return (row.git.vs_integration ?? row.git.vs_trunk)?.ahead ?? null;
}

function Ahead({ n }: { n: number | null }) {
  if (n === null) return <span className="ig-ahead" />;
  return (
    <span className="ig-ahead">
      {Array.from({ length: Math.min(n, 6) }, (_, i) => (
        <i key={i} />
      ))}
      <span>{n} ahead</span>
    </span>
  );
}

function Evidence({ row }: { row: IntegrationRow }) {
  const r = row.git.receipt;
  if (!r) return <span className="ig-hash ig-hash--none">no receipt</span>;
  return (
    <span className="ig-hash">
      {row.receiptStatus ? `${row.receiptStatus} @ ` : "@ "}
      {short(r.commit)}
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
        <IncomingHead note="reading\u2026" />
        <div className="ig-grid">
          {WORKER_SLOTS.map((slot) => (
            <div className="ig-br" key={slot}>
              <span>
                <Skeleton width="80%" />
              </span>
              <span className="ig-br__body">
                <b>{seatLabel(panes, slot)}</b>
                <Skeleton width="60%" />
              </span>
              <span className="ig-ahead">
                <Skeleton />
              </span>
              <span className="ig-hash">
                <Skeleton />
              </span>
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
  return wrap(
    <>
      <Head
        trunk={read.trunk ? `trunk: ${read.trunk.name}` : "trunk unknown"}
        when={`read ${ago(now, state.at)} · ${state.predicting ? "predicting conflicts…" : `refreshes every ${REFRESH_MS / 1000} s`}`}
      />
      <Readiness read={read} rows={rows} predicting={state.predicting} target={store?.target ?? null} />
      <IncomingHead note={`${rows.length} worker branch${rows.length === 1 ? "" : "es"}`} />
      {rows.length === 0 ? (
        <div className="ig-empty">
          <strong>no worker branches</strong>
          <span className="ig-note">no seat has committed since this run started</span>
        </div>
      ) : (
        <div className="ig-grid">
          {rows.map((row) => {
            const detail = detailOf(row, read);
            const shown = detail && open === row.git.slot;
            const edge = row.state === "conflict" || row.state === "receipt stale" ? " rowedge rowedge--hot" : row.state === "waiting on review" ? " rowedge rowedge--warm" : "";
            const cells = (
              <>
                <span>
                  <span className={PILL[row.state]}>{row.state}</span>
                </span>
                <span className="ig-br__body">
                  <b>{row.task ? `${workerPane(row.git.slot)} \u00b7 #${row.task.number}` : workerPane(row.git.slot)}</b>
                  <span className="ig-br__sub">
                    <Reason row={row} read={read} />
                  </span>
                </span>
                <Ahead n={aheadOf(row)} />
                <Evidence row={row} />
              </>
            );
            return (
              <div key={row.git.slot}>
                {detail ? (
                  <button
                    type="button"
                    className={`ig-br ig-br--btn${edge} ${shown ? "open" : ""}`}
                    aria-expanded={!!shown}
                    onClick={() => setOpen(shown ? null : row.git.slot)}
                  >
                    {cells}
                  </button>
                ) : (
                  <div className={`ig-br${edge}`}>{cells}</div>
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

function IncomingHead({ note }: { note: string }) {
  return (
    <div className="ig-sec">
      <b>Incoming</b>
      <span>{note}</span>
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
