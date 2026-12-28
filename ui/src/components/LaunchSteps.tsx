// A launch before its panes exist: the backend's own steps, drawn as a pane's boot
// steps are, which take over once orch is placed (D-491).

import { useEffect, useState } from "react";
import { onLaunchStep, type LaunchStep } from "../fleet/api";

const LABEL: Record<LaunchStep, (reopen: boolean) => string> = {
  checking: () => "checking logins and models",
  closing: () => "stopping and saving the running fleet",
  opening: (reopen) => (reopen ? "restoring the saved sessions" : "setting up the project copy"),
};

export function LaunchStepList({ title, reopen, closes, at }: { title: string; reopen: boolean; closes: boolean; at: LaunchStep }) {
  const steps: LaunchStep[] = closes ? ["checking", "closing", "opening"] : ["checking", "opening"];
  const now = steps.indexOf(at);
  return (
    <div className="launch-steps" role="status">
      <h2>{title}</h2>
      <div className="boot-sequence">
        {steps.map((step, i) => (
          <div key={step} className={`boot-step ${i < now ? "boot-step--done" : i === now ? "boot-step--active" : ""}`}>
            <span className="boot-step__mark">{i < now ? "✓" : i === now ? "▸" : "·"}</span>
            <span className="boot-step__label">{LABEL[step](reopen)}</span>
            {i === now && <span className="boot-step__cursor" />}
          </div>
        ))}
      </div>
    </div>
  );
}

/// The step a launch is on, from before the launch is asked for so none is missed.
export function useLaunchStep(): [LaunchStep, () => void] {
  const [at, setAt] = useState<LaunchStep>("checking");
  useEffect(() => {
    const off = onLaunchStep(setAt);
    return () => void off.then((stop) => stop()).catch(() => {});
  }, []);
  return [at, () => setAt("checking")];
}
