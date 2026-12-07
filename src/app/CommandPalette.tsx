import { useId, useMemo, useState } from "react";
import { useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type AccountSummary, type Favourite, type GameInfo, type Settings, type VaultStatus } from "../api";
import { gameOptions, qk, useFavourites, useInstances } from "../data";
import { t, type Key } from "../i18n";
import { Dialog } from "../ui/Dialog";
import { Input } from "../ui/Field";
import { Icon, type IconName } from "../ui/Icon";
import { toastError } from "../ui/Toast";
import { accountName, Avatar } from "../features/accounts/shared";
import { isLive } from "../features/launch/Running";
import { targetPlace } from "../features/launch/target";
import { AREAS, settingsCategory } from "../features/settings/areas";
import { jumpTo } from "../features/settings/jumpTo";
import { fold, placeNames, search } from "../features/settings/search";
import { playTarget, SECTION_ICON, SECTION_VIEW, VIEW_NAME, type Section, type View } from "./navigation";

const CATEGORIES = {
  pages: "palette.pages",
  actions: "launch.running.actions",
  accounts: "app.nav.accounts",
  settings: "app.nav.settings",
  clients: "monitor.clients",
  favourites: "mainLauncher.favourites",
  recent: "launch.recent",
} as const satisfies Record<string, Key>;
type Category = keyof typeof CATEGORIES;
type Item = { id: string; label: string; detail?: string; category: Category; icon: IconName; account?: AccountSummary; art?: string | null; run: () => void };

const VIEW_ICONS = Object.fromEntries((Object.keys(SECTION_VIEW) as Section[]).map((section) =>
  [SECTION_VIEW[section], SECTION_ICON[section]],
)) as Record<Exclude<View, "settings">, IconName>;
const viewIcon = (view: View): IconName => view === "settings" ? "settings" : VIEW_ICONS[view];
const areaIcon = new Map(AREAS.map((area) => [area.id, area.icon]));
const LIMITS: Record<Category, number> = { pages: 16, actions: 4, accounts: 8, settings: 12, clients: 6, favourites: 7, recent: 6 };

function ResultArt({ item }: { item: Item }) {
  const [failed, setFailed] = useState<string | null>(null);
  if (item.account) return <Avatar account={item.account} size={28} />;
  return <span aria-hidden="true" className="grid size-7 shrink-0 place-items-center overflow-hidden rounded-md bg-hover text-fg-2">
    {item.art && item.art !== failed
      ? <img src={item.art} alt="" loading="lazy" decoding="async" className="size-full object-cover" onError={() => setFailed(item.art!)} />
      : <Icon name={item.icon} size={16} />}
  </span>;
}

