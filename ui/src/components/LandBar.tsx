// Land to trunk, the review's foot (D-266, D-401; look per D-307). Land to trunk is
// the one accent fill; a refusal is needs-you text with no edge, the button kept, disabled.

import type { LandState } from "../fleet/review";

const short = (sha: string) => sha.slice(0, 7);

function shortBranch(branch: string): string {
  const parts = branch.split("/");
  return parts.length > 2 ? `${parts[0]}/…/${parts.slice(-2).join("/")}` : branch;
}

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

export function LandBar({
  state,
  busy,
  onLand,
  onCheck,
}: {
  state: LandState | null;
  busy: boolean;
  onLand: () => void;
  onCheck: () => void;
}) {
  if (!state) return <footer className="land land__quiet">Checking whether this run can land…</footer>;
  const button = (enabled: boolean) => (
    <button className="land__btn" disabled={!enabled || busy} onClick={onLand}>
      {busy ? "Landing…" : "Land to trunk"}
    </button>
  );
  switch (state.state) {
    case "ready":
      return (
        <footer className="land">
          <span className="land__text">
            <span>
              <span className="rv-mono">{shortBranch(state.from)}</span> into <span className="rv-mono">{state.into}</span> in your folder
            </span>
            <span className="land__sub">
              No conflicts predicted. {plural(state.commits.length, "commit")}, touching {plural(state.files, "file")}.
            </span>
          </span>
          <span className="land__grow" />
          {button(true)}
        </footer>
      );
    case "refused":
      return (
        <footer className="land land--refused">
          <span className="land__text">
            <span>{state.why}</span>
            {state.paths.length > 0 && <span className="land__sub rv-mono">{state.paths.join(", ")}</span>}
          </span>
          <span className="land__grow" />
          <button className="land__btn land__btn--quiet" onClick={onCheck}>
            Check again
          </button>
          {button(false)}
        </footer>
      );
    case "landed":
      return (
        <footer className="land">
          <span className="land__text">
            <span>
              Landed {plural(state.commits, "commit")} into <span className="rv-mono">{state.into}</span> as{" "}
              <span className="rv-mono">{short(state.after)}</span>.
            </span>
            <span className="land__sub">
              To undo, if nothing has landed since, run <span className="rv-chip">git reset --hard {short(state.before)}</span> in your folder.
            </span>
          </span>
        </footer>
      );
    case "nothing":
      return (
        <footer className="land land__quiet">
          <span>
            <span className="rv-mono">{state.into}</span> already has everything this fleet integrated.
          </span>
        </footer>
      );
    case "unavailable":
      return <footer className="land land__quiet">{state.why}</footer>;
  }
}
