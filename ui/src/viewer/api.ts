import { invoke } from "@tauri-apps/api/core";

export type DocEntry = { path: string; kind: "html" | "md"; modified_ms: number; size: number; ignored?: boolean };

export type ViewerSource = {
  list(pane: string): Promise<DocEntry[]>;
  read(pane: string, path: string): Promise<string>;
  /// Writes `text` only if the file still reads `base` (D-502).
  save(pane: string, path: string, base: string, text: string): Promise<"saved" | "changed">;
};

export const MAX_PREVIEW_BYTES = 1_048_576;

/// A document in a window of its own (D-494).
export const openDocWindow = (pane: string, path: string, dark: boolean) => invoke<void>("doc_window_open", { pane, path, dark });

export const tauriSource: ViewerSource = {
  list: (pane) => invoke<DocEntry[]>("worktree_docs", { pane }),
  read: (pane, path) => invoke<string>("worktree_doc", { pane, path }),
  save: (pane, path, base, text) => invoke<"saved" | "changed">("worktree_doc_save", { pane, path, base, text }),
};
