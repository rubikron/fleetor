import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { onFleetEvent, sendAsOperator } from "../fleet/api";
import type { OrderView } from "./types";

type OrderAction =
  | { action: "show" }
  | { action: "intent"; purpose?: string; end_state?: string }
  | { action: "approve"; draft?: number }
  | { action: "decide"; n: number; accept: boolean }
  | { action: "shelve" };

function act(action: OrderAction): Promise<OrderView> {
  return invoke<OrderView>("fleet_order", { action });
}

/// The run's order, refreshed on every order event in the run log (D-340).
/// `stop` is the app's own Stop fleet path, so a shelved run ends like a stopped one.
export function useOrder(stop: () => Promise<void>) {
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

  // D-344: recorded first, then the fleet stops.
  const shelve = () =>
    guarded(async () => {
      if (!(await run({ action: "shelve" }))) return;
      try {
        await stop();
      } catch {
        setError("Shelved. Stop the fleet to end the run.");
      }
    })();

  // D-343: an accepted amendment tells orch and the seats it names; a rejection tells orch.
  const decide = (n: number, accept: boolean) =>
    guarded(async () => {
      const next = await run({ action: "decide", n, accept });
      const amendment = next?.amendments.find((a) => a.n === n);
      if (!amendment) return;
      const text = accept
        ? `Amendment ${n} accepted: ${amendment.note} \`fleet order show\` has the updated order.`
        : `Amendment ${n} rejected. The order stands as it was.`;
      const to = accept ? ["orch", ...amendment.seats.filter((s) => s !== "orch")] : ["orch"];
      await tell(to, text);
    })();

  const tell = async (to: string[], text: string) => {
    const missed: string[] = [];
    for (const pane of to) {
      try {
        await sendAsOperator(pane as Parameters<typeof sendAsOperator>[0], text);
      } catch {
        missed.push(pane);
      }
    }
    if (missed.length) setError(`Recorded, but the message didn't reach ${missed.join(", ")}.`);
  };

  // After approval an intent edit is the operator's own amendment; orch hears of it.
  const editIntent = (field: "purpose" | "end_state", value: string) =>
    void (async () => {
      const wasApproved = order?.status === "approved";
      const next = await run({ action: "intent", [field]: value });
      if (next && wasApproved) {
        const n = next.amendments[next.amendments.length - 1]?.n;
        await tell(["orch"], `I changed the intent (amendment ${n}). \`fleet order show\` has it.`);
      }
    })();

  return {
    order,
    error,
    busy,
    approve,
    shelve,
    editIntent,
    accept: (n: number) => decide(n, true),
    reject: (n: number) => decide(n, false),
  };
}
