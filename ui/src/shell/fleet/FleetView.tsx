// The Fleet tab (D-499): the running fleet as a Map or a Timeline, now or at any
// moment of the run. It reads; only the operator's buttons send or decide.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { keyIsElsewhere } from "../useRowKeys";
import { stateAt, type LiveRead, type Prepared, type Select } from "../../fleet/view/model";
import { playRate, useTick } from "../../fleet/view/useFleetData";
import { setDraftView, useDraftView } from "../../fleet/view/choice";
import { MAP_FIT, TIME_FIT, ZOOM_MAX, stepZoom, timeWindow, zoomAt, zoomTime, type MapZoom, type TimeZoom } from "../../fleet/view/zoom";
import { clock, type ViewProps } from "./shared";
import { MapView } from "./MapView";
import { TimelineView } from "./TimelineView";
import { SidePane, useComposer } from "./SidePane";
import { Strip, type NeedsProps } from "./Strip";

const reducedMotion = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/// What outlives a switch to another tab and back. The time does not: the tab always opens at Live.
const kept: { select: Select; whole: boolean; run: number } = { select: null, whole: false, run: 0 };

export function FleetView({ data, live, needs }: { data: Prepared; live: LiveRead; needs: NeedsProps }) {
  if (kept.run !== data.start) Object.assign(kept, { select: null, run: data.start });
  const draft = useDraftView();
  const [at, setAt] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const [select, setSelect] = useState<Select>(kept.select);
  const [whole, setWhole] = useState(kept.whole);
  const [mapZoom, setMapZoom] = useState<MapZoom>(MAP_FIT);
  const [timeZoom, setTimeZoom] = useState<TimeZoom>(TIME_FIT);
  const composer = useComposer();
  const reduced = useMemo(reducedMotion, []);
  const stage = useRef<HTMLDivElement>(null);
  const now = useTick(500);
  const end = Math.max(now, data.last);
  const length = end - data.start;
  const rate = playRate(length);
  const t = at === null ? end : Math.min(end, Math.max(data.start, at));
  const isLive = at === null;
  const unit = isLive ? 1000 : 1000 * rate;
  Object.assign(kept, { select, whole });

  const st = useMemo(() => stateAt(data, t, isLive ? live : null, 4500 * rate), [data, t, isLive, live, rate]);

  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    let last: number | null = null;
    let drawn = 0;
    const step = (ms: number) => {
      const dt = last === null ? 0 : Math.min(100, ms - last);
      last = ms;
      drawn += dt;
      if (drawn >= 100) {
        const passed = drawn;
        drawn = 0;
        setAt((from) => {
          const next = (from ?? data.start) + passed * rate;
          if (next < Math.max(Date.now(), data.last)) return next;
          setPlaying(false);
          return null;
        });
      }
      frame = window.requestAnimationFrame(step);
    };
    frame = window.requestAnimationFrame(step);
    return () => window.cancelAnimationFrame(frame);
  }, [playing, rate, data.start, data.last]);

  const zoomed = draft === "map" ? mapZoom.k : timeZoom.k;
  const fit = useCallback(() => {
    setMapZoom(MAP_FIT);
    setTimeZoom(TIME_FIT);
  }, []);
  // The buttons zoom around the middle of the view.
  const zoomStep = (dir: 1 | -1) => {
    const port = stage.current?.querySelector<HTMLElement>(".fl-zoomport");
    if (draft === "map" && port) {
      const w = port.clientWidth;
      const h = port.clientHeight;
      setMapZoom((z) => zoomAt(z, stepZoom(z.k, dir), w / 2, Math.min(h, window.innerHeight * 0.6) / 2, w, h));
    } else {
      const base = whole ? Math.max(1000, length) : 36_000 * rate;
      setTimeZoom((z) => zoomTime(z, timeWindow(z, st.start, st.t, base, !whole), stepZoom(z.k, dir), 0.5));
    }
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || keyIsElsewhere(e)) return;
      if (zoomed > 1) fit();
      else if (select) setSelect(null);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [zoomed, select, fit]);

  const onPick = useCallback<ViewProps["onPick"]>(
    (type, id) => {
      setSelect((s) => (s?.type === type && s.id === id ? null : { type, id }));
      if (type === "seat") composer.setTo(id);
    },
    [composer],
  );
  const view: ViewProps = { st, select, unit, reduced, onPick };
  const clockNow = useCallback(() => (at === null ? Date.now() : at), [at]);

  const seek = (next: number) => setAt(next >= end - 500 ? null : next);
  const seconds = Math.ceil(length / 500) / 2;
  const value = isLive ? seconds : (t - data.start) / 1000;
  const zoomButtons = (
    <span className="fl-zoom" role="group" aria-label="Zoom">
      <button type="button" className="fl-ctl" aria-label="Zoom out" title="Zoom out" disabled={zoomed <= 1} onClick={() => zoomStep(-1)}>
        −
      </button>
      <button type="button" className="fl-ctl" aria-label="Zoom in" title="Zoom in" disabled={zoomed >= ZOOM_MAX} onClick={() => zoomStep(1)}>
        +
      </button>
      <button type="button" className="fl-ctl" onClick={fit} title="Fit (Esc)">
        Fit
      </button>
    </span>
  );

  return (
    <section className="fleetview" aria-label="Fleet">
      <div className="fl-body">
        <div className="fl-transport">
          <button
            type="button"
            className="fl-ctl fl-play"
            onClick={() => {
              if (!playing && isLive) setAt(data.start);
              setPlaying((p) => !p);
            }}
          >
            {playing ? "Pause" : "Play"}
          </button>
          <input
            type="range"
            min={0}
            max={seconds}
            step={0.5}
            value={value}
            aria-label="Time in the run"
            aria-valuetext={isLive ? "Live" : clock(t - data.start)}
            onChange={(e) => {
              setPlaying(false);
              seek(data.start + Number(e.target.value) * 1000);
            }}
          />
          {isLive ? (
            <span className="fl-clock">Live</span>
          ) : (
            <button
              type="button"
              className="fl-ctl fl-clock"
              title="Back to Live"
              aria-label={`${clock(t - data.start)} of ${clock(length)}. Back to Live`}
              onClick={() => {
                setPlaying(false);
                setAt(null);
              }}
            >
              {clock(t - data.start)} / {clock(length)}
            </button>
          )}
        </div>
        <div className="fl-moments">
          <nav aria-label="Jump to a moment">
            {data.moments.map((m, i) => {
              const on = st.moments[st.moments.length - 1]?.name === m.name;
              return (
                <button
                  key={m.name}
                  type="button"
                  className={`fl-ctl${on ? " on" : ""}`}
                  aria-current={on ? "step" : undefined}
                  onClick={() => {
                    setPlaying(false);
                    setSelect(null);
                    seek(m.t + 1500 * rate);
                  }}
                >
                  {i + 1}. {m.name}
                </button>
              );
            })}
          </nav>
          <span className="fl-seg fl-switch" role="group" aria-label="View">
            {(["map", "timeline"] as const).map((d) => (
              <button key={d} type="button" className={`fl-ctl${draft === d ? " on" : ""}`} aria-pressed={draft === d} onClick={() => setDraftView(d)}>
                {d === "map" ? "Map" : "Timeline"}
              </button>
            ))}
          </span>
        </div>
        <Strip st={st} live={isLive} needs={needs} zoom={zoomButtons} />
        <div className="fl-stage" ref={stage}>
          <div className="fl-view">
            {!st.anyTask ? (
              <p className="fl-before">Once orch posts the first task, the goal’s parts and the workers on them appear here.</p>
            ) : draft === "map" ? (
              <MapView view={view} zoom={mapZoom} onZoom={setMapZoom} now={clockNow} />
            ) : (
              <TimelineView view={view} zoom={timeZoom} onZoom={setTimeZoom} whole={whole} onWhole={(w) => {
                setWhole(w);
                setTimeZoom(TIME_FIT);
              }} length={length} rate={rate} />
            )}
          </div>
          <SidePane st={st} select={select} onPick={onPick} onClose={() => setSelect(null)} draft={composer} />
        </div>
      </div>
    </section>
  );
}
