// The right panel's status row, right side (D-307): each limit the order set,
// against what is used where the app knows it. Spend and attempts used come with S4's limit data.

import type { Limits } from "../order/types";

const span = (min: number) => (min < 60 ? `${min} m` : `${Math.floor(min / 60)} h${min % 60 ? ` ${min % 60} m` : ""}`);

export function LimitsLine({ limits, startedMs, now }: { limits?: Limits; startedMs?: number; now: number }) {
  if (!limits) return null;
  const parts: { k: string; used?: string; cap: string }[] = [];
  if (limits.spend_usd != null) parts.push({ k: "spend", cap: `$${limits.spend_usd}` });
  if (limits.time_min != null)
    parts.push({ k: "time", used: startedMs ? span(Math.max(0, Math.floor((now - startedMs) / 60_000))) : undefined, cap: span(limits.time_min) });
  if (limits.attempts != null) parts.push({ k: "attempts", cap: String(limits.attempts) });
  if (parts.length === 0) return null;
  return (
    <span className="limitline mono">
      {parts.map((p, i) => (
        <span key={p.k}>
          {i > 0 && " · "}
          {p.k} {p.used && <b>{p.used}</b>}
          {p.used ? "/" : "≤ "}
          {p.cap}
        </span>
      ))}
    </span>
  );
}
