// The new goal / new task screen: the same fields `fleet task post` takes.

import { useState } from "react";
import type { TaskRecord } from "../fleet/board";
import { Field, ListInput, filled, useChange, type TaskOps } from "./taskKit";

export function NewForm({
  kind,
  goals,
  ops,
  onDone,
  onCancel,
}: {
  kind: "goal" | "task";
  goals: TaskRecord[];
  ops: TaskOps;
  onDone: (number: number) => void;
  onCancel: () => void;
}) {
  const [outcome, setOutcome] = useState("");
  const [technical, setTechnical] = useState<string[]>([]);
  const [vision, setVision] = useState<string[]>([]);
  const [instructions, setInstructions] = useState("");
  const [kill, setKill] = useState("");
  const [parent, setParent] = useState<string>("");
  const [error, busy, act] = useChange();

  const submit = () =>
    act(async () => {
      const number = await ops.run({
        action: "post",
        goal: kind === "goal",
        outcome,
        technical: filled(technical),
        vision: filled(vision),
        instructions: instructions.trim() || null,
        parent: parent ? Number(parent) : null,
        kill: kill.trim() || null,
      });
      onDone(Number(number));
    });

  return (
    <div className="task-screen">
      <div className="tasks__head">
        <h3>New {kind}</h3>
      </div>
      <form
        className="task-form task-form--new"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <Field label="Outcome" hint="What this makes possible">
          <input className="task-input" value={outcome} onChange={(e) => setOutcome(e.target.value)} />
        </Field>
        {kind === "task" && (
          <Field label="Technical checks" hint="Optional, something anyone could run">
            <ListInput items={technical} onChange={setTechnical} add="Add a check" placeholder="Another check…" />
          </Field>
        )}
        <Field label="Vision" hint={kind === "task" ? "Optional, which part of the goal it serves" : "Optional, what done looks like"}>
          <ListInput items={vision} onChange={setVision} add="Add another" placeholder="Another…" />
        </Field>
        {kind === "task" && (
          <>
            <Field label="Kill criterion" hint="Optional">
              <input className="task-input" value={kill} onChange={(e) => setKill(e.target.value)} />
            </Field>
            <Field label="Instructions" hint="Optional">
              <textarea
                className="task-input"
                rows={2}
                placeholder="Context a cold worker needs…"
                value={instructions}
                onChange={(e) => setInstructions(e.target.value)}
              />
            </Field>
            <Field label="Goal">
              <select className="task-input" value={parent} onChange={(e) => setParent(e.target.value)}>
                <option value="">No goal</option>
                {goals.map((goal) => (
                  <option key={goal.number} value={goal.number}>
                    #{goal.number} {goal.block.outcome}
                  </option>
                ))}
              </select>
            </Field>
          </>
        )}
        <span className="task-form__k" />
        <div className="task-form__v task-form__actions">
          <button type="submit" className="task-btn task-btn--primary" disabled={busy}>
            Open {kind}
          </button>
          <button type="button" className="task-btn" onClick={onCancel}>
            Cancel
          </button>
        </div>
        {error && <p className="task-form__error">{error}</p>}
      </form>
    </div>
  );
}
