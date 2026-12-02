import { useMonitors } from "../../data";
import type { MainTuning } from "../../bindings/MainTuning";
import type { MainPriority } from "../../bindings/MainPriority";
import type { MainWindowMode } from "../../bindings/MainWindowMode";
import { fmtNum, t, type Key } from "../../i18n";
import { NumberField, OffOrNumberField, Switch } from "../../ui/controls";
import { Field, Select } from "../../ui/Field";
import { RANGES } from "../../ui/ranges";

export const priorityLabel: Record<MainPriority, Key> = { native: "mainProfiles.native", high: "mainProfiles.high", normal: "mainProfiles.normal", belowNormal: "mainProfiles.belowNormal" };
const windowLabel: Record<MainWindowMode, Key> = { native: "mainProfiles.native", windowed: "mainProfiles.windowed", maximized: "mainProfiles.maximized", borderless: "mainProfiles.borderless" };

export function MainTuningFields({ custom, volume, muted, disabled, editCustom, editAudio, part = "all" }: {
  custom: MainTuning;
  volume: number;
  muted: boolean;
  disabled: boolean;
  part?: "all" | "graphics" | "cpu" | "display" | "size" | "audio";
  editCustom: (patch: Partial<MainTuning>) => void;
  editAudio: (patch: Partial<{ volume: number; muted: boolean }>) => void;
}) {
  const display = part === "all" || part === "display";
  const graphics = part === "all" || part === "graphics";
  const audio = part === "all" || part === "audio";
  const monitors = useMonitors(display).data ?? [];
  const choices = [
    { value: "", label: t("mainProfiles.currentMonitor") },
    ...monitors.map((m, i) => ({ value: m.id, label: t("mainProfiles.display", { n: i + 1, width: fmtNum(m.width), height: fmtNum(m.height) }) })),
  ];
  if (custom.monitor && !choices.some((m) => m.value === custom.monitor)) {
    choices.push({ value: custom.monitor, label: t("mainProfiles.unavailableMonitor") });
  }
  const canSize = custom.windowMode === "native" || custom.windowMode === "windowed";
  return (
    <fieldset className="grid min-w-0 gap-3 sm:grid-cols-2" disabled={disabled}>
      {graphics && <>
      <Field label={t("mainProfiles.graphics")}>
        {({ id }) => <Select id={id} value={String(custom.graphics)} onChange={(value) => editCustom({ graphics: Number(value) })}
          options={[{ value: "0", label: t("mainProfiles.native") }, ...Array.from({ length: 10 }, (_, i) => ({ value: String(i + 1), label: t("mainProfiles.graphicsLevel", { level: i + 1 }) }))]} />}
      </Field>
      <div className="flex flex-col gap-1.5">
        <span className="label">{t("accounts.detail.fpsCap")}</span>
        <OffOrNumberField label={t("accounts.detail.fpsCap")} value={custom.fps} range={RANGES.fpsCap} unit={t("accounts.detail.fpsUnit")} short="FPS" onCommit={(fps) => editCustom({ fps })} />
      </div>
      </>}
      {(part === "all" || part === "cpu") && <>
      <Field label={t("mainProfiles.cpuPriority")}>
        {({ id }) => <Select id={id} value={custom.priority} onChange={(priority) => editCustom({ priority })}
          options={(Object.keys(priorityLabel) as MainPriority[]).map((value) => ({ value, label: t(priorityLabel[value]) }))} />}
      </Field>
      <div className="flex flex-col gap-1.5">
        <span className="label">{t("launch.limits.cpu")}</span>
        <NumberField name={t("launch.limits.cpu")} value={custom.cpuCap} min={0} max={100} unit="%" short="%" onCommit={(cpuCap) => editCustom({ cpuCap })} />
      </div>
      </>}
      {audio && <div className="flex flex-col gap-1.5">
        <span className="label">{t("mainLauncher.volume")}</span>
        <div className="flex items-center gap-2">
          <NumberField name={t("mainLauncher.volume")} value={volume} min={0} max={100} unit="%" short="%" onCommit={(volume) => editAudio({ volume })} />
          <Switch label={t("mainLauncher.mute")} checked={muted} onChange={(muted) => editAudio({ muted })} />
        </div>
      </div>}
      {display && <>
      <Field label={t("mainProfiles.monitor")}>
        {({ id }) => <Select id={id} value={custom.monitor} options={choices} onChange={(monitor) => editCustom({ monitor })} />}
      </Field>
      <Field label={t("mainProfiles.windowMode")}>
        {({ id }) => <Select id={id} value={custom.windowMode} onChange={(windowMode) => editCustom({ windowMode })}
          options={(Object.keys(windowLabel) as MainWindowMode[]).map((value) => ({ value, label: t(windowLabel[value]) }))} />}
      </Field>
      </>}
      {(part === "all" || part === "size") && <>
      <div className="flex flex-col gap-1.5">
        <span className="label">{t("mainProfiles.customSize")}</span>
        <Switch label={t("mainProfiles.customSize")} checked={!!custom.width} disabled={!canSize}
          onChange={(on) => editCustom(on ? { width: 1280, height: 720 } : { width: 0, height: 0 })} />
      </div>
      {canSize && !!custom.width && <>
        <div className="flex flex-col gap-1.5">
          <span className="label">{t("mainProfiles.width")}</span>
          <NumberField name={t("mainProfiles.width")} value={custom.width} min={640} max={7680} unit="px" short="px" onCommit={(width) => editCustom({ width })} />
        </div>
        <div className="flex flex-col gap-1.5">
          <span className="label">{t("mainProfiles.height")}</span>
          <NumberField name={t("mainProfiles.height")} value={custom.height} min={360} max={4320} unit="px" short="px" onCommit={(height) => editCustom({ height })} />
        </div>
      </>}
      </>}
    </fieldset>
  );
}
