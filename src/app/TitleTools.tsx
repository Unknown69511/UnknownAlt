import type { VaultMode } from "../api";
import { t } from "../i18n";
import { IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { IconSwap } from "../ui/motion";
import { OwnedUpdateButton, type OwnedUpdateControl } from "../features/update/OwnedUpdate";

/** The title bar's own keys: refresh (as F5), the layout, the theme, and the vault (a lock key with a
 * master password, else the encryption's state). */
export function TitleTools({ dark, onRefresh, update, onToggleTheme, accountsOpen, onToggleAccounts, onLock, vaultMode }: {
  dark: boolean;
  onRefresh?: () => void;
  update?: OwnedUpdateControl;
  onToggleTheme?: () => void;
  accountsOpen?: boolean;
  onToggleAccounts?: () => void;
  onLock?: () => void;
  vaultMode?: VaultMode;
}) {
  return (
    <div className="title-tools">
      {onRefresh && <IconButton icon="refresh" label={t("ui.refresh")} shortcut="F5" onClick={onRefresh} />}
      {update && <OwnedUpdateButton update={update} />}
      {onToggleAccounts && (
        <IconButton icon={accountsOpen ? "chevronsLeft" : "chevronsRight"} label={t(accountsOpen ? "ui.hideAccountSidebar" : "ui.showAccountSidebar")}
          aria-expanded={accountsOpen} aria-controls="account-sidebar" onClick={onToggleAccounts} />
      )}
      {onToggleTheme && (
        <button type="button" className="wc" aria-label={dark ? t("ui.lightTheme") : t("ui.darkTheme")} data-tip={dark ? t("ui.lightTheme") : t("ui.darkTheme")} onClick={onToggleTheme}>
          <IconSwap name={dark ? "sun" : "moon"} />
        </button>
      )}
      {onLock ? (
        <IconButton icon="lock" label={t("ui.lockVault")} shortcut="Ctrl+L" onClick={onLock} />
      ) : (
        vaultMode === "dpapi" && (
          <span className="vault-glyph" role="img" aria-label={t("app.vaultUnlockedDpapi")} data-tip={t("app.encrypted")}>
            <Icon name="shield" />
          </span>
        )
      )}
    </div>
  );
}
