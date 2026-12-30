import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { ICON } from "../shell/Frame";
import { tauriSource, type DocEntry, type ViewerSource } from "./api";
import { message } from "../editor/liveDoc";
import { saveAll } from "../editor/pending";
import { DocView } from "./DocView";
import { useStuckPaths } from "./fileDocs";
import { useDocs, type Docs, type OpenDoc } from "./useDocs";
import "./viewer.css";

type Props = {
  pane: string;
  source?: ViewerSource;
  head?: ReactNode;
  /// The pane's documents, when the app already reads them.
  docs?: Docs;
  /// The document to show, as an agent has just written it (D-493).
  open?: OpenDoc | null;
  /// Opens a document in its own window (D-494).
  onPopOut?: (path: string) => Promise<void>;
};

export function WorktreeViewer({ pane, source = tauriSource, head, docs, open, onPopOut }: Props) {
  const [collapsed, setCollapsed] = useState(false);
  const [full, setFull] = useState(false);
  useEffect(() => {
    if (!full) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      setFull(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [full]);
  const own = useDocs(docs ? null : pane, source);
  const shown = open?.pane === pane ? open : null;
  useEffect(() => {
    if (shown) setCollapsed(false);
  }, [shown]);
  // keyed by pane so one worker's list and selection never show for another
  return <Panel key={pane} pane={pane} source={source} head={head} docs={docs ?? own} open={shown} collapsed={collapsed} onCollapse={setCollapsed} full={full} onFull={setFull} onPopOut={onPopOut} />;
}

function Panel({
  pane,
  source,
  head,
  docs: { files: listed, error: listError },
  open,
  collapsed,
  onCollapse,
  full,
  onFull,
  onPopOut,
}: Required<Pick<Props, "pane" | "source" | "docs" | "open">> & Pick<Props, "head" | "onPopOut"> & {
  collapsed: boolean;
  onCollapse: (collapsed: boolean) => void;
  full: boolean;
  onFull: (full: boolean) => void;
}) {
  const [selected, setSelected] = useState<string | null>(null);
  const [popError, setPopError] = useState<string | null>(null);
  // A deleted file keeps its tab while it holds text that is not saved.
  const stuck = useStuckPaths(pane, source);
  const known = useRef(new Map<string, DocEntry>());
  listed?.forEach((f) => known.current.set(f.path, f));
  const files = listed && [...listed, ...stuck.flatMap((path) => (listed.some((f) => f.path === path) ? [] : (known.current.get(path) ?? [])))];
  const paths = files?.map((f) => f.path).join("\0");

  useEffect(() => {
    if (files) setSelected((prev) => (files.some((f) => f.path === prev) ? prev : (files[0]?.path ?? null)));
    // `files` is a new list on every render; `paths` changes with what is in it
  }, [paths]);

  useEffect(() => {
    if (open) setSelected(open.path);
  }, [open]);

  const file = files?.find((f) => f.path === selected);
  const index = files?.findIndex((f) => f.path === selected) ?? -1;
  const tabs = useRef<HTMLDivElement>(null);

  // on selection or reorder only, so a poll does not undo the operator's scrolling
  useEffect(() => {
    tabs.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [selected, index, collapsed]);

  const onTabKey = (e: KeyboardEvent) => {
    if (!files?.length) return;
    const last = files.length - 1;
    const next = { ArrowLeft: index > 0 ? index - 1 : last, ArrowRight: index < last ? index + 1 : 0, Home: 0, End: last }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    setSelected(files[next].path);
    tabs.current?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
  };
  if (collapsed) {
    return (
      <aside className="viewer viewer--collapsed">
        <button type="button" className="viewer__toggle" aria-label="Expand worktree files" onClick={() => onCollapse(false)}>
          ‹
        </button>
        <span className="viewer__label viewer__label--turned">Files</span>
      </aside>
    );
  }

  return (
    <aside className={full ? "viewer viewer--full" : "viewer"}>
      {!full && head}
      <div className="viewer__bar" data-tauri-drag-region={full ? "" : undefined}>
        <div className="viewer__tabs" role="tablist" aria-label="Worktree files" ref={tabs} onKeyDown={onTabKey}>
          {files?.map((f) => (
            <button
              key={f.path}
              type="button"
              role="tab"
              className="viewer__tab"
              aria-selected={f.path === selected}
              tabIndex={f.path === selected ? 0 : -1}
              title={f.path}
              onClick={() => setSelected(f.path)}
            >
              {f.path}
              {stuck.includes(f.path) && <span className="viewer__unsaved"> not saved</span>}
            </button>
          ))}
        </div>
        <span className="viewer__grow" />
        {files?.some((f) => f.kind === "html") && (
          <span className="viewer__sandbox" title="sandboxed · no network · can't reach the app">
            sandboxed: no scripts, no network
          </span>
        )}
        {file && (
          <>
            <button type="button" className="ghost" title={full ? "Exit full screen (Esc)" : "Full screen"} aria-label={full ? "Exit full screen" : "Full screen"} onClick={() => onFull(!full)}>
              <svg {...ICON}>
                <path d={full ? "M9.5 2.5v4h4M13.5 2.5l-4 4M6.5 13.5v-4h-4M2.5 13.5l4-4" : "M9.5 2.5h4v4M6.5 13.5h-4v-4M13.5 2.5l-4 4M2.5 13.5l4-4"} />
              </svg>
            </button>
            {onPopOut && (
              <button
                type="button"
                className="ghost"
                title="Open in a new window"
                aria-label="Open in a new window"
                onClick={() => {
                  onFull(false);
                  setPopError(null);
                  saveAll()
                    .then(() => onPopOut(file.path))
                    .catch((e) => setPopError(message(e)));
                }}
              >
                <svg {...ICON}>
                  <path d="M7 3H3v10h10V9M9.5 2.5h4v4M13.5 2.5 8 8" />
                </svg>
              </button>
            )}
          </>
        )}
        {!full && (
          <button type="button" className="viewer__toggle" aria-label="Collapse worktree files" onClick={() => onCollapse(true)}>
            ›
          </button>
        )}
      </div>

      {popError !== null && <p className="viewer__note">Couldn’t open a new window: {popError}</p>}
      {listError !== null ? (
        <p className="viewer__note">{listError}</p>
      ) : files?.length === 0 ? (
        <p className="viewer__note">No HTML or Markdown files in this worktree yet.</p>
      ) : null}

      {file && (
        <div className="viewer__preview" role="tabpanel" aria-label={file.path}>
          <DocView pane={pane} file={file} source={source} />
        </div>
      )}
    </aside>
  );
}
