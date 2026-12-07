const listeners = new Set<(ids: number[]) => void>();

export function onReauthenticate(listener: (ids: number[]) => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function reauthenticate(ids: number[]) {
  const requested = [...new Set(ids)];
  if (requested.length) listeners.forEach((listener) => listener(requested));
}
