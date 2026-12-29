import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { OrderPanel } from "../order/OrderPanel";
import type { OrderView } from "../order/types";
import { useOrder } from "../order/useOrder";
import { orderFixtures } from "./orderFixtures";
import { pageOf, SampleHub } from "./orderPage";

type Scenario = keyof typeof orderFixtures;

const query = new URLSearchParams(location.search);

/// `?dev=order`: sample data. `&s=C` picks a scenario, `&theme=light` the theme, `&w=400`
/// the panel width. `?dev=order&live`: the running fleet's real order.
export default function OrderDev() {
  const theme = query.get("theme");
  if (theme) document.documentElement.dataset.theme = theme;
  if (query.has("live")) return <Panel />;
  return <SampleOrder />;
}

function Panel() {
  const { order, page, error, busy, approve, shelve, useSuggestion, saveAmendment, accept, reject } = useOrder(() => invoke("fleet_stop"));
  if (!order || !page) return <p style={{ padding: "1rem" }}>{error ?? "Loading the order…"}</p>;
  return (
    <div style={{ width: Number(query.get("w")) || 620, height: "100%", minHeight: 0, margin: "0 auto" }}>
      <OrderPanel
        order={order}
        page={page}
        seatCount={4}
        busy={busy}
        error={error}
        onApprove={approve}
        onShelve={shelve}
        onUseSuggestion={useSuggestion}
        onSaveAmendment={saveAmendment}
        onAccept={accept}
        onReject={reject}
      />
    </div>
  );
}

function SampleOrder() {
  const names = Object.keys(orderFixtures) as Scenario[];
  const [scenario, setScenario] = useState<Scenario>(names.find((k) => k.startsWith(`${query.get("s")} `)) ?? "A drafting");
  const [hub, setHub] = useState(() => serve(scenario));
  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      <nav style={{ display: "flex", flexWrap: "wrap", justifyContent: "center", gap: "0.5rem", padding: "0.5rem" }}>
        {names.map((name) => (
          <button
            key={name}
            type="button"
            aria-pressed={name === scenario}
            onClick={() => {
              setHub(serve(name));
              setScenario(name);
            }}
          >
            {name}
          </button>
        ))}
        <button type="button" onClick={() => hub.orch()}>
          orch writes
        </button>
      </nav>
      <div style={{ flex: 1, minHeight: 0 }}>
        <Panel key={scenario} />
      </div>
    </div>
  );
}

function serve(scenario: Scenario): SampleHub {
  const sample: Omit<OrderView, "page" | "revision"> = orderFixtures[scenario];
  const hub = new SampleHub({ ...sample, page: pageOf(sample), revision: 1 });
  mockIPC(
    (cmd, args) => {
      const { action } = args as { action: Parameters<SampleHub["act"]>[0] };
      if (cmd === "fleet_order") return hub.act(action);
      console.log(cmd, JSON.stringify(args));
      return null;
    },
    { shouldMockEvents: true },
  );
  return hub;
}
