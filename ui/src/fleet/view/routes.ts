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
  /// Half the gap between boxes, so lines run down its middle at any app zoom.
  gap: number;
  /// The bottom of the head row.
  headBottom: number;
  /// Set while the row of seats with no task shows.
  free?: Box;
  width: number;
  /// The head row's message sits under its cards, so a line leaves them sideways.
  stacked?: boolean;
}

interface Exit {
  port: Point;
  /// The corridor the line turns into after the port.
  x: number;
  /// Horizontal channels this end reaches from that corridor.
  channels: number[];
}

function exit(end: End, towards: End, layout: Layout): Exit[] {
  const { card } = end;
  const { gap } = layout;
  const cy = card.y + card.h / 2;
  if (end.kind === "part" && end.region) {
    const r = end.region;
    const right = towards.card.x + towards.card.w / 2 >= card.x + card.w / 2;
    const x = right ? r.x + r.w + gap : r.x - gap;
    return [{ port: [right ? card.x + card.w : card.x, cy], x, channels: [r.y - gap, r.y + r.h + gap] }];
  }
  if (end.kind === "free" && layout.free) {
    const x = card.x - 4;
    return [{ port: [card.x, cy], x, channels: [layout.free.y - gap, layout.free.y + layout.free.h + gap] }];
  }
  if (layout.stacked) {
    const left = card.x < gap;
    return [{ port: [left ? card.x : card.x + card.w, cy], x: left ? -gap : layout.width + gap, channels: [layout.headBottom + gap] }];
  }
  return [{ port: [card.x + card.w / 2, card.y + card.h], x: card.x + card.w / 2, channels: [layout.headBottom + gap] }];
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
      const mid = through ? -layout.gap : b.kind === "part" ? to.x : from.x;
      points.push([mid, first], [mid, second]);
    }
    points.push([to.x, second]);
  }
  points.push([to.x, to.port[1]], to.port);
  return points.filter((p, i) => i === 0 || p[0] !== points[i - 1][0] || p[1] !== points[i - 1][1]);
}

const CORNER = 6;

/// `from` moved up to `by` towards `to`, never past the middle.
function towards(from: Point, to: Point, by: number): Point {
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  const k = length === 0 ? 0 : Math.min(by, length / 2) / length;
  return [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k];
}

/// The line through `points` with rounded corners.
export const pathOf = (points: Point[]) =>
  points
    .map((p, i) => {
      if (i === 0) return `M${p}`;
      if (i === points.length - 1) return `L${p}`;
      return `L${towards(p, points[i - 1], CORNER)} Q${p} ${towards(p, points[i + 1], CORNER)}`;
    })
    .join(" ");
