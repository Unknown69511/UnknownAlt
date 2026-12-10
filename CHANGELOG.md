# UnknownALT 1.2.25

- Fix launch blocks caused by an idle Roblox tray process. UnknownALT verifies live Player processes in the current Windows session, keeps sign-in protection for regular games including minimized windows, and rechecks on Retry or after Roblox exits.
- Add opt-in automatic installation in Settings → Updates. UnknownALT downloads and verifies the update in the background, waits until the app is idle and managed clients are closed, then restarts. Settings shows update progress and the last check.
- Add MAIN Tuner with Off, Watch and Auto modes, three targets, Quick Check and Find My Limit. Auto adjusts eligible background alts in steps. Optional Windows frame telemetry adds measured FPS, 1% lows, and a frame-time graph for MAIN.
- Add a Sidebar layout, a one-click layout switch next to Discord, and Auto, Inline list and Menu choices for More Tools. Navigation transitions follow the motion setting.
- Add opt-in local MCP with Read and Manage permissions, setup examples, and an agent activity view under Settings → Remote. Saved credentials stay in the vault.
- Show an action when Roblox requires account verification, and pause automatic attempts for that account until it can be used again.
- Confirm manual vault locking and keep the original background snow and winter startup logo with the existing Seasonal Touches schedule.

# UnknownALT 1.2.24

- Ctrl+K now groups pages, actions, accounts, settings, clients, favourites and recent games. Results use the matching app icons, Roblox game artwork or account avatars. Search stays local.
- The Windows updater fetches public assets from UnknownALT's official GitHub release URLs, retries failed background checks with backoff, and gives you a visible Retry update action. Installation still verifies the signed manifest and SHA-256 before replacing files.
- Reconnect can try the last confirmed public server after a connection loss. Optional stuck-launch recovery and coordinated Roblox client updates protect the Main Account, held clients and unrelated sessions.
- Client cards show scheduled close and restart countdowns. Related disconnect alerts are grouped, and Discord can send an opt-in daily report of aggregate activity.
- Undo offers a short grace period when removing accounts, groups and favourites. Favourites can carry an alt launch profile and apply it to other alt launches in the same game.
- Windows taskbar shortcuts open Home, Play, Main Account and Settings. Settings can check Windows power and memory and temporarily turn live previews off.
- Security Checkup can read Roblox moderation status for the saved account. Unknown or unavailable responses are shown as unconfirmed.
- Sign in to saved accounts in sequence while keeping aliases, groups and Main Account assignments. Open Roblox's official session controls from the account menu.
- Vault Activity, failed-password delays, Security Checkup and Streamer Mode add local controls for account privacy and security.
- Select and manage multiple alts, rename client windows, switch between clients with shortcuts and see launch progress in the taskbar. Bulk actions protect the Main Account.
- Set a time to close alts, optionally keep the PC awake and use Load Shield or high-memory protection. Monitor shows UnknownALT and Roblox resource use separately.
- Activity History keeps 14 days of local events with filters and CSV export. While You Were Away summarizes unattended client activity.
- Schedule and verify encrypted backups. Export portable settings and public game favourites without credentials, and review the app's external connections in About.
- Seasonal Touches offers Auto, On and Off. Auto runs November 30 through January 6. Frost is optional, and Brown remains the default for new installations. The splash and idle management polling are faster.

# UnknownALT 1.2.23

- Replace the old setup and tour with a four-step walkthrough for adding accounts, choosing a Main Account, reviewing performance profiles, and opening Roblox launch controls.
- Keep language, appearance, and vault options available without adding setup steps. Skip at any time or replay from Settings → About.
- Keep the walkthrough in place while account sign-in and profile dialogs are open. Improve keyboard focus, theme contrast, and small-window layouts.

# UnknownALT 1.2.22

- Add a dedicated Main Account launcher with game discovery, favorites, recent games, and friend joins through Roblox's privacy controls.
- Organize Main Account settings into dedicated cards for graphics, display, audio, Gaming Mode, launch protection, game profiles, and the performance overlay.
- Save per-game graphics, FPS targets, audio, and window options. Gaming Mode reduces background work, and Performance Protection makes pending alt launches wait for CPU and RAM headroom.
- Distinguish managed clients from a regular Roblox client, protect existing desktop login files during managed launches, and leave the Main Account open when closing alts.
- Separate internal beta numbering from public releases. The updater accepts a newer signed stable release, including the stable version that follows a matching beta.

