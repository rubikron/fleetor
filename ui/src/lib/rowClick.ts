import type { MouseEvent } from "react";

/// A click anywhere on a row acts as its title's button (D-490); its own controls keep theirs.
export const rowClick = (act?: () => void) =>
  act && ((e: MouseEvent) => {
    if (!(e.target as Element).closest("button, input")) act();
  });
