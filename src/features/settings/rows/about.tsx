import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../../../api";
import { Dialog } from "../../../ui/Dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { DISCORD_INVITE } from "../../../app/links";
import { fmtDate, fmtNum, t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { replayOnboarding } from "../../onboarding/qa";
import { toast, toastError } from "../../../ui/Toast";
import { SettingRow } from "../kit/SettingRow";
export function VersionRow() {

 return <SettingRow id="version" name={`UnknownALT ${import.meta.env.APP_VERSION}`} title={<span className="set-label">UnknownALT <span className="mono">{import.meta.env.APP_VERSION}</span></span>} detail="MIT licensed · inspectsoftware">
 <Button size="md" iconEnd="external" onClick={() => openUrl("https://github.com/Unknown69511/UnknownAlt/releases").catch(toastError)}>{t("settings.openReleases")}</Button></SettingRow>;
}
export function VerifyCopyRow() {
  const [busy, setBusy] = useState(false);
  const verify = async () => {
    setBusy(true);
    try {
      const match = await api.verifyThisCopy();
      toast(t(match ? "privacy.copyVerified" : "privacy.copyMismatch"), match ? "ok" : "error");
    } catch (e) { toastError(e); }
    finally { setBusy(false); }
  };
  return <SettingRow id="verifyCopy">
    <Button size="md" icon="shield" disabled={busy} busy={busy} onClick={() => void verify()}>{t("privacy.verifyCopy")}</Button>
  </SettingRow>;
}

export function ConnectionsRow() {
  const [open, setOpen] = useState(false);
  const query = useQuery({ queryKey: ["externalHosts"], queryFn: api.externalHosts, enabled: open });
  return <SettingRow id="externalHosts">
    <Button size="md" icon="globe" onClick={() => setOpen(true)}>{t("privacy.connections")}</Button>
    {open && <Dialog open title={t("privacy.connections")} onClose={() => setOpen(false)} width={540}>
      <div className="dlg-body flex flex-col gap-3">
        <p className="text-sm text-fg-2">{t("privacy.connectionsHint")}</p>
        {query.isError ? <p role="alert">{t("activity.failed")}</p> : query.isPending ? <p>{t("common.loading")}</p> :
          <ul>{query.data.map((row) => <li key={row.host} className="flex flex-wrap gap-2 border-b border-line py-2">
            <strong>{row.host}</strong><span className="text-fg-2">{fmtNum(row.requests)}</span>
            <time className="ms-auto text-xs text-fg-2">{fmtDate(row.lastAt)}</time>
          </li>)}</ul>}
        {!query.data?.length && !query.isPending && !query.isError && <p>{t("activity.empty")}</p>}
        <Button size="md" icon="refresh" busy={query.isFetching} className="self-start" onClick={() => void query.refetch()}>{t("ui.refresh")}</Button>
      </div>
    </Dialog>}
  </SettingRow>;
}

export function ReplayTourRow() { return <SettingRow id="replayTour"><Button size="md" onClick={replayOnboarding}>{t("onboarding.replayButton")}</Button></SettingRow>; }
export function SupportRow() { return <SettingRow id="support" title={<span className="set-label">{t("app.joinDiscord")}</span>}><Button size="md" iconEnd="external" onClick={() => openUrl(DISCORD_INVITE).catch(toastError)}>{t("app.joinDiscord")}</Button></SettingRow>; }

