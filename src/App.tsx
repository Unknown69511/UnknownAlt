import { lazy, Suspense, useEffect, useId, useRef, useState } from "react";
import { QueryClientProvider, useQueryClient } from "@tanstack/react-query";
import { api, events, type VaultStatus } from "./api";
import { qk, queryClient, useSetSettings, useSettings, useVault } from "./data";
import { AppMenu } from "./app/AppMenu";
import { TitleTools } from "./app/TitleTools";
import { useFocused, useTheme } from "./app/theme";
import { Snow } from "./features/season/Snow";
import { useSeasonal } from "./features/season/season";
import { playAllAgain } from "./features/dashboard/Ended";
import { syncPreviewPreference } from "./features/dashboard/previewFps";
import { PublicNetworkBanner } from "./features/settings/PublicNetworkBanner";
import { resetLaunches } from "./features/launch/launchQueue";
import { Splash } from "./features/splash/Splash";
import { WhileAway } from "./features/crashes/WhileAway";
import { afterStartup } from "./features/notifications/startup";
import { RecoveryCodeHost } from "./features/vault/recoveryCode";
import { UnlockScreen, type LockReason } from "./features/vault/UnlockScreen";
import { applyNumberFormat, t, useLang } from "./i18n";
import { Announcer } from "./ui/a11y";
import { MotionRoot } from "./ui/motion";
import { Dialog } from "./ui/Dialog";
import { TitleBar } from "./ui/TitleBar";
import { LoadFailed, toast, toastError, Toaster } from "./ui/Toast";
import { TooltipHost } from "./ui/Tooltip";
import { useOwnedUpdate } from "./features/update/OwnedUpdate";
import { ClientManagementBar } from "./features/management/Management";
import { accountSidebarOpen } from "./app/navigation";

// The start shows the splash or the unlock screen first: the shell (every view) loads alongside,
// asked for now rather than at unlock.
const shellChunk = import("./app/Shell");
const Shell = lazy(() => shellChunk.then((m) => ({ default: m.Shell })));

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <MotionRoot>
        <Root />
        <Toaster />
        <TooltipHost />
        <Announcer />
      </MotionRoot>
    </QueryClientProvider>
  );
}

