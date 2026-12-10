import { lazy, startTransition, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, ViewTransition, type ComponentType, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { useQueryClient } from "@tanstack/react-query";
import { LoadFailed, toast, toastError } from "../ui/Toast";
import { api, events, type Favourite, type SameServer, type Settings, type VaultStatus } from "../api";
import { qk, useAccounts, useGroups, useInstances } from "../data";
import { isRtl, t } from "../i18n";
import { AddAccountDialog, type Tab as AddTab } from "../features/accounts/AddAccountDialog";
import { onReauthenticate, reauthenticate } from "../features/accounts/reauth";
import { AccountRail } from "../features/dashboard/AccountRail";
import { DashboardView } from "../features/dashboard/DashboardView";
import { useHomeTabs, useSectionOrder } from "../features/dashboard/homeLayout";
import { favouriteAccountIds } from "../features/launch/Favourites";
import { LaunchFlight } from "../features/launch/LaunchButton";
import { lastLaunchAccount, setSessionFps } from "../features/launch/launchQueue";
import { isLive } from "../features/launch/Running";
import { draftFor, EMPTY_DRAFT, acceptsPastedTarget, type Draft } from "../features/launch/target";
import type { SettingsArea } from "../features/settings/areas";
import type { OwnedUpdateControl } from "../features/update/OwnedUpdate";
import { jumpTo } from "../features/settings/jumpTo";
import { useSplashPhase } from "../features/splash/phase";
import { onReplay, useOnboardingOpen } from "../features/onboarding/qa";
import { overlayOpen } from "../ui/a11y";
import { Button } from "../ui/Button";
import { Island } from "../ui/island/Island";
import type { IslandLeaf, IslandModel } from "../ui/island/model";
import { DUR, EASE, markViewEntering, useMotionOff, useReducedMotionFlag } from "../ui/motion";
import { Divider, usePanelWidth } from "../ui/Resizer";
import { readStored, writeStored } from "../ui/stored";
import { LiveActivities } from "./LiveActivities";
import { NavigationRail } from "./NavigationRail";
import { useNavigationSwap } from "./useNavigationSwap";
import type { NavigationLayout } from "../bindings/NavigationLayout";
import { useFollowedGameUpdates } from "../features/discover/store";
import { useRobloxStatus } from "../features/discover/useRobloxStatus";
import { useMainPlayActivity } from "../features/accounts/mainPlayActivity";
import { useNotificationSources } from "../features/notifications/useNotificationSources";
import { finishStartupNotices } from "../features/notifications/startup";
import { accountSidebarOpen, MAIN_SECTIONS, requestNavigation, SECTION_ICON, SECTION_VIEW, SHORTCUT_VIEW, shortcutFor, TOOL_SECTIONS, useNavigationRequests, VIEW_NAME, type BrowseRequest, type Request, type Section, type View } from "./navigation";

// Home is the start; every other view is its own chunk, fetched once Home has painted.
function lazyView<M, C extends ComponentType<any>>(load: () => Promise<M>, pick: (m: M) => C) {
  return lazy(() => load().then((m) => ({ default: pick(m) })));
}
const AccountsView = lazyView(() => import("../features/accounts/AccountsView"), (m) => m.AccountsView);
const BrowseView = lazyView(() => import("../features/browse/BrowseView"), (m) => m.BrowseView);
const DebugView = lazyView(() => import("../features/debug/DebugView"), (m) => m.DebugView);
const DiscordView = lazyView(() => import("../features/discord/DiscordView"), (m) => m.DiscordView);
const MainAccountView = lazyView(() => import("../features/accounts/MainAccountView"), (m) => m.MainAccountView);
const LaunchView = lazyView(() => import("../features/launch/LaunchView"), (m) => m.LaunchView);
const ModsView = lazyView(() => import("../features/mods/ModsView"), (m) => m.ModsView);
const MonitorView = lazyView(() => import("../features/monitor/MonitorView"), (m) => m.MonitorView);
const FarmView = lazyView(() => import("../features/management/FarmView"), (m) => m.FarmView);
const UpdatesPage = lazyView(() => import("../features/update/UpdatesPage"), (m) => m.UpdatesPage);
const DiscoverView = lazyView(() => import("../features/discover/DiscoverView"), (m) => m.DiscoverView);
const StatusView = lazyView(() => import("../features/discover/StatusView"), (m) => m.StatusView);
const ServersView = lazyView(() => import("../features/servers/ServersView"), (m) => m.ServersView);
const CrashesView = lazyView(() => import("../features/crashes/CrashesView"), (m) => m.CrashesView);
const SettingsView = lazyView(() => import("../features/settings/SettingsView"), (m) => m.SettingsView);

const SignInAgain = lazy(() => import("../features/accounts/SignInAgain").then((m) => ({ default: m.SignInAgain })));
const CommandPalette = lazy(() => import("./CommandPalette").then((m) => ({ default: m.CommandPalette })));
const Onboarding = lazy(() => import("../features/onboarding/Onboarding").then(({ Onboarding }) => ({ default: Onboarding })));

const MAIN = ".stage main";
const navigationEnterFrom = (layout: NavigationLayout) =>
  layout === "top" ? "0 -5px" : isRtl() ? "5px 0" : "-5px 0";
/** Numbers Browse's asks; outlives the shell (a lock unmounts it), as Browse's "already followed" does. */
let browseSeq = 0;

/** Focuses the first match and says whether there was one: a view's <main> becomes focusable for
 * it, and a field's text is selected. */
function focusIn(selector: string) {
  const el = document.querySelector<HTMLElement>(selector);
  if (!el) return false;
  if (el.matches("main")) el.setAttribute("tabindex", "-1");
  el.focus({ preventScroll: true });
  if (el instanceof HTMLInputElement) el.select();
  return true;
}

const SAME_SERVER_KEY = "UnknownAlt.sameServer";
const SAME_SERVERS: readonly SameServer[] = ["off", "pickFirst", "followFirst", "ownPrivate", "randomPublic", "closest", "mostFull", "mostEmpty"];
function readSameServer(): SameServer {
  const raw = readStored(SAME_SERVER_KEY);
  return SAME_SERVERS.includes(raw as SameServer) ? (raw as SameServer) : "off";
}

/** The navigation, account panel and current view once the vault is open. Owns the state that must outlive a view: picked accounts, the
 * draft target, Home's tabs, a launch in flight. */
export function Shell({ vault, settings, islandSlot, update }: { vault: VaultStatus; settings: Settings; islandSlot: HTMLElement | null; update: OwnedUpdateControl }) {
  useFollowedGameUpdates();
  useRobloxStatus();
  const nav = usePanelWidth("nav", 228, 180, 320);
  const reduced = useReducedMotionFlag();
  const motionOff = useMotionOff();
  const qc = useQueryClient();
  const accounts = useAccounts();
  useMainPlayActivity();
  useNotificationSources(accounts.data, update.status);
  const groups = useGroups();
  const instances = useInstances().data ?? [];
  const [view, setView] = useState<View>("dashboard");
  const [discoveryGame, setDiscoveryGame] = useState<number>();
  const [openedBulletin, setOpenedBulletin] = useState<string>();
  // The Settings area a link asked for on the way there (the app menu's shortcuts, a notice). None
  // once Settings is left: it then opens where it was.
  const [area, setArea] = useState<SettingsArea | null>(null);
  const [group, setGroup] = useState<number | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [openSelected, setOpenSelected] = useState(false);
  // The Launch view's accounts; the last one launched until something else is picked.
  const [picked, setPicked] = useState<number[]>(() => {
    const id = lastLaunchAccount();
    return id === null ? [] : [id];
  });
  const [sameServer, setSameServerState] = useState<SameServer>(readSameServer);
  const setSameServer = (next: SameServer) => {
    setSameServerState(next);
    writeStored(SAME_SERVER_KEY, next);
  };
  const [draft, setDraft] = useState<Draft>(EMPTY_DRAFT);
  const homeTabs = useHomeTabs(accounts.data);
  const [sectionOrder, setSectionOrder] = useSectionOrder();
  // The game the Servers view shows.
  const [serversPlace, setServersPlace] = useState<number | null>(null);
  // What Browse was last asked to show (an account's "Open on roblox.com"); `n` tells two alike apart.
  const [browseAsk, setBrowseAsk] = useState<(BrowseRequest & { n: number }) | null>(null);
  const [adding, setAdding] = useState(false);
  const [palette, setPalette] = useState(false);
  const [reauthIds, setReauthIds] = useState<number[]>([]);
  useEffect(() => onReauthenticate((ids) => setReauthIds((opened) => opened.length ? opened : ids)), []);
  const [addOn, setAddOn] = useState<AddTab>("login");
  const phase = useSplashPhase();
  const rail = useRef<HTMLElement>(null);
  const getNavigationElement = useCallback((layout: NavigationLayout) =>
    layout === "sidebar" ? rail.current : islandSlot, [islandSlot]);
  const { shown: layout, changed: layoutChanged } = useNavigationSwap(
    settings.navigationLayout, getNavigationElement, navigationEnterFrom,
    phase !== "play" && !!islandSlot && !!accounts.data && !!groups.data,
  );
  useEffect(() => {
    if (phase !== "gone" || !accounts.data || !groups.data || !islandSlot) return;
    const frame = requestAnimationFrame(() => finishStartupNotices());
    return () => cancelAnimationFrame(frame);
  }, [phase, accounts.data, groups.data, islandSlot]);
  const [onboarding, setOnboarding] = useOnboardingOpen(phase === "gone" && !!accounts.data && !!groups.data, settings.onboarded, accounts.data?.length ?? 0);
  useEffect(() => onReplay(() => setOnboarding(true)), [setOnboarding]);
  // What takes the focus once that view is on screen: its <main> (a shortcut), or a field. Tied to
  // the view: a switch still pending when the next one is asked for commits first, and must not use it.
  const focusNext = useRef<{ view: View; to: string } | null>(null);
  // The view last asked for; a view switch is a transition, so it may not be on screen yet.
  const wanted = useRef<View>(view);
  const known = useRef<Set<number> | null>(null);
  // The Play target's game last handed to Servers.
  const seeded = useRef<number | null>(null);
  const viewName = t(VIEW_NAME[view]);

  useEffect(() => {
    document.title = `${viewName} · UnknownALT`;
  }, [viewName]);

  // Warm only the common first actions, once startup and the first paint have finished.
  useEffect(() => {
    if (phase !== "gone") return;
    const load = () => {
      void import("../features/accounts/AccountsView");
      void import("../features/launch/LaunchView");
      void import("../features/settings/SettingsView");
    };
    // The website demo also runs in Safari, which has no requestIdleCallback before 18.4.
    if (!("requestIdleCallback" in window)) {
      const timer = setTimeout(load, 1000);
      return () => clearTimeout(timer);
    }
    const idle = requestIdleCallback(load, { timeout: 3000 });
    return () => cancelIdleCallback(idle);
  }, [phase]);

  // A new account needs its headshot; the backend only asks Roblox for the missing ones.
  // Also pre-pick a sole valid account when nothing valid is picked yet so Play is ready in one click.
  useEffect(() => {
    if (!accounts.data) return;
    const ids = new Set(accounts.data.map((a) => a.id));
    if (known.current && [...ids].some((id) => !known.current?.has(id))) qc.invalidateQueries({ queryKey: qk.headshots });
    known.current = ids;
    const valid = accounts.data.filter((a) => a.status === "valid");
    if (valid.length === 1) {
      const only = valid[0].id;
      setPicked((prev) => (prev.some((id) => valid.some((a) => a.id === id)) ? prev : [only]));
    }
  }, [accounts.data, qc]);

  /** Switches the view: the content cross-fades (a view transition), the island and rail stay live.
   * `focus` (a selector): what takes the focus once the view is on screen. */
  const go = (next: View, opts: { focus?: string } = {}) => {
    if (next === view && next === wanted.current) {
      if (opts.focus) focusIn(opts.focus);
      return;
    }
    focusNext.current = opts.focus ? { view: next, to: opts.focus } : null;
    if (next === wanted.current) return;
    wanted.current = next;
    markViewEntering();
    startTransition(() => {
      setView(next);
      if (next !== "settings") setArea(null);
    });
  };

  useLayoutEffect(() => {
    const next = focusNext.current;
    if (next?.view !== view) return;
    focusNext.current = null;
    focusIn(next.to);
  }, [view]);

  const openArea = (a: SettingsArea) => {
    setArea(a);
    go("settings");
  };

  const openAdd = (tab: AddTab = "login") => {
    setAddOn(tab);
    setAdding(true);
  };

  // Opens on Play's game whenever Play's target moved to another game since; a game loaded in
  // Servers stays otherwise.
  const openServers = (opts: { focus?: string } = {}) => {
    const p = draft.parsed?.text === draft.text ? draft.parsed.value : null;
    const target = p?.kind === "target" ? p.target : null;
    if (target && "placeId" in target && target.placeId !== seeded.current) {
      seeded.current = target.placeId;
      setServersPlace(target.placeId);
    }
    go("servers", opts);
  };

  // Asked for from outside the shell (the app menu, an island sheet).
  const handlers = useRef({ go, openArea });
  handlers.current = { go, openArea };
  useNavigationRequests(
    useCallback((r: Request) => {
      if (r.view === "settings" && r.area) handlers.current.openArea(r.area);
      else {
        const browse = r.browse;
        if (browse) setBrowseAsk({ ...browse, n: ++browseSeq });
        if (r.play) setDraft(draftFor(r.play));
        if (r.view === "discover") setDiscoveryGame(r.game);
        if (r.view === "updates") setOpenedBulletin(r.bulletin);
        handlers.current.go(r.view);
      }
    }, []),
  );

  // A `unknownalt://` link fills in Play: one UnknownAlt was started with (taken once the vault is open) or
  // one that arrived while it runs.
  useEffect(() => {
    const take = () =>
      void Promise.all([api.takePendingLink(), api.takeShortcutPage()]).then(([target, page]) => {
        if (target) {
          setDraft(draftFor(target));
          handlers.current.go("launch");
        } else if (page) {
          handlers.current.go(page);
        }
      }, toastError);
    take();
    const un = events.onOpenLink(take);
    return () => void un.then((f) => f());
  }, []);

  // Re-bound each render: Ctrl+4 needs the current draft. Alt is left alone (AltGr types characters).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (overlayOpen() || onboarding || palette) return;
      const typing = e.target instanceof HTMLElement && e.target.matches("input, textarea, select, [contenteditable]");
      if (e.key === "?" && !typing && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        // As a request, so Settings also ends a search when it is already on Shortcuts.
        requestNavigation("settings", "shortcuts");
        return;
      }
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const k = e.key.toLowerCase();
      const to = SHORTCUT_VIEW[e.code];
      if (to) {
        e.preventDefault();
        // A field saves on blur: what was typed goes with it, not lost with the view.
        if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        if (to === "servers") openServers({ focus: MAIN });
        else go(to, { focus: MAIN });
      } else if (e.code === "Digit9") {
        // Performance, once a view of its own: Settings' area. As a request, as "?" above.
        e.preventDefault();
        if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
        requestNavigation("settings", "performance");
      } else if (k === "k") {
        e.preventDefault();
        if (!e.repeat) setPalette(true);
      } else if (k === "n") {
        e.preventDefault();
        openAdd();
      } else if (k === "f") {
        e.preventDefault();
        // The current view's own search first (Settings, Debug, Accounts), else the accounts filter.
        if (!focusIn(".stage main [data-find], #settings-search, #account-filter")) go("accounts", { focus: "#account-filter" });
      }
    };
    const onPaste = (e: ClipboardEvent) => {
      if (overlayOpen() || onboarding || palette || e.defaultPrevented ||
          (e.target instanceof Element && e.target.closest("input, textarea, select, [contenteditable]:not([contenteditable=false])"))) return;
      const text = e.clipboardData?.getData("text").trim();
      if (!text || !acceptsPastedTarget(text)) return;
      e.preventDefault();
      setDraft({ ...EMPTY_DRAFT, text });
      go("launch", { focus: "#launch-target" });
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("paste", onPaste);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("paste", onPaste);
    };
  });

  const failed = (!accounts.data && accounts.error) || (!groups.data && groups.error);
  if (failed) return <LoadFailed error={failed} busy={accounts.isFetching || groups.isFetching} onRetry={() => { accounts.refetch(); groups.refetch(); }} />;
  if (!accounts.data || !groups.data) return <div className="flex-1" />;

  const showAll = () => {
    go("accounts");
    setGroup(null);
  };
  /** Opens Launch with these accounts picked; ones that can't launch (signed out, already
   * playing) are left out, and with none left nothing changes. */
  const launchAs = (ids: number[]) => {
    if (ids.length === 1 && accounts.data?.some((a) => a.id === ids[0] && a.main)) {
      go("mainAccount");
      return;
    }
    const live = new Set(instances.filter(isLive).map((i) => i.accountId));
    const valid = ids.filter((id) => !live.has(id) && accounts.data?.some((a) => a.id === id && a.status === "valid"));
    if (valid.length < ids.length) toast(t("app.leftOut", { count: ids.length - valid.length }));
    if (!valid.length) return;
    setPicked(valid);
    go("launch");
  };
  const pickFavourite = (f: Favourite) => {
    setDraft(draftFor(f.target, f.id, f.name));
    const valid = favouriteAccountIds(f, accounts.data ?? []).filter((id) => accounts.data?.some((a) => a.id === id && a.status === "valid"));
    if (valid.length) setPicked(valid);
    // The way it was saved to launch; one saved with none leaves Play as it is.
    if (f.options.sameServer) setSameServer(f.options.sameServer);
    if (f.options.fpsCap) setSessionFps(f.options.fpsCap);
    go("launch");
  };

  const leaf = (s: Section): IslandLeaf => {
    const v = SECTION_VIEW[s];
    return {
      id: s,
      icon: SECTION_ICON[s],
      label: t(VIEW_NAME[v]),
      shortcut: shortcutFor(v),
      current: view === v,
      count: s === "accounts" && accounts.data!.length > 0 ? accounts.data!.length : undefined,
      onSelect: () => (s === "servers" ? openServers() : s === "accounts" ? showAll() : go(v)),
    };
  };
  const model: IslandModel = {
    label: t("app.sections"),
    main: MAIN_SECTIONS.map(leaf),
    mainOrder: { ids: sectionOrder, onOrder: setSectionOrder },
    groups: [
      { id: "tools", icon: "tools", label: t("app.nav.moreTools"), children: TOOL_SECTIONS.map(leaf), order: { ids: sectionOrder, onOrder: setSectionOrder } },
    ],
    // Settings' areas are listed on its own page, so it is one tile.
    end: [
      {
        id: "settings",
        icon: "settings",
        label: t("app.nav.settings"),
        shortcut: shortcutFor("settings"),
        current: view === "settings",
        // A request: Settings, when already on screen, ends a search for it.
        onSelect: () => requestNavigation("settings"),
      },
    ],
  };

  const sidebarLayout = layout === "sidebar";
  const showAccounts = accountSidebarOpen(settings, layout);
  const slide = reduced ? 0 : isRtl() ? 12 : -12;
  const live = <LiveActivities accounts={accounts.data} settings={settings} onPick={launchAs} />;
  return (
    <div className="shell">
      <span className="sr-only" aria-live="polite">{viewName}</span>
      {islandSlot &&
        phase !== "play" &&
        createPortal(sidebarLayout ? <div className="sidebar-live">{live}</div> : <Island model={model} live={live} layoutSwitch={layoutChanged} />, islandSlot)}
      {sidebarLayout && <NavigationRail ref={rail} model={model} moreToolsDisplay={settings.moreToolsDisplay} />}
      {/* Where a launch button's pill flies from into the island; outlives the view that launched. */}
      <LaunchFlight />
      <div id="account-sidebar" className="account-sidebar" data-open={showAccounts || undefined} inert={!showAccounts}
        style={{ "--account-sidebar-preference": `${nav.width}px` } as CSSProperties}>
        <AnimatePresence initial={false}>
          {showAccounts && (
            <motion.div className="account-sidebar-content" initial={{ opacity: 0, x: slide }} animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, x: slide }} transition={{ duration: motionOff ? 0 : (reduced ? DUR.fast : DUR.base) / 1000, ease: EASE.out }}>
              <AccountRail
                accounts={accounts.data}
                instances={instances}
                home={homeTabs}
                onHome={view === "dashboard"}
                onOpen={() => go("dashboard")}
                onAdd={() => openAdd()}
              />
              <Divider panel={nav} side="left" label={t("app.sidebarWidth")} />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      <div className="stage">
      {(view === "dashboard" || view === "accounts") && accounts.data.some((a) => a.status === "invalid" || a.status === "challenged") &&
        <div className="flex flex-wrap items-center gap-2 border-b border-line px-4 py-2">
          <span className="text-sm text-fg-2">{t("reauth.needs")}</span>
          <Button size="sm" icon="signin" onClick={() => reauthenticate(accounts.data!
            .filter((a) => a.status === "invalid" || a.status === "challenged").map((a) => a.id))}>
            {t("accounts.detail.signInAgain")}
          </Button>
        </div>}
        {/* Outside the keyed transition: a view whose chunk is still on its way never flashes an empty stage. */}
        <Suspense fallback={null}>
        <ViewTransition key={view} enter="view-in" exit="view-out" update="none" default="none">
          {view === "dashboard" ? (
            <DashboardView
              accounts={accounts.data}
              home={homeTabs}
              onAdd={() => openAdd()}
              onImport={() => openAdd("many")}
              onAccounts={showAll}
              onPickFavourite={pickFavourite}
            />
          ) : view === "mainAccount" ? (
            <MainAccountView accounts={accounts.data} onAdd={() => openAdd()} />
          ) : view === "accounts" ? (
            <AccountsView
              accounts={accounts.data}
              groups={groups.data}
              density={settings.density}
              vaultMode={vault.mode}
              clipboardSeconds={settings.clipboardClearSeconds}
              group={group}
              setGroup={setGroup}
              selected={selected}
              setSelected={setSelected}
              onOpenSelected={openSelected ? () => setOpenSelected(false) : undefined}
              onAdd={() => openAdd()}
              onLaunch={launchAs}
            />
          ) : view === "launch" ? (
            <LaunchView
              accounts={accounts.data.filter((a) => !a.main)}
              mainAccounts={accounts.data}
              picked={picked}
              setPicked={setPicked}
              sameServer={sameServer}
              setSameServer={setSameServer}
              draft={draft}
              setDraft={setDraft}
              onAdd={() => openAdd()}
              onServers={openServers}
              onPickFavourite={pickFavourite}
              onHome={() => go("dashboard")}
              onAccounts={showAll}
              onSettings={() => jumpTo("client")}
            />
          ) : view === "browse" ? (
            <BrowseView accounts={accounts.data} ask={browseAsk} />
          ) : view === "servers" ? (
            <ServersView
              accounts={accounts.data.filter((a) => !a.main)}
              picked={picked}
              setPicked={setPicked}
              place={serversPlace}
              setPlace={setServersPlace}
            />
          ) : view === "farm" ? (
            <FarmView accounts={accounts.data} />
          ) : view === "updates" ? (
            <UpdatesPage openedBulletin={openedBulletin} update={update} />
          ) : view === "discover" ? (
            <DiscoverView openGame={discoveryGame} />
          ) : view === "status" ? (
            <StatusView />
          ) : view === "monitor" ? (
            <MonitorView accounts={accounts.data} />
          ) : view === "discord" ? (
            <DiscordView />
          ) : view === "mods" ? (
            <ModsView />
          ) : view === "crashes" ? (
            <CrashesView />
          ) : view === "debug" ? (
            <DebugView />
          ) : (
            <SettingsView area={area} />
          )}
        </ViewTransition>
        </Suspense>
      </div>

      {reauthIds.length > 0 && <Suspense fallback={null}>
        <SignInAgain ids={reauthIds} accounts={accounts.data} onClose={() => setReauthIds([])} />
      </Suspense>}
      {palette && <Suspense fallback={null}>
        <CommandPalette accounts={accounts.data} settings={settings} vault={vault} onClose={() => setPalette(false)}
          onView={(next) => next === "accounts" ? showAll() : go(next, { focus: MAIN })}
          onAccount={(id) => { showAll(); setSelected(id); setOpenSelected(true); }} onFavourite={pickFavourite} onAdd={() => openAdd()} />
      </Suspense>}
      {onboarding && <Suspense fallback={null}>
        <Onboarding
          settings={settings}
          accounts={accounts.data}
          onAdd={() => openAdd()}
          onFinish={(destination) => {
            setOnboarding(false);
            if (destination) go(destination, destination === "mainAccount" ? { focus: "#main-launch-link" } : {});
          }}
        />
      </Suspense>}
      <AddAccountDialog
        open={adding}
        startOn={addOn}
        firstRun={accounts.data.length === 0}
        // The group on show in Accounts is where a new account goes, unless another is picked.
        group={view === "accounts" ? group : null}
        onClose={() => setAdding(false)}
        onAdded={(a, into) => {
          if (onboarding) return;
          // Keep a first sign-in on its current page. The account-list effect picks it for Play.
          if (accounts.data.length === 0) return;
          // Filed into the group on show: that stays. Else every account, where the new one is.
          if (into !== null && into === group) go("accounts");
          else showAll();
          setSelected(a.id);
        }}
      />
    </div>
  );
}
