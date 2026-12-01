import { useEffect, useState, type RefObject } from "react";
import { api } from "../../api";
import type { PreviewFps } from "./previewFps";
import { showWindowThumb } from "./windowThumbs";

const STATUSES = ["live", "minimized", "noWindow", "pending", "unsupported"] as const;
export type PictureStatus = (typeof STATUSES)[number];

const PICTURES_PER_SECOND = 20;
const STATUS_MS = 4000;
const STALE_MS = 3000;
let nextPictureAt = 0;

const visibleCards = new Set<Element>();
const watchers = new Map<Element, { visible: (shown: boolean) => void; refresh: () => void }>();
const refreshAll = () => watchers.forEach((watcher) => watcher.refresh());

function listen(active: boolean) {
  const method = active ? "addEventListener" : "removeEventListener";
  document[method]("visibilitychange", refreshAll);
  window[method]("focus", refreshAll);
  window[method]("blur", refreshAll);
}
const observer = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    const update = watchers.get(entry.target);
    if (!update) continue;
    if (entry.isIntersecting) visibleCards.add(entry.target);
    else visibleCards.delete(entry.target);
    update.visible(entry.isIntersecting);
  }
});

/** No frame requests while hidden, offscreen, or Off. An unfocused visible window receives
 * fewer captures, and a single budget spreads work across all visible cards. */
export function useThumbnail(id: string, canvas: RefObject<HTMLCanvasElement | null>, fps: PreviewFps, covered: RefObject<boolean>) {
  const [status, setStatus] = useState<PictureStatus | null>(null);
  const [painted, setPainted] = useState(false);
  const [ageS, setAgeS] = useState<number | null>(null);
  useEffect(() => {
    const mounted = canvas.current;
    if (!mounted) return;
    const el: HTMLCanvasElement = mounted;
    let stopped = false;
    let inView = false;
    let pending = false;
    let timer = 0;
    let generation = 0;
    let known = 0;
    let askingSince = 0;
    let thumb: (() => void) | undefined;
    const visible = () => inView && !document.hidden;
    const release = () => { thumb?.(); thumb = undefined; };

    function clearPicture() {
      if (el.width || el.height) {
        el.width = 0;
        el.height = 0;
      }
      known = 0;
      setPainted(false);
      setAgeS(null);
    }

    if (!fps) clearPicture();

    function schedule(delay: number) {
      clearTimeout(timer);
      if (!stopped && visible()) timer = window.setTimeout(tick, delay);
    }

    async function tick() {
      if (pending || stopped || !visible()) return;
      const started = performance.now();
      const focus = document.hasFocus();
      const budget = focus ? PICTURES_PER_SECOND : 4;
      // DWM draws on focus. Check window state occasionally so it can switch back to capture.
      const pictures = fps > 0 && !thumb;
      if (pictures && started < nextPictureAt) return schedule(Math.ceil(nextPictureAt - started));
      if (pictures) nextPictureAt = started + 1000 / budget;
      const epoch = generation;
      pending = true;
      try {
        const width = pictures ? Math.min(fps <= 5 || !focus ? 480 : 960, Math.max(160, Math.round(el.clientWidth * devicePixelRatio))) : 0;
        const buf = await api.instanceThumbnail(id, width, known);
        if (stopped || !visible() || epoch !== generation || buf.byteLength < 24) return;
        const head = new DataView(buf);
        const [w, h, code, age] = [head.getUint32(0, true), head.getUint32(4, true), head.getUint32(8, true), head.getUint32(20, true)];
        if (width && w > 0 && h > 0 && buf.byteLength === 24 + w * h * 4) {
          if (el.width !== w) el.width = w;
          if (el.height !== h) el.height = h;
          el.getContext("2d")?.putImageData(new ImageData(new Uint8ClampedArray(buf, 24), w, h), 0, 0);
          known = head.getUint32(16, true);
          setPainted(true);
        }
        const state = STATUSES[code];
        if (state === "unsupported" && fps && focus) {
          if (!thumb) {
            const tile = el.closest(".tile");
            thumb = showWindowThumb(id, el.parentElement ?? el, () => !!covered.current || !!tile?.matches(":hover, :focus-within"));
          }
        } else release();
        setStatus(thumb ? "live" : state);
        setAgeS(width && state === "live" && age >= STALE_MS && started - askingSince >= STALE_MS ? Math.floor(age / 1000) : null);
      } catch {
        // A stopped client will leave on the next instance change.
      } finally {
        pending = false;
        if (epoch !== generation) schedule(0);
        else {
          const period = !fps || thumb ? STATUS_MS : Math.max(1000 / fps, visibleCards.size * 1000 / budget, focus ? 0 : 1000);
          schedule(Math.max(8, period - (performance.now() - started)));
        }
      }
    }

    function refresh() {
      ++generation;
      release();
      askingSince = performance.now();
      if (!visible()) clearPicture();
      schedule(0);
    }

    if (!watchers.size) listen(true);
    watchers.set(el, { refresh, visible: (shown) => {
      if (inView === shown) return;
      inView = shown;
      refresh();
    } });
    observer.observe(el);
    return () => {
      stopped = true;
      clearTimeout(timer);
      release();
      el.width = 0;
      el.height = 0;
      observer.unobserve(el);
      visibleCards.delete(el);
      watchers.delete(el);
      if (!watchers.size) listen(false);
    };
  }, [id, canvas, fps, covered]);
  return { status, painted, ageS };
}