# UnknownALT 1.2.21

- Simplify Discord Rich Presence to an enable switch, Quick Looks, and logo or game art. Use the Main Account’s game first, then the earliest selected eligible launch, with actual session duration and an alt count that excludes the Main Account.
- Select, change, or clear the Main Account from Home and Play, or mark an account from its menu. Show its badge in account lists and client views.

# UnknownALT 1.2.20

- Set Discord Rich Presence to Competing by default with “Managing ALTS,” “On an Adventure,” and updated website and community buttons.

# UnknownALT 1.2.15

- Added Ultra Alts with a 5 FPS target where supported, lowest graphics,
  previews off, and tighter Windows limits for background clients.
- Fixed hardware capacity estimates that showed zero on busy PCs. Reduced dashboard
  metrics polling and released cached preview resources when they are no longer needed.
- Matched the launch progress and running client indicators to the themed navigation buttons.
- Verify the original problem after every repair and show Detected, Repairing,
  Resolved or Failed with the next action. Apply a cooldown to failed attempts.
- Use per-account idle reminders without sending game input. Preserve the
  existing opt-ins and interval. Show why a reminder is paused or unavailable.
- Leave Roblox idle disconnects for manual rejoin. Other recovery settings
  continue to apply to crashes and eligible disconnects.

# UnknownALT 1.2.14

- Expanded Discord Rich Presence with activity types, idle text, placeholders, images,
  buttons, presets, and an in-app preview.
- Added a monitor picker and remembered account spots for Roblox layouts.
- Isolated human verification to affected accounts, added a Sign in again action,
  and stopped batch launches on Roblox rate limits.
- Added local VPN troubleshooting and scoped tray cleanup to verified child processes.
- Reduced background instance polling, idle preview work, and Discord reconnect attempts.

# UnknownALT 1.2.13

- Removed the Roblox Analytics pages, charts, creator reports, settings, and background collection. The app clears old Analytics caches and no longer contacts third-party analytics providers.
- Discover keeps Roblox search, rankings, and similar games. Existing saved games, followed-game alerts, and older game notifications carry over to Discover.
- Number Format is now in Appearance, and Rolimons values is in About.
- The signed Windows update preserves the account vault and existing settings.

# UnknownALT 1.2.9

- Historical charts keep loaded data, the selected metric, the date range,
  and zoom during refreshes. Late responses cannot replace newer readings.
- Merge recorded history by game, metric, and time bucket. Preserve recorded
  zeroes, show missing dates as gaps, and use each game's creation date for ranges.
- Cross-check recorded daily data from RoWatcher and CCUCheck. Show daily,
  weekly, and monthly averages, peaks, growth, and update comparisons.
- Add daily history tables with CSV export, exact hover values, grouped update
  markers, and locally observed icon and thumbnail history.
- Also includes the 1.2.7 and 1.2.8 analytics, studios, number format, and
  Farm Control Center changes. The in-app updater preserves existing accounts,
  encrypted vaults, settings, and watchlists.

# UnknownALT 1.2.6

- Rebuilt Roblox Analytics around individual game pages, public chart and genre
  views, player comparisons, CSV exports and a customizable creator dashboard.
- Discover adds observed player records, game previews and interactive player
  history. Game pages show public passes, badges, thumbnails and update dates.
- Added notification preferences and clickable history. On Windows, alerts can
  use native notifications while the app is in the background.
- Simplified Farm Control Center navigation and fixed official announcement
  image loading. The updater uses the UnknownALT mascot in the taskbar and
  reports verified backup progress with faster file validation.

# UnknownALT 1.2.5

- Added Discover with Roblox's trending and popular charts, local growth and
  underrated rankings, recent experience creation dates, category filters,
  watchlist actions and similar games.
- Added official Roblox Status with current service health, incident history,
  a saved offline view and optional in-app alerts.
