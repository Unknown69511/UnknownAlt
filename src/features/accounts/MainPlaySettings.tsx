import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import type { MainPrefs } from "../../bindings/MainPrefs";
import { t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/controls";
import { Dialog } from "../../ui/Dialog";
import { Field, Select } from "../../ui/Field";
import { toastError } from "../../ui/Toast";
import { tuningOf } from "./MainPerformance";
import type { IconName } from "../../ui/Icon";
import type { ReactNode } from "react";
import { MainControlCard } from "./MainControlCard";
import { MainTuningFields } from "./MainTuningFields";
import type { MainGameProfile, MainPlayOptions, MainPlayState, OverlayCorner } from "./mainPlayTypes";

export type GameProfileTarget = Pick<MainGameProfile, "name" | "universeId" | "rootPlaceId">;
const corners: Record<OverlayCorner, Key> = {
  topLeft: "mainPlay.topLeft", topRight: "mainPlay.topRight",
  bottomLeft: "mainPlay.bottomLeft", bottomRight: "mainPlay.bottomRight",
};

export function MainPlaySettings({ accountId, playing, activeGame, selected, onSelect }: {
  accountId: number;
  playing: boolean;
  activeGame: GameProfileTarget | undefined;
  selected: GameProfileTarget | null;
  onSelect: (game: GameProfileTarget | null) => void;
}) {
  const client = useQueryClient();
  const queryKey = ["mainPlay", accountId];
  const state = useQuery({ queryKey, queryFn: () => api.mainPlayGet(accountId), staleTime: Infinity });
  const defaults = useQuery({ queryKey: ["mainClientPrefs", accountId], queryFn: () => api.mainPrefs(accountId), enabled: !!selected, staleTime: Infinity });
  const options = useMutation({
    mutationFn: (value: MainPlayOptions) => api.mainPlayOptions(accountId, value),
    onSuccess: (_, value) => client.setQueryData<MainPlayState>(queryKey, (prior) => prior && [value, prior[1]]),
    onError: toastError,
  });
  const saveProfile = useMutation({
    mutationFn: ({ id, profile }: { id: number; profile: MainGameProfile | null }) => api.mainGameSave(accountId, id, profile),
    onSuccess: (_, { id, profile }) => {
      client.setQueryData<MainPlayState>(queryKey, (prior) => {
        if (!prior) return prior;
        const next = prior[1].filter((p) => p.universeId !== id);
        if (profile) next.push(profile);
        return [prior[0], next];
      });
      onSelect(null);
    },
    onError: toastError,
  });
  const prefs = state.data?.[0];
  const games = state.data?.[1] ?? [];
  const saved = selected && games.find((p) => p.universeId === selected.universeId);
  const change = (patch: Partial<MainPlayOptions>) => { if (prefs) options.mutate({ ...prefs, ...patch }); };
  return <>
    {prefs ? <div className="grid gap-3 lg:grid-cols-3">
      <Option icon="bolt" label={t("mainPlay.gaming")} text={t("mainPlay.gamingHint")} checked={prefs.gaming} disabled={options.isPending} onChange={(gaming) => change({ gaming })}>
        {playing && prefs.gaming && <span className="tag self-start">{t("mainPlay.active")}</span>}
      </Option>
      <Option icon="shield" label={t("mainPlay.protection")} text={t("mainPlay.protectionHint")} checked={prefs.protection} disabled={options.isPending} onChange={(protection) => change({ protection })} />
      <Option icon="monitor" label={t("mainPlay.overlay")} text={t("mainPlay.overlayHint")} checked={prefs.overlay} disabled={options.isPending} onChange={(overlay) => change({ overlay })}>
        {prefs.overlay && <Field className="pt-2" label={t("mainPlay.corner")}>
          {({ id }) => <Select id={id} disabled={options.isPending} value={prefs.corner}
            options={(Object.keys(corners) as OverlayCorner[]).map((value) => ({ value, label: t(corners[value]) }))}
            onChange={(corner) => change({ corner })} />}
        </Field>}
      </Option>
    </div> : state.isError ? <Button size="md" className="self-start" onClick={() => void state.refetch()}>{t("common.tryAgain")}</Button> : <p role="status">{t("common.loading")}</p>}
    <MainControlCard icon="grid" title={t("mainPlay.gameProfiles")}
      action={activeGame && <Button size="sm" onClick={() => onSelect(activeGame)}>{t("mainPlay.editCurrent")}</Button>}>
      {games.length === 0 && <p className="text-sm text-fg-2">{t("mainPlay.gameProfilesHint")}</p>}
      {games.length > 0 && <ul className="flex flex-wrap gap-2">
        {games.map((game) => <li className="min-w-0 max-w-full" key={game.universeId}>
          <Button className="max-w-full" size="sm" onClick={() => onSelect(game)}><span className="truncate">{game.name}</span></Button>
        </li>)}
      </ul>}
    </MainControlCard>
    <Dialog open={!!selected} title={selected ? t("mainPlay.profileFor", { name: selected.name }) : t("mainPlay.gameProfiles")} width={600}
      onClose={() => { if (!saveProfile.isPending) onSelect(null); }}>
      {selected && state.isSuccess && (saved || defaults.data) ? <GameEditor key={selected.universeId}
        target={selected} saved={saved || null} defaults={defaults.data} busy={saveProfile.isPending}
        onCancel={() => onSelect(null)} onSave={(profile) => saveProfile.mutate({ id: selected.universeId, profile })} />
        : selected && (state.isError || defaults.isError) ? <p role="alert" className="alert">{t("mainPlay.profileError")}</p>
        : <p role="status">{t("common.loading")}</p>}
    </Dialog>
  </>;
}

function Option({ icon, label, text, checked, disabled, onChange, children }: {
  icon: IconName; label: string; text: string; checked: boolean; disabled: boolean;
  onChange: (value: boolean) => void; children?: ReactNode;
}) {
  return <MainControlCard icon={icon} title={label} description={text}
    action={<Switch label={label} checked={checked} disabled={disabled} onChange={onChange} />}>
    {children}
  </MainControlCard>;
}

function GameEditor({ target, saved, defaults, busy, onCancel, onSave }: {
  target: GameProfileTarget; saved: MainGameProfile | null; defaults?: MainPrefs; busy: boolean;
  onCancel: () => void; onSave: (value: MainGameProfile | null) => void;
}) {
  const [draft, setDraft] = useState<MainGameProfile>(() => saved ?? {
    universeId: target.universeId, rootPlaceId: target.rootPlaceId, name: target.name,
    tuning: tuningOf(defaults!), volume: defaults!.volume, muted: defaults!.muted,
  });
  return <div className="flex flex-col gap-4">
    <p className="text-sm text-fg-2">{t("mainPlay.profileNextLaunch")}</p>
    <MainTuningFields custom={draft.tuning} volume={draft.volume} muted={draft.muted} disabled={busy}
      editCustom={(patch) => setDraft((prior) => ({ ...prior, tuning: { ...prior.tuning, ...patch } }))}
      editAudio={(patch) => setDraft((prior) => ({ ...prior, ...patch }))} />
    <div className="flex flex-wrap justify-end gap-2">
      {saved && <Button size="md" className="me-auto" disabled={busy} onClick={() => onSave(null)}>{t("mainPlay.useDefaults")}</Button>}
      <Button size="md" variant="ghost" disabled={busy} onClick={onCancel}>{t("common.cancel")}</Button>
      <Button size="md" variant="primary" busy={busy} disabled={busy} onClick={() => onSave(draft)}>{t("mainPlay.saveProfile")}</Button>
    </div>
  </div>;
}
