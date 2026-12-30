// The name in square blocks, as on the website (D-506).

const ROWS = [
  ".##..#..............#............",
  ".#...#..............#............",
  "####.#..###...###..###..###..#.##",
  ".#...#.#...#.#...#..#..#...#.##..",
  ".#...#.#####.#####..#..#...#.#...",
  ".#...#.#.....#......#..#...#.#...",
  ".#...#..###...###...##..###..#...",
];

const row = (cells: string, y: number) => [...cells].map((c, x) => (c === "#" ? `M${x} ${y}h.88v.88h-.88z` : "")).join("");

export function Wordmark() {
  return (
    <svg className="rail__wordmark" viewBox="0 0 33 7" preserveAspectRatio="xMinYMid" role="img" aria-label="fleetor">
      {ROWS.map((cells, y) => (
        <path key={y} d={row(cells, y)} opacity={1 - 0.22 * (y / 6) ** 1.4} />
      ))}
    </svg>
  );
}
