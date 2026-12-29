// The smallest set of line edits between two texts, so a file that changed on disk
// updates in place without moving the cursor or the scroll (D-502).

export interface Change {
  from: number;
  to: number;
  insert: string;
}

/// Past this many differing lines the middle is replaced whole.
const MAX_EDITS = 400;

/// Lines with their breaks, so offsets are plain sums.
const lines = (text: string) => text.match(/[^\n]*\n|[^\n]+$/g) ?? [];

export function changesBetween(before: string, after: string): Change[] {
  if (before === after) return [];
  const a = lines(before);
  const b = lines(after);
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;

  const starts = [0];
  for (const line of a) starts.push(starts[starts.length - 1] + line.length);
  const shared = matches(a.slice(head, a.length - tail), b.slice(head, b.length - tail));
  const changes: Change[] = [];
  let i = head;
  let j = head;
  for (const [nextI, nextJ] of [...shared.map(([x, y]) => [x + head, y + head]), [a.length - tail, b.length - tail]]) {
    if (i < nextI || j < nextJ) changes.push(trim(starts[i], a.slice(i, nextI).join(""), b.slice(j, nextJ).join("")));
    i = nextI + 1;
    j = nextJ + 1;
  }
  return changes;
}

/// Only the characters that differ, so a cursor elsewhere in the line stays put.
function trim(from: number, was: string, now: string): Change {
  let head = 0;
  while (head < was.length && head < now.length && was[head] === now[head]) head++;
  let tail = 0;
  while (tail < was.length - head && tail < now.length - head && was[was.length - 1 - tail] === now[now.length - 1 - tail]) tail++;
  return { from: from + head, to: from + was.length - tail, insert: now.slice(head, now.length - tail) };
}

/// Myers: index pairs of the lines the two lists share, in order.
function matches(a: string[], b: string[]): [number, number][] {
  if (a.length === 0 || b.length === 0) return [];
  const max = Math.min(MAX_EDITS, a.length + b.length);
  const trace: Map<number, number>[] = [];
  let v = new Map([[1, 0]]);
  for (let d = 0; d <= max; d++) {
    trace.push(new Map(v));
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && (v.get(k - 1) ?? -1) < (v.get(k + 1) ?? -1)) ? (v.get(k + 1) ?? 0) : (v.get(k - 1) ?? 0) + 1;
      let y = x - k;
      while (x < a.length && y < b.length && a[x] === b[y]) {
        x++;
        y++;
      }
      v.set(k, x);
      if (x >= a.length && y >= b.length) return walk(trace, a.length, b.length);
    }
  }
  return [];
}

function walk(trace: Map<number, number>[], x: number, y: number): [number, number][] {
  const out: [number, number][] = [];
  for (let d = trace.length - 1; d >= 0; d--) {
    const v = trace[d];
    const k = x - y;
    const down = k === -d || (k !== d && (v.get(k - 1) ?? -1) < (v.get(k + 1) ?? -1));
    const prevK = down ? k + 1 : k - 1;
    const prevX = d === 0 ? 0 : (v.get(prevK) ?? 0);
    const prevY = d === 0 ? 0 : prevX - prevK;
    const [startX, startY] = d === 0 ? [0, 0] : down ? [prevX, prevY + 1] : [prevX + 1, prevY];
    while (x > startX && y > startY) out.push([--x, --y]);
    x = prevX;
    y = prevY;
  }
  return out.reverse();
}