- Fixed Analytics search results disappearing, added comparison timelines,
  and added game follow alerts and player activity around Roblox update dates.
- F11 toggles real fullscreen, including inside Browse on Windows. Escape
  restores the previous window placement.

# UnknownALT 1.2.2

- Farm Control Center brings together managed-client problems, recovery actions,
  CPU and RAM readings, a priority account, session alerts and the audio mixer.
- Storage Dashboard measures app data, database, logs and encrypted snapshots.
  Cleanup targets cached results and rotated app logs.
- Updates shows UnknownALT release notes, Roblox release notes and DevForum
  announcements with filters and unread status. The pinned updater controls
  Windows EXE installation and progress.
- Added Windows MSIX packaging and native archive build targets for macOS and
  Linux. The GitHub release includes the Windows EXE. Store certification and
  native macOS/Linux builds are pending. See [platform builds](docs/PLATFORMS.md).

## Reliability improvements included in 1.2.2

- Treat unconfirmed client exits separately from confirmed crashes. Match Windows
  fault records to both process ID and creation time; require an associated crash
  handler log before treating a nearby dump as crash evidence.
- Give slow initial launches two minutes before showing a stalled-launch diagnosis.
  Keep their windows open and recover the displayed state if they finish loading.
- Smart Troubleshooter checks local installation/runtime, recent errors, launch
  state and resource/pause conditions. Safe repairs are explicit; reinstalling Roblox
  requires confirmation, an encrypted data snapshot and no running Roblox clients.
- Create verified encrypted local snapshots before built-in application updates,
  retaining the five newest completed snapshots. Failed backups stop that update.
  Manual snapshots are available in Settings > Data. No private data is uploaded.
- Pause All and Resume All suspend/resume management without closing or suspending
  Roblox processes. Individual Take control choices remain intact.
- Smart Launch Queue waits for CPU/RAM headroom, uses stable recovery thresholds,
  and supports cancellation while paused. Configure it in Settings > Launching.

See [local safeguards](docs/LOCAL-SAFEGUARDS.md) for recovery limits and the
isolated verification procedure. Windows
Authenticode signing remains separate from the existing owner-signed update feed.

# UnknownALT 1.2.0

Ported from inspectsoftware/RoALT through `59b027b`, retaining the MIT license and
upstream notices. UnknownALT keeps its independent application identity, custom
mascot, Brown factory accent, Discord community and verified owner-controlled
release channel. Original authenticated vault/backup markers remain only for data
compatibility; they are not release feeds or visible branding.

- First-run language, appearance, protection and account setup, with a four-view
  tour; replay at Settings > About > Setup and tour.
- Take control per client suspends automation, CPU management and layout, restores
  and focuses its window, and unmutes it. Give control back by unticking it.
- Off/1 FPS previews, bounded nonblocking capture, slower background work and
  Windows 10 change-driven drawing. Off is recommended for busy PCs.
- Managed-client quit question, tray option, lock/sleep master-vault protection
  with the documented automation exception and locked-session anti-AFK alerts.
- Discord ping severity and Rich Presence visibility, timer, buttons and two
  template lines supporting {game} and {count}.
- Running-client limits for all, group defaults with override clearing, additional
  Roblox share/invite targets and key-recording/clearing hotkey controls.
- Removed unused private-server ownership/purchase and friend-request interfaces;
  keep private link joining, private server listing, Limiteds, account befriending
  and Browse purchase lock. Clips, Trades and Outfits are absent.
- Restricted isolated sign-in profile, restricted Browse, expiring exports with a
  protected current-user-only directory, and cookie cleanup on quit.
- Serialized settings updates, background backup restoration and language-safe
  pending crash restarts. Corrected F13/minimized-client anti-AFK explanation.
- News, Donate, Upstream and their background/supporter feeds remain absent.
- Log messages are sanitized before writing to disk or the UI. Public commits use
  Unknown69511, the GitHub no-reply address and UTC dates.

Windows Authenticode signing is not enabled. A SignPath Foundation application is
pending review; the independent update manifest signature is a different mechanism.
See docs/BUILD.md for build, verification and release instructions.
