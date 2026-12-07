import { useId, useState } from "react";
import type { AccountSummary } from "../../api";
import { useUpdateAccount } from "../../data";
import { t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Input } from "../../ui/Field";
import { Icon } from "../../ui/Icon";
import { MenuItem } from "../../ui/Popover";
import { accountName, Avatar, MainBadge, streamerMode } from "./shared";

export function MainAccountMenuItem({ account }: { account: AccountSummary }) {
  const update = useUpdateAccount();
  return (
    <MenuItem icon="star" disabled={update.isPending} onSelect={() => update.mutate({ id: account.id, patch: { main: !account.main } })}>
      {t(account.main ? "accounts.main.remove" : "accounts.main.set")}
    </MenuItem>
  );
}

export function MainAccountSection({ accounts, onAdd, heading = "accounts.main.title" }: { accounts: AccountSummary[]; onAdd: () => void; heading?: Key }) {
  const title = useId();
  const update = useUpdateAccount();
  const [open, setOpen] = useState(false);
  const [filter, setFilter] = useState("");
  const main = accounts.find((a) => a.main);
  const needle = filter.trim().toLowerCase();
  const shown = accounts.filter((a) => !needle || `${accountName(a)} @${a.username}`.toLowerCase().includes(needle));

  const pick = () => {
    if (!accounts.length) return onAdd();
    setFilter("");
    setOpen(true);
  };

  return (
    <section aria-labelledby={title} className="panel flex flex-wrap items-center justify-between gap-3 p-3.5">
      <div className="flex flex-1 items-center gap-3 min-w-0">
        {main ? <Avatar account={main} size={36} /> : <Icon name="star" size={22} className="text-fg-2 flex-none" />}
        <div className="min-w-0">
          <h2 id={title} className="section-title text-sm">{t(heading)}</h2>
          {main ? (
            <div className="flex gap-2 items-center min-w-0">
              <span className="text-sm text-fg-2 truncate" title={streamerMode() ? undefined : `@${main.username}`}>{streamerMode() ? accountName(main) : accountName(main) === main.username ? `@${main.username}` : `${accountName(main)} · @${main.username}`}</span>
              <MainBadge />
            </div>
          ) : <p className="text-sm text-fg-2">{t("accounts.main.empty")}</p>}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <Button size="md" icon={accounts.length ? "accounts" : "plus"} disabled={update.isPending} onClick={pick}>
          {t(!accounts.length ? "accounts.add.title" : main ? "accounts.main.change" : "accounts.main.select")}
        </Button>
        {main && (
          <Button size="md" variant="ghost" disabled={update.isPending} onClick={() => update.mutate({ id: main.id, patch: { main: false } })}>
            {t("accounts.main.remove")}
          </Button>
        )}
      </div>
      <Dialog open={open} onClose={() => !update.isPending && setOpen(false)} title={t("accounts.main.select")}>
        <div className="flex flex-col gap-2.5">
          {accounts.length > 8 && <Input aria-label={t("accounts.main.search")} placeholder={t("accounts.main.search")} value={filter} onChange={(e) => setFilter(e.target.value)} />}
          <ul className="well scroll max-h-[320px] p-1.5">
            {shown.map((a) => (
              <li key={a.id}>
                <button
                  type="button"
                  className="menu-item w-full flex items-center gap-2 min-w-0"
                  disabled={update.isPending}
                  onClick={() => a.main ? setOpen(false) : update.mutate({ id: a.id, patch: { main: true } }, { onSuccess: () => setOpen(false) })}
                >
                  <Avatar account={a} size={28} />
                  <span className="flex-1 min-w-0 flex flex-col text-start">
                    <span className="truncate">{accountName(a)}</span>
                    <span data-private-account className="truncate text-xs text-fg-2">@{a.username}</span>
                  </span>
                  {a.main && <MainBadge />}
                </button>
              </li>
            ))}
          </ul>
          {!shown.length && <p className="text-sm text-fg-2">{t("accounts.noMatch")}</p>}
        </div>
      </Dialog>
    </section>
  );
}
