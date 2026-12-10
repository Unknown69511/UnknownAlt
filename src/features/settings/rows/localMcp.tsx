import "./localMcp.css";
import { useState } from "react";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { api } from "../../../api";
import { t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { Select } from "../../../ui/Field";
import { Dialog } from "../../../ui/Dialog";
import { friendly, toast, toastError } from "../../../ui/Toast";
import { useLogStream } from "../../debug/useLogStream";
import { SettingRow } from "../kit/SettingRow";

type Connection = { url: string; headers: { Authorization: string } };
const FORMATS = [
  { value: "codex", label: "Codex" },
  { value: "vscode", label: "VS Code" },
  { value: "claude", label: "Claude Code" },
  { value: "other", label: "Streamable HTTP" },
] as const;
type Format = typeof FORMATS[number]["value"];

const EXAMPLE: Connection = {
  url: "http://127.0.0.1:52000/mcp",
  headers: { Authorization: "Bearer EXAMPLE_TOKEN" },
};
const READ_PROMPT = "Show my running UnknownALT clients.";

function setup(format: Format, connection: Connection) {
  const { url, headers } = connection;
  switch (format) {
    case "codex":
      return `[mcp_servers.unknownalt]\nurl = ${JSON.stringify(url)}\nhttp_headers = { Authorization = ${JSON.stringify(headers.Authorization)} }`;
    case "vscode":
      return JSON.stringify({ servers: { unknownalt: { type: "http", url, headers } } }, null, 2);
    case "claude":
      return `claude mcp add --transport http unknownalt "${url}" --header "Authorization: ${headers.Authorization}"`;
    case "other":
      return JSON.stringify(connection, null, 2);
  }
}

export function LocalMcpRow() {
  const [format, setFormat] = useState<Format>("codex");
  const [busy, setBusy] = useState(false);
  const copy = async () => {
    setBusy(true);
    try {
      const connection: Connection = JSON.parse(await api.localMcpConnection());
      await writeText(setup(format, connection));
      toast(t("mcp.copied"));
    } catch (error) {
      toastError(error);
    } finally {
      setBusy(false);
    }
  };
  return <SettingRow id="localMcpConnection">
    <div className="mcp-copy">
      <Select aria-label={t("mcp.format")} value={format} onChange={setFormat} options={FORMATS} />
      <Button size="sm" icon="copy" busy={busy} onClick={() => void copy()}>{t("mcp.copy")}</Button>
    </div>
  </SettingRow>;
}

const AGENT_LOG = /(?:^|\s)Local MCP: (accounts|clients|activity|client_window) (completed|refused or failed)$/;

function LocalMcpActivity() {
  const log = useLogStream(false);
  const rows = log.lines.flatMap(({ id, text }) => {
    const match = AGENT_LOG.exec(text);
    return match ? [{ id, tool: match[1], ok: match[2] === "completed" }] : [];
  }).slice(-25).reverse();

  if (log.error) return <div className="mcp-copy" role="alert">
    <p>{friendly(log.error)}</p>
    <Button size="sm" onClick={log.retry}>{t("common.retry")}</Button>
  </div>;
  if (log.loading) return <p role="status">{t("common.loading")}</p>;
  if (!rows.length) return <p>{t("mcp.noActivity")}</p>;
  return <ul className="mcp-activity">
    {rows.map(({ id, tool, ok }) => <li key={id}>
      <code>{tool}</code>
      <span>{t(ok ? "mcp.completed" : "mcp.refused")}</span>
    </li>)}
  </ul>;
}

export function LocalMcpActivityRow() {
  const [open, setOpen] = useState(false);
  return <SettingRow id="localMcpActivity">
    <Button size="sm" icon="clock" onClick={() => setOpen(true)}>{t("mcp.viewActivity")}</Button>
    <Dialog open={open} title={t("mcp.activity")} width={480} onClose={() => setOpen(false)}>
      <div className="dlg-body">{open && <LocalMcpActivity />}</div>
    </Dialog>
  </SettingRow>;
}

const SCREENSHOTS = {
  enable: new URL("./mcp-guide/permissions.png", import.meta.url).href,
  copy: new URL("./mcp-guide/copy.png", import.meta.url).href,
  test: new URL("./mcp-guide/test.png", import.meta.url).href,
  activity: new URL("./mcp-guide/activity.png", import.meta.url).href,
};

function McpGuide() {
  const [format, setFormat] = useState<Format>("codex");
  const copyPrompt = () => writeText(READ_PROMPT).then(() => toast(t("mcp.promptCopied")), toastError);

  return <ol className="mcp-guide">
    <li>
      <h3>{t("mcp.guideEnable")}</h3>
      <p>{t("mcp.guidePermissions")}</p>
      <img src={SCREENSHOTS.enable} alt={t("mcp.guideEnableAlt")} loading="lazy" />
    </li>
    <li>
      <h3>{t("mcp.guideConnect")}</h3>
      <p>{t("mcp.guideConnectHint")}</p>
      <img src={SCREENSHOTS.copy} alt={t("mcp.guideCopyAlt")} loading="lazy" />
      <Select aria-label={t("mcp.format")} value={format} onChange={setFormat} options={FORMATS} />
      <p>{t(`mcp.guideClient.${format}`)}</p>
      <pre><code>{setup(format, EXAMPLE)}</code></pre>
      <p>{t("mcp.guidePrivate")}</p>
    </li>
    <li>
      <h3>{t("mcp.guideTest")}</h3>
      <p>{t("mcp.guideTestHint")}</p>
      <img src={SCREENSHOTS.test} alt={t("mcp.guideTestAlt")} loading="lazy" />
      <div className="mcp-copy">
        <code>{READ_PROMPT}</code>
        <Button size="sm" icon="copy" onClick={() => void copyPrompt()}>{t("common.copy")}</Button>
      </div>
    </li>
    <li>
      <h3>{t("mcp.guideReview")}</h3>
      <p>{t("mcp.guideReviewHint")}</p>
      <img src={SCREENSHOTS.activity} alt={t("mcp.guideActivityAlt")} loading="lazy" />
    </li>
  </ol>;
}

export function LocalMcpGuideRow() {
  return <SettingRow id="localMcpGuide" more={<McpGuide />} />;
}
