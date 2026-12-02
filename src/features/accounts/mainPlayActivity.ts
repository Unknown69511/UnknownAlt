import { useEffect, useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../../api";

let quieter = false;
const listeners = new Set<() => void>();
export const isMainGaming = () => quieter;
const subscribe = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };
export const useMainGaming = () => useSyncExternalStore(subscribe, isMainGaming, isMainGaming);
function publish(value: boolean) {
  if (quieter === value) return;
  quieter = value;
  listeners.forEach((f) => f());
}
export function useMainPlayActivity() {
  useEffect(() => {
    let stale = false;
    let received = false;
    const listener = listen<boolean>("main-play://quiet", ({ payload }) => {
      received = true;
      if (!stale) publish(payload);
    });
    void listener.then(() => api.mainPlayQuiet()).then((value) => {
      if (!stale && !received) publish(value);
    }).catch(() => {});
    return () => { stale = true; void listener.then((remove) => remove()).catch(() => {}); };
  }, []);
}
