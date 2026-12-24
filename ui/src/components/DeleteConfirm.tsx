// Delete a lineage, asked in place (R15, D-446, D-384): what goes, what is kept,
// and one box to take unlanded work too. Esc keeps it.

import { useEffect, useState } from "react";
import type { DeletePlan } from "../fleet/types";

export interface DeleteConfirmProps {
  label: string;
  plan: DeletePlan | null;
  error?: string | null;
  busy?: boolean;
  onCancel: () => void;
  onConfirm: (takeUnlanded: boolean) => void;
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

function takes(plan: DeletePlan): string {
  const parts = [`${plural(plan.sittings, "archived sitting")} and their sessions`];
  if (plan.worktrees > 0) parts.push(plural(plan.worktrees, "worktree"));
  if (plan.branches > 0) parts.push(`${plural(plan.branches, "branch", "branches")} already in your branches`);
  return `Takes ${parts.join(", ")}.`;
}

export function DeleteConfirm({ label, plan, error, busy, onCancel, onConfirm }: DeleteConfirmProps) {
  const [take, setTake] = useState(false);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onCancel]);
  return (
    <div className="delete-confirm" role="group" aria-label={`Delete ${label}`}>
      <p className="delete-confirm__ask">
        <span className="delete-confirm__q">Delete “{label}”?</span>{" "}
        {plan ? takes(plan) : !error && <span className="delete-confirm__muted">Checking what this removes…</span>}
      </p>
      <span className="delete-confirm__actions">
        <button onClick={onCancel} disabled={busy}>
          Keep
        </button>
        <button className="delete-confirm__delete" onClick={() => onConfirm(take)} disabled={!plan || busy}>
          {busy ? "Deleting…" : "Delete"}
        </button>
      </span>
      {plan && plan.kept.length > 0 && (
        <p className="delete-confirm__kept">
          Keeps{" "}
          {plan.kept.map((k, i) => (
            <span key={k.name}>
              {i > 0 && ", "}
              <code className="delete-confirm__branch">{k.name}</code> ({k.why})
            </span>
          ))}
          , work that never landed and fLeetor holds the only copy of.{" "}
          <label>
            <input type="checkbox" checked={take} onChange={(e) => setTake(e.target.checked)} />
            Delete {plan.kept.length === 1 ? "it" : `these ${plan.kept.length}`} too
          </label>
        </p>
      )}
      {error && <p className="delete-confirm__error">{error}</p>}
    </div>
  );
}
