import { useEffect, useRef, useState } from "react";
import { api } from "../../api";
import unknownAltIcon from "../../assets/UnknownALT-icon.png";
import { setSplashPhase, type SplashPhase } from "./phase";
import type { SeasonalTouches } from "../../bindings/SeasonalTouches";
import { Snow, Snowflake } from "../season/Snow";
import { seasonalActive } from "../season/season";
import "./splash.css";

const MIN_MS = 2400;
const MAX_MS = 4800;
const MARK_FADE_MS = 180;
/** Set once the splash has run: a webview reload doesn't play it again. */
const KEY = "UnknownAlt.splash";

/** Temporary glitch layers use the same unmodified mascot as the settled image. */
function MascotLayer({ className }: { className: string }) {
  return (
    <img className={className} src={unknownAltIcon} width="120" height="120" alt="" aria-hidden="true" draggable={false} />
  );
}

function seen() {
  // A dev preview with ?splash=1 plays it again.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("splash")) return false;
  // Settings.skip_splash, from `main_window`: the window is already full size.
  if ((window as { __UNKNOWNALT_SKIP_SPLASH?: boolean }).__UNKNOWNALT_SKIP_SPLASH) return true;
  try {
    const current = sessionStorage.getItem(KEY);
    if (current !== null) return true;
    // Compatibility for a WebView session that survived an older branded build.
    const legacy = sessionStorage.getItem("roalt.splash");
    if (legacy !== null) {
      sessionStorage.setItem(KEY, legacy);
      sessionStorage.removeItem("roalt.splash");
      return true;
    }
    return false;
  } catch {
    return false;
  }
}

// Decided before anything renders, so the island knows to wait for it.
const FIRST: SplashPhase = seen() ? "gone" : "play";
setSplashPhase(FIRST);

/** The start-up splash over the app: the tile glitches into the UnknownAlt mark, then the window
 * (opened small by `splash::start`) grows into the app and this fades away. */
export function Splash({ ready, moving }: { ready: boolean; moving: boolean }) {
  const [state, setState] = useState<SplashPhase>(FIRST);
  const [leaving, setLeaving] = useState(false);
  const since = useRef(performance.now());
  const season = seasonalActive((window as { __UNKNOWNALT_SEASONAL?: SeasonalTouches }).__UNKNOWNALT_SEASONAL ?? "auto", new Date());

  useEffect(() => setSplashPhase(state), [state]);

  useEffect(() => {
    if (state !== "play") return;
    if (leaving) {
      // Fade the mark at a stable size before WebView2 starts resizing or maximizing the window.
      const grow = setTimeout(() => {
        try { sessionStorage.setItem(KEY, "1"); } catch { /* a reload can replay it */ }
        void api.splashDone().then(() => setState("out"), () => setState("out"));
      }, MARK_FADE_MS);
      return () => clearTimeout(grow);
    }
    const idle = setTimeout(() => setLeaving(true), Math.max(0, (ready ? MIN_MS : MAX_MS) - (performance.now() - since.current)));
    return () => clearTimeout(idle);
  }, [state, ready, leaving]);

  // A background window or reduced motion may never dispatch transitionend.
  useEffect(() => {
    if (state !== "out") return;
    const done = setTimeout(() => setState("gone"), 600);
    return () => clearTimeout(done);
  }, [state]);

  if (state === "gone") return null;
  return (
    <div
      className={`splash ${season ? "winter" : ""} ${leaving ? "leaving" : ""} ${state === "out" ? "out" : ""}`}
      data-hold={!moving || undefined}
      data-tauri-drag-region
      onTransitionEnd={(e) => state === "out" && e.target === e.currentTarget && e.propertyName === "opacity" && setState("gone")}
      aria-hidden="true"
    >
      {season && <Snow moving={moving} />}
      <div className="mark" data-tauri-drag-region>
        <div className="logo">
          {season ? <Snowflake /> : <>
          <MascotLayer className="cube" />
          <div className="tile">
            <MascotLayer className="red" />
            <MascotLayer className="cyan" />
            <MascotLayer className="core" />
            <MascotLayer className="slice-a" />
            <MascotLayer className="slice-b" />
          </div>
          </>}
        </div>
      </div>
      <div className="mark">
        <div className="word">
          <b>UnknownALT</b>
          <span>v{import.meta.env.APP_VERSION}</span>
        </div>
      </div>
      <div className="scan" />
    </div>
  );
}

