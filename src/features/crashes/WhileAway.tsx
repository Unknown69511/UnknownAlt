import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../../api";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { requestNavigation } from "../../app/navigation";

const TWO_HOURS = 2 * 3_600_000;
const drops = new Set(["disconnected", "crashed", "hung"]);
const restarts = new Set(["memoryRestart", "timedRestart"]);

export function WhileAway({ active, unlocked }: { active: boolean; unlocked: boolean }) {
  const since = useRef<number | null>(null);
  const [period, setPeriod] = useState<[number, number] | null>(null);
  useEffect(() => {
    const now = Date.now();
    if (!active || !unlocked) {
      since.current ??= now;
      return;
    }
    if (since.current != null && now - since.current >= TWO_HOURS) setPeriod([since.current, now]);
    since.current = null;
  }, [active, unlocked]);
  const show = !!period && active && unlocked;
  const query = useQuery({ queryKey: ["activity", "away", period], queryFn: api.activityList, enabled: show, staleTime: 30_000 });
  if (!show || !period || !query.data) return null;
  const rows = query.data.filter((row) => row.at >= period[0] && row.at <= period[1]);
  const joined = rows.filter((row) => row.kind === "joined").length;
  const failed = rows.filter((row) => drops.has(row.kind)).length;
  const restarted = rows.filter((row) => restarts.has(row.kind)).length;
  if (!joined && !failed && !restarted) return null;
  return <aside className="panel mx-4 my-2 px-3 py-2 flex flex-wrap items-center gap-2">
    <div className="min-w-0 flex-1">
      <strong>{t("activity.away")}</strong>
      <p className="text-sm text-fg-2">{t("activity.awayCounts", { joined, failed, restarted })}</p>
    </div>
    <Button size="md" icon="clock" onClick={() => { setPeriod(null); requestNavigation("crashes"); }}>{t("activity.title")}</Button>
    <Button size="md" variant="ghost" onClick={() => setPeriod(null)}>{t("common.close")}</Button>
  </aside>;
}
