import { useState } from "react";

/// The fleet's last error, over the frame until dismissed. The title bar's other
/// parts moved into the frame (D-307): the title to the centre's top bar.
export function ErrorBanner({ error }: { error: string | null }) {
  const [dismissed, setDismissed] = useState<string | null>(null);
  if (!error || dismissed === error) return null;
  return (
    <div className="topbar-banner topbar-banner--error">
      <span>{error}</span>
      <button type="button" className="topbar-banner__dismiss" onClick={() => setDismissed(error)} aria-label="Dismiss">
        ×
      </button>
    </div>
  );
}
