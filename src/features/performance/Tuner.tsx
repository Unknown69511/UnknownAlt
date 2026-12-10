import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import { requestNavigation } from "../../app/navigation";
import type { Frames } from "../../bindings/Frames";
import type { TunerStatus } from "../../bindings/TunerStatus";
import { useAccounts, useInstances, useSettings } from "../../data";
import { fmtNum, t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Icon } from "../../ui/Icon";
import { toast, toastError } from "../../ui/Toast";
import { accountName } from "../accounts/shared";
import { SettingRow } from "../settings/kit/SettingRow";
import { jumpTo } from "../settings/jump";
import "./tuner.css";

export function useTuner() {
  return useQuery({ queryKey: ["main-tuner"], queryFn: api.tunerStatus, refetchInterval: 1800, retry: false });
}

export function frameNumber(value?: number | null) {
  return value == null ? t("tuner.unavailable") : fmtNum(value, { maximumFractionDigits: 1 });
}

const causes: Record<string, Key> = {
  memory: "tuner.memory", cpu: "tuner.cpu", gpu: "tuner.gpu", frame: "tuner.frame",
};
const modes: Record<string, Key> = { off: "common.off", watch: "tuner.watch", auto: "tuner.auto" };
const targets: Record<string, Key> = { strict: "tuner.strict", balanced: "tuner.balanced", relaxed: "tuner.relaxed" };

function captureState(status?: TunerStatus): string {
  if (!status || status.collector === "off") return t("tuner.unavailable");
  if (status.collector === "ready") return t("tuner.capturing");
  if (status.collector === "notInstalled") return t("tuner.installRecorder");
  if (status.collector === "unavailable") return t("tuner.accessNeeded");
  return t("tuner.noFrames");
}

