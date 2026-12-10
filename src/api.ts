// Typed wrappers for every Tauri command and event. Types come from src/bindings (ts-rs).
import { invoke as rawInvoke, type InvokeArgs } from "@tauri-apps/api/core";
import type { BulletinSource } from "./bindings/BulletinSource";
import type { Bulletins } from "./bindings/Bulletins";
import type { FarmStatus } from "./bindings/FarmStatus";
import type { FarmSettings } from "./bindings/FarmSettings";
import type { AudioChange } from "./bindings/AudioChange";
import type { AudioLevel } from "./bindings/AudioLevel";
import type { DiskUsage } from "./bindings/DiskUsage";
export type { BulletinSource, Bulletins, AudioChange };
export type { Bulletin } from "./bindings/Bulletin";
import type { ManagementConfig } from "./bindings/ManagementConfig";
import type { ManagementStatus } from "./bindings/ManagementStatus";
import type { TroubleshootReport } from "./bindings/TroubleshootReport";
import type { Repair } from "./bindings/Repair";
import type { AutomaticBackup } from "./bindings/AutomaticBackup";
export type { ManagementConfig, ManagementStatus, TroubleshootReport, Repair, AutomaticBackup };
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AccountInfo } from "./bindings/AccountInfo";
import type { AppUpdate } from "./bindings/AppUpdate";
import type { UpdateAuth } from "./bindings/UpdateAuth";
export type { UpdateAuth } from "./bindings/UpdateAuth";
import type { BrowseNav } from "./bindings/BrowseNav";
import type { GameSort } from "./bindings/GameSort";
import type { GameStats } from "./bindings/GameStats";
import type { AccountValue } from "./bindings/AccountValue";
import type { PlaytimeRow } from "./bindings/PlaytimeRow";
import type { PaneRect } from "./bindings/PaneRect";
import type { ThumbPlace } from "./bindings/ThumbPlace";
import type { AccountPatch } from "./bindings/AccountPatch";
import type { AccountPresence } from "./bindings/AccountPresence";
import type { AccountSummary } from "./bindings/AccountSummary";
import type { BandwidthStatus } from "./bindings/BandwidthStatus";
import type { BulkProgress } from "./bindings/BulkProgress";
import type { BulkRequest } from "./bindings/BulkRequest";
import type { ClientMetrics } from "./bindings/ClientMetrics";
import type { TunerStatus } from "./bindings/TunerStatus";
import type { SystemUsage } from "./bindings/SystemUsage";
import type { Profile } from "./bindings/Profile";
import type { Benchmark } from "./bindings/Benchmark";
import type { Specs } from "./bindings/Specs";
import type { ServerVisit } from "./bindings/ServerVisit";
import type { PlayedServer } from "./bindings/PlayedServer";
import type { ConflictPolicy } from "./bindings/ConflictPolicy";
import type { Crash } from "./bindings/Crash";
import type { DataDir } from "./bindings/DataDir";
import type { DiscordStatus } from "./bindings/DiscordStatus";
import type { ErrorPayload } from "./bindings/ErrorPayload";
import type { Favourite } from "./bindings/Favourite";
import type { FavouriteInput } from "./bindings/FavouriteInput";
import type { GameInfo } from "./bindings/GameInfo";
import type { Group } from "./bindings/Group";
import type { GroupInput } from "./bindings/GroupInput";
import type { Headshot } from "./bindings/Headshot";
import type { ImportReport } from "./bindings/ImportReport";
import type { FriendReport } from "./bindings/FriendReport";
import type { CookieExport } from "./bindings/CookieExport";
import type { InstallProgress } from "./bindings/InstallProgress";
import type { Instance } from "./bindings/Instance";
import type { JoinCandidate } from "./bindings/JoinCandidate";
import type { LaunchInfo } from "./bindings/LaunchInfo";
import type { LaunchTarget } from "./bindings/LaunchTarget";
import type { Limits } from "./bindings/Limits";
import type { LogsCleaned } from "./bindings/LogsCleaned";
import type { Market } from "./bindings/Market";
import type { ModsList } from "./bindings/ModsList";
import type { ModImported } from "./bindings/ModImported";
import type { MultiInstanceStatus } from "./bindings/MultiInstanceStatus";
import type { Notice } from "./bindings/Notice";
import type { Online } from "./bindings/Online";
import type { ParsedInput } from "./bindings/ParsedInput";
import type { PrivateServerPage } from "./bindings/PrivateServerPage";
import type { NetworkStatus } from "./bindings/NetworkStatus";
import type { RobloxClient } from "./bindings/RobloxClient";
import type { RobloxLauncher } from "./bindings/RobloxLauncher";
import type { ServerOrder } from "./bindings/ServerOrder";
import type { ServerPage } from "./bindings/ServerPage";
import type { MonitorInfo } from "./bindings/MonitorInfo";
import type { Settings } from "./bindings/Settings";
import type { SettingsPatch } from "./bindings/SettingsPatch";
import type { PlaytimeDay } from "./bindings/PlaytimeDay";
import type { RobuxKind } from "./bindings/RobuxKind";
import type { RobuxTotals } from "./bindings/RobuxTotals";
import type { RobuxTransaction } from "./bindings/RobuxTransaction";
import type { UserRef } from "./bindings/UserRef";
import type { VaultMode } from "./bindings/VaultMode";
import type { VaultStatus } from "./bindings/VaultStatus";

