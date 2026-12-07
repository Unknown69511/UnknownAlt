import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../../api";
import { useAccounts } from "../../data";
import { fmtDate, t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/Field";
import { accountName } from "../accounts/shared";
import { exportCsv } from "./exportCsv";

const labels: Record<string, Key> = {
  joined: "activity.joined", disconnected: "activity.disconnected", crashed: "activity.crashed",
  hung: "activity.hung", memoryRestart: "activity.memoryRestart", timedRestart: "activity.timedRestart",
  reauthenticated: "activity.reauthenticated", unlockFailed: "activity.unlockFailed", cookieRevealed: "activity.cookieRevealed",
  cookieCopied: "activity.cookieCopied", backupSaved: "activity.backupSaved", vaultChanged: "activity.vaultChanged",
};
const vaultKinds = ["unlockFailed", "cookieRevealed", "cookieCopied", "backupSaved", "vaultChanged"];

export function ActivityList({ vaultOnly = false }: { vaultOnly?: boolean }) {
  const query = useQuery({ queryKey: ["activity"], queryFn: api.activityList, staleTime: 5_000 });
  const accounts = useAccounts().data ?? [];
  const [account, setAccount] = useState("");
  const [kind, setKind] = useState("");
  const [limit, setLimit] = useState(50);
  const names = new Map(accounts.map((a) => [a.id, accountName(a)]));
  const all = (query.data ?? []).filter((row) => !vaultOnly || vaultKinds.includes(row.kind));
  const kinds = [...new Set(all.map((row) => row.kind))];
  const rows = all.filter((row) => (!account || String(row.accountId) === account) && (!kind || row.kind === kind));
  return <div className="flex flex-col gap-3 min-w-0">
    <p className="text-fg-2">{t("activity.hint")}</p>
    <div className="flex flex-wrap gap-2">
      <Select aria-label={t("monitor.account")} value={account} onChange={(value) => { setAccount(value); setLimit(50); }}
        options={[{ value: "", label: t("common.allAccounts") }, ...accounts.map((a) => ({ value: String(a.id), label: accountName(a) }))]} />
      <Select aria-label={t("crashes.kind")} value={kind} onChange={(value) => { setKind(value); setLimit(50); }}
        options={[{ value: "", label: t("crashes.allKinds") }, ...kinds.map((value) => ({ value, label: t(labels[value] ?? "activity.record") }))]} />
      <Button size="md" icon="refresh" busy={query.isFetching} onClick={() => void query.refetch()}>{t("ui.refresh")}</Button>
      {!vaultOnly && <Button size="md" icon="download" disabled={!rows.length} onClick={() =>
        void exportCsv("UnknownALT-activity", (path) => api.activityExport(path, account ? Number(account) : null, kind || null))}>{t("common.exportCsv")}</Button>}
    </div>
    {query.isError ? <p role="alert" className="text-attention">{t("activity.failed")}</p>
       : query.isPending ? <p role="status">{t("common.loading")}</p>
       : !rows.length ? <p className="text-fg-2">{t("activity.empty")}</p>
       : <ul className="grid gap-1">
         {rows.slice(0, limit).map((row) => <li key={row.id} className="panel px-3 py-2 flex flex-wrap items-baseline gap-x-3 gap-y-1">
           <strong>{t(labels[row.kind] ?? "activity.record")}</strong>
           {row.accountId && names.get(row.accountId) && <span className="text-fg-2">{names.get(row.accountId)}</span>}
           {row.placeId && <span className="text-fg-2">{t("dashboard.place", { id: row.placeId })}</span>}
           <time className="text-xs text-fg-2 ms-auto" dateTime={new Date(row.at).toISOString()}>{fmtDate(row.at)}</time>
         </li>)}
       </ul>}
    {rows.length > limit && <Button size="md" className="self-start" onClick={() => setLimit((n) => n + 50)}>{t("activity.more")}</Button>}
  </div>;
}
