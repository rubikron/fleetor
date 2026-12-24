import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { OrderPanel } from "../order/OrderPanel";
import type { Amendment, OrderView } from "../order/types";
import { useOrder } from "../order/useOrder";
import { orderFixtures } from "./orderFixtures";

/// `?dev=order&live`: the running fleet's real order.
function LiveOrder() {
  const { order, error, busy, approve, shelve, editIntent, accept, reject } = useOrder(() => invoke("fleet_stop"));
  if (!order) return <p style={{ padding: "1rem" }}>{error ?? "Loading the order…"}</p>;
  return (
    <div style={{ width: 620, height: "100%", margin: "0 auto" }}>
      <OrderPanel
        order={order}
        seatCount={4}
        busy={busy}
        error={error}
        onApprove={approve}
        onShelve={shelve}
        onEditIntent={editIntent}
        onAccept={accept}
        onReject={reject}
      />
    </div>
  );
}

type Scenario = keyof typeof orderFixtures;

export default function OrderDev() {
  if (new URLSearchParams(location.search).has("live")) return <LiveOrder />;
  return <FixtureOrder />;
}

/// `&s=C` picks a scenario, `&theme=light` the theme, `&w=400` the panel width.
function FixtureOrder() {
  const query = new URLSearchParams(location.search);
  const theme = query.get("theme");
  if (theme) document.documentElement.dataset.theme = theme;
  const initial =
    (Object.keys(orderFixtures) as Scenario[]).find((k) => k.startsWith(`${query.get("s")} `)) ?? "A drafting";
  const [scenario, setScenario] = useState<Scenario>(initial);
  const [order, setOrder] = useState<OrderView>(orderFixtures[initial]);

  const change = (name: string, args: unknown[], next: (o: OrderView) => OrderView) => {
    console.log(name, ...args);
    setOrder(next);
  };
  const resolve = (n: number, status: Amendment["status"]) =>
    change(status, [n], (o) => ({
      ...o,
      body: (status === "accepted" && o.amendments.find((a) => a.n === n)?.body) || o.body,
      amendments: o.amendments.map((a) => (a.n === n ? { ...a, status } : a)),
    }));

  return (
    <div style={{ display: "flex", flexDirection: "column", alignItems: "center", height: "100%" }}>
      <nav style={{ display: "flex", gap: "0.5rem", padding: "0.5rem" }}>
        {(Object.keys(orderFixtures) as Scenario[]).map((name) => (
          <button
            key={name}
            type="button"
            aria-pressed={name === scenario}
            onClick={() => {
              setScenario(name);
              setOrder(orderFixtures[name]);
            }}
          >
            {name}
          </button>
        ))}
      </nav>
      <div style={{ width: Number(query.get("w")) || 620, flex: 1, minHeight: 0 }}>
        <OrderPanel
          key={scenario}
          order={order}
          seatCount={4}
          onApprove={(draft) =>
            change("approve", [draft], (o) => ({ ...o, status: "approved", approved: { draft, at: Date.now() } }))
          }
          onShelve={() => change("shelve", [], (o) => ({ ...o, status: "shelved" }))}
          onEditIntent={(field, value) =>
            change("editIntent", [field, value], (o) => ({
              ...o,
              intent: { ...o.intent, [field]: value || null },
            }))
          }
          onAccept={(n) => resolve(n, "accepted")}
          onReject={(n) => resolve(n, "rejected")}
        />
      </div>
    </div>
  );
}
