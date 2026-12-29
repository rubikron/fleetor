import { useEffect, useState } from "react";
import { WorktreeViewer } from "../viewer/WorktreeViewer";
import { useDocs, useNewDoc, type OpenDoc } from "../viewer/useDocs";
import { viewerFixtures, type SampleWorktree } from "./viewerFixtures";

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
        <SampleViewer key={scenario} source={viewerFixtures[scenario]} />
      )}
    </div>
  );
}

/// The viewer as the app mounts it, over a worktree in memory with an agent to write in it.
function SampleViewer({ source }: { source: SampleWorktree }) {
  const [open, setOpen] = useState<OpenDoc | null>(null);
  const docs = useDocs("worker-3", source);
  useNewDoc("sample", "worker-3", docs.files, setOpen);
  const edit = async () => {
    const path = document.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.title;
    if (path) source.write(path, `${await source.read("worker-3", path)}\nThe agent added this.\n`);
  };
  return (
    <>
      <div style={{ display: "flex", flexDirection: "column", gap: "0.5rem", padding: "0.5rem" }}>
        <button type="button" onClick={() => void edit()}>
          agent edits
        </button>
        <button type="button" onClick={() => source.write(`docs/new-${Date.now()}.md`, "# Just written\n")}>
          agent adds a file
        </button>
      </div>
      <WorktreeViewer pane="worker-3" source={source} docs={docs} open={open} />
    </>
  );
}
