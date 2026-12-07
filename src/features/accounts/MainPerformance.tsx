import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import type { MainPrefs } from "../../bindings/MainPrefs";
import type { MainProfile } from "../../bindings/MainProfile";
import type { MainPriority } from "../../bindings/MainPriority";
import type { MainTuning } from "../../bindings/MainTuning";
import { t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/controls";
import { Dialog } from "../../ui/Dialog";
import { toast } from "../../ui/Toast";
import { MainControlCard } from "./MainControlCard";
import { MainTuningFields, priorityLabel } from "./MainTuningFields";
import { PerformanceCard } from "../performance/PerformanceCard";

const profiles = [
  { id: "maximum", title: "mainProfiles.maximum", description: "mainProfiles.maximumHint", fps: 360, graphics: 10, priority: "high" },
  { id: "balanced", title: "mainProfiles.balanced", description: "mainProfiles.balancedHint", fps: 60, graphics: 5, priority: "normal" },
  { id: "robloxDefaults", title: "mainProfiles.robloxDefaults", description: "mainProfiles.robloxDefaultsHint", fps: 0, graphics: 0, priority: "native" },
  { id: "maxAlts", title: "mainProfiles.maxAlts", description: "mainProfiles.maxAltsHint", fps: 10, graphics: 1, priority: "belowNormal" },
  { id: "ultraAlts", title: "mainProfiles.ultraAlts", description: "mainProfiles.ultraAltsHint", fps: 5, graphics: 1, priority: "belowNormal" },
  { id: "custom", title: "mainProfiles.custom", description: "mainProfiles.customHint" },
] as const satisfies readonly { id: MainProfile; title: Key; description: Key; fps?: number; graphics?: number; priority?: MainPriority }[];

export function tuningOf(settings: MainPrefs): MainTuning {
  const profile = profiles.find((profile) => profile.id === settings.profile);
  if (!profile || !("fps" in profile)) return settings.custom;
  return { fps: profile.fps, graphics: profile.graphics, priority: profile.priority, cpuCap: 0, monitor: settings.custom.monitor, windowMode: settings.custom.windowMode, width: settings.custom.width, height: settings.custom.height };
}

function facts({ fps, graphics, priority }: Pick<MainTuning, "fps" | "graphics" | "priority">) {
  const quality = graphics ? t("mainProfiles.graphicsLevel", { level: graphics }) : t("mainProfiles.native");
  return [
    fps ? t("mainProfiles.fpsTarget", { fps }) : t("mainProfiles.nativeFps"),
    t("mainProfiles.graphicsSummary", { value: quality }),
    t("mainProfiles.cpuSummary", { value: t(priorityLabel[priority]) }),
  ];
}

export function MainPerformance({ accountId, profilesOnly = false }: { accountId: number; profilesOnly?: boolean }) {
  const qc = useQueryClient();
  const queryKey = ["mainClientPrefs", accountId];
  const query = useQuery({ queryKey, queryFn: () => api.mainPrefs(accountId), staleTime: Infinity });
  const [draft, setDraft] = useState<MainPrefs | null>(null);
  const save = useMutation({
    mutationFn: (settings: MainPrefs) => api.mainSavePrefs(accountId, settings),
    onSuccess: (audio, settings) => {
      qc.setQueryData(queryKey, settings);
      if (!audio) toast(t("mainLauncher.audioPending"));
    },
  });
  const settings = query.data;
  const selected = draft && profiles.find((p) => p.id === draft.profile);
  const editCustom = (patch: Partial<MainTuning>) => setDraft((value) => value && { ...value, custom: { ...value.custom, ...patch } });
  const editAudio = (patch: Pick<Partial<MainPrefs>, "muted" | "volume">) => setDraft((value) => value && { ...value, ...patch });
  const custom = draft?.custom;
  const previewFacts = selected && custom ? facts("fps" in selected ? selected : custom) : [];

  const liveFields = settings && {
    custom: settings.custom, volume: settings.volume, muted: settings.muted, disabled: save.isPending,
    editCustom: (patch: Partial<MainTuning>) => save.mutate({ ...settings, custom: { ...settings.custom, ...patch } }),
    editAudio: (patch: Partial<Pick<MainPrefs, "volume" | "muted">>) => save.mutate({ ...settings, ...patch }),
  };
  return <>
    <MainControlCard icon="gauge" title={t("mainSections.performance")} description={t("mainSections.performanceHint")}>
    {!profilesOnly && <>
    <div className="flex flex-wrap justify-between items-center gap-3">
      {settings && <div className="flex flex-wrap items-center gap-2 text-sm">
        <span>{t("mainLauncher.smartPriority")}</span>
        <Switch label={t("mainLauncher.smartPriority")} checked={settings.smartPriority} disabled={save.isPending}
          onChange={(smartPriority) => save.mutate({ ...settings, smartPriority }, { onError: () => toast(t("mainProfiles.saveError"), "error") })} />
      </div>}
    </div>
    <p className="text-sm text-fg-2">{t("mainProfiles.smartHint")}</p>
    </>}
    {!settings ? query.isError ? <Button size="md" className="self-start" onClick={() => void query.refetch()}>{t("common.tryAgain")}</Button> : <p role="status">{t("common.loading")}</p> : (
      <div className="perf-presets">
        {(profilesOnly ? profiles.slice(0, 3) : profiles).map((p) => <PerformanceCard key={p.id} title={t(p.title)} description={t(p.description)}
          facts={facts("fps" in p ? p : settings.custom)} active={settings.profile === p.id} disabled={save.isPending}
          onPick={() => { save.reset(); setDraft({ ...settings, profile: p.id }); }} />)}
      </div>
    )}

    </MainControlCard>
    {!profilesOnly && liveFields && <div className="grid items-start gap-3 lg:grid-cols-2">
      <MainControlCard icon="layoutTop" title={t("mainSections.display")} description={t("mainSections.displayHint")}>
        <MainTuningFields {...liveFields} part="display" />
        <details className="border-t border-line pt-2">
          <summary className="cursor-pointer text-sm text-fg-2">{t("mainSections.advancedDisplay")}</summary>
          <div className="pt-2"><MainTuningFields {...liveFields} part="size" /></div>
        </details>
      </MainControlCard>
      <MainControlCard icon="bell" title={t("mainSections.audio")} description={t("mainSections.audioHint")}>
        <MainTuningFields {...liveFields} part="audio" />
      </MainControlCard>
    </div>}
    <Dialog open={!!draft} title={selected ? t(selected.title) : t("mainProfiles.heading")} width={560}
      onClose={() => { if (!save.isPending) setDraft(null); }}>
      {draft && selected && <div className="flex flex-col gap-4">
        <p className="text-fg-2">{t(selected.description)}</p>
        {selected.id === "custom" && custom ? (
          <>
          <MainTuningFields part="graphics" custom={custom} volume={draft.volume} muted={draft.muted} disabled={save.isPending} editCustom={editCustom} editAudio={editAudio} />
          <details><summary className="cursor-pointer text-sm text-fg-2">{t("mainSections.advancedPerformance")}</summary>
            <div className="pt-2"><MainTuningFields part="cpu" custom={custom} volume={draft.volume} muted={draft.muted} disabled={save.isPending} editCustom={editCustom} editAudio={editAudio} /></div>
          </details>
          </>
        ) : <ul className="flex flex-wrap gap-2">
          {previewFacts.map((fact) => <li key={fact} className="tag">{fact}</li>)}
        </ul>}
        <p className="text-sm text-fg-2">{t("mainProfiles.applies")}</p>
        {save.isError && <p role="alert" className="alert">{t("mainProfiles.saveError")}</p>}
        <div className="flex justify-end gap-2">
          <Button size="md" variant="ghost" disabled={save.isPending} onClick={() => setDraft(null)}>{t("common.cancel")}</Button>
          <Button size="md" variant="primary" busy={save.isPending} disabled={save.isPending}
            onClick={() => save.mutate(draft, { onSuccess: () => setDraft(null) })}>{t("mainProfiles.apply")}</Button>
        </div>
      </div>}
    </Dialog>
  </>;
}
