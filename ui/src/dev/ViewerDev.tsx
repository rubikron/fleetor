import { useEffect, useState } from "react";
import { WorktreeViewer } from "../viewer/WorktreeViewer";
import { viewerFixtures } from "./viewerFixtures";

type Scenario = keyof typeof viewerFixtures;

/// `?dev=viewer`: fixtures (`&scenario=`, `&tab=<path>`, `&collapsed`). `?dev=viewer&live&pane=worker-1`: the running fleet.
export default function ViewerDev() {
  const query = new URLSearchParams(location.search);
  const live = query.has("live");
  const [scenario, setScenario] = useState<Scenario>((query.get("scenario") as Scenario | null) ?? "two files");

  useEffect(() => {
    const params = new URLSearchParams(location.search);
    const tab = params.get("tab");
    const target = params.has("collapsed") ? ".viewer__toggle" : tab && `[role="tab"][title="${tab}"]`;
    if (!target) return;
    const timer = window.setTimeout(() => document.querySelector<HTMLElement>(target)?.click(), 300);
    return () => window.clearTimeout(timer);
  }, []);

  return (
    <div style={{ display: "flex", justifyContent: "flex-end", height: "100%" }}>
      {!live && (
        <nav style={{ marginRight: "auto", display: "flex", alignItems: "flex-start", gap: "0.5rem", padding: "0.5rem" }}>
          {(Object.keys(viewerFixtures) as Scenario[]).map((name) => (
            <button key={name} type="button" aria-pressed={name === scenario} onClick={() => setScenario(name)}>
              {name}
            </button>
          ))}
          <button
            type="button"
            onClick={() => {
              const root = document.documentElement;
              root.dataset.theme = root.dataset.theme === "light" ? "dark" : "light";
            }}
          >
            theme
          </button>
        </nav>
      )}
      {live ? (
        <WorktreeViewer pane={query.get("pane") ?? "worker-1"} />
      ) : (
        <WorktreeViewer key={scenario} pane="worker-3" source={viewerFixtures[scenario]} />
      )}
    </div>
  );
}
