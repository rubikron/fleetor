// The Map's message lines, routed through the padding and gaps between boxes so a
// line never crosses text (D-499). Pure: boxes in, a path's corner points out.

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type Point = [number, number];

export interface End {
  card: Box;
  /// The part card holding it; absent for the row above the parts.
  region?: Box;
  /// Where it sits: the head row, the row of seats with no task, or a part.
  kind: "head" | "free" | "part";
}

export interface Layout {
  /// The top of the parts grid and the bottom of the head row.
  partsTop: number;
  headBottom: number;
  /// Set while the row of seats with no task shows.
  free?: Box;
  width: number;
  /// The head row's message sits under its cards, so a line leaves them sideways.
  stacked?: boolean;
}

const GAP = 7;

interface Exit {
  port: Point;
  /// The corridor the line turns into after the port.
  x: number;
  /// Horizontal channels this end reaches from that corridor.
  channels: number[];
}

function exit(end: End, towards: End, layout: Layout): Exit[] {
  const { card } = end;
  const cy = card.y + card.h / 2;
  if (end.kind === "part" && end.region) {
    const r = end.region;
    const right = towards.card.x + towards.card.w / 2 >= card.x + card.w / 2;
    const x = right ? r.x + r.w + GAP : r.x - GAP;
    return [{ port: [right ? card.x + card.w : card.x, cy], x, channels: [r.y - GAP, r.y + r.h + GAP] }];
  }
  if (end.kind === "free" && layout.free) {
    const x = card.x - 4;
    return [{ port: [card.x, cy], x, channels: [layout.free.y - GAP, layout.free.y + layout.free.h + GAP] }];
  }
  if (layout.stacked) {
    const left = card.x < GAP;
    return [{ port: [left ? card.x : card.x + card.w, cy], x: left ? -GAP : layout.width + GAP, channels: [layout.headBottom + GAP] }];
  }
  return [{ port: [card.x + card.w / 2, card.y + card.h], x: card.x + card.w / 2, channels: [layout.headBottom + GAP] }];
}

const near = (list: number[], to: number) => list.reduce((best, y) => (Math.abs(y - to) < Math.abs(best - to) ? y : best), list[0]);

/// The corner points from `a` to `b`.
export function route(a: End, b: End, layout: Layout): Point[] {
  // You and orch stand side by side: straight across.
  if (a.kind === "head" && b.kind === "head") {
    const rightwards = a.card.x < b.card.x;
    const y = Math.min(a.card.y + a.card.h / 2, b.card.y + b.card.h / 2);
    return [
      [rightwards ? a.card.x + a.card.w : a.card.x, y],
      [rightwards ? b.card.x : b.card.x + b.card.w, y],
    ];
  }
  const from = exit(a, b, layout)[0];
  const to = exit(b, a, layout)[0];
  const points: Point[] = [from.port, [from.x, from.port[1]]];
  const sameCorridor = Math.abs(from.x - to.x) < 2 && a.kind === "part" && b.kind === "part";
  if (!sameCorridor) {
    const first = near(from.channels, b.card.y);
    const second = near(to.channels, first);
    points.push([from.x, first]);
    if (Math.abs(first - second) > 2) {
      // Past the row of seats with no task, the outer margin is the only clear way down.
      const through = layout.free && (first - layout.free.y) * (second - layout.free.y) < 0;
      // Only a part's gutter runs clear through the rows.
      const mid = through ? -GAP : b.kind === "part" ? to.x : from.x;
      points.push([mid, first], [mid, second]);
    }
    points.push([to.x, second]);
  }
  points.push([to.x, to.port[1]], to.port);
  return points.filter((p, i) => i === 0 || p[0] !== points[i - 1][0] || p[1] !== points[i - 1][1]);
}

export const pathOf = (points: Point[]) => `M${points.map((p) => p.join(",")).join(" L")}`;

/// The point `u` (0 to 1) of the way along the line.
export function along(points: Point[], u: number): Point {
  const lengths = points.slice(1).map((p, i) => Math.hypot(p[0] - points[i][0], p[1] - points[i][1]));
  let left = Math.max(0, Math.min(1, u)) * lengths.reduce((s, l) => s + l, 0);
  for (let i = 0; i < lengths.length; i++) {
    if (left <= lengths[i] && lengths[i] > 0) {
      const k = left / lengths[i];
      return [points[i][0] + (points[i + 1][0] - points[i][0]) * k, points[i][1] + (points[i + 1][1] - points[i][1]) * k];
    }
    left -= lengths[i];
  }
  return points[points.length - 1];
}
