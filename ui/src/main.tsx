import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./dev/ErrorBoundary";
import { installDevErrorReporting } from "./dev/devLog";
import "./styles.css";
import "./spec/index.css";

// Async throws and rejected promises never reach a React boundary. Installed
// before the first render so a failure during mount is still reported.
installDevErrorReporting();

const root = document.getElementById("root");
if (!root) throw new Error("missing #root");

// Launch contract: panels on a dev route until the app shell lands.
const ContinueDev =
  import.meta.env.DEV && new URLSearchParams(location.search).get("dev") === "continue"
    ? lazy(() => import("./dev/ContinueDev"))
    : null;
const OrderDev =
  import.meta.env.DEV && new URLSearchParams(location.search).get("dev") === "order"
    ? lazy(() => import("./dev/OrderDev"))
    : null;
const ViewerDev =
  import.meta.env.DEV && new URLSearchParams(location.search).get("dev") === "viewer"
    ? lazy(() => import("./dev/ViewerDev"))
    : null;
const ReviewDev =
  import.meta.env.DEV && new URLSearchParams(location.search).get("dev") === "review"
    ? lazy(() => import("./dev/ReviewDev"))
    : null;

// **One window, one root, no branch** in production (D-073).
createRoot(root).render(
  <StrictMode>
    <ErrorBoundary>
      {ContinueDev ? (
        <Suspense fallback={null}>
          <ContinueDev />
        </Suspense>
      ) : OrderDev ? (
        <Suspense fallback={null}>
          <OrderDev />
        </Suspense>
      ) : ViewerDev ? (
        <Suspense fallback={null}>
          <ViewerDev />
        </Suspense>
      ) : ReviewDev ? (
        <Suspense fallback={null}>
          <ReviewDev />
        </Suspense>
      ) : (
        <App />
      )}
    </ErrorBoundary>
  </StrictMode>,
);
