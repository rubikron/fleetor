// What a worker moved at its usage limit was told (D-508), read-only.

import { useEffect, useState } from "react";
import { fetchHandover } from "../fleet/api";
import type { PaneId } from "../fleet/types";
import { Prose } from "../order/Prose";

export function Handover({ pane }: { pane: PaneId }) {
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setText(null);
    setError(null);
    fetchHandover(pane)
      .then((t) => live && setText(t))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [pane]);
  if (error) return <p className="needs__error act-result act-result--bad" role="alert">{error}</p>;
  if (text === null) return <p className="needs__calm">Reading the handover…</p>;
  return <Prose markdown={text} />;
}
