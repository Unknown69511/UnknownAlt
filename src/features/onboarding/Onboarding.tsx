import { useLayoutEffect, useRef, useState } from "react";
import type { AccountSummary, Settings } from "../../api";
import { useSetSettings, useVault } from "../../data";
import { LANGUAGES, t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Segmented } from "../../ui/controls";
import { Dialog } from "../../ui/Dialog";
import { Select } from "../../ui/Field";
import { Icon, type IconName } from "../../ui/Icon";
import { MainAccountSection } from "../accounts/MainAccountSection";
import { MainPerformance } from "../accounts/MainPerformance";
import { PRESETS, isApplied, type Preset } from "../performance/presets";
import { ReviewDialog } from "../performance/ReviewDialog";
import { storedFps } from "../dashboard/previewFps";
import { ACCENTS } from "../settings/rows/appearance";
import { VaultFlowDialog } from "../vault/VaultFlowDialog";
import "./onboarding.css";

const STEPS: readonly { icon: IconName; title: Key }[] = [
  { icon: "accounts", title: "accounts.add.title" },
  { icon: "star", title: "accounts.main.title" },
  { icon: "gauge", title: "performance.presets" },
  { icon: "play", title: "onboarding.launch.title" },
];

export type TutorialDestination = "mainAccount" | "launch";

export function Onboarding({ settings, accounts, onAdd, onFinish }: {
  settings: Settings;
  accounts: AccountSummary[];
  onAdd: () => void;
  onFinish: (view?: TutorialDestination) => void;
}) {
  const [at, setAt] = useState(0);
  const step = STEPS[at];
  const last = at === STEPS.length - 1;
  const heading = useRef<HTMLHeadingElement>(null);
  const main = accounts.find((account) => account.main);
  const canPlayMain = main?.status === "valid";
  const canPlayAlts = accounts.some((account) => !account.main && account.status === "valid");
  const completion = useSetSettings({ quiet: true });

  useLayoutEffect(() => {
    heading.current?.focus();
  }, [at]);

  const finish = (destination?: TutorialDestination) => {
    if (completion.isPending) return;
    if (settings.onboarded) onFinish(destination);
    else completion.mutate({ onboarded: true }, { onSuccess: () => onFinish(destination) });
  };

  return (
    <Dialog open onClose={() => finish()} title={t("onboarding.title")} width={556}
      className="onb-dialog">
      <ol className="onb-progress" aria-label={t("onboarding.stepOf", { n: at + 1, total: STEPS.length })}>
        {STEPS.map(({ icon, title }, i) => (
          <li key={title}>
            <button type="button" className="onb-stop" aria-current={i === at ? "step" : undefined}
              data-completed={i < at || undefined} disabled={i > at || completion.isPending}
              onClick={() => setAt(i)}>
              <Icon name={i < at ? "check" : icon} />
              <span>{t(title)}</span>
            </button>
          </li>
        ))}
      </ol>
      <div className="dlg-body onb-body" key={at}>
        <div className="onb-header">
          <span className="onb-icon"><Icon name={step.icon} size={22} /></span>
          <h3 tabIndex={-1} ref={heading} data-autofocus>{t(step.title)}</h3>
        </div>
        {at === 0 && (
          <>
            <p>{accounts.length ? t("onboarding.account.have", { count: accounts.length }) : t("onboarding.account.text")}</p>
            <Button size="md" variant={accounts.length ? "secondary" : "primary"} icon="plus" className="self-start" onClick={onAdd}>
              {t("onboarding.account.signIn")}
            </Button>
            <SetupOptions settings={settings} />
          </>
        )}
        {at === 1 && (
          <>
            <p>{t("onboarding.main.text")}</p>
            <MainAccountSection accounts={accounts} onAdd={onAdd} />
          </>
        )}
        {at === 2 && <Profiles settings={settings} main={main} />}
        {last && (
          <>
            <p>{t("onboarding.launch.text")}</p>
            <ol className="onb-launch-list">
              <li><Icon name="link" />{t("onboarding.launch.link")}</li>
              <li><Icon name="accounts" />{t("onboarding.launch.accounts")}</li>
              <li><Icon name="play" />{t("onboarding.launch.play")}</li>
            </ol>
            <div className="onb-actions">
              {canPlayMain && <Button size="md" variant="primary" icon="star" disabled={completion.isPending} onClick={() => finish("mainAccount")}>
                {t("onboarding.launch.main")}
              </Button>}
              {canPlayAlts && <Button size="md" variant={canPlayMain ? "secondary" : "primary"} icon="play" disabled={completion.isPending} onClick={() => finish("launch")}>
                {t("onboarding.launch.alts")}
              </Button>}
              {!canPlayMain && !canPlayAlts && <Button size="md" icon="plus" onClick={onAdd}>{t("onboarding.account.signIn")}</Button>}
            </div>
          </>
        )}
      </div>
      {completion.isError && <p role="alert" className="dlg-body alert">{t("onboarding.saveError")}</p>}
      <div className="dlg-foot onb-foot">
        {!last && <Button size="md" variant="ghost" className="me-auto" disabled={completion.isPending} onClick={() => finish()}>{t("onboarding.skip")}</Button>}
        {at > 0 && <Button size="md" variant="ghost" disabled={completion.isPending} onClick={() => setAt(at - 1)}>{t("onboarding.back")}</Button>}
        <Button size="md" variant={last && (canPlayMain || canPlayAlts) ? "secondary" : "primary"} disabled={completion.isPending} busy={completion.isPending}
          onClick={() => last ? finish() : setAt(at + 1)}>
          {t(last ? "common.done" : "onboarding.next")}
        </Button>
      </div>
    </Dialog>
  );
}