export type {
  AccountInfo, AccountPresence, Headshot,
  Favourite, FavouriteInput, JoinCandidate, LaunchInfo, LaunchTarget, ParsedInput, UserRef,
  BandwidthStatus, ClientMetrics, Crash, DiscordStatus, Instance, MultiInstanceStatus, BulkProgress, BulkRequest, ServerOrder, ServerPage, GameInfo, PrivateServerPage, DataDir, LogsCleaned, Notice, RobloxClient, RobloxLauncher,
  AccountPatch, AccountSummary, AppUpdate, ConflictPolicy, ErrorPayload, Group, GroupInput,
  ImportReport, InstallProgress, Settings, SettingsPatch, VaultMode, VaultStatus,
};
export type { AccountStatus } from "./bindings/AccountStatus";
export type { Adaptive } from "./bindings/Adaptive";
export type { Profile } from "./bindings/Profile";
export type { ServerVisit } from "./bindings/ServerVisit";
export type { PlayedServer } from "./bindings/PlayedServer";
export type { AntiAfk } from "./bindings/AntiAfk";
export type { BulkStage } from "./bindings/BulkStage";
export type { CrashKind } from "./bindings/CrashKind";
export type { Density } from "./bindings/Density";
export type { DiscordEvents } from "./bindings/DiscordEvents";
export type { DiscordRpc } from "./bindings/DiscordRpc";
export type { GameServer } from "./bindings/GameServer";
export type { PrivateServer } from "./bindings/PrivateServer";
export type { SameServer } from "./bindings/SameServer";
export type { InstanceState } from "./bindings/InstanceState";
export type { Limits } from "./bindings/Limits";
export type { Presence } from "./bindings/Presence";
export type { PresenceKind } from "./bindings/PresenceKind";
export type { BrowsePage } from "./bindings/BrowsePage";
export type { BrowsePlay } from "./bindings/BrowsePlay";
export type { BrowseBlocked } from "./bindings/BrowseBlocked";
export type { PaneRect, GameStats, AccountValue };
export type { PopularGame } from "./bindings/PopularGame";
export type { GamePass } from "./bindings/GamePass";
export type { GameBadge } from "./bindings/GameBadge";
export type { LimitedItem } from "./bindings/LimitedItem";
export type { RolimonsItem } from "./bindings/RolimonsItem";
import type { PlayerStats } from "./bindings/PlayerStats";
import type { PlayerValue } from "./bindings/PlayerValue";
export type { PlayerStats, PlayerValue };
import type { PageCard } from "./bindings/PageCard";

/** What instance_show does with a client's window (window::Show). */
export type WindowShow = "focus" | "minimize" | "restore";

/** Rejected invokes carry an ErrorPayload; anything else becomes an "internal" one. */
export function asError(e: unknown): ErrorPayload {
  if (e && typeof e === "object" && "kind" in e && "message" in e) return e as ErrorPayload;
  return { kind: "internal", message: String(e) };
}

/** A line into UnknownAlt.log (the Debug tab), target "ui". Never throws. */
export function debugLog(level: "error" | "warn" | "info" | "debug", message: string) {
  rawInvoke("debug_log", { level, message }).catch(() => {});
}

/** `invoke`, logging rejections Rust didn't make (unknown command, bad arguments, not allowed):
 * Rust logs its own AppErrors. Never logs arguments or results (passwords, cookies, PINs). */
function invoke<T>(cmd: string, args?: InvokeArgs): Promise<T> {
  return rawInvoke<T>(cmd, args).catch((e: unknown) => {
    if (!(e && typeof e === "object" && "kind" in e && "message" in e)) debugLog("error", `invoke ${cmd} failed: ${String(e)}`);
    throw e;
  });
}

/** One `log://log` event (tauri-plugin-log's Webview target): level 1 trace … 5 error. */
type LogRecord = { level: number; message: string };

