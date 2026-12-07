import { playSound, type Sound } from "./sounds";
import { useEffect, useLayoutEffect, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { asError, type ErrorPayload } from "../api";
import { Button, IconButton } from "./Button";
import { isRtl, t, type Key } from "../i18n";
import { SPRING, TWEEN, useReducedMotionFlag } from "./motion";
import { signal } from "./signal";

type Tone = "ok" | "error";
type Item = { id: number; text: string; tone: Tone; open?: () => void; undo?: () => void; commit?: () => void };

let items: Item[] = [];
let nextId = 0;
const { subscribe, notify } = signal();
const publish = (next: Item[]) => {
  items = next;
  notify();
};

/** Gone from the list at once; AnimatePresence plays its exit. */
function dismiss(id: number, undo = false) {
  clearTimeout(timers.get(id));
  timers.delete(id);
  const item = items.find((entry) => entry.id === id);
  publish(items.filter((entry) => entry.id !== id));
  if (undo) item?.undo?.();
  else item?.commit?.();
}

function push(item: Omit<Item, "id">, ms: number | null) {
  const id = ++nextId;
  // An unrelated notification must never hide an active Undo action.
  const next = [...items.filter((entry) => entry.undo), ...items.filter((entry) => !entry.undo).slice(-3), { id, ...item }];
  for (const gone of items) {
    if (!next.includes(gone)) { clearTimeout(timers.get(gone.id)); timers.delete(gone.id); }
  }
  publish(next.sort((a, b) => a.id - b.id));
  if (ms !== null) later(id, ms);
}

/** Shows a short message at the bottom end. Callable from anywhere, including outside React. A
 *  sticky one stays until dismissed. */
export function toast(text: string, tone: Tone = "ok", sticky = false, sound?: Sound, open?: () => void) {
  playSound(sound ?? (tone === "error" ? "error" : "success"));
  push({ text, tone, open }, sticky ? null : tone === "error" ? 7000 : 4000);
}

export function toastUndo(text: string, undo: () => void, commit: () => void) {
  push({ text, tone: "ok", undo, commit }, 8000);
}

/** Pointer or focus on a toast holds it: it is being read. */
const timers = new Map<number, number>();
function later(id: number, ms: number) {
  timers.set(id, window.setTimeout(() => dismiss(id), ms));
}
function hold(id: number) {
  clearTimeout(timers.get(id));
}
function resume(id: number) {
  if (timers.has(id)) later(id, 3000);
}

const FRIENDLY: Record<string, Key> = {
  locked: "ui.error.locked",
  wrongPassword: "ui.error.wrongPassword",
  network: "ui.error.network",
  notFound: "ui.error.notFound",
  crypto: "ui.error.crypto",
  storage: "ui.error.storage",
  roblox: "ui.error.roblox",
  internal: "ui.error.internal",
};

/** User-facing text for an IPC error. Raw Roblox / OS errors stay in unknownalt.log; the UI speaks plain language. */
export function friendly(e: ErrorPayload): string {
  const k = e.kind === "roblox" && e.code === "forbidden" ? "ui.error.forbidden" : FRIENDLY[e.kind];
  const text = k ? t(k) : e.message || t("ui.error.generic");
  return e.hint ? `${text} ${e.hint}` : text;
}

/** Error toast; a cancelled action (closed window, dismissed Windows Hello) stays quiet. */
export function toastError(e: unknown) {
  const err = asError(e);
  if (err.kind !== "cancelled") toast(friendly(err), "error");
}

/** In place of a screen whose data could not be read: why, and Try again. */
export function LoadFailed({ title, error, busy, onRetry }: { title?: string; error: unknown; busy?: boolean; onRetry: () => void }) {
  return (
    <div className="flex-1 grid place-items-center p-8">
      <div role="alert" className="notice max-w-md" data-tone="attention">
        <div className="flex-[1_1_240px] min-w-0 flex flex-col gap-1">
          {title && <h1 className="section-title">{title}</h1>}
          <p className="alert">{friendly(asError(error))}</p>
        </div>
        <Button size="md" icon="refresh" busy={busy} onClick={onRetry}>{t("common.tryAgain")}</Button>
      </div>
    </div>
  );
}

/** The modal dialog on top, if any. A modal makes everything outside it inert, so the toasts move
 * into it while it is open (they would sit dimmed under it, out of reach, otherwise). */
function useTopModal() {
  const [top, setTop] = useState<HTMLDialogElement | null>(null);
  useEffect(() => {
    let stack = [...document.querySelectorAll<HTMLDialogElement>("dialog:modal")];
    setTop(stack.at(-1) ?? null);
    const mo = new MutationObserver((records) => {
      for (const { type, target } of records) {
        if (type !== "attributes" || !(target instanceof HTMLDialogElement)) continue;
        stack = stack.filter((d) => d !== target);
        if (target.matches(":modal")) stack.push(target);
      }
      stack = stack.filter((d) => d.isConnected && d.matches(":modal"));
      setTop(stack.at(-1) ?? null);
    });
    // childList too: a dialog its owner unmounts while open leaves with no change to `open`.
    mo.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["open"] });
    return () => mo.disconnect();
  }, []);
  return top;
}

