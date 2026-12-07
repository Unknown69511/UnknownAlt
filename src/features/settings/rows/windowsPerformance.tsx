import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../../../api";
import { t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { usePreviewFps, type PreviewFps } from "../../dashboard/previewFps";
import { SettingRow } from "../kit/SettingRow";

export function WindowsPerformanceRow() {
  return <SettingRow id="windowsPerformance"><Check /></SettingRow>;
}

function Check() {
  const report = useQuery({ queryKey: ["windowsPerformance"], queryFn: api.windowsPerformanceCheck, enabled: false, retry: false });
  const [fps, setFps] = usePreviewFps();
  const [previous, setPrevious] = useState<PreviewFps | null>(null);
  const [plugged, saver, used, total] = report.data ?? [];
  const percent = used != null && total != null && total > 0 ? Math.round(100 * used / total) : null;
  return <div className="flex flex-wrap items-center gap-2">
    <Button size="sm" icon="gauge" busy={report.isFetching} onClick={() => void report.refetch()}>{t("windowsPerformance.run")}</Button>
    {report.isFetched && <p role="status" className="w-full text-sm text-fg-2">
      {report.isError ? t("windowsPerformance.unavailable") : [
        plugged === false ? t("windowsPerformance.battery") : plugged === true ? t("windowsPerformance.plugged") : t("windowsPerformance.powerUnknown"),
        saver === true ? t("windowsPerformance.saver") : null,
        percent !== null ? t("windowsPerformance.memory", { percent }) : null,
      ].filter(Boolean).join(" · ")}
    </p>}
    {report.data && fps > 0 && <Button size="sm" onClick={() => { setPrevious(fps); setFps(0); }}>{t("windowsPerformance.pausePreviews")}</Button>}
    {previous !== null && fps === 0 && <Button size="sm" onClick={() => { setFps(previous); setPrevious(null); }}>{t("windowsPerformance.restorePreviews")}</Button>}
  </div>;
}
