import type { ITheme } from "@xterm/xterm";

// Warm 16-color palette from BUILDING §7 / §176. The app has NO blue anywhere:
// ANSI blue -> gold (#c69a4e), ANSI cyan -> tan (#a98f5f), so claude's TUI sits
// on-theme. Exit-test caveat (§176): if CC's own color semantics suffer, favor
// legibility over theme — flagged for the visual check.
// background/cursorAccent are kept in lockstep with --term-bg (spec/files.css):
// xterm paints its own canvas from this hardcoded value rather than the CSS
// custom property, and .terminal-host's padding shows the pane's real
// --term-bg around that canvas — if the two drift, every pane gets a visible
// seam where the container color meets the terminal's. --term-bg is
// redeclared per theme (see that file's :root and :root[data-theme="light"]
// blocks) specifically so it can track whichever of warmTheme/warmThemeLight
// TerminalPane.tsx currently hands to xterm.
export const warmTheme: ITheme = {
  background: "#1b1917",
  foreground: "#a5a09c",
  cursor: "#a5a09c",
  cursorAccent: "#1b1917",
  selectionBackground: "#3a3a3a",
  selectionForeground: "#eae8e6",

  black: "#2a2a2a",
  red: "#d66f66",
  green: "#7fa36a",
  yellow: "#c69a4e",
  blue: "#c69a4e", // remapped from blue -> gold
  magenta: "#b98a6a",
  cyan: "#a98f5f", // remapped from cyan -> tan
  white: "#a5a09c",

  brightBlack: "#8a8a8a",
  brightRed: "#d97a70",
  brightGreen: "#8fb37a",
  brightYellow: "#d6ab5e",
  brightBlue: "#d6ab5e", // remapped
  brightMagenta: "#c99a7a",
  brightCyan: "#b99f6f", // remapped
  brightWhite: "#eae8e6",
};

// Light counterpart. Not a straight inversion of warmTheme's hex values —
// same approach as styles.css's light-mode CSS variables: the hue colors are
// deepened so they hold up as text on a cream background instead of near-
// black, and the neutral roles (background/foreground/black/white) are
// re-picked for the new lightness direction rather than swapped 1:1. Bright
// variants stay a *more saturated* step from their normal counterpart, not a
// lighter one — literally lightening them toward the cream background would
// make bold/bright text less legible, the opposite of what "bright" is for.
// brightWhite = foreground (darkest, most prominent), mirroring warmTheme's
// own brightWhite = foreground pattern.
export const warmThemeLight: ITheme = {
  background: "#f4f1ec",
  foreground: "#5c554e",
  cursor: "#5c554e",
  cursorAccent: "#f4f1ec",
  selectionBackground: "#d9d9d9",
  selectionForeground: "#221d19",

  black: "#3a3a3a",
  red: "#b23f39",
  green: "#4f7a3d",
  yellow: "#93691f",
  blue: "#93691f", // remapped from blue -> gold
  magenta: "#8f5833",
  cyan: "#7d6226", // remapped from cyan -> tan
  white: "#5c554e",

  brightBlack: "#737373",
  brightRed: "#c65950",
  brightGreen: "#628f4e",
  brightYellow: "#a67b2e",
  brightBlue: "#a67b2e", // remapped
  brightMagenta: "#a8683f",
  brightCyan: "#8f7638", // remapped
  brightWhite: "#221d19",
};

// The theme switch's morph (styles.css, THEME MORPH). xterm paints its canvas
// outside CSS, so that transition cannot reach it: TerminalPane steps the
// terminal's own theme instead, and these are what keep it in lockstep with the
// chrome around it. Both must match `:root[data-theme-morph]`'s duration and
// its cubic-bezier(0.65, 0, 0.35, 1) — this is that curve's usual closed form,
// close to it rather than identical.
export const THEME_MORPH_MS = 600;

export function easeThemeMorph(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

const HEX = /^#[0-9a-f]{6}$/i;

// Mixed channel by channel in sRGB, which is where a CSS transition between two
// hex colours interpolates too — so a pane's canvas and the ring around it pass
// through the same colours on the way.
function mixHex(from: string, to: string, t: number): string {
  const a = parseInt(from.slice(1), 16);
  const b = parseInt(to.slice(1), 16);
  const channel = (shift: number) => {
    const x = (a >> shift) & 0xff;
    const y = (b >> shift) & 0xff;
    return Math.round(x + (y - x) * t);
  };
  const rgb = (channel(16) << 16) | (channel(8) << 8) | channel(0);
  return `#${rgb.toString(16).padStart(6, "0")}`;
}

// One frame of a switch: every colour `to` names, `t` of the way there from
// `from`. Anything that is not a plain hex pair lands on `to`'s value as-is.
export function mixTheme(from: ITheme, to: ITheme, t: number): ITheme {
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(to) as (keyof ITheme)[]) {
    const a = from[key];
    const b = to[key];
    out[key] = typeof a === "string" && typeof b === "string" && HEX.test(a) && HEX.test(b) ? mixHex(a, b, t) : b;
  }
  return out as ITheme;
}
