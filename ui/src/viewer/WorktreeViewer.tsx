import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Prose } from "../order/Prose";
import { MAX_PREVIEW_BYTES, tauriSource, type ViewerSource } from "./api";
import { ICON } from "../shell/Frame";
import { frameDoc } from "./frame";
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
  /// The viewer is the whole window (D-494): nothing to collapse, fill or move out.
  standalone?: boolean;
  onPopOut?: (path: string | null) => Promise<void>;
};
type Loaded = { path: string; text?: string; error?: string };

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function WorktreeViewer({ pane, source = tauriSource, head, docs, open, standalone, onPopOut }: Props) {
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
  return <Panel key={pane} pane={pane} source={source} head={head} docs={docs ?? own} open={shown} collapsed={collapsed} onCollapse={setCollapsed} full={full} onFull={setFull} standalone={standalone} onPopOut={onPopOut} />;
}

function Panel({
  pane,
  source,
  head,
  docs: { files, error: listError },
  open,
  collapsed,
  onCollapse,
  full,
  onFull,
  standalone,
  onPopOut,
}: Required<Pick<Props, "pane" | "source" | "docs" | "open">> & Pick<Props, "head" | "standalone" | "onPopOut"> & {
  collapsed: boolean;
  onCollapse: (collapsed: boolean) => void;
  full: boolean;
  onFull: (full: boolean) => void;
}) {
  const [selected, setSelected] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [popError, setPopError] = useState<string | null>(null);

  useEffect(() => {
    if (files) setSelected((prev) => (files.some((f) => f.path === prev) ? prev : (files[0]?.path ?? null)));
  }, [files]);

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
  const path = file?.path;
  const modified = file?.modified_ms;
  const tooLarge = !!file && file.size > MAX_PREVIEW_BYTES;

  useEffect(() => {
    if (path === undefined || tooLarge) return;
    let live = true;
    source.read(pane, path).then(
      (text) => live && setLoaded({ path, text }),
      (e) => live && setLoaded({ path, error: message(e) }),
    );
    return () => {
      live = false;
    };
  }, [pane, source, path, modified, tooLarge]);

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

  const doc = loaded?.path === path ? loaded : null;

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
            </button>
          ))}
        </div>
        <span className="viewer__grow" />
        {files?.some((f) => f.kind === "html") && (
          <span className="viewer__sandbox" title="sandboxed · no network · can't reach the app">
            sandboxed: no scripts, no network
          </span>
        )}
        {!standalone && file && (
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
                  onPopOut(selected).catch((e) => setPopError(message(e)));
                }}
              >
                <svg {...ICON}>
                  <path d="M7 3H3v10h10V9M9.5 2.5h4v4M13.5 2.5 8 8" />
                </svg>
              </button>
            )}
          </>
        )}
        {!standalone && !full && (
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
          {tooLarge ? (
            <p className="viewer__note">too large to preview</p>
          ) : doc?.error !== undefined ? (
            <p className="viewer__note">{doc.error}</p>
          ) : doc?.text === undefined ? null : file.kind === "html" ? (
            <div className="viewer__html">
              {/* no scripts (D-347): a script can navigate the frame to any URL */}
              <iframe
                key={file.path}
                className="viewer__frame"
                sandbox=""
                srcDoc={frameDoc(doc.text)}
                title={file.path}
              />
            </div>
          ) : (
            <div className="viewer__md" key={file.path}>
              <Prose markdown={doc.text} />
            </div>
          )}
        </div>
      )}
    </aside>
  );
}
