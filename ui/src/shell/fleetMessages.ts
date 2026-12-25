// Fleet messages in a chat (D-317): a verb's line reads as one fact; a burst folds.

export interface Fact {
  verb: "claimed" | "finished";
  task: string;
  /// The claim's outcome, or the receipt's commit.
  what: string;
  /// A receipt's check: passed, or the exit code it failed with.
  check?: { ok: boolean; exit: string };
  /// The claim's declared files, for the tooltip.
  files?: string;
}

/// `[backbrief] 14 outcome\napproach: …\nfiles: a, b` and
/// `[receipt] 14 · fleet/worker-2 @ a1b2c3d · exit 0 · `cmd` — output: …`, as the CLI writes them.
export function factOf(text: string): Fact | null {
  const brief = /^\[backbrief\] #?(\d+) ([^\n]*)(?:[\s\S]*?\nfiles: ([^\n]*))?/.exec(text);
  if (brief) return { verb: "claimed", task: brief[1], what: brief[2].trim(), files: brief[3]?.trim() };
  const receipt = /^\[receipt\] #?(\d+) · ([^·]*?) · (exit \d+|[^·]+?) · /.exec(text);
  if (receipt) {
    const commit = /@ ([0-9a-f]{7,})/.exec(receipt[2])?.[1] ?? receipt[2].trim();
    const exit = receipt[3].trim();
    return { verb: "finished", task: receipt[1], what: commit, check: { ok: exit === "exit 0", exit } };
  }
  return null;
}

/// A run of this many fleet messages folds into one line (D-317).
export const FOLD_AT = 3;
