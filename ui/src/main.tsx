import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./dev/ErrorBoundary";
import { installDevErrorReporting } from "./dev/devLog";
import "./styles.css";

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

// **One window, one root, no branch** in production (D-073).
createRoot(root).render(
  <StrictMode>
    <ErrorBoundary>
      {ContinueDev ? (
        <Suspense fallback={null}>
          <ContinueDev />
        </Suspense>
      ) : (
        <App />
      )}
    </ErrorBoundary>
  </StrictMode>,
);
