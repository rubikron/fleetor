import { useEffect, useState } from "react";
import { Prose } from "../order/Prose";
import { MAX_PREVIEW_BYTES, type DocEntry, type ViewerSource } from "./api";
import { frameDoc } from "./frame";

type Loaded = { path: string; text?: string; error?: string };

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/// One document, formatted. A change on disk reads it again.
export function DocView({ pane, file, source }: { pane: string; file: DocEntry; source: ViewerSource }) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const { path, modified_ms, size } = file;
  const tooLarge = size > MAX_PREVIEW_BYTES;

  useEffect(() => {
    if (tooLarge) return;
    let live = true;
    source.read(pane, path).then(
      (text) => live && setLoaded({ path, text }),
      (e) => live && setLoaded({ path, error: message(e) }),
    );
    return () => {
      live = false;
    };
  }, [pane, source, path, modified_ms, size, tooLarge]);

  const doc = loaded?.path === path ? loaded : null;
  if (tooLarge) return <p className="viewer__note">too large to preview</p>;
  if (doc?.error !== undefined) return <p className="viewer__note">{doc.error}</p>;
  if (doc?.text === undefined) return null;
  return file.kind === "html" ? (
    <div className="viewer__html">
      {/* no scripts (D-347): a script can navigate the frame to any URL */}
      <iframe key={path} className="viewer__frame" sandbox="" srcDoc={frameDoc(doc.text)} title={path} />
    </div>
  ) : (
    <div className="viewer__md" key={path}>
      <Prose markdown={doc.text} />
    </div>
  );
}
