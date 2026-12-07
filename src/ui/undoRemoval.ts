import { useSyncExternalStore } from "react";
import { toastError, toastUndo } from "./Toast";

type Kind = "accounts" | "groups" | "favourites";
const pending: Record<Kind, ReadonlySet<number>> = { accounts: new Set(), groups: new Set(), favourites: new Set() };
const listeners = new Set<() => void>();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function usePendingRemoval(kind: Kind) {
  return useSyncExternalStore(subscribe, () => pending[kind]);
}

/** Keep the original rows and their relations intact until the grace period ends. */
export function removeWithUndo(kind: Kind, ids: readonly number[], message: string, commit: () => Promise<unknown>) {
  if (!ids.length || ids.some((id) => pending[kind].has(id))) return;
  const set = (hide: boolean) => {
    const next = new Set(pending[kind]);
    for (const id of ids) {
      if (hide) next.add(id);
      else next.delete(id);
    }
    pending[kind] = next;
    listeners.forEach((listener) => listener());
  };
  set(true);
  toastUndo(message, () => set(false), () => void Promise.resolve().then(commit).catch(toastError).finally(() => set(false)));
}