export function Toaster() {
  const list = useSyncExternalStore(subscribe, () => items);
  const reduced = useReducedMotionFlag();
  const away = (isRtl() ? -1 : 1) * 16;
  const top = useTopModal();
  // One container for the toaster's life, moved here rather than portalled anew into each modal:
  // React never sees its parent change, so it never removes a node from where it no longer is.
  const [box] = useState(() => {
    const el = document.createElement("div");
    el.popover = "manual";
    el.dataset.passive = "";
    el.dataset.tauriDragRegion = "false";
    el.className = "toaster flex flex-col items-end gap-2 pointer-events-none";
    return el;
  });
  useEffect(() => () => box.remove(), [box]);
  const newest = list.at(-1)?.id;
  // In the top layer, and raised again for each new toast: above whatever opened since (a menu).
  // A move out of the document hides it, so it is shown again after each move too.
  useLayoutEffect(() => {
    const host = top ?? document.body;
    if (box.parentNode !== host) host.append(box);
    if (box.matches(":popover-open")) box.hidePopover();
    box.showPopover();
  }, [box, top, newest]);
  // Each toast is its own status or alert region: no live region around them (read twice).
  return createPortal(
    <AnimatePresence initial={false}>
      {list.map((item) => (
        <motion.div
          key={item.id}
          layout={reduced ? false : "position"}
          role={item.tone === "error" ? "alert" : "status"}
          className={`toast ${item.tone === "error" ? "toast-error" : ""}`}
          // It rises as a squashed drop and wobbles to rest; it leaves as a drop that shrinks away.
          initial={{ opacity: 0, y: reduced ? 0 : 28, scaleX: reduced ? 1 : 0.7, scaleY: reduced ? 1 : 0.85 }}
          animate={{ opacity: 1, y: 0, scaleX: 1, scaleY: 1, transition: { ...SPRING.snappy, bounce: 0.45, visualDuration: 0.42, opacity: TWEEN.fade } }}
          exit={{ opacity: 0, x: reduced ? 0 : away, scale: reduced ? 1 : 0.6, transition: TWEEN.exit }}
          onPointerEnter={() => hold(item.id)}
          onPointerLeave={() => resume(item.id)}
          onFocus={() => hold(item.id)}
          onBlur={() => resume(item.id)}
        >
          <span aria-hidden="true" className="toast-mark" />
          {item.open ? <button className="flex-1 min-w-0 break-words text-start" onClick={() => { dismiss(item.id); item.open?.(); }}>{item.text}</button>
            : <span className="flex-1 min-w-0 break-words">{item.text}</span>}
          {item.undo && <Button size="sm" onClick={() => dismiss(item.id, true)}>{t("common.undo")}</Button>}
          <IconButton icon="x" size="sm" label={t("common.dismiss")} onClick={() => dismiss(item.id)} />
        </motion.div>
      ))}
    </AnimatePresence>,
    box,
  );
}
