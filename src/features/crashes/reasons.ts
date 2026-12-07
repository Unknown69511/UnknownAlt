import { t, type Key } from "../../i18n";

export function disconnectExplanation(reason?: string | null) {
  if (!reason) return null;
  const number = Number(reason.trim().replace(/ \([^)]*\)$/, "").split(/\s+/).at(-1));
  let key: Key | undefined;
  if ([17, 260, 261, 262, 266, 277, 279].includes(number)) key = "disconnect.connection";
  else if ([264, 273].includes(number)) key = "disconnect.elsewhere";
  else if ([271, 274, 275, 288, 610].includes(number)) key = "disconnect.server";
  else if (number === 278) key = "disconnect.idle";
  else if (number === 524 || number === 600) key = "disconnect.restricted";
  else if (number === 529) key = "disconnect.service";
  else if (number >= 769 && number <= 773) key = "disconnect.teleport";
  return key ? t(key) : null;
}
