// The word that takes a status word's slot on a card and a pane head (WP-35).
// A pane with no signal keeps today's status word.

import { paneTone, paneWord, quietFor } from "../lib/attention";
import type { Attention, PaneStatus } from "../fleet/types";

interface AttentionWordProps {
  status: PaneStatus;
  attention?: Attention;
  /// `mc-card__status` or `pane__status`; the tone modifier is added here.
  block: string;
}

export function AttentionWord({ status, attention, block }: AttentionWordProps) {
  return (
    <span className={`${block} mono ${block}--${paneTone(status, attention)}`}>
      {paneWord(status, attention)}
      {attention?.state === "quiet" && attention.quiet_ms !== undefined && (
        <small className="attention__for"> {quietFor(attention.quiet_ms)}</small>
      )}
    </span>
  );
}

export function AttentionBanner() {
  return (
    <p className="attention-banner" role="status">
      <b>Attention</b>
      <span>
        Could not read pane signals: <code>attention read failed</code>. Status words are today&apos;s.
        Trying again in 3 s.
      </span>
    </p>
  );
}
