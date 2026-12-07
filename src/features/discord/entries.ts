import type { Entry } from "../settings/registry";
import { RANGES } from "../../ui/ranges";

const events = { view: "discord", group: "discord.events" } as const;
const ev = (key: "launch" | "crash" | "hang" | "disconnect" | "restart" | "memRestart" | "breaker" | "batchDone" | "signIn" | "throttle" | "update" | "pc" | "dailyReport", label: Entry["label"], hint: Entry["label"]): Entry => ({
  id: `ev.${key}`,
  place: events,
  label,
  hint,
  field: `discord.${key}`,
  control: { kind: "switch" },
});

const rpcPlace = { view: "discord" } as const;
const rpcOn = (c: { s: { discordPresence: boolean } }) => c.s.discordPresence;

/** Discord's settings for the settings registry (search, jumps, rows), in screen order. */
export const DISCORD_ENTRIES: readonly Entry[] = [
  { id: "presence", place: rpcPlace, label: "settings.discord", hint: "discord.presenceShort", more: "settings.discordHint", field: "discordPresence", control: { kind: "switch" }, aliases: ["rich presence", "status"] },
  {
    id: "rpcLooks", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.look", hint: "discord.rpc.lookHint", field: "discordRpc.look",
    control: { kind: "segmented", options: [
      { value: "default", label: "discord.rpc.lookDefault" },
      { value: "idle", label: "discord.rpc.lookIdle" },
      { value: "minimal", label: "discord.rpc.lookMinimal" },
    ] },
    aliases: ["rich presence", "preset", "idle"],
  },
  {
    id: "rpcImage", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.image", hint: "discord.rpc.imageHint", field: "discordRpc.image",
    control: { kind: "segmented", options: [
      { value: "logo", label: "discord.rpc.imgLogo" },
      { value: "game", label: "discord.rpc.imgGame" },
    ] },
    aliases: ["rich presence", "picture", "icon", "logo"],
  },
  { id: "webhook", place: rpcPlace, label: "discord.webhook", control: { kind: "custom" }, aliases: ["url", "channel", "alerts", "notifications"] },
  {
    id: "ping", place: { view: "discord" }, label: "discord.ping", hint: "discord.pingHint", field: "discord.ping",
    control: { kind: "text", placeholder: "settings.placeholderOff", size: "md" }, aliases: ["mention", "notify", "user id", "role"],
  },
  {
    id: "pingLevel", place: { view: "discord" }, label: "discord.pingLevel", hint: "discord.pingLevelHint", field: "discord.pingLevel",
    control: {
      kind: "segmented",
      label: "discord.pingLevel",
      options: [
        { value: "urgent", label: "discord.pingUrgent" },
        { value: "warnings", label: "discord.pingWarnings" },
      ],
    },
    aliases: ["mention", "notify", "severity", "urgent", "warnings"],
  },
  ev("launch", "discord.evLaunch", "discord.evLaunchHint"),
  ev("crash", "discord.evCrash", "discord.evCrashHint"),
  ev("hang", "discord.evHang", "discord.evHangHint"),
  ev("disconnect", "discord.evDisconnect", "discord.evDisconnectHint"),
  ev("signIn", "discord.evSignIn", "discord.evSignInHint"),
  ev("restart", "discord.evRestart", "discord.evRestartHint"),
  ev("memRestart", "discord.evMemRestart", "discord.evMemRestartHint"),
  ev("breaker", "discord.evBreaker", "discord.evBreakerHint"),
  ev("batchDone", "discord.evBatchDone", "discord.evBatchDoneHint"),
  ev("throttle", "discord.evThrottle", "discord.evThrottleHint"),
  ev("update", "discord.evUpdate", "discord.evUpdateHint"),
  ev("pc", "discord.evPc", "discord.evPcHint"),
  ev("dailyReport", "discord.dailyReport", "discord.dailyReportHint"),
  {
    id: "statusSummary", place: events, label: "discord.statusSummary", hint: "discord.statusSummaryHint", field: "discord.statusEveryMin",
    control: { kind: "offOrValue", ...RANGES.statusEveryMin, unit: "settings.unit.minutes", short: "settings.unit.min" }, aliases: ["report", "ram", "cpu"],
  },
];
