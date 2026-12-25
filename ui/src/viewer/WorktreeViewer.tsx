import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Prose } from "../order/Prose";
import { MAX_PREVIEW_BYTES, tauriSource, type DocEntry, type ViewerSource } from "./api";
import { frameDoc } from "./frame";
import "./viewer.css";

const POLL_MS = 5000;

type Props = { pane: string; source?: ViewerSource; head?: ReactNode };
type Loaded = { path: string; text?: string; error?: string };

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function WorktreeViewer({ pane, source = tauriSource, head }: Props) {
  const [collapsed, setCollapsed] = useState(false);
  // keyed by pane so one worker's list and selection never show for another
  return <Panel key={pane} pane={pane} source={source} head={head} collapsed={collapsed} onCollapse={setCollapsed} />;
}

function Panel({
  pane,
  source,
  head,
  collapsed,
  onCollapse,
}: Required<Pick<Props, "pane" | "source">> & Pick<Props, "head"> & { collapsed: boolean; onCollapse: (collapsed: boolean) => void }) {
  const [files, setFiles] = useState<DocEntry[] | null>(null);
  const [listError, setListError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<Loaded | null>(null);

  useEffect(() => {
    let live = true;
    let timer: number | undefined;
    const poll = async () => {
      try {
        const next = await source.list(pane);
        if (!live) return;
        setFiles(next);
        setListError(null);
        setSelected((prev) => (next.some((f) => f.path === prev) ? prev : (next[0]?.path ?? null)));
      } catch (e) {
        if (!live) return;
        setFiles(null);
        setListError(message(e));
      }
      timer = window.setTimeout(poll, POLL_MS);
    };
    void poll();
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [pane, source]);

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
    <aside className="viewer">
      {head}
      <div className="viewer__bar">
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
        <button type="button" className="viewer__toggle" aria-label="Collapse worktree files" onClick={() => onCollapse(true)}>
          ›
        </button>
      </div>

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
