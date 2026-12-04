// A poll of `fleet_attention` (WP-35, D-172). The shell reads paint, exit and the
// transcript's last turn; this only asks.

import { useEffect, useState } from "react";
import { fetchAttention } from "./api";
import type { AttentionMap } from "./types";

const POLL_MS = 3_000;

export interface AttentionView {
  map: AttentionMap;
  /// The last read failed; today's status words stand until one succeeds.
  failed: boolean;
}

export const NO_ATTENTION: AttentionView = { map: {}, failed: false };

export function useAttention(active: boolean): AttentionView {
  const [view, setView] = useState<AttentionView>(NO_ATTENTION);

  useEffect(() => {
    if (!active) return;
    let cancelled = false;

    const poll = async () => {
      try {
        const rows = await fetchAttention();
        if (cancelled) return;
        const map: AttentionMap = {};
        for (const row of rows) map[row.pane] = row;
        setView({ map, failed: false });
      } catch {
        if (!cancelled) setView({ map: {}, failed: true });
      }
    };

    void poll();
    const id = window.setInterval(() => void poll(), POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [active]);

  return view;
}