function Root() {
  const qc = useQueryClient();
  useEffect(syncPreviewPreference, []);
  const vault = useVault();
  const settings = useSettings();
  const setSettings = useSetSettings();
  const update = useOwnedUpdate();
  const focused = useFocused();
  const [visible, setVisible] = useState(() => !document.hidden);
  useEffect(() => {
    const sync = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", sync);
    return () => document.removeEventListener("visibilitychange", sync);
  }, []);
  const moving = focused && visible;
  const dark = useTheme(settings.data, moving);
  const seasonal = useSeasonal(settings.data?.seasonalTouches ?? "auto");
  const [lockReason, setLockReason] = useState<LockReason>("start");
  const [islandSlot, setIslandSlot] = useState<HTMLDivElement | null>(null);
  const [bootViewMounted, setBootViewMounted] = useState(false);
  const [confirmation, setConfirmation] = useState<"quit" | "lock" | null>(null);
  const manualLockAt = useRef(0);
  const updateHealthReady = useRef(false);
  const v = vault.data;
  const s = settings.data;
  // Before any child renders, so the whole tree uses the chosen language.
  useLang(s?.language);
  document.documentElement.toggleAttribute("data-streamer", s?.streamerMode === true);
  if (s?.numberFormat) applyNumberFormat(s.numberFormat);
  const unlocked = !!v && !v.locked;

  useEffect(() => {
    if (updateHealthReady.current || !bootViewMounted || vault.error || settings.error || !v || !s) return;
    let stopped = false;
    // Validate that the shell code loaded as well as the vault/settings before accepting an update.
    void shellChunk.then(() => {
      if (stopped || updateHealthReady.current) return;
      updateHealthReady.current = true;
      return api.updateHealthReady().then((result) => {
        // Boot reads rejected by the trial-update barrier must recover after native commit.
        // These queries otherwise remain failed because their usual policy disables retries.
        void qc.invalidateQueries({ predicate: (q) => q.state.status === "error" });
        if (result) afterStartup(`update-health:${result.status}`, () => toast(result.message, result.status === "success" ? "ok" : "error"));
      });
    }).catch((e) => {
      if (!stopped) {
        console.error("Update startup health acknowledgement failed", e);
        toastError(e);
      }
    });
    return () => { stopped = true; };
  }, [bootViewMounted, v, s, vault.error, settings.error, qc]);

  const markLocked = () => {
    setConfirmation((current) => current === "lock" ? null : current);
    qc.setQueryData<VaultStatus>(qk.vault, (old) => old && { ...old, locked: true });
    for (const queryKey of [qk.accounts, qk.presence, ["info"], qk.favourites, qk.join, qk.privateServers, qk.discord, ["robux"], ["robuxTotals"], qk.values, ["playerValue"], ["activity"]]) qc.removeQueries({ queryKey });
    // A launch kept on show from here (its target can hold a private server's code) goes too. The
    // backend's batch (qk.bulk) stays: "unlock, then launch the ones cancelled" shows after unlock.
    resetLaunches();
  };

  // Everything on screen asks again; the webview itself is never reloaded. Not the background
  // image: only Appearance changes it (and refreshes it), and a reread is up to 8 MB.
  const refresh = () => void qc.invalidateQueries({ predicate: (q) => q.queryKey[0] !== qk.background[0] }, { cancelRefetch: false });

  const lock = () => {
    manualLockAt.current = Date.now();
    setLockReason("manual");
    api.vaultLock().then(markLocked, toastError);
  };

  useEffect(() => {
    const subs = [
      events.onAccountsChanged(() => {
        // A restore fires it too.
        for (const queryKey of [qk.accounts, qk.groups, qk.vault]) qc.invalidateQueries({ queryKey });
      }),
      events.onInstancesChanged(() => {
        for (const queryKey of [qk.instances, qk.multi, qk.crashes, ["serverHistory"]]) qc.invalidateQueries({ queryKey });
      }),
      events.onBulkProgress((p) => {
        void qc.cancelQueries({ queryKey: qk.bulk }, { revert: false, silent: true });
        qc.setQueryData(qk.bulk, p);
      }),
      events.onRobloxClient((c) => qc.setQueryData(qk.client, c)),
      events.onNetwork((n) => qc.setQueryData(qk.network, n)),
      events.onAppUpdate((u) => qc.setQueryData(qk.appUpdate, u)),
      events.onSettingsChanged(() => {
        void qc.invalidateQueries({ queryKey: qk.settings });
      }),
      events.onPlayAgain(() => playAllAgain(qc)),
      events.onCloseAsk(() => setConfirmation("quit")),
      // Errors stay until dismissed: the window may have been hidden in the tray.
      events.onNotice((n) => afterStartup(`native:${n.error}:${n.message}`,
        () => toast(n.message, n.error ? "error" : "ok", n.error, n.error ? "error" : "notification"))),
      events.onVaultLocked(() => {
        // A manual lock waits up to ~5 s for session windows to close first.
        if (Date.now() - manualLockAt.current > 8000) setLockReason("idle");
        markLocked();
        qc.invalidateQueries({ queryKey: qk.vault });
      }),
    ];
    return () => subs.forEach((p) => p.then((un) => un()));
  }, [qc]);

  useActivity(unlocked);

  // Keyboard use: when what had focus went away (a menu item, a button that disabled itself),
  // focus goes to the page, not to nowhere, where the next Tab starts over.
  useEffect(() => {
    let keys = false;
    const key = () => void (keys = true);
    const pointer = () => void (keys = false);
    const lost = () =>
      requestAnimationFrame(() => {
        if (!keys || document.activeElement !== document.body) return;
        const to = document.querySelector<HTMLElement>("dialog[open]") ?? document.querySelector<HTMLElement>("main");
        to?.setAttribute("tabindex", "-1");
        to?.focus({ preventScroll: true });
      });
    window.addEventListener("keydown", key, true);
    window.addEventListener("pointerdown", pointer, true);
    window.addEventListener("focusout", lost);
    return () => {
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("pointerdown", pointer, true);
      window.removeEventListener("focusout", lost);
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      if ((ctrl && k === "r") || e.key === "F5") e.preventDefault(); // never reload the webview
      if (e.key === "F5" && unlocked) refresh();
      if (ctrl && k === "l" && unlocked && v?.mode === "master") {
        e.preventDefault();
        if (confirmation !== "lock") lock();
      }
    };
    // The WebView2 menu (Reload, Inspect) has no place in the app; fields keep theirs.
    const onMenu = (e: MouseEvent) => {
      if (import.meta.env.PROD && !(e.target instanceof Element && e.target.closest("input, textarea, .selectable"))) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("contextmenu", onMenu);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("contextmenu", onMenu);
    };
  });

  const failed = vault.error ?? (!s ? settings.error : null);
  return (
    <div className="app">
      {seasonal && s && <Snow moving={moving} />}
      <Splash ready={bootViewMounted} moving={moving} />
      <TitleBar
        focused={focused}
        islandSlot={setIslandSlot}
        start={<AppMenu
          unlocked={unlocked}
          vaultMode={v?.mode}
          onRefresh={refresh}
          layout={s?.navigationLayout}
          onLayoutChange={unlocked ? (navigationLayout) => setSettings.mutate({ navigationLayout }) : undefined}
        />}
        tools={
          <TitleTools
            dark={dark}
            onRefresh={unlocked ? refresh : undefined}
            update={update}
            onToggleTheme={s ? () => setSettings.mutate({ theme: dark ? "light" : "dark" }) : undefined}
            onLock={unlocked && v.mode === "master" ? () => setConfirmation("lock") : undefined}
            vaultMode={unlocked ? v.mode : undefined}
            accountsOpen={s && accountSidebarOpen(s)}
            onToggleAccounts={unlocked && s ? () => setSettings.mutate(s.navigationLayout === "sidebar"
              ? { sidebarAccountsOpen: !s.sidebarAccountsOpen }
              : { tabLayout: s.tabLayout === "side" ? "top" : "side" }) : undefined}
          />
        }
      />
      {/* Unlocked, the island carries notices; locked, there is no island. */}
      {unlocked && s && !failed && <ClientManagementBar />}
      <WhileAway active={moving} unlocked={unlocked} />
      {s && !failed && !unlocked && <PublicNetworkBanner settings={s} />}
      {failed ? (
        <LoadFailed title={t("app.startFailed")} error={failed} onRetry={() => qc.invalidateQueries()} />
      ) : !v || !s ? (
        <div className="flex-1" />
      ) : v.locked ? (
        <>
          <UnlockScreen status={v} reason={lockReason} />
          <StartupReady onReady={setBootViewMounted} />
        </>
      ) : (
        <Suspense fallback={<div className="flex-1" />}>
          <Shell vault={v} settings={s} islandSlot={islandSlot} update={update} />
          <StartupReady onReady={setBootViewMounted} />
        </Suspense>
      )}
      {/* A new recovery code no flow is showing (a recovered unlock, a lock mid-flow): up here because it must outlive what made it, as the old code is void by now. Never while locked: it would open the vault for whoever comes by. */}
      <RecoveryCodeHost unlocked={unlocked} />
      <AppConfirmation action={confirmation} onClose={() => setConfirmation(null)} onLock={lock} />
    </div>
  );
}

