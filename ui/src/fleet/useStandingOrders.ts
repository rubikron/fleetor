import { useCallback, useEffect, useState } from "react";
import { addStandingOrder, retireStandingOrder, standingOrders } from "./api";
import type { StandingOrders, StandingOrdersView } from "./review";

/// The standing orders of the project an archived run was against (D-404).
export function useStandingOrders(run: string | null): StandingOrders {
  const [view, setView] = useState<StandingOrdersView | null>(null);
  const reload = useCallback(() => {
    if (!run) return Promise.resolve();
    return standingOrders(run).then(setView, () => setView(null));
  }, [run]);
  useEffect(() => {
    setView(null);
    void reload();
  }, [reload]);
  const add = useCallback(
    async (text: string, check: string | null) => {
      if (!run) return;
      await addStandingOrder(run, text, check);
      await reload();
    },
    [run, reload],
  );
  const retire = useCallback(
    async (order: string) => {
      if (!run) return;
      await retireStandingOrder(run, order);
      await reload();
    },
    [run, reload],
  );
  return { view, add, retire };
}
