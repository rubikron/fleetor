// Land to trunk, the review sheet's foot (D-266, D-401). Refusals keep ink text
// with a needs-you edge (S1's hi-fi, D-305); the button stays, disabled.

import type { LandState } from "../fleet/review";

const short = (sha: string) => sha.slice(0, 7);

function shortBranch(branch: string): string {
  const parts = branch.split("/");
  return parts.length > 2 ? `${parts[0]}/…/${parts.slice(-2).join("/")}` : branch;
}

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
  if (!state) return <footer className="land">Checking whether this run can land…</footer>;
  const button = (enabled: boolean) => (
    <button className="land__btn" disabled={!enabled || busy} onClick={onLand}>
      {busy ? "Landing…" : "Land to trunk"}
    </button>
  );
  switch (state.state) {
    case "ready":
      return (
        <footer className="land">
          <span className="land__line">
            <span className="rv-mono">{shortBranch(state.from)}</span> into <span className="rv-mono">{state.into}</span> in your folder
          </span>
          {button(true)}
          <span className="land__sub">
            No conflicts predicted. {state.commits.length} commit{state.commits.length === 1 ? "" : "s"}, touching {state.files} file
            {state.files === 1 ? "" : "s"}.
          </span>
        </footer>
      );
    case "refused":
      return (
        <footer className="land land--refused">
          <span className="land__line">{state.why}</span>
          <span className="land__acts">
            <button className="land__btn land__btn--quiet" onClick={onCheck}>
              Check again
            </button>
            {button(false)}
          </span>
          {state.paths.length > 0 && <span className="land__sub rv-mono">{state.paths.join(", ")}</span>}
        </footer>
      );
    case "landed":
      return (
        <footer className="land">
          <span className="land__line">
            Landed {state.commits} commit{state.commits === 1 ? "" : "s"} into {state.into} as <span className="rv-mono">{short(state.after)}</span>.
          </span>
          <span className="land__sub">
            To undo, if nothing has landed since, run <span className="rv-mono">git reset --hard {short(state.before)}</span> in your folder.
          </span>
        </footer>
      );
    case "nothing":
      return <footer className="land">{state.into} already has everything this fleet integrated.</footer>;
    case "unavailable":
      return <footer className="land">{state.why}</footer>;
  }
}
