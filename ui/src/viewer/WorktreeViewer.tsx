import { useEffect, useState } from "react";
import { Prose } from "../order/Prose";
import { MAX_PREVIEW_BYTES, tauriSource, type DocEntry, type ViewerSource } from "./api";
import { frameDoc } from "./frame";
import "./viewer.css";

const POLL_MS = 5000;

type Props = { pane: string; source?: ViewerSource };
type Loaded = { path: string; text?: string; error?: string };

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function age(ms: number): string {
  const minutes = Math.floor((Date.now() - ms) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes}m`;
  if (minutes < 1440) return `${Math.floor(minutes / 60)}h`;
  return `${Math.floor(minutes / 1440)}d`;
}

export function WorktreeViewer({ pane, source = tauriSource }: Props) {
  const [collapsed, setCollapsed] = useState(false);
  // keyed by pane so one worker's list and selection never show for another
  return <Panel key={pane} pane={pane} source={source} collapsed={collapsed} onCollapse={setCollapsed} />;
}

function Panel({
  pane,
  source,
  collapsed,
  onCollapse,
}: Required<Props> & { collapsed: boolean; onCollapse: (collapsed: boolean) => void }) {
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
      <header className="viewer__head">
        <span className="viewer__label">Worktree files</span>
        <button type="button" className="viewer__toggle" onClick={() => onCollapse(true)}>
          collapse ›
        </button>
      </header>

      {listError !== null ? (
        <p className="viewer__note">{listError}</p>
      ) : files?.length === 0 ? (
        <p className="viewer__note">No HTML or Markdown files in this worktree yet.</p>
      ) : (
        <ul className="viewer__files">
          {files?.map((f) => (
            <li key={f.path}>
              <button
                type="button"
                className="viewer__file"
                aria-pressed={f.path === selected}
                title={f.path}
                onClick={() => setSelected(f.path)}
              >
                <span className="viewer__kind">{f.kind.toUpperCase()}</span>
                <span className="viewer__path">{f.path}</span>
                <span className="viewer__age">{age(f.modified_ms)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}

      {file && (
        <div className="viewer__preview">
          {tooLarge ? (
            <p className="viewer__note">too large to preview</p>
          ) : doc?.error !== undefined ? (
            <p className="viewer__note">{doc.error}</p>
          ) : doc?.text === undefined ? null : file.kind === "html" ? (
            <>
              <span className="viewer__caption">sandboxed · no network · can't reach the app</span>
              {/* no scripts (D-347): a script can navigate the frame to any URL */}
              <iframe
                key={file.path}
                className="viewer__frame"
                sandbox=""
                srcDoc={frameDoc(doc.text)}
                title={file.path}
              />
            </>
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
