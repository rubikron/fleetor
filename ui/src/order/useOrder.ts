import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import { LiveDoc, message, type SaveResult, type Saved } from "../editor/liveDoc";
import { unsavedReason } from "../editor/pending";
import { onFleetEvent, sendAsOperator } from "../fleet/api";
import type { OrderView } from "./types";

type OrderAction =
  | { action: "show" }
  | { action: "edit"; revision: number; text: string }
  | { action: "intent"; purpose?: string; end_state?: string }
  | { action: "approve"; draft?: number }
  | { action: "decide"; n: number; accept: boolean }
  | { action: "shelve" };

function act(action: OrderAction): Promise<OrderView> {
  return invoke<OrderView>("fleet_order", { action });
}

/// What the order still lacks before it can be approved.
export function missingToApprove({ intent, body }: OrderView): string | null {
  if (!intent.purpose) return "Set the purpose to approve.";
  if (!intent.end_state) return "Set “Done when” to approve.";
  if (!body.check) return "Add a check to approve.";
  return null;
}

const saved = (view: OrderView): Saved => ({ text: view.page, version: view.revision });

/// The run's order, refreshed on every order event in the run log (D-340), and its page
/// as the operator edits it (D-503). `stop` is the app's own Stop fleet path, so a shelved
/// run ends like a stopped one. `reveal` brings the Order tab on screen.
export function useOrder(stop: () => Promise<void>, run?: string, reveal?: () => void) {
  const [order, setOrder] = useState<OrderView | null>(null);
  const [page, setPage] = useState<LiveDoc | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const latest = useRef<{ order: OrderView | null; page: LiveDoc | null }>({ order: null, page: null });
  const shown = useRef(reveal);
  shown.current = reveal;

  const save = useCallback(async (from: Saved, text: string): Promise<SaveResult> => {
    const edit = async (revision: number) => ({ saved: saved(take(await act({ action: "edit", revision, text }))) });
    try {
      return await edit(from.version);
    } catch (e) {
      const now = take(await act({ action: "show" }));
      if (now.revision === from.version) throw e;
      // An amendment came and went and the page is the same: the edit still fits.
      if (now.page === from.text) return edit(now.revision);
      return { changed: saved(now) };
    }
  }, []);

  /// The newest view wins, whatever order the answers arrive in.
  const take = useCallback(
    (next: OrderView): OrderView => {
      const now = latest.current;
      if (now.order && next.revision < now.order.revision) return next;
      now.order = next;
      if (!now.page) {
        now.page = new LiveDoc({ name: "the order", start: saved(next), save, reveal: () => shown.current?.() });
        setPage(now.page);
      }
      // After approval an edit changes what the fleet is building, so it waits for a button.
      now.page.auto = next.status !== "approved";
      now.page.offer(saved(next));
      setOrder(next);
      return next;
    },
    [save],
  );

  const send = useCallback(
    async (action: OrderAction): Promise<OrderView | null> => {
      try {
        const next = take(await act(action));
        setError(null);
        return next;
      } catch (e) {
        setError(message(e));
        return null;
      }
    },
    [take],
  );

  // Another run's order is another page.
  const ran = useRef(run);
  useEffect(() => {
    if (run !== undefined && ran.current !== undefined && run !== ran.current) {
      latest.current.page?.discard();
      latest.current = { order: null, page: null };
      setOrder(null);
      setPage(null);
      setError(null);
    }
    ran.current = run ?? ran.current;
    void send({ action: "show" });
    const off = onFleetEvent((event) => {
      if ((event as { type: string }).type.startsWith("order-")) void send({ action: "show" });
    });
    return () => void off.then((unlisten) => unlisten());
  }, [send, run]);

  const guarded = async (f: () => Promise<void>) => {
    setBusy(true);
    try {
      await f();
    } finally {
      setBusy(false);
    }
  };

  // D-343: the broadcast is the operator's message, sent only after the approval is recorded.
  const approve = () =>
    guarded(async () => {
      if (page && !(await page.flush())) return;
      const now = latest.current.order;
      if (!now || now.draft === null || missingToApprove(now) !== null) return;
      const { draft } = now;
      if (!(await send({ action: "approve", draft }))) return;
      try {
        const workers = now.body.workers?.length ? " orch: the workers it lists are starting; message each new one." : "";
        await sendAsOperator("all", `Order approved (draft ${draft}). Build to it: \`fleet order show\`.${workers}`);
      } catch (e) {
        setError(`Approved, but the message to the seats failed: ${message(e)}`);
      }
    });

  // D-344: recorded first, then the fleet stops.
  const shelve = () =>
    guarded(async () => {
      // An order that can't be saved is being set aside; a file that can't is not.
      if (page && !(await page.flush())) page.discard();
      const why = await unsavedReason();
      if (why) return setError(`Not shelved: ${why}.`);
      if (!(await send({ action: "shelve" }))) return;
      try {
        await stop();
      } catch {
        setError("Shelved. Stop the fleet to end the run.");
      }
    });

  // D-343: an accepted amendment tells orch and the seats it names; a rejection tells orch.
  const decide = (n: number, accept: boolean) =>
    guarded(async () => {
      const next = await send({ action: "decide", n, accept });
      const amendment = next?.amendments.find((a) => a.n === n);
      if (!amendment) return;
      const text = accept
        ? `Amendment ${n} accepted: ${amendment.note} \`fleet order show\` has the updated order.`
        : `Amendment ${n} rejected. The order stands as it was.`;
      const to = accept ? ["orch", ...amendment.seats.filter((s) => s !== "orch")] : ["orch"];
      await tell(to, text);
    });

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

  // The operator's own amendment (D-342): recorded, then orch hears of it.
  const saveAmendment = () =>
    guarded(async () => {
      const before = latest.current.order?.amendments.length ?? 0;
      if (!page || !(await page.save())) return;
      const made = latest.current.order?.amendments.slice(before).find((a) => a.from === "operator");
      if (!made) return;
      const what = made.note.replace(/^The operator/, "I").replace(/\.$/, "");
      await tell(["orch"], `${what} (amendment ${made.n}). \`fleet order show\` has it.`);
    });

  /// orch's suggested end state, taken as it is.
  const suggested = (end_state: string) =>
    guarded(async () => {
      if (page && !(await page.flush())) return;
      await send({ action: "intent", end_state });
    });

  return {
    order,
    page,
    error,
    busy,
    approve,
    shelve,
    saveAmendment,
    useSuggestion: suggested,
    accept: (n: number) => decide(n, true),
    reject: (n: number) => decide(n, false),
  };
}
