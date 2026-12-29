import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { useTheme } from "../ui/useTheme";
import { useZoom } from "../ui/useZoom";
import { useDocs, useNewDoc, type OpenDoc } from "./useDocs";
import { WorktreeViewer } from "./WorktreeViewer";

/// The whole of a documents window (D-494): one seat's files, a new one shown as it is written.
export function DocsWindow({ pane, path }: { pane: string; path: string | null }) {
  useTheme();
  useZoom();
  const docs = useDocs(pane);
  const show = useCallback((next: string) => setOpen({ pane, path: next, nonce: Date.now() }), [pane]);
  const [open, setOpen] = useState<OpenDoc | null>(path === null ? null : { pane, path, nonce: 0 });
  useNewDoc("window", pane, docs.files, setOpen);
  useEffect(() => {
    const off = listen<string | null>("fleet://docs-show", (e) => e.payload !== null && show(e.payload));
    return () => void off.then((stop) => stop());
  }, [show]);
  return (
    <div className="docs-window">
      <WorktreeViewer pane={pane} docs={docs} open={open} standalone />
    </div>
  );
}
