// Delete a lineage (R15, D-446): what goes, what is kept, and one box to take
// unlanded work too.

import { useState } from "react";
import type { DeletePlan } from "../fleet/types";

export interface DeleteSheetProps {
  label: string;
  plan: DeletePlan | null;
  error?: string | null;
  busy?: boolean;
  onCancel: () => void;
  onConfirm: (takeUnlanded: boolean) => void;
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export function DeleteSheet({ label, plan, error, busy, onCancel, onConfirm }: DeleteSheetProps) {
  const [take, setTake] = useState(false);
  return (
    <div className="sheet-scrim" role="dialog" aria-label={`Delete ${label}`}>
      <div className="delete-sheet">
        <h3>Delete “{label}”?</h3>
        {plan ? (
          <ul className="delete-sheet__goes">
            <li>{plural(plan.sittings, "archived sitting")} and their sessions</li>
            {plan.worktrees > 0 && <li>{plural(plan.worktrees, "worktree")}</li>}
            {plan.branches > 0 && (
              <li>
                {plural(plan.branches, "branch", "branches")} already in your branches
                {plan.repo ? ` (${plan.repo})` : ""}
              </li>
            )}
          </ul>
        ) : (
          !error && <p className="delete-sheet__loading">Checking what this removes…</p>
        )}
        {plan && plan.kept.length > 0 && (
          <div className="delete-sheet__kept">
            <p>Kept, because this is work that never landed and fLeetor holds the only copy:</p>
            <ul>
              {plan.kept.map((k) => (
                <li key={k.name}>
                  <span className="mono">{k.name}</span> {k.why}
                </li>
              ))}
            </ul>
            <label className="delete-sheet__take">
              <input type="checkbox" checked={take} onChange={(e) => setTake(e.target.checked)} />
              Delete {plan.kept.length === 1 ? "it" : `these ${plan.kept.length}`} too
            </label>
          </div>
        )}
        {error && <p className="delete-sheet__error">{error}</p>}
        <div className="delete-sheet__actions">
          <button onClick={onCancel} disabled={busy}>
            Cancel
          </button>
          <button className="delete-sheet__delete" onClick={() => onConfirm(take)} disabled={!plan || busy}>
            Delete
          </button>
        </div>
      </div>
    </div>
  );
}
