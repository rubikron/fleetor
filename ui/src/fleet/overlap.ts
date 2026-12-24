// Which open claims touch the same files. The matching rule mirrors
// `fleetor_core::task::overlaps`; Rust is the authority when they disagree.

import type { TaskRecord } from "./board";
import type { PaneId } from "./types";

export interface Overlap {
  task: number;
  owner: PaneId;
  /// [theirs, yours] for each pair that meets.
  pairs: [string, string][];
}

export interface Claim {
  task: number;
  owner: PaneId;
}

export interface OverlapPair {
  a: Claim;
  b: Claim;
  /// The narrower path of each pair that meets.
  paths: string[];
}

const pathKey = (raw: string): string =>
  raw
    .replace(/\r\n?/g, "\n")
    .replace(/(?![\n\t])\p{Cc}/gu, "")
    .trim()
    .replace(/^(\.\/)+/, "")
    .replace(/\/+$/, "");

const meets = (a: string, b: string): boolean => a === b || a.startsWith(`${b}/`) || b.startsWith(`${a}/`);

/// The files the current owner's latest claim declared.
export function declaredFiles(record: TaskRecord): string[] {
  const { owner, chain } = record;
  if (!owner) return [];
  for (let i = chain.length - 1; i >= 0; i--) {
    const { entry, from, lineage } = chain[i];
    if (entry.entry === "taken-up" && from === owner.pane && lineage === owner.lineage) return entry.files ?? [];
  }
  return [];
}

const openClaims = (board: TaskRecord[], lineage: string | null | undefined) =>
  board.flatMap((r) =>
    r.status === "in-progress" && r.owner && r.owner.lineage === lineage
      ? [{ task: r.number, owner: r.owner.pane, files: declaredFiles(r).map(pathKey).filter(Boolean) }]
      : [],
  );

const meeting = (theirs: string[], yours: string[]): [string, string][] =>
  theirs.flatMap((t) => yours.filter((y) => meets(t, y)).map((y): [string, string] => [t, y]));

export function overlapsFor(
  board: TaskRecord[],
  me: PaneId,
  lineage: string | null | undefined,
  files: string[],
): Overlap[] {
  const mine = files.map(pathKey).filter(Boolean);
  return openClaims(board, lineage)
    .filter((c) => c.owner !== me)
    .map(({ task, owner, files }) => ({ task, owner, pairs: meeting(files, mine) }))
    .filter((o) => o.pairs.length > 0);
}

export function overlaps(board: TaskRecord[], lineage: string | null | undefined): OverlapPair[] {
  const claims = openClaims(board, lineage);
  return claims.flatMap((a, i) =>
    claims.slice(i + 1).flatMap((b) => {
      if (a.owner === b.owner) return [];
      const paths = [...new Set(meeting(a.files, b.files).map(([x, y]) => (x.length >= y.length ? x : y)))];
      return paths.length > 0
        ? [{ a: { task: a.task, owner: a.owner }, b: { task: b.task, owner: b.owner }, paths }]
        : [];
    }),
  );
}