function FrameGraph({ frames }: { frames: Frames }) {
  const span = Math.max(...frames.graph, 34);
  const points = frames.graph.map((ms, i) => `${i * 240 / Math.max(1, frames.graph.length - 1)},${43 - 40 * ms / span}`).join(" ");
  return (
    <svg className="tuner-frame-graph" viewBox="0 0 240 46" preserveAspectRatio="none" role="img" aria-label={t("tuner.graph")}>
      <path d="M0 16h240M0 32h240" fill="none" stroke="var(--line)" vectorEffect="non-scaling-stroke" />
      <polyline points={points} fill="none" stroke="var(--accent-text)" strokeWidth="1.6" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

export function MainFrameSummary() {
  const { data } = useTuner();
  const frames = data?.main;
  return <div className="panel tuner-main-reading" aria-label={t("tuner.title")}>
    <div><strong>{t("tuner.fps")}</strong><span>{frameNumber(frames?.fps)}</span></div>
    <div><strong>{t("tuner.low")}</strong><span>{frameNumber(frames?.low)}</span></div>
    <div><strong>{t("tuner.bottleneck")}</strong><span>{data?.bottleneck ? t(causes[data.bottleneck] ?? "tuner.unavailable") : t(frames ? "tuner.noneDetected" : "tuner.unavailable")}</span></div>
    {frames ? <FrameGraph frames={frames} /> : <span className="text-fg-3 text-xs">{captureState(data)}</span>}
  </div>;
}

export function TunerHomeCard() {
  const { data } = useTuner();
  const settings = useSettings().data;
  const mode = settings?.tunerMode ?? "watch";
  return <aside className="panel tuner-home-card">
    <div className="flex gap-2 items-center"><Icon name="gauge" /><strong>{t("tuner.title")}</strong></div>
    <span className="text-fg-2 text-sm">{t(modes[mode])} · {t(targets[settings?.tunerTarget ?? "balanced"])}</span>
    <span className="text-fg-3 text-xs">{data?.step && mode !== "off"
      ? t(mode === "watch" ? "tuner.proposedStep" : "tuner.activeStep", { step: data.step })
      : captureState(data)}</span>
    <Button size="sm" onClick={() => {
      requestNavigation("settings", "performance");
      jumpTo("tuneNow");
    }}>{t("tuner.tuneNow")}</Button>
  </aside>;
}

export function TuneNowRow() {
  const qc = useQueryClient();
  const state = useTuner();
  const status = state.data;
  const settings = useSettings().data;
  const accounts = useAccounts().data ?? [];
  const instances = useInstances().data ?? [];
  const [saving, setSaving] = useState(false);
  const [picking, setPicking] = useState(false);
  const [selected, setSelected] = useState<number[]>([]);
  const [suggesting, setSuggesting] = useState(false);
  const main = accounts.find(a => a.main);
  const running = instances.some(i => i.accountId === main?.id && i.state === "inGame");
  const eligible = accounts.filter(a => !a.main && !a.fullQuality && a.status === "valid" &&
    !instances.some(i => i.accountId === a.id && i.state !== "exited"));
  const startable = running && !!status?.recorderInstalled && !!settings?.frameTelemetry && !status.trial.running && !saving;
  const execute = (run: () => Promise<unknown>) => {
    setSaving(true);
    void run().catch(toastError).finally(() => {
      setSaving(false);
      void qc.invalidateQueries({ queryKey: ["main-tuner"] });
    });
  };
  const start = (ids: number[]) => execute(async () => { await api.tunerStart(ids); setPicking(false); });
  const openPicker = (suggest: boolean) => { setSelected([]); setSuggesting(suggest); setPicking(true); };
  return (
    <SettingRow id="tuneNow" detail={<div className="flex flex-col gap-1 text-xs text-fg-2">
      <p>{captureState(status)}</p>
      {!running && <p>{t("tuner.startMain")}</p>}
      {status?.trial.message && <p role="status">{status.trial.message}</p>}
      {!!status?.trial.total && <p>{t("tuner.trialProgress", { done: status.trial.completed, total: status.trial.total })}</p>}
    </div>}>
      <div className="flex flex-wrap gap-2 justify-end">
        {!status?.recorderInstalled && <Button size="sm" icon="download" disabled={saving} onClick={() => execute(api.tunerInstallRecorder)}>{t("tuner.installRecorder")}</Button>}
        {status?.trial.running ? <Button size="sm" disabled={saving} onClick={() => execute(api.tunerCancel)}>{t("common.cancel")}</Button> : <>
          <Button size="sm" disabled={!startable} onClick={() => start([])}>{t("tuner.quickCheck")}</Button>
          <Button size="sm" disabled={!startable || !eligible.length} onClick={() => openPicker(false)}>{t("tuner.findLimit")}</Button>
          {status?.capacity?.limited && <Button size="sm" disabled={!eligible.length || saving} onClick={() => openPicker(true)}>{t("tuner.suggest")}</Button>}
        </>}
      </div>
      <Dialog open={picking} onClose={() => setPicking(false)} title={t(suggesting ? "tuner.suggest" : "tuner.findLimit")} width={450}>
        <p className="text-sm text-fg-2 mb-3">{t(suggesting ? "tuner.suggestHint" : "tuner.selectHint")}</p>
        <div className="scroll max-h-[240px] grid gap-2">
          {eligible.map(account => <label key={account.id} className="flex items-center gap-2">
            <input type="checkbox" className="cb" checked={selected.includes(account.id)} onChange={e =>
              setSelected(ids => e.target.checked ? [...ids, account.id] : ids.filter(id => id !== account.id))
            } />
            {accountName(account)}
          </label>)}
        </div>
        <div className="flex justify-end gap-2 mt-4">
          <Button size="sm" onClick={() => setPicking(false)}>{t("common.cancel")}</Button>
          <Button size="sm" disabled={saving || selected.length < 1 || selected.length > 24} onClick={() => {
            if (!suggesting) { start(selected); return; }
            execute(async () => {
              const count = await api.tunerApplySuggestion(selected);
              setPicking(false);
              toast(t("tuner.suggestDone", { n: count }));
            });
          }}>{t(suggesting ? "tuner.applySuggestion" : "tuner.startCheck")}</Button>
        </div>
      </Dialog>
    </SettingRow>
  );
}
