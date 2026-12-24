import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { cardPng, drawRunCard, drawTaskCard, type CardTheme, type RunCardData, type TaskCardData } from "./card";
import "./card.css";

type Props = ({ kind: "task"; data: TaskCardData } | { kind: "run"; data: RunCardData }) & { onClose: () => void };

export function ShareCardSheet(props: Props) {
  const { onClose } = props;
  const canvas = useRef<HTMLCanvasElement>(null);
  const [theme, setTheme] = useState<CardTheme>("dark");
  const [hideRepo, setHideRepo] = useState(false);
  const [copyFailed, setCopyFailed] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const png = () =>
    props.kind === "task" ? cardPng("task", props.data, theme, hideRepo) : cardPng("run", props.data, theme, hideRepo);

  useEffect(() => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx) return;
    if (props.kind === "task") drawTaskCard(ctx, props.data, theme, hideRepo);
    else drawRunCard(ctx, props.data, theme, hideRepo);
  });

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);

  const save = async () => {
    setError(null);
    try {
      const suggestedName = props.kind === "task" ? `fleetor-task-${props.data.number}` : "fleetor-run";
      await invoke("fleet_save_card", { png: Array.from(await png()), suggestedName });
    } catch (e) {
      setError(String(e));
    }
  };

  // The item takes a promise so the write stays inside the click, as WebKit requires.
  const copy = async () => {
    try {
      const blob = png().then((bytes) => new Blob([bytes as BlobPart], { type: "image/png" }));
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
    } catch {
      setCopyFailed(true);
    }
  };

  return createPortal(
    <>
      <div className="share-scrim" onClick={onClose} />
      <div className="share-sheet" role="dialog" aria-modal="true" aria-label="Share card">
        <div className="share-head">
          <button type="button" className="share-back" autoFocus onClick={onClose}>
            ← Share card
          </button>
        </div>
        <div className="share-body">
          <canvas ref={canvas} className="share-preview" width={2400} height={1350} aria-label="card preview" />
          <div className="share-row">
            <span className="share-tog" role="group" aria-label="card theme">
              {(["dark", "light"] as const).map((t) => (
                <button key={t} type="button" aria-pressed={theme === t} onClick={() => setTheme(t)}>
                  {t === "dark" ? "Dark" : "Light"}
                </button>
              ))}
            </span>
            <label className="share-check">
              <input type="checkbox" checked={hideRepo} onChange={(e) => setHideRepo(e.target.checked)} />
              Hide repo name
            </label>
          </div>
          <div className="share-row">
            <button type="button" className="share-btn share-btn--primary" onClick={save}>
              Save image…
            </button>
            {copyFailed ? (
              <span className="share-note">Copy isn't available here; use Save image.</span>
            ) : (
              <button type="button" className="share-btn" onClick={copy}>
                Copy image
              </button>
            )}
            <span className="share-note">Made on this Mac; nothing is uploaded.</span>
          </div>
          {error && <p className="share-note">{error}</p>}
        </div>
      </div>
    </>,
    document.body,
  );
}