export function CommandPalette({ settings, vault, accounts, onClose, onView, onAccount, onFavourite, onAdd }: {
  settings: Settings;
  vault: VaultStatus;
  accounts: AccountSummary[];
  onClose: () => void;
  onView: (view: View) => void;
  onAccount: (id: number) => void;
  onFavourite: (f: Favourite) => void;
  onAdd: () => void;
}) {
  const qc = useQueryClient();
  const id = useId();
  const [text, setText] = useState("");
  const [active, setActive] = useState(0);
  const recent = useQuery({ queryKey: ["playtime"], queryFn: api.playtimeList, staleTime: 60_000 }).data;
  const favourites = useFavourites().data;
  const clients = useInstances().data;
  const recents = useMemo(() => {
    const places = new Map<number, number>();
    for (const row of recent ?? []) places.set(row.placeId, Math.max(row.lastPlayed, places.get(row.placeId) ?? 0));
    return [...places].sort((a, b) => b[1] - a[1]).slice(0, 12).map(([place]) => place);
  }, [recent]);
  const artworkPlaces = useMemo(() => [...new Set([
    ...recents.slice(0, 6),
    ...(favourites ?? []).slice(0, 10).flatMap((f) => {
      const place = targetPlace(f.target);
      return place === null ? [] : [place];
    }),
    ...recents,
  ])].slice(0, 16), [favourites, recents]);
  // Fetch a bounded set of known games through the existing cache. Search text stays local.
  const gameInfo = useQueries({
    queries: artworkPlaces.map(gameOptions),
    combine: (results) => results.map((result) => result.data),
  });

  const base = useMemo(() => {
    const games = new Map(gameInfo.flatMap((game) => game ? [[game.placeId, game] as const] : []));
    const people = new Map(accounts.map((a) => [a.id, a]));
    const accountImage = (a: AccountSummary | undefined) => settings.streamerMode ? undefined : a;
    const person = (a: AccountSummary | undefined) => a ? accountName(a) : t("palette.client");
    const choices: Item[] = [
      ...(Object.keys(VIEW_NAME) as View[]).map((view): Item => ({
        id: view, label: t(VIEW_NAME[view]), category: "pages", icon: viewIcon(view), run: () => onView(view),
      })),
      { id: "add", label: t("accounts.add.title"), category: "actions", icon: "plus", run: onAdd },
      ...accounts.map((account): Item => ({
        id: `account-${account.id}`, label: person(account), category: "accounts", icon: "accounts", account: accountImage(account),
        detail: settings.streamerMode ? undefined : account.username, run: () => onAccount(account.id),
      })),
      ...(clients ?? []).filter(isLive).map((client): Item => {
        const account = people.get(client.accountId);
        return {
          id: `client-${client.id}`, label: person(account), category: "clients", icon: "monitor", account: accountImage(account),
          run: () => void api.instanceShow(client.id, "focus").catch(toastError),
        };
      }),
      ...(favourites ?? []).map((favourite): Item => {
        const place = targetPlace(favourite.target);
        const game = place === null ? undefined : games.get(place) ?? qc.getQueryData<GameInfo>(qk.game(place));
        return { id: `favourite-${favourite.id}`, label: favourite.name, category: "favourites", icon: "star", art: game?.iconUrl, run: () => onFavourite(favourite) };
      }),
      ...recents.map((placeId): Item => {
        const game = games.get(placeId);
        return {
          id: `recent-${placeId}`, label: game?.name ?? t("dashboard.place", { id: placeId }), category: "recent", icon: "clock", art: game?.iconUrl,
          run: () => playTarget({ kind: "place", placeId, launchData: null }),
        };
      }),
    ];
    return choices.map((item) => ({
      item, label: fold(item.label), match: fold(`${item.label} ${item.detail ?? ""} ${t(CATEGORIES[item.category])}`),
    }));
  }, [accounts, clients, favourites, gameInfo, onAccount, onAdd, onFavourite, onView, qc, recents, settings.language, settings.streamerMode]);

  const { groups, items } = useMemo(() => {
    const query = fold(text.trim());
    const words = query.split(/\s+/).filter(Boolean);
    const matches = query ? base.filter(({ match }) => words.every((word) => match.includes(word)))
      .sort((a, b) => Number(b.label.startsWith(query)) - Number(a.label.startsWith(query))) : base;
    const byCategory = new Map<Category, Item[]>();
    for (const { item } of matches) {
      const group = byCategory.get(item.category);
      if (group) group.push(item);
      else byCategory.set(item.category, [item]);
    }
    if (query) byCategory.set("settings", search(text, { s: settings, vault, background: !!qc.getQueryData(qk.background) }).flatMap((group) =>
      group.hits.map(({ row }): Item => ({
        id: `setting-${row.id}`, category: "settings", label: t(row.label), detail: placeNames(group.place)[0],
        icon: group.place.view === "settings" ? areaIcon.get(settingsCategory(group.place.area)) ?? "settings" : viewIcon(group.place.view),
        run: () => jumpTo(row.id),
      }))));
    const groups = (Object.keys(CATEGORIES) as Category[]).flatMap((category) => {
      const items = byCategory.get(category)?.slice(0, LIMITS[category]) ?? [];
      return items.length ? [{ category, items }] : [];
    });
    return { groups, items: groups.flatMap((group) => group.items) };
  }, [base, qc, settings, text, vault]);

  const picked = Math.min(active, items.length - 1);
  const run = (item: Item) => {
    onClose();
    item.run();
  };

  return <Dialog open title={t("palette.title")} width={560} onClose={onClose}>
    <div className="dlg-body flex min-h-0 flex-col gap-2">
      <Input data-autofocus leading="search" role="combobox" aria-label={t("palette.title")} aria-expanded={true} aria-autocomplete="list"
        aria-controls={id} aria-activedescendant={picked >= 0 ? `${id}-${items[picked].id}` : undefined}
        value={text} onChange={(e) => { setText(e.target.value); setActive(0); }}
        placeholder={t("palette.placeholder")} onKeyDown={(e) => {
          if (!items.length) return;
          if (e.key === "Enter") {
            e.preventDefault();
            run(items[picked]);
          } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            const next = (picked + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length;
            setActive(next);
            document.getElementById(`${id}-${items[next].id}`)?.scrollIntoView({ block: "nearest" });
          }
        }} />
      <div id={id} role="listbox" className="scroll min-h-0 max-h-[min(55vh,28rem)] overflow-auto">
        {groups.map((group) => {
          const heading = `${id}-group-${group.category}`;
          return <div key={group.category} role="group" aria-labelledby={heading} className="mb-1">
            <div id={heading} className="px-2 pb-1 pt-2 text-xs font-semibold text-fg-2">{t(CATEGORIES[group.category])}</div>
            {group.items.map((item) => {
              const selected = items[picked] === item;
              return <div key={item.id} id={`${id}-${item.id}`} role="option" aria-selected={selected}
                className={`menu-item min-h-10 flex gap-2.5 cursor-pointer ${selected ? "bg-hover" : ""}`}
                onMouseDown={(e) => e.preventDefault()} onClick={() => run(item)}>
                <ResultArt item={item} />
                <span className="min-w-0 flex-1 truncate">{item.label}</span>
                {item.detail && item.detail !== item.label && <span className="max-w-[38%] truncate text-xs text-fg-2">{item.detail}</span>}
              </div>;
            })}
          </div>;
        })}
      </div>
      {!items.length && <p role="status" className="text-fg-2">{t("palette.empty")}</p>}
    </div>
  </Dialog>;
}
