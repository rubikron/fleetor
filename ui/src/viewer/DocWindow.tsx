import { useEffect, useState } from "react";
import { useTheme } from "../ui/useTheme";
import { useZoom } from "../ui/useZoom";
import { tauriSource, type DocEntry } from "./api";
import { DocView } from "./DocView";
import { useDocs } from "./useDocs";
import "./viewer.css";

/// The whole of a document's own window (D-494): that file, kept up to date.
export function DocWindow({ pane, path }: { pane: string; path: string }) {
  useTheme();
  useZoom();
  const { files, error } = useDocs(pane);
  const now = files?.find((f) => f.path === path);
  const [last, setLast] = useState<DocEntry | null>(null);
  useEffect(() => {
    if (now) setLast(now);
  }, [now]);
  const file = now ?? last;
  const note = error ?? (files && !now ? `${path} was moved or deleted.` : null);
  return (
    <main className="doc-window">
      {note !== null && <p className="viewer__note">{note}</p>}
      {file && <DocView pane={pane} file={file} source={tauriSource} />}
    </main>
  );
}
