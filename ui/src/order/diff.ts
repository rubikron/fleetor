import type { Limits, OrderBody } from "./types";

export interface Row<T> {
  item: T;
  /// "edited": the current text survives whole, with `inserted` added inside it.
  state: "same" | "new" | "edited" | "removed";
  inserted?: [start: number, end: number];
  /// check, kill or chosen differs.
  detailChanged: boolean;
}

export function insertedRange(before: string, after: string): [number, number] | null {
  if (!before || after.length <= before.length) return null;
  let head = 0;
  while (head < before.length && before[head] === after[head]) head++;
  let tail = 0;
  while (tail < before.length - head && before[before.length - 1 - tail] === after[after.length - 1 - tail]) tail++;
  return head + tail === before.length ? [head, after.length - tail] : null;
}

export function diffList<T>(
  current: T[],
  proposed: T[],
  text: (item: T) => string,
  detail: (item: T) => string = () => "",
): Row<T>[] {
  const left: (T | null)[] = [...current];
  const take = (i: number) => {
    const old = left[i] as T;
    left[i] = null;
    return old;
  };
  const find = (match: (old: T) => boolean) => left.findIndex((old) => old !== null && match(old));

  // exact matches claim their items before any edited match can
  const exact = proposed.map((item) => {
    const i = find((old) => text(old) === text(item));
    return i < 0 ? null : take(i);
  });
  const rows: Row<T>[] = proposed.map((item, n) => {
    let old = exact[n];
    if (old !== null) return { item, state: "same", detailChanged: detail(old) !== detail(item) };
    const i = find((o) => insertedRange(text(o), text(item)) !== null);
    if (i < 0) return { item, state: "new", detailChanged: false };
    old = take(i);
    return {
      item,
      state: "edited",
      inserted: insertedRange(text(old), text(item))!,
      detailChanged: detail(old) !== detail(item),
    };
  });
  left.forEach((old, i) => {
    if (old !== null) rows.splice(Math.min(i, rows.length), 0, { item: old, state: "removed", detailChanged: false });
  });
  return rows;
}

const limitsKey = (l?: Limits) => JSON.stringify([l?.spend_usd ?? null, l?.time_min ?? null, l?.attempts ?? null]);
const listKey = (list?: unknown[]) => JSON.stringify(list ?? []);

export function diffBodies(current: OrderBody, proposed: OrderBody) {
  return {
    changed: {
      check: (current.check ?? "") !== (proposed.check ?? ""),
      situation: (current.situation ?? "") !== (proposed.situation ?? ""),
      assumptions: listKey(current.assumptions) !== listKey(proposed.assumptions),
      approach:
        (current.approach ?? "") !== (proposed.approach ?? "") || listKey(current.options) !== listKey(proposed.options),
      approachProse: (current.approach ?? "") !== (proposed.approach ?? ""),
      blocks: listKey(current.blocks) !== listKey(proposed.blocks),
      predicted: (current.predicted ?? "") !== (proposed.predicted ?? ""),
      limits: limitsKey(current.limits) !== limitsKey(proposed.limits),
      triggers: listKey(current.triggers) !== listKey(proposed.triggers),
    },
    assumptions: diffList(current.assumptions ?? [], proposed.assumptions ?? [], (a) => a.text, (a) => a.check ?? ""),
    options: diffList(current.options ?? [], proposed.options ?? [], (o) => o.text, (o) => String(o.chosen)),
    blocks: diffList(
      current.blocks ?? [],
      proposed.blocks ?? [],
      (b) => b.outcome,
      (b) => JSON.stringify([b.check ?? "", b.kill ?? ""]),
    ),
    triggers: diffList(current.triggers ?? [], proposed.triggers ?? [], (t) => t),
  };
}

export const isMarked = (row: Row<unknown>) => row.state !== "same" || row.detailChanged;

/// [1,2,3,4,6] -> "1–4 and 6"
export function formatRuns(numbers: number[]): string {
  const runs: [number, number][] = [];
  for (const n of numbers) {
    const last = runs[runs.length - 1];
    if (last && last[1] === n - 1) last[1] = n;
    else runs.push([n, n]);
  }
  const parts = runs.map(([a, b]) => (a === b ? `${a}` : `${a}–${b}`));
  return parts.length < 2 ? parts.join("") : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
}
