import { useEffect, useState } from "react";
import { landPreview, runCard, runReview } from "../fleet/api";
import type { RunCardData } from "./card";
import { runCardData } from "./runData";
import { ShareCardBody } from "./ShareCardView";
import "./card.css";

/// The run card, mounted from the after-run review (D-306); reads the run once on open.
export function RunShareCard({ run }: { run: string }) {
  const [data, setData] = useState<RunCardData | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setData(null);
    setError(null);
    Promise.all([runReview(run), runCard(run), landPreview(run).catch(() => null)]).then(
      ([review, card, land]) => live && setData(runCardData(review, card, land)),
      (e) => live && setError(String(e)),
    );
    return () => {
      live = false;
    };
  }, [run]);
  return (
    <section className="share-view" aria-label="Share card">
      {data ? (
        <ShareCardBody kind="run" data={data} />
      ) : (
        <p className="share-note share-body">{error ?? "Reading the run…"}</p>
      )}
    </section>
  );
}
