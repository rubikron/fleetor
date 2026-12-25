// The receipt card, drawn in the 600 x 337.5 units of docs/notes/design/receipt-card.html
// and scaled to the canvas, so these colours are the card's own, not tokens.

export interface TaskCardData {
  number: number;
  title: string;
  repo: string | null;
  goal: string | null;
  seat: string;
  harness: string | null;
  model: string | null;
  /// When the receipt was recorded.
  at: number;
  check: string;
  status: string;
  commit: string | null;
  branch: string | null;
  uncommitted: boolean;
  claimedAt: number | null;
  doneAt: number | null;
  accepted: boolean;
}

export interface RunCardData {
  title: string;
  repo: string | null;
  workers: number;
  harnesses: string[];
  at: number;
  linesMet: number;
  linesTotal: number;
  receiptsPassed: number;
  commitsLanded: number;
  durationMs: number;
  receipt: { check: string; status: string; commit: string | null } | null;
  moreReceipts: number;
}

export type CardTheme = "dark" | "light";

const WIDTH = 600;
const HEIGHT = 337.5;
const LEFT = 33;
const RIGHT = WIDTH - 33;
const INNER = RIGHT - LEFT;

const COLORS = {
  dark: { bg: "#201d18", fg: "#e9e7e2", border: "#383229", dim: "#c2baae", mute: "#b6aa96" },
  light: { bg: "#fffaf2", fg: "#2b2318", border: "#d9c9a8", dim: "#453c30", mute: "#5a5244" },
};

const SANS = "system-ui, -apple-system, sans-serif";
const MONO = 'ui-monospace, "SF Mono", Menlo, monospace';
const SERIF = 'ui-serif, "New York", Georgia, serif';