/** A passive effect runs only after this boot branch commits, never for a suspended render. */
function StartupReady({ onReady }: { onReady: (ready: boolean) => void }) {
  useEffect(() => {
    onReady(true);
    return () => onReady(false);
  }, [onReady]);
  return null;
}

/** Closing while clients are running and using the manual vault button share the same confirmation. */
function AppConfirmation({ action, onClose, onLock }: { action: "quit" | "lock" | null; onClose: () => void; onLock: () => void }) {
  const textId = useId();
  const locking = action === "lock";
  const answer = async (run: () => Promise<void> | void) => {
    onClose();
    try {
      await run();
    } catch (error) {
      toastError(error);
    }
  };
  return (
    <Dialog open={action !== null} onClose={onClose} title={t(locking ? "app.lockAsk.title" : "app.closeAsk.title")} width={440} describedBy={textId}>
      <div id={textId} className="dlg-body text-fg-2">{t(locking ? "app.lockAsk.text" : "app.closeAsk.text")}</div>
      <div className="dlg-foot">
        <button type="button" className="btn btn-danger" onClick={() => void answer(locking ? onLock : api.appQuit)}>
          {t(locking ? "app.lockAsk.confirm" : "app.closeAsk.quit")}
        </button>
        <button type="button" className="btn btn-primary" onClick={locking ? onClose : () => void answer(api.windowToTray)} data-autofocus>
          {t(locking ? "common.cancel" : "app.closeAsk.keep")}
        </button>
      </div>
    </Dialog>
  );
}

/** Tells the backend about user input (auto-lock), at most once every 30 s. */
function useActivity(enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    let last = 0;
    const ping = () => {
      const now = Date.now();
      if (now - last < 30_000) return;
      last = now;
      api.appActivity().catch(() => {});
    };
    const types = ["pointerdown", "pointermove", "keydown", "wheel"] as const;
    types.forEach((t) => window.addEventListener(t, ping, { passive: true, capture: true }));
    return () => types.forEach((t) => window.removeEventListener(t, ping, { capture: true }));
  }, [enabled]);
}