export const api = {
  managementStatus: () => invoke<ManagementStatus>("management_status"),
  managementPause: (paused: boolean) => invoke<ManagementStatus>("management_pause", { paused }),
  managementConfigure: (config: ManagementConfig) => invoke<ManagementStatus>("management_configure", { config }),
  managementCancelPending: () => invoke<void>("management_cancel_pending"),
  troubleshootDiagnose: () => invoke<TroubleshootReport>("troubleshoot_diagnose"),
  troubleshootFix: (id: string, action: Repair, confirmed: boolean) => invoke<TroubleshootReport>("troubleshoot_fix", { id, action, confirmed }),
  automaticBackupsList: () => invoke<AutomaticBackup[]>("automatic_backups_list"),
  automaticBackupNow: () => invoke<AutomaticBackup>("automatic_backup_now"),
  automaticBackupsOpen: () => invoke<void>("automatic_backups_open"),
  vaultStatus: () => invoke<VaultStatus>("vault_status"),
  vaultUnlock: (password: string) => invoke<void>("vault_unlock", { password }),
  vaultLock: () => invoke<void>("vault_lock"),
  vaultSetMode: (mode: VaultMode, currentPassword?: string, newPassword?: string) =>
    invoke<void>("vault_set_mode", { mode, currentPassword, newPassword }),
  /** Sets the new password and unlocks; returns the fresh code, since this one is used up. */
  vaultRecover: (code: string, newPassword: string) => invoke<string>("vault_recover", { code, newPassword }),
  /** A new recovery code; the one before stops working. */
  vaultRecoveryCreate: (currentPassword: string) => invoke<string>("vault_recovery_create", { currentPassword }),
  vaultRecoverySave: (path: string, code: string) => invoke<void>("vault_recovery_save", { path, code }),
  vaultRecoveryCopy: (code: string) => invoke<void>("vault_recovery_copy", { code }),
  appActivity: () => invoke<void>("app_activity"),
  /** The splash reached its grow: resolves once the window has grown into the app. */
  splashDone: () => invoke<void>("splash_done"),

  accountsList: () => invoke<AccountSummary[]>("accounts_list"),
  /** [account id, Robux] as each info panel last read it; nothing is asked of Roblox. */
  accountsRobux: () => invoke<[number, number][]>("accounts_robux"),
  accountAddCookie: (cookie: string) => invoke<AccountSummary>("account_add_cookie", { cookie }),
  /** Every .ROBLOSECURITY in the text, added one by one (slow: each is checked with Roblox). */
  accountsImportCookies: (text: string) => invoke<ImportReport>("accounts_import_cookies", { text }),
  /** Roblox Account Manager's AccountData.json (plain or DPAPI, not password-locked). */
  accountsImportRam: (path: string) => invoke<ImportReport>("accounts_import_ram", { path }),
  /** Roblox's sign-in window, resolving once the cookie is captured; `fill` goes into its form (a bulk `user:pass` line), never stored. */
  accountAddLogin: (fill?: { username: string; password: string }) => invoke<AccountSummary>("account_add_login", { username: fill?.username, password: fill?.password }),
  accountReauthenticate: (id: number) => invoke<AccountSummary>("account_reauthenticate", { id }),
  automaticBackupsVerify: () => invoke<import("./bindings/AutomaticBackup").AutomaticBackup>("automatic_backups_verify"),
  instanceBulkAction: (ids: string[], action: "restore" | "minimize" | "hold" | "giveBack" | "close") =>
    invoke<void>("instance_bulk_action", { ids, action }),
  appUsage: () => invoke<{ memoryMb: number; cpuPct: number | null; processCount: number } | null>("app_usage"),
  verifyThisCopy: () => invoke<boolean>("verify_this_copy"),
  externalHosts: () => invoke<{ host: string; requests: number; lastAt: number }[]>("external_hosts"),
  exportPreferences: (path: string) => invoke<void>("export_preferences", { path }),
  activityList: () => invoke<import("./bindings/ActivityEntry").ActivityEntry[]>("activity_list"),
  activityExport: (path: string, accountId: number | null, kind: string | null) => invoke<void>("activity_export", { path, accountId, kind }),
  /** Closes the open sign-in window: its accountAddLogin fails "cancelled". */
  accountLoginCancel: () => invoke<void>("account_login_cancel"),
  accountUpdate: (id: number, patch: AccountPatch) => invoke<AccountSummary>("account_update", { id, patch }),
  accountsReorder: (ids: number[]) => invoke<void>("accounts_reorder", { ids }),
  accountsRemove: (ids: number[]) => invoke<void>("accounts_remove", { ids }),
  accountsValidate: (ids?: number[]) => invoke<AccountSummary[]>("accounts_validate", { ids }),
  accountsBefriend: (ids: number[]) => invoke<FriendReport>("accounts_befriend", { ids }),
  /** Master mode needs the password; DPAPI mode shows Windows Hello. */
  accountRevealCookie: (id: number, password?: string) => invoke<string>("account_reveal_cookie", { id, password }),
  accountCopyCookie: (id: number, password?: string) => invoke<void>("account_copy_cookie", { id, password }),
  /** `username:cookie` lines in a file in UnknownAlt's folder, selected in Explorer; all accounts with no ids. */
  accountsExportCookies: (accountIds?: number[], password?: string) => invoke<CookieExport>("accounts_export_cookies", { accountIds, password }),
  cookieExportDelete: () => invoke<number>("cookie_export_delete"),
  cookieExportReveal: () => invoke<void>("cookie_export_reveal"),

  /** Cached for settings.cacheMinutes unless refresh. Parts Roblox didn't answer are null and named in `unavailable`. */
  accountInfo: (id: number, refresh = false) => invoke<AccountInfo>("account_info", { id, refresh }),
  accountModeration: (id: number) => invoke<"warning" | "ban" | null>("account_moderation_check", { id }),
  /** The account's limiteds as last counted (null: never); `refresh` counts them now (slow). */
  accountValue: (id: number, refresh = false) => invoke<AccountValue | null>("account_value", { id, refresh }),
  /** Avatar URLs for all accounts (cached 6 h); accounts without one are missing from the list. */
  accountsHeadshots: () => invoke<Headshot[]>("accounts_headshots"),
  /** Presence of these accounts, each asked with its own cookie (accounts without a valid cookie are left out). */
  accountsPresence: (ids: number[]) => invoke<AccountPresence[]>("accounts_presence", { ids }),

  /** Local, instant: what pasted text points at. */
  targetParse: (input: string) => invoke<ParsedInput>("target_parse", { input }),
  /** Browse › Limiteds: every limited Rolimons lists; null while Rolimons values are off. */
  marketItems: () => invoke<Market | null>("market_items"),
  /** Item pictures (asset id, image URL), at most 200 ids a call. */
  assetThumbnails: (ids: number[]) => invoke<[number, string][]>("asset_thumbnails", { ids }),
  /** Every mod (top first) and how the last launch with mods on went. */
  modsList: () => invoke<ModsList>("mods_list"),
  /** Imports the zip at `path` as a new mod, on and at the top. */
  modsImport: (path: string) => invoke<ModImported>("mods_import", { path }),
  modsExport: (id: string, path: string) => invoke<void>("mods_export", { id, path }),
  modsExportName: (id: string) => invoke<string>("mods_export_name", { id }),
  modsRemove: (id: string) => invoke<void>("mods_remove", { id }),
  modsSetOn: (id: string, on: boolean) => invoke<void>("mods_set_on", { id, on }),
  /** The new order, top first: the top mod wins a file two mods change. */
  modsReorder: (ids: string[]) => invoke<void>("mods_reorder", { ids }),
  /** The game or server of the `unknownalt://` link UnknownAlt was last opened with, once. */
  takePendingLink: () => invoke<LaunchTarget | null>("take_pending_link"),
  takeShortcutPage: () => invoke<"dashboard" | "launch" | "mainAccount" | "settings" | null>("take_shortcut_page"),
  /** A Roblox username (current or previous) to its user. */
  userLookup: (name: string) => invoke<UserRef>("user_lookup", { name }),
  /** Starts the Roblox client as this account. `fpsCap`: this launch's own, instead of the account's and the default; 0 or none: those. */
  launch: (accountId: number, target: LaunchTarget, fpsCap?: number | null, favouriteId?: number | null) =>
    invoke<LaunchInfo>("launch", { accountId, target, fpsCap: fpsCap || null, favouriteId: favouriteId ?? null }),
  favouritesList: () => invoke<Favourite[]>("favourites_list"),
  favouriteSave: (input: FavouriteInput) => invoke<Favourite>("favourite_save", { input }),
  favouriteRemove: (id: number) => invoke<void>("favourite_remove", { id }),
  favouritesReorder: (ids: number[]) => invoke<void>("favourites_reorder", { ids }),
  /** Friends online plus the other stored accounts, for "Join user". */
  joinCandidates: (accountId: number, friendsOnly = false) => invoke<JoinCandidate[]>("join_candidates", { accountId, friendsOnly }),

  instancesList: () => invoke<Instance[]>("instances_list"),
  clientActionDeadlines: () => invoke<[string, number | null, number | null][]>("client_action_deadlines"),
  windowsPerformanceCheck: () => invoke<[boolean | null, boolean | null, number | null, number | null]>("windows_performance_check"),
  /** Graceful unless `force`; not counted as an unexpected exit. */
  instanceClose: (id: string, force: boolean) => invoke<void>("instance_close", { id, force }),
  /** Browse: www.roblox.com/`path` as the account, at `rect` (the main window's CSS pixels). */
  browseOpen: (accountId: number, path: string, rect: PaneRect) => invoke<void>("browse_open", { accountId, path, rect }),
  browseBounds: (rect: PaneRect, shown: boolean) => invoke<void>("browse_bounds", { rect, shown }),
  browseNav: (action: BrowseNav) => invoke<void>("browse_nav", { action }),
  browseClose: () => invoke<void>("browse_close"),
  /** Roblox's Charts lists with icons (Browse's Popular; cached). */
  gamesPopular: () => invoke<GameSort[]>("games_popular"),
  /** Every account's time in each place, the most played first. */
  playtimeList: () => invoke<PlaytimeRow[]>("playtime_list"),
  /** Closes a playing account's client and launches it again into `target` (the smallest other
   * server when that is the game it is in). `fpsCap` as `launch`'s; none: the old client's. */
  instanceMove: (id: string, target: LaunchTarget, fpsCap?: number | null) =>
    invoke<LaunchInfo>("instance_move", { id, target, fpsCap: fpsCap || null }),
  /** Graceful, like `instanceClose` without `force`. */
  instancesCloseAll: () => invoke<void>("instances_close_all"),
  instancesClearEnded: () => invoke<void>("instances_clear_ended"),
  /** CPU cap, efficiency mode, trim interval and cores for one running client (they win over adaptive ones). */
  instanceSetLimits: (id: string, limits: Limits) => invoke<void>("instance_set_limits", { id, limits }),
  instancesApplyLimits: (limits: Limits) => invoke<number>("instances_apply_limits", { limits }),
  /** Trims the client: its Memory column before and after, in MB. */
  instanceTrim: (id: string) => invoke<[number, number]>("instance_trim", { id }),
  /** Opts one running client in or out of anti-AFK. */
  instanceSetAntiAfk: (id: string, enabled: boolean) => invoke<void>("instance_set_anti_afk", { id, enabled }),
  /** Takes control of one running client (UnknownAlt leaves it alone, its window comes to the front) or gives it back. */
  instanceTakeControl: (id: string, on: boolean) => invoke<void>("instance_take_control", { id, on }),
  /** The client's preview at most maxW wide: always a 24-byte header, then RGBA unless its picture number is `known` or it has no picture (`window::Preview::to_bytes`). */
  clientPreviewsEnabled: (enabled: boolean) => invoke<void>("client_previews_enabled", { enabled }),
  instanceThumbnail: (id: string, maxW: number, known: number) => invoke<ArrayBuffer>("instance_thumbnail", { id, maxW, known }),
  /** Where live pictures would get Windows' yellow frame: Windows draws each client in `places` over its card, the rest go. */
  instanceThumbs: (places: ThumbPlace[]) => invoke<void>("instance_thumbs", { places }),
  /** Brings the client's window to the front, minimizes or restores it. */
  instanceShow: (id: string, what: WindowShow) => invoke<void>("instance_show", { id, what }),
  /** Minimizes or restores every running client's window. */
  instancesShowAll: (what: Exclude<WindowShow, "focus">) => invoke<void>("instances_show_all", { what }),
  /** Makes the client's window 320×240 (or puts it back); resolves to the client area it got, [w, h]. */
  instanceMicro: (id: string, on: boolean, size?: [number, number]) => invoke<[number, number]>("instance_micro", { id, on, size }),
  /** Lays every running client that isn't hidden or minimized out in a grid on UnknownAlt's monitor; how many it laid out. */
  instancesTile: (micro: boolean) => invoke<number>("instances_tile", { micro }),
  /** Draws the window layout's spots for launching these accounts (in order) over UnknownAlt's monitor for a few seconds. */
  layoutPreview: (accountIds: number[], running: string) => invoke<void>("layout_preview", { accountIds, running }),
  /** Takes the layout preview off the screen before its time. */
  layoutPreviewStop: () => invoke<void>("layout_preview_stop"),
  monitors: () => invoke<MonitorInfo[]>("monitors"),
  /** CPU, memory and IO of each running client (sampled at most every 2 s). */
  instancesMetrics:() => invoke<ClientMetrics[]>("instances_metrics"),
  /** How busy the whole PC is (sampled at most every 2 s); null if Windows doesn't say. */
  systemUsage: () => invoke<SystemUsage | null>("system_usage"),
  /** Stops trying to bring this client back. */
  instanceStopRelaunch: (id: string) => invoke<void>("instance_stop_relaunch", { id }),
  /** Relaunches waiting to try again do so now. */
  instancesRetryRelaunch: () => invoke<void>("instances_retry_relaunch"),
  /** The Roblox bandwidth limit and whether it is in force now. */
  bandwidthStatus: () => invoke<BandwidthStatus>("bandwidth_status"),
  /** Sets the outbound limit for all Roblox clients (0 removes it); Windows asks for admin rights. */
  bandwidthApply: (kbps: number) => invoke<BandwidthStatus>("bandwidth_apply", { kbps }),
  multiInstanceStatus: () => invoke<MultiInstanceStatus>("multi_instance_status"),
  multiInstanceSet: (enabled: boolean) => invoke<MultiInstanceStatus>("multi_instance_set", { enabled }),
  /** Takes the lock from the running Roblox by closing its singleton event in each client (ask first). */
  /** Every Roblox client, tracked or not; then takes the multi-instance lock if enabled. */
  robloxCloseAll: () => invoke<MultiInstanceStatus>("roblox_close_all"),
  /** Panic button: cancels the batch, no rejoins or restarts, terminates every Roblox client. */
  panicKill: () => invoke<MultiInstanceStatus>("panic_kill"),
  /** The close question's answers (`events.onCloseAsk`). */
  windowToTray: () => invoke<void>("window_to_tray"),
  appQuit: () => invoke<void>("app_quit"),
  /** Clients that crashed, were disconnected or hung, newest first (the last 200). */
  crashesList: () => invoke<Crash[]>("crashes_list"),
  /** A cleaned report to send when something goes wrong (`diagnostics`). */
  diagnosticsText: () => invoke<string>("diagnostics_text"),
  diagnosticsSave: (path: string) => invoke<void>("diagnostics_save", { path }),
  serverHistory: (accountId: number) => invoke<ServerVisit[]>("server_history", { accountId }),
  /** Every account's servers, newest first, each server once. */
  serverRecent: () => invoke<PlayedServer[]>("server_history_recent"),
  /** Opens that crash's client log in the default app. */
  crashOpenLog: (id: number) => invoke<void>("crash_open_log", { id }),

  /** Whether a Discord webhook is set (and its id's last digits; never the URL). */
  discordGet: () => invoke<DiscordStatus>("discord_get"),
  /** Stores a Discord webhook URL in the vault; null or "" removes it. */
  discordSet: (url: string | null) => invoke<DiscordStatus>("discord_set", { url }),
  /** Posts a test message to the webhook. */
  discordTest: () => invoke<void>("discord_test"),

  /** Starts a batch in the background; progress comes as bulk://progress. Returns its id. */
  bulkLaunch: (request: BulkRequest) => invoke<string>("bulk_launch", { request }),
  bulkCancel: (batchId: string, accountId?: number) => invoke<void>("bulk_cancel", { batchId, accountId }),
  bulkCurrent: () => invoke<BulkProgress | null>("bulk_current"),
  serversList: (placeId: number, order: ServerOrder, excludeFull: boolean, limit: 10 | 25 | 50 | 100, cursor?: string, accountId?: number) =>
    invoke<ServerPage>("servers_list", { placeId, order, excludeFull, limit, cursor, accountId }),
  gameInfo: (placeId: number) => invoke<GameInfo>("game_info", { placeId }),
  gameStats: (universeId: number) => invoke<GameStats>("game_stats", { universeId }),
  /** Shows the profile card on Browse's page (null: takes it away). */
  browseCard: (card: PageCard | null) => invoke<void>("browse_card", { card }),
  /** A Roblox player's profile, asked as `accountId` (the Browse account). */
  playerStats: (accountId: number, userId: number) => invoke<PlayerStats>("player_stats", { accountId, userId }),
  /** A player's limiteds: a recent count kept, else counted now (slow for big inventories). */
  playerValue: (accountId: number, userId: number, refresh = false) => invoke<PlayerValue>("player_value", { accountId, userId, refresh }),
  /** The place a target leads to (universes, share links with the account's cookie). */
  targetPlace: (target: LaunchTarget, accountId?: number) => invoke<number>("target_place", { target, accountId }),
  privateServersList: (placeId: number, accountId: number, cursor?: string) =>
    invoke<PrivateServerPage>("private_servers_list", { placeId, accountId, cursor }),

  robuxTransactions: (accountId: number, kind: RobuxKind) => invoke<RobuxTransaction[]>("robux_transactions", { accountId, kind }),
  robuxTotals: (accountId: number) => invoke<RobuxTotals>("robux_totals", { accountId }),
  playtimeDays: () => invoke<PlaytimeDay[]>("playtime_days"),
  crashesExport: (path: string) => invoke<void>("crashes_export", { path }),
  playtimeExport: (path: string) => invoke<void>("playtime_export", { path }),

  groupsList: () => invoke<Group[]>("groups_list"),
  groupSave: (input: GroupInput) => invoke<Group>("group_save", { input }),
  groupRemove: (id: number) => invoke<void>("group_remove", { id }),
  groupClearOverrides: (id: number) => invoke<number>("group_clear_overrides", { id }),

  /** The current performance settings as a profile (JSON text). */
  performanceProfile: (previewFps: number) => invoke<string>("performance_profile", { previewFps }),
  performanceExport: (path: string, previewFps: number) => invoke<void>("performance_export", { path, previewFps }),
  /** A profile file or text, checked; nothing is saved until it goes through settingsSet. */
  performanceRead: (path: string) => invoke<Profile>("performance_read", { path }),
  performanceParse: (text: string) => invoke<Profile>("performance_parse", { text }),
  /** Watches the clients in a game for about 22 s, then what to turn on for `target` clients like them (default: as many). */
  performanceBenchmark: (target?: number) => invoke<Benchmark>("performance_benchmark", { target }),
  /** This PC's specs and about how many clients each preset fits, by specs alone (nothing launched). */
  performanceSpecs: () => invoke<Specs>("performance_specs"),
  tunerStatus: () => invoke<TunerStatus>("tuner_status"),
  tunerStart: (accountIds: number[]) => invoke<void>("tuner_start", { accountIds }),
  tunerCancel: () => invoke<void>("tuner_cancel"),
  tunerApplySuggestion: (accountIds: number[]) => invoke<number>("tuner_apply_suggestion", { accountIds }),
  tunerInstallRecorder: () => invoke<void>("tuner_install_recorder"),
  localMcpConnection: () => invoke<string>("local_mcp_connection"),
  /** Every account, group and favourite. Master mode needs the master password (currentPassword); DPAPI mode shows Windows Hello. */
  backupExport: (path: string, password: string, currentPassword?: string) =>
    invoke<number>("backup_export", { path, password, currentPassword }),
  /** `settings`: also restore the backup's settings and Discord webhook over this PC's. */
  backupImport: (path: string, password: string, onConflict: ConflictPolicy, settings: boolean) =>
    invoke<ImportReport>("backup_import", { path, password, onConflict, settings }),

  robloxClient: () => invoke<RobloxClient>("roblox_client"),
  /** Downloads Roblox's installer, checks it is signed by Roblox Corporation, runs it; progress on onRobloxInstall. */
  robloxInstall: () => invoke<RobloxClient>("roblox_install"),
  robloxUpdateAndReopenAlts: () => invoke<[RobloxClient, number, number]>("roblox_update_and_reopen_alts"),
  /** Roblox, the bootstrappers installed and UnknownAlt: who can open Roblox's links, and who does. */
  robloxLaunchers: () => invoke<RobloxLauncher[]>("roblox_launchers"),
  /** Makes one of `robloxLaunchers` open Roblox's links (UnknownAlt launches through it); the list again. */
  robloxLauncherSet: (path: string) => invoke<RobloxLauncher[]>("roblox_launcher_set", { path }),
  onlinePing: () => invoke<Online | null>("online_ping"),
  /** UnknownAlt's version and the newer release the last check found (no network). */
  selfUpdateStatus: () => invoke<AppUpdate>("self_update_status"),
  updateBulletins: () => invoke<Bulletins>("update_bulletins"),
  publicDiscoveryGames: (universes: number[]) => invoke<import("./features/discover/types").PublicSnapshot>("public_discovery_games", { universes }),
  publicDiscoveryUpdates: (universes: number[]) => invoke<import("./features/discover/types").GameUpdate[]>("public_discovery_updates", { universes }),
  publicDiscoverySearch: (query: string) => invoke<import("./features/discover/types").PublicSnapshot>("public_discovery_search", { query }),
  publicDiscovery: () => invoke<import("./features/discover/types").Discovery>("public_discovery"),
  publicSimilarGames: (universe: number) => invoke<import("./features/discover/types").PublicSnapshot>("public_similar_games", { universe }),
  nativeNotification: (id: string, title: string, body: string) => invoke<void>("native_notification", { id, title, body }),
  friendRequestCounts: (ids: number[]) => invoke<[number, number][]>("friend_request_counts", { ids }),
  robloxServiceStatus: () => invoke<import("./features/discover/status-data").StatusResponse>("roblox_service_status"),
  farmStatus: () => invoke<FarmStatus>("farm_status"),
  farmConfigure: (settings: FarmSettings) => invoke<void>("farm_configure", { settings }),
  mainPlayGet: (accountId: number) => invoke<import("./features/accounts/mainPlayTypes").MainPlayState>("main_play_get", { accountId }),
  mainPlayOptions: (accountId: number, value: import("./features/accounts/mainPlayTypes").MainPlayOptions) => invoke<void>("main_play_options", { accountId, value }),
  mainGameSave: (accountId: number, universeId: number, profile: import("./features/accounts/mainPlayTypes").MainGameProfile | null) => invoke<void>("main_game_save", { accountId, universeId, profile }),
  mainPlayQuiet: () => invoke<boolean>("main_play_quiet"),
  mainPrefs: (accountId: number) => invoke<import("./bindings/MainPrefs").MainPrefs>("main_prefs", { accountId }),
  mainSavePrefs: (accountId: number, settings: import("./bindings/MainPrefs").MainPrefs) => invoke<boolean>("main_save_prefs", { accountId, settings }),
  farmAudio: (id: string, change: AudioChange | null) => invoke<AudioLevel>("farm_audio", { id, change }),
  diskUsage: () => invoke<DiskUsage>("disk_usage"),
  diskCleanup: (cache: boolean, logs: boolean) => invoke<DiskUsage>("disk_cleanup", { cache, logs }),
  selfUpdateCheck: () => invoke<AppUpdate>("self_update_check"),
  /** Native code selects the owned release and verifies its signature before any install. */
  selfUpdateInstall: () => invoke<void>("self_update_install"),
  /** Public device-flow state only; tokens never cross the native bridge. */
  updateAuthStatus: () => invoke<UpdateAuth>("update_auth_status"),
  updateAuthStart: () => invoke<UpdateAuth>("update_auth_start"),
  updateAuthPoll: () => invoke<UpdateAuth>("update_auth_poll"),
  updateAuthDisconnect: () => invoke<UpdateAuth>("update_auth_disconnect"),
  /** Acknowledge loaded UI and data after a managed update; consume its result once, if present. */
  updateHealthReady: () => invoke<{ status: string; message: string } | null>("update_health_ready"),
  dataDirInfo: () => invoke<DataDir>("data_dir_info"),
  dataDirOpen: () => invoke<void>("data_dir_open"),
  /** Copies the database to `path` and restarts UnknownAlt to use it (resolves only on failure). */
  dataDirMove: (path: string) => invoke<void>("data_dir_move", { path }),
  /** UnknownAlt's own log folder (data folder\logs) in Explorer. */
  logsOpen: () => invoke<void>("logs_open"),
  /** The last lines of UnknownAlt.log, oldest first. */
  debugTail: (lines: number) => invoke<string[]>("debug_tail", { lines }),
  backgroundSet: (path: string) => invoke<void>("background_set", { path }),
  backgroundClear: () => invoke<void>("background_clear"),
  backgroundGet: () => invoke<ArrayBuffer>("background_get"),
  /** Deletes Roblox client logs over a day old or 50 MB, never a running client's. */
  logsClean: () => invoke<LogsCleaned>("logs_clean"),
  browserDataReset: () => invoke<boolean>("browser_data_reset"),
  /** Windows shuts down in `inSecs` or at `atMs` (1 min to 7 days); the deadline (Unix ms). */
  shutdownSchedule: (when: { atMs?: number; inSecs?: number }, closeClients: boolean) =>
    invoke<number | null>("shutdown_schedule", { atMs: when.atMs ?? null, inSecs: when.inSecs ?? null, closeClients }),
  shutdownCancel: () => invoke<number | null>("shutdown_cancel"),
  /** The deadline of the shutdown UnknownAlt scheduled, or null. */
  shutdownStatus: () => invoke<number | null>("shutdown_status"),

  /** Whether a Public network is connected; app://network sends changes. */
  networkStatus: () => invoke<NetworkStatus>("network_status"),

  settingsGet: () => invoke<Settings>("settings_get"),
  settingsSet: (patch: SettingsPatch) => invoke<Settings>("settings_set", { patch }),
};

