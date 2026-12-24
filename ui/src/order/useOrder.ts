import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { onFleetEvent, sendAsOperator } from "../fleet/api";
import type { OrderView } from "./types";

type OrderAction =
  | { action: "show" }
  | { action: "intent"; purpose?: string; end_state?: string }
  | { action: "approve"; draft?: number }
  | { action: "shelve" };

function act(action: OrderAction): Promise<OrderView> {
  return invoke<OrderView>("fleet_order", { action });
}

/// The run's order, refreshed on every order event in the run log (D-340).
export function useOrder() {
  const [order, setOrder] = useState<OrderView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = useCallback(async (action: OrderAction): Promise<OrderView | null> => {
    try {
      const next = await act(action);
      setOrder(next);
      setError(null);
      return next;
    } catch (e) {
      setError(String(e));
      return null;
    }
  }, []);

  useEffect(() => {
    void run({ action: "show" });
    const off = onFleetEvent((event) => {
      if ((event as { type: string }).type.startsWith("order-")) void run({ action: "show" });
    });
    return () => void off.then((unlisten) => unlisten());
  }, [run]);

  const guarded = (f: () => Promise<void>) => async () => {
    setBusy(true);
    try {
      await f();
    } finally {
      setBusy(false);
    }
  };

  // D-343: the broadcast is the operator's message, sent only after the approval is recorded.
  const approve = (draft: number) =>
    guarded(async () => {
      const done = await run({ action: "approve", draft });
      if (!done) return;
      try {
        await sendAsOperator("all", `Order approved (draft ${draft}). Build to it: \`fleet order show\`.`);
      } catch (e) {
        setError(`Approved, but the message to the seats failed: ${String(e)}`);
      }
    })();

  // D-344: recorded first; stopping the fleet is S5's `fleet_stop` once it lands.
  const shelve = () =>
    guarded(async () => {
      if (!(await run({ action: "shelve" }))) return;
      try {
        await invoke("fleet_stop");
      } catch {
        setError("Shelved. Stop the fleet to end the run.");
      }
    })();

  const editIntent = (field: "purpose" | "end_state", value: string) =>
    void run({ action: "intent", [field]: value });

  return { order, error, busy, approve, shelve, editIntent };
}
