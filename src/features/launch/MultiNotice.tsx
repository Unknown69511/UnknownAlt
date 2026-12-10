import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api, type MultiInstanceStatus } from "../../api";
import { qk, useMultiStatus } from "../../data";
import { t } from "../../i18n";
import { ConfirmDialog } from "../../ui/Dialog";
import { readStored, writeStored } from "../../ui/stored";
import { toastError } from "../../ui/Toast";

const NOTICE_KEY = "UnknownAlt.multiInstanceNotice";

/** Turns multi-instance on or off. The first time it is turned on, Roblox's stance on several
 * clients is shown first; render `dialog` next to the switch. */
/** `onError`: where a failed switch is told (a toast unless the caller shows it at its row). */
export function useMultiToggle(onStatus?: (s: MultiInstanceStatus) => void, onError: (e: unknown) => void = toastError) {
  const qc = useQueryClient();
  const [asking, setAsking] = useState(false);
  const set = (enabled: boolean) =>
    api.multiInstanceSet(enabled).then((s) => {
      qc.setQueryData(qk.multi, s);
      qc.invalidateQueries({ queryKey: qk.settings });
      onStatus?.(s);
    }, onError);
  const toggle = (enabled: boolean) => (enabled && readStored(NOTICE_KEY) !== "1" ? setAsking(true) : void set(enabled));
  const dialog = (
    <ConfirmDialog
      open={asking}
      onClose={() => setAsking(false)}
      onConfirm={() => {
        writeStored(NOTICE_KEY, "1");
        setAsking(false);
        void set(true);
      }}
      title={t("launch.multi.turnOnTitle")}
      text={t("launch.multi.turnOnText")}
      confirmLabel={t("launch.multi.turnOn")}
      safe
    />
  );
  return { toggle, dialog };
}

/** Explains a desktop conflict without offering to close someone else's game. */
export function MultiNotice({ wanted, replaces, className = "" }: { wanted: boolean; replaces?: boolean; className?: string }) {
  const { data: status, isFetching, refetch } = useMultiStatus();
  const { toggle, dialog } = useMultiToggle();
  if (!status) return null;
  const external = status.blockedBy.length > 0;
  const blocked = external || ((wanted || replaces) && !status.active);
  if (!blocked) return null;
  return <>
    <div className={`enter notice ${className}`} data-tone="attention">
      <p role="status" className="flex-[1_1_320px] min-w-0">
        {status.message ?? t("launch.multi.needText")}
      </p>
      {external || status.enabled ? (
        <button className="btn btn-sm" disabled={isFetching} onClick={() => void refetch({ throwOnError: true }).catch(toastError)}>
          {t("common.tryAgain")}
        </button>
      ) : (
        <button className="btn btn-sm" onClick={() => toggle(true)}>{t("launch.multi.turnOn")}</button>
      )}
    </div>
    {dialog}
  </>;
}
