import { invoke } from "@tauri-apps/api/core";

export type DocEntry = { path: string; kind: "html" | "md"; modified_ms: number; size: number; ignored?: boolean };

export type ViewerSource = {
  list(pane: string): Promise<DocEntry[]>;
  read(pane: string, path: string): Promise<string>;
};

export const MAX_PREVIEW_BYTES = 1_048_576;

/// The seat's documents in a window of their own (D-494).
export const openDocsWindow = (pane: string, path: string | null, dark: boolean) => invoke<void>("docs_window_open", { pane, path, dark });
export const docsWindows = () => invoke<string[]>("docs_windows");

export const tauriSource: ViewerSource = {
  list: (pane) => invoke<DocEntry[]>("worktree_docs", { pane }),
  read: (pane, path) => invoke<string>("worktree_doc", { pane, path }),
};