const pad = (n: number) => String(n).padStart(2, "0");
const day = (at: number) => {
  const d = new Date(at);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
};
const time = (at: number) => `${pad(new Date(at).getHours())}:${pad(new Date(at).getMinutes())}`;
const span = (ms: number) => {
  const min = Math.round(ms / 60000);
  const h = Math.floor(min / 60);
  return h ? `${h} h ${min % 60} m` : `${min} m`;
};
const short = (commit: string | null) => (commit ? commit.slice(0, 7) : "no commit");
const exit = (status: string) => status.replace(/^exit /, "");
/// A check command is free text; the card shows no path that leaves the repo.
const safe = (check: string) => check.replace(/\s+/g, " ").replace(/(^|[\s="'`(:])(?:~\/|\.\.\/|\/(?=[\w.]))[^\s"'`)]*/g, "$1…");
const join = (parts: (string | null)[]) => parts.filter(Boolean).join(" · ");

function fit(ctx: CanvasRenderingContext2D, text: string, max: number): string {
  if (ctx.measureText(text).width <= max) return text;
  const chars = [...text];
  let low = 0;
  let high = chars.length;
  while (low < high) {
    const mid = Math.ceil((low + high) / 2);
    if (ctx.measureText(`${chars.slice(0, mid).join("")}…`).width <= max) low = mid;
    else high = mid - 1;
  }
  return `${chars.slice(0, low).join("").trimEnd()}…`;
}

function text(ctx: CanvasRenderingContext2D, value: string, x: number, y: number, font: string, color: string, max = INNER) {
  ctx.font = font;
  ctx.fillStyle = color;
  ctx.fillText(fit(ctx, value, max), x, y);
}

function frame(ctx: CanvasRenderingContext2D, theme: CardTheme, label: string, title: string, sub: string) {
  const c = COLORS[theme];
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  ctx.setTransform(ctx.canvas.width / WIDTH, 0, 0, ctx.canvas.height / HEIGHT, 0, 0);
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  ctx.beginPath();
  ctx.roundRect(0.5, 0.5, WIDTH - 1, HEIGHT - 1, 11.5);
  ctx.fillStyle = c.bg;
  ctx.fill();
  ctx.lineWidth = 1;
  ctx.strokeStyle = c.border;
  ctx.stroke();

  ctx.letterSpacing = "-0.32px";
  text(ctx, "fLeetor", LEFT, 44, `650 16px ${SANS}`, c.mute);
  ctx.letterSpacing = "0px";
  ctx.textAlign = "right";
  text(ctx, label, RIGHT, 44, `11px ${MONO}`, c.mute);
  ctx.textAlign = "left";
  // The title wraps to a second line before it is cut (D-468); the line under it moves down.
  ctx.font = `600 23px ${SERIF}`;
  const [first, rest] = wrap(ctx, title, INNER);
  text(ctx, first, LEFT, 83, ctx.font, c.fg);
  if (rest) text(ctx, rest, LEFT, 111, ctx.font, c.fg);
  text(ctx, sub, LEFT, rest ? 134 : 106, `12.5px ${SANS}`, c.dim);
}

/// The words that fit on one line, and the rest.
function wrap(ctx: CanvasRenderingContext2D, value: string, max: number): [string, string] {
  if (ctx.measureText(value).width <= max) return [value, ""];
  const words = value.split(" ");
  let n = 1;
  while (n < words.length && ctx.measureText(words.slice(0, n + 1).join(" ")).width <= max) n += 1;
  return [words.slice(0, n).join(" "), words.slice(n).join(" ")];
}

function footer(ctx: CanvasRenderingContext2D, theme: CardTheme, left: string, right: string) {
  const c = COLORS[theme];
  ctx.fillStyle = c.border;
  ctx.fillRect(LEFT, 285, INNER, 1);
  ctx.font = `10.5px ${MONO}`;
  const taken = right ? ctx.measureText(right).width + 16 : 0;
  text(ctx, left, LEFT, 305, ctx.font, c.mute, INNER - taken);
  ctx.textAlign = "right";
  text(ctx, right, RIGHT, 305, ctx.font, c.mute);
  ctx.textAlign = "left";
}

export function drawTaskCard(ctx: CanvasRenderingContext2D, data: TaskCardData, theme: CardTheme, hideRepo: boolean) {
  const c = COLORS[theme];
  const seat = data.harness ? `${data.seat} on ${data.harness}` : data.seat;
  ctx.save();
  frame(
    ctx,
    theme,
    `task receipt · ${day(data.at)} ${time(data.at)}`,
    `#${data.number} ${data.title}`,
    join([hideRepo ? null : data.repo, data.goal, seat, data.model]),
  );

  ctx.beginPath();
  ctx.roundRect(LEFT + 0.5, 200.5, INNER - 1, 70, 6);
  ctx.strokeStyle = c.border;
  ctx.stroke();
  const keys = ["check", "exit", "commit"];
  ctx.font = `11px ${SANS}`;
  const x = LEFT + 13 + Math.max(...keys.map((k) => ctx.measureText(k).width)) + 14;
  const max = RIGHT - 13 - x;
  keys.forEach((key, i) => text(ctx, key, LEFT + 13, 221 + i * 17, `11px ${SANS}`, c.mute));
  const mono = `12px ${MONO}`;
  text(ctx, safe(data.check), x, 221, mono, c.fg, max);
  text(ctx, `${data.accepted ? "✓ " : ""}${exit(data.status)}`, x, 238, mono, c.fg, max);
  const dirty = data.uncommitted ? " + uncommitted changes" : "";
  ctx.font = mono;
  const where = data.branch ? ` on ${data.branch}` : "";
  text(ctx, `${fit(ctx, `${short(data.commit)}${where}`, max - ctx.measureText(dirty).width)}${dirty}`, x, 255, mono, c.fg, max);

  footer(
    ctx,
    theme,
    join([data.claimedAt === null ? null : `claimed ${time(data.claimedAt)}`, data.doneAt === null ? null : `done ${time(data.doneAt)}`]),
    data.accepted ? "accepted: receipt passed, merged" : "not accepted yet",
  );
  ctx.restore();
}

export function drawRunCard(ctx: CanvasRenderingContext2D, data: RunCardData, theme: CardTheme, hideRepo: boolean) {
  const c = COLORS[theme];
  ctx.save();
  frame(
    ctx,
    theme,
    `run receipt · ${day(data.at)}`,
    data.title,
    join([hideRepo ? null : data.repo, `orch + ${data.workers}`, data.harnesses.join(", ")]),
  );

  const stats = [
    [`${data.linesMet}/${data.linesTotal}`, "end-state lines met"],
    [String(data.receiptsPassed), "receipts passed"],
    [String(data.commitsLanded), "commits landed"],
    [span(data.durationMs), "run time"],
  ];
  let x = LEFT;
  for (const [value, label] of stats) {
    ctx.font = `600 22px ${MONO}`;
    const valueWidth = ctx.measureText(value).width;
    text(ctx, value, x, 248, ctx.font, c.fg);
    ctx.font = `11px ${SANS}`;
    const labelWidth = ctx.measureText(label).width;
    text(ctx, label, x, 266, ctx.font, c.mute);
    x += Math.max(valueWidth, labelWidth) + 28;
  }

  const first = data.receipt;
  footer(
    ctx,
    theme,
    first ? join([safe(first.check), first.status, short(first.commit)]) : "no receipt recorded",
    data.moreReceipts > 0 ? `+${data.moreReceipts} receipt${data.moreReceipts === 1 ? "" : "s"}` : "",
  );
  ctx.restore();
}

export function cardPng(kind: "task", data: TaskCardData, theme: CardTheme, hideRepo: boolean): Promise<Uint8Array>;
export function cardPng(kind: "run", data: RunCardData, theme: CardTheme, hideRepo: boolean): Promise<Uint8Array>;
export async function cardPng(kind: "task" | "run", data: TaskCardData | RunCardData, theme: CardTheme, hideRepo: boolean): Promise<Uint8Array> {
  const canvas = document.createElement("canvas");
  canvas.width = WIDTH * 4;
  canvas.height = HEIGHT * 4;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("no 2d canvas");
  if (kind === "task") drawTaskCard(ctx, data as TaskCardData, theme, hideRepo);
  else drawRunCard(ctx, data as RunCardData, theme, hideRepo);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
  if (!blob) throw new Error("the card could not be encoded");
  return new Uint8Array(await blob.arrayBuffer());
}
