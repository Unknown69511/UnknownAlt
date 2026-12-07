import { useEffect, useState } from "react";
import type { SeasonalTouches } from "../../bindings/SeasonalTouches";

export function seasonalActive(mode: SeasonalTouches, date: Date) {
  if (mode !== "auto") return mode === "on";
  const month = date.getMonth();
  const day = date.getDate();
  return (month === 10 && day === 30) || month === 11 || (month === 0 && day <= 6);
}

export function useSeasonal(mode: SeasonalTouches) {
  const [today, setToday] = useState(() => new Date());
  useEffect(() => {
    if (mode !== "auto") return;
    let timer = 0;
    function refresh() {
      clearTimeout(timer);
      const now = new Date();
      setToday(now);
      const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
      timer = window.setTimeout(refresh, tomorrow.getTime() - now.getTime());
    }
    refresh();
    document.addEventListener("visibilitychange", refresh);
    window.addEventListener("focus", refresh);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", refresh);
      window.removeEventListener("focus", refresh);
    };
  }, [mode]);
  return seasonalActive(mode, today);
}
