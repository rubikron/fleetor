import { useSyncExternalStore } from "react";
import type { DocState, LiveDoc } from "./liveDoc";

export function useDocState(doc: LiveDoc): DocState {
  return useSyncExternalStore(doc.subscribe, () => doc.state);
}

/// What stands between the typed text and its save: the other side changed too, or the
/// save failed. Nothing when all is well.
export function ChangedLine({ doc, changed }: { doc: LiveDoc; changed: string }) {
  const { theirs, error, held } = useDocState(doc);
  if (theirs === null && error === null && !held) return null;
  const line = theirs === null ? /^line (\d+):/.exec(error ?? "")?.[1] : undefined;
  return (
    <div className="md-line" role="status">
      <span className={theirs === null && error !== null ? "md-line__text md-line__text--error" : "md-line__text"}>
        {theirs !== null ? changed : error !== null ? `Not saved: ${error}.` : "Not saved."}
        {held && " Close again to discard what you typed."}
      </span>
      {line && (
        <button type="button" className="btn" onClick={() => doc.goTo?.(Number(line))}>
          Show the line
        </button>
      )}
      {theirs !== null && (
        <>
          <button type="button" className="btn" onClick={() => doc.useTheirs()}>
            Use the new version
          </button>
          <button type="button" className="btn" onClick={() => doc.keepMine()}>
            Keep mine
          </button>
        </>
      )}
    </div>
  );
}
