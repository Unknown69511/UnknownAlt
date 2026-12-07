import { useEffect, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api, asError, type AccountSummary } from "../../api";
import { qk } from "../../data";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { friendly } from "../../ui/Toast";
import { accountName } from "./shared";

export function SignInAgain({ ids, accounts, onClose }: { ids: number[]; accounts: AccountSummary[]; onClose: () => void }) {
  const qc = useQueryClient();
  const [at, setAt] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [done, setDone] = useState(0);
  const running = useRef(false);
  const cancelled = useRef(false);
  const account = accounts.find((a) => a.id === ids[at]);
  useEffect(() => {
    cancelled.current = false;
    return () => {
      cancelled.current = true;
      if (running.current) void api.accountLoginCancel().catch(() => {});
    };
  }, []);
  async function run() {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    let progress = at;
    try {
      for (; progress < ids.length && !cancelled.current; progress++) {
        setAt(progress);
        await api.accountReauthenticate(ids[progress]);
        void qc.invalidateQueries({ queryKey: qk.accounts });
        if (!cancelled.current) setDone((n) => n + 1);
      }
      if (!cancelled.current) setAt(progress);
    } catch (e) {
      if (!cancelled.current) setError(friendly(asError(e)));
    } finally {
      running.current = false;
      if (!cancelled.current) setBusy(false);
    }
  }
  const close = () => {
    cancelled.current = true;
    onClose();
  };
  return <Dialog open onClose={close} title={t("accounts.detail.signInAgain")}>
    <div className="dlg-body flex flex-col gap-2">
      {at < ids.length ? <>
        <p>{t("reauth.step", { n: at + 1, total: ids.length, name: account ? accountName(account) : t("accounts.title") })}</p>
        <p className="text-fg-2">{t("reauth.hint")}</p>
      </> : <p role="status">{t("reauth.complete", { n: done })}</p>}
      {busy && <p role="status">{t("accounts.add.waiting")}</p>}
      {error && <p role="alert" className="alert">{error}</p>}
    </div>
    <div className="dlg-foot">
      <Button size="md" onClick={close}>{t(at === ids.length ? "common.done" : "common.cancel")}</Button>
      {error && <Button size="md" disabled={busy} onClick={() => { setAt((i) => i + 1); setError(undefined); }}>{t("reauth.skip")}</Button>}
      {at < ids.length && <Button size="md" variant="primary" icon="signin" disabled={busy} busy={busy} data-autofocus onClick={() => void run()}>{t("accounts.detail.signInAgain")}</Button>}
    </div>
  </Dialog>;
}
