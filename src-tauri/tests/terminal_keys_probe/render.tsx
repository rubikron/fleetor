// The probe behind `tests/terminal_keys.rs` (D-517): what each key types into a seat.

import { terminalKey } from "../../../ui/src/ui/terminalKeys";

const press = (key: string, held = "") =>
  terminalKey({
    key,
    altKey: held.includes("alt"),
    metaKey: held.includes("cmd"),
    ctrlKey: held.includes("ctrl"),
    shiftKey: held.includes("shift"),
  });

console.log(
  JSON.stringify({
    wordLeft: press("ArrowLeft", "alt"),
    wordRight: press("ArrowRight", "alt"),
    lineStart: press("ArrowLeft", "cmd"),
    lineEnd: press("ArrowRight", "cmd"),
    newLine: press("Enter", "shift"),
    left: [press("Enter"), press("ArrowLeft"), press("ArrowUp", "alt"), press("ArrowLeft", "alt shift"), press("ArrowLeft", "ctrl"), press("k", "cmd")],
  }),
);
