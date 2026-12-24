// Dev route for the review sheet until S5's shell merges: ?dev=review[&k=none][&land=…][&panel=landing].
import { useState } from "react";
import { ReviewSheet } from "../components/ReviewSheet";
import type { StandingOrdersView } from "../fleet/review";
import { LandBar } from "../components/LandBar";
import { LandingPanel } from "../components/LandingPanel";
import { landStates, noOrder, trace, withOrder } from "./reviewFixtures";

export default function ReviewDev() {
  const params = new URLSearchParams(location.search);
  if (params.get("theme")) document.documentElement.dataset.theme = params.get("theme")!;
  const none = params.get("k") === "none";
  const land = landStates[params.get("land") ?? (none ? "older" : "ready")] ?? landStates.ready;
  const review = none ? noOrder : withOrder;
  const [view, setView] = useState<StandingOrdersView>({
    project: "parser-config",
    orders: [{ id: "so-1", text: "Run the parser suite before fleet done.", check: "cargo test -p parser", from_run: "2026-12-19T10-00-00Z", at: 0 }],
  });
  const orders = {
    view,
    add: async (text: string, check: string | null) =>
      setView((v) => ({ ...v, orders: [...v.orders, { id: `so-${v.orders.length + 1}`, text, check: check ?? undefined, from_run: review.run, at: Date.now() }] })),
    retire: async (id: string) =>
      setView((v) => ({ ...v, orders: v.orders.map((o) => (o.id === id ? { ...o, retired_at: Date.now() } : o)) })),
  };
  if (params.get("panel") === "landing") {
    return (
      <div style={{ width: "31rem", minHeight: "100vh", background: "var(--panel)" }}>
        <LandingPanel trace={params.get("trace") === "none" ? null : trace} land={land} review={review} />
      </div>
    );
  }
  return (
    <div className="rv-overlay">
      <ReviewSheet
        title={none ? "Run of 8 December" : "Relaxed JSON configs"}
        meta={none ? "ended 10:02 · ran 48 m with 2 seats" : "ended 23:10 · ran 2 h 14 m with 4 seats"}
        review={review}
        onClose={() => {}}
        orders={orders}
        footer={<LandBar state={land} busy={false} onLand={() => {}} onCheck={() => {}} />}
      />
    </div>
  );
}