function SetupOptions({ settings }: { settings: Settings }) {
  const [expanded, setExpanded] = useState(false);
  const set = useSetSettings();
  const theme = settings.theme === "custom" ? "system" : settings.theme;

  return (
    <details className="onb-options" onToggle={(e) => setExpanded(e.currentTarget.open)}>
      <summary><Icon name="settings" />{t("onboarding.preferences")}</summary>
      {expanded && <div className="onb-fields">
        <label className="onb-field">
          <span>{t("settings.language")}</span>
          <Select aria-label={t("settings.language")} value={settings.language} onChange={(language) => set.mutate({ language })}
            options={[{ value: "", label: t("settings.languageWindows") }, ...LANGUAGES.map(([value, text]) => ({ value, label: text, lang: value }))]} />
        </label>
        <div className="onb-field">
          <span>{t("settings.theme")}</span>
          <Segmented label={t("settings.theme")} value={theme} onChange={(theme) => set.mutate({ theme })}
            options={[
              { value: "system" as const, label: t("settings.themeSystem") },
              { value: "dark" as const, label: t("settings.themeDark") },
              { value: "light" as const, label: t("settings.themeLight") },
            ]} />
        </div>
        <div className="onb-field">
          <span>{t("settings.accentColour")}</span>
          <div role="group" aria-label={t("settings.accentColour")} className="set-swatches">
            <button type="button" className="swatch set-mono" aria-pressed={!settings.accent} aria-label={t("settings.accent.mono")}
              data-tip={t("settings.accent.mono")} onClick={() => set.mutate({ accent: "" })}>
              <span aria-hidden="true" className="set-mono-half" />
            </button>
            {ACCENTS.map(([accent, name]) => (
              <button key={accent} type="button" className="swatch" style={{ background: accent }} aria-pressed={settings.accent === accent}
                aria-label={t(name)} data-tip={t(name)} onClick={() => set.mutate({ accent })} />
            ))}
          </div>
        </div>
        <VaultOption />
      </div>}
    </details>
  );
}

function VaultOption() {
  const mode = useVault().data?.mode;
  const [open, setOpen] = useState(false);
  return (
    <div className="onb-field">
      <span>{t("onboarding.safe.title")}</span>
      <p>{t(mode === "master" ? "onboarding.safe.change" : "onboarding.safe.text")}</p>
      {mode === "dpapi" && <Button size="md" icon="lock" className="self-start" onClick={() => setOpen(true)}>{t("onboarding.safe.master")}</Button>}
      <VaultFlowDialog flow={open ? "setMaster" : null} onClose={() => setOpen(false)} />
    </div>
  );
}

function Profiles({ settings, main }: { settings: Settings; main?: AccountSummary }) {
  const [preset, setPreset] = useState<Preset | null>(null);
  const [mainOpen, setMainOpen] = useState(false);
  return (
    <>
      <p>{t("onboarding.profiles.text")}</p>
      <div className="onb-presets">
        {PRESETS.map((p) => {
          const applied = isApplied(p.profile, settings) && p.profile.previewFps === storedFps();
          return <button type="button" className="onb-preset" key={p.id} aria-pressed={applied} onClick={() => setPreset(p)}>
            <span><Icon name={applied ? "check" : "gauge"} />{t(p.label)}</span>
            <small>{t(p.tag)}</small>
          </button>;
        })}
      </div>
      {main && (
        <details className="onb-options" onToggle={(e) => setMainOpen(e.currentTarget.open)}>
          <summary><Icon name="star" />{t("mainProfiles.heading")}</summary>
          {mainOpen && <MainPerformance key={main.id} accountId={main.id} profilesOnly />}
        </details>
      )}
      <ReviewDialog profile={preset?.profile ?? null} settings={settings} onClose={() => setPreset(null)} />
    </>
  );
}
