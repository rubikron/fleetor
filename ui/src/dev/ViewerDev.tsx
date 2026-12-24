import { useState } from "react";
import { WorktreeViewer } from "../viewer/WorktreeViewer";
import { viewerFixtures } from "./viewerFixtures";

type Scenario = keyof typeof viewerFixtures;

/// `?dev=viewer`: fixtures. `?dev=viewer&live&pane=worker-1`: the running fleet.
export default function ViewerDev() {
  const query = new URLSearchParams(location.search);
  const live = query.has("live");
  const [scenario, setScenario] = useState<Scenario>("three files");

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