export const events = {
  onNotificationOpen: (f: (id: string) => void): Promise<UnlistenFn> => listen<string>("notification://open", ({ payload }) => f(payload)),
  onAccountsChanged: (f: () => void): Promise<UnlistenFn> => listen("accounts://changed", f),
  onVaultLocked: (f: () => void): Promise<UnlistenFn> => listen("vault://locked", f),
  onInstancesChanged: (f: () => void): Promise<UnlistenFn> => listen("instances://changed", f),
  onNotice: (f: (n: Notice) => void): Promise<UnlistenFn> => listen<Notice>("app://notice", (e) => f(e.payload)),
  /** The backend changed a setting by itself (the tray's Anti-AFK tick). */
  onSettingsChanged: (f: () => void): Promise<UnlistenFn> => listen("settings://changed", f),
  /** The tray's Play all again was picked. */
  onPlayAgain: (f: () => void): Promise<UnlistenFn> => listen("app://play-again", f),
  /** The window was closed while UnknownAlt looks after running clients: ask whether to quit. */
  onCloseAsk: (f: () => void): Promise<UnlistenFn> => listen("app://close-ask", f),
  /** UnknownAlt was opened with a `unknownalt://` link: `api.takePendingLink` has it. */
  onOpenLink: (f: () => void): Promise<UnlistenFn> => listen("app://open-link", f),
  onLog: (f: (r: LogRecord) => void): Promise<UnlistenFn> => listen<LogRecord>("log://log", (e) => f(e.payload)),
  onBulkProgress: (f: (p: BulkProgress) => void): Promise<UnlistenFn> => listen<BulkProgress>("bulk://progress", (e) => f(e.payload)),
  /** The client or its versions changed (version check at start and every 30 min, an install). */
  onRobloxClient: (f: (c: RobloxClient) => void): Promise<UnlistenFn> => listen<RobloxClient>("roblox://client", (e) => f(e.payload)),
  onAppUpdate: (f: (u: AppUpdate) => void): Promise<UnlistenFn> => listen<AppUpdate>("app://update", (e) => f(e.payload)),
  onTunerAlert: (f: (alert: string) => void): Promise<UnlistenFn> => listen<string>("tuner://alert", (e) => f(e.payload)),
  onRobloxInstall: (f: (p: InstallProgress) => void): Promise<UnlistenFn> => listen<InstallProgress>("roblox://install", (e) => f(e.payload)),
  /** Joined or left a Public network (checked every 10 s). */
  onNetwork: (f: (n: NetworkStatus) => void): Promise<UnlistenFn> => listen<NetworkStatus>("app://network", (e) => f(e.payload)),
};
