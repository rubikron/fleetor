// Home with no fleet open: the live fleet's cards, the recent runs, and the way to New fleet
// (D-307), which is a dialog over this frame.

import type { RunsView } from "../fleet/useRuns";
import { HomeCards, type HomeCardsProps } from "./MissionControl";

interface HomepageProps {
  runs: RunsView;
  /// A launch is in flight: the session rows wait for it.
  launching: boolean;
  onNewFleet: () => void;
  onOpen: (id: string) => void;
  onShowFleet: () => void;
  /// The live fleet's worker cards; null with no fleet running.
  fleet?: HomeCardsProps | null;
}

export function Homepage({
  runs,
  launching,
  onNewFleet,
  onOpen,
  onShowFleet,
  fleet,
}: HomepageProps) {
  return (
    <div className="home">
      {fleet && <HomeCards {...fleet} />}
      <div className="homepage">
        <div className="homepage__empty">
          {!fleet && runs.runs.length === 0 && <p>No fleet yet.</p>}
          <button className="btn" onClick={onNewFleet}>
            New fleet
          </button>
        </div>
        {runs.runs.length > 0 && (
          <div className="homepage__sessions">
            <h3 className="homepage__heading">Recent</h3>
            <ul className="homepage__run-list">
              {runs.runs.slice(0, 5).map((run) => {
                const body = (
                  <>
                    <span className="homepage__run-label">{run.label || run.id.slice(0, 8)}</span>
                    <span className="homepage__run-meta mono">
                      {run.state === "running"
                        ? "Running now"
                        : run.state === "archiving"
                          ? "Archiving…"
                          : run.cannot_reopen
                            ? `can’t reopen — ${run.cannot_reopen}`
                            : `${run.messages} msgs${run.target ? ` · ${run.target}` : ""}`}
                    </span>
                  </>
                );
                return (
                  <li key={run.id}>
                    {run.state === "running" ? (
                      <button className="homepage__run" onClick={onShowFleet} title="Go to the running fleet">
                        {body}
                      </button>
                    ) : run.state === "archiving" || run.cannot_reopen ? (
                      <div className="homepage__run homepage__run--closed">{body}</div>
                    ) : (
                      <button
                        className="homepage__run"
                        onClick={() => onOpen(run.id)}
                        disabled={launching}
                        title="Open this session — the fleet you have now is archived first"
                      >
                        {body}
                      </button>
                    )}
                  </li>
                );
              })}
            </ul>
            {runs.error && <p className="homepage__error">{runs.error}</p>}
          </div>
        )}
      </div>
    </div>
  );
}
