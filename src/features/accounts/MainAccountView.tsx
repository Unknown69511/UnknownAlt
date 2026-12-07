import { useEffect, useRef, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type AccountSummary, type Favourite, type LaunchTarget } from "../../api";
import { reauthenticate } from "./reauth";
import { qk, useFavourites, useGame, useInstances, useMultiStatus } from "../../data";
import { t } from "../../i18n";
import { Button, IconButton } from "../../ui/Button";
import { ConfirmDialog } from "../../ui/Dialog";
import { Input } from "../../ui/Field";
import { Icon } from "../../ui/Icon";
import { toastError } from "../../ui/Toast";
import { removeWithUndo } from "../../ui/undoRemoval";
import { count, useDiscovery, useGameSearch } from "../discover/catalog";
import type { PublicGame } from "../discover/types";
import { FavIcon } from "../launch/Favourites";
import { MultiNotice } from "../launch/MultiNotice";
import { JoinDialog } from "../launch/JoinDialog";
import { launchOne, useLaunchStep } from "../launch/launchQueue";
import { RecentGames } from "../launch/RecentGames";
import { STATES } from "../launch/Running";
import { ServerDrawer } from "../launch/ServerDrawer";
import { TargetField } from "../launch/TargetField";
import { draftFor, EMPTY_DRAFT, resolveTarget, targetPlace } from "../launch/target";
import { MainAccountSection } from "./MainAccountSection";
import { MainPlaySettings, type GameProfileTarget } from "./MainPlaySettings";
import { MainPerformance } from "./MainPerformance";

const placeTarget = (placeId: number): LaunchTarget => ({ kind: "place", placeId, launchData: null });

export function MainAccountView({ accounts, onAdd }: { accounts: AccountSummary[]; onAdd: () => void }) {
  const main = accounts.find((a) => a.main);
  return <main className="scroll flex-1 min-w-0 page flex flex-col gap-4">
    <h1 className="page-title">{t("accounts.main.title")}</h1>
    <MainAccountSection accounts={accounts} onAdd={onAdd} heading="mainSections.account" />
    {main && <Launcher key={main.userId} account={main} />}
  </main>;
}

function Launcher({ account }: { account: AccountSummary }) {
  const [draft, setDraft] = useState(EMPTY_DRAFT);
  const mounted = useRef(false);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const [search, setSearch] = useState("");
  const [term, setTerm] = useState("");
  const [shown, setShown] = useState(12);
  const [friends, setFriends] = useState(false);
  const [editGame, setEditGame] = useState<GameProfileTarget | null>(null);
  const [servers, setServers] = useState(false);
  const [pendingMove, setPendingMove] = useState<LaunchTarget | null>(null);
  const [close, setClose] = useState(false);
  const [working, setWorking] = useState(false);
  const qc = useQueryClient();
  const list = useInstances().data ?? [];
  const current = list.find((i) => i.accountId === account.id && i.state !== "exited");
  const active = useGame(current?.placeId ?? null).data;
  const canPlay = account.status === "valid";
  const multi = useMultiStatus().data;
  const altsRunning = list.some((i) => i.accountId !== account.id && i.state !== "exited");
  const launchStep = useLaunchStep();
  const ready = canPlay && !working && !launchStep && !multi?.blockedBy.length && (!altsRunning || !!multi?.active);
  const fav = useFavourites().data ?? [];
  const mainFavourites = fav.filter((f) => f.accountIds.includes(account.id));
  const catalog = useDiscovery(!term);
  const results = useGameSearch(term);
  const source = term ? results : catalog;
  const games = term ? results.data?.games ?? [] : catalog.data?.snapshot.games ?? [];
  const place = draft.parsed?.text === draft.text && draft.parsed.value.kind === "target" ? targetPlace(draft.parsed.value.target) : null;

  const run = (target: LaunchTarget) => {
    if (!ready) return;
    if (current) setPendingMove(target);
    else void launchOne(account, target);
  };
  const readLink = async () => {
    if (!ready) return;
    setWorking(true);
    try {
      const target = await resolveTarget(draft, setDraft);
      if (mounted.current) run(target);
    }
    catch (e) { toastError(e); }
    finally { setWorking(false); }
  };
  const favourite = useMutation({
    mutationFn: async (game: PublicGame) => {
      const saved = qc.getQueryData<Favourite[]>(qk.favourites) ?? mainFavourites;
      const prior = saved.find((f) => f.accountIds.includes(account.id) && f.target.kind === "place" && f.target.placeId === game.rootPlaceId);
      if (prior && prior.accountIds.length > 1) {
        await api.favouriteSave({ ...prior, accountIds: prior.accountIds.filter((id) => id !== account.id) });
      } else if (prior) {
        removeWithUndo("favourites", [prior.id], t("launch.fav.deleted", { name: prior.name }), async () => {
          await api.favouriteRemove(prior.id);
          qc.setQueryData<Favourite[]>(qk.favourites, (list) => list?.filter((item) => item.id !== prior.id));
        });
      } else {
        await api.favouriteSave({ name: game.name, target: placeTarget(game.rootPlaceId), accountIds: [account.id], inTray: false });
      }
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: qk.favourites }),
  });

  return <>
    <section className="panel flex flex-wrap items-center gap-3 p-4">
      {active?.iconUrl && <img src={active.iconUrl} alt="" width={52} height={52} className="rounded-lg" />}
      <div className="min-w-0 flex-1">
        <h2 className="font-semibold truncate">{active?.name ?? (current?.placeId ? t("dashboard.place", { id: current.placeId }) : t("mainLauncher.noGame"))}</h2>
        <p className="text-sm text-fg-2" role="status">{current ? STATES[current.state][0] : t("home.acct.notRunning")}</p>
        {current?.note && <p className="text-sm text-fg-2">{current.note}</p>}
      </div>
      <div className="flex flex-wrap gap-2">
        {current && <Button size="md" icon="eye" disabled={working} onClick={() => void api.instanceShow(current.id, "focus").catch(toastError)}>{t("mainLauncher.focus")}</Button>}
        {current && <Button size="md" icon="x" disabled={working || !!launchStep} onClick={() => setClose(true)}>{t("mainLauncher.close")}</Button>}
        {!canPlay && <Button size="md" icon="signin" onClick={() => reauthenticate([account.id])}>{t("accounts.detail.signInAgain")}</Button>}
      </div>
    </section>
    <MainPerformance accountId={account.id} />
    <MainPlaySettings accountId={account.id} playing={current?.state === "inGame"} activeGame={active} selected={editGame} onSelect={setEditGame} />
    <section className="panel flex flex-col gap-3 p-4" aria-label={t("mainLauncher.join")}>
      <TargetField id="main-launch-link" draft={draft} setDraft={setDraft} disabled={!canPlay || working} />
      <div className="flex flex-wrap gap-2">
        <Button size="md" variant="primary" icon="play" disabled={!ready || !draft.text.trim()} onClick={() => void readLink()}>{t("app.nav.launch")}</Button>
        <Button size="md" icon="accounts" disabled={!ready} onClick={() => setFriends(true)}>{t("mainLauncher.friends")}</Button>
        <Button size="md" icon="servers" disabled={!canPlay || working} onClick={() => setServers(true)}>{t("play.browse")}</Button>
      </div>
      <MultiNotice wanted={altsRunning} />
      <RecentGames accountId={account.id} onPick={(id) => setDraft(draftFor(placeTarget(id)))} />
      {mainFavourites.length > 0 && <div className="flex flex-col gap-2">
        <h3 className="label">{t("mainLauncher.favourites")}</h3>
        <div className="flex flex-wrap gap-2">{mainFavourites.map((f) => <Button key={f.id} size="sm" onClick={() => setDraft(draftFor(f.target))}><FavIcon size={18} target={f.target} />{f.name}</Button>)}</div>
      </div>}
    </section>
    <section aria-label={t("mainLauncher.browse")} className="flex flex-col gap-3">
      <h2 className="section-title">{t("mainLauncher.browse")}</h2>
      <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); setShown(12); setTerm(search.trim()); if (search.trim() === term) void source.refetch(); }}>
        <Input className="flex-1 min-w-0" aria-label={t("mainLauncher.search")} placeholder={t("mainLauncher.search")} value={search} maxLength={300} onChange={(e) => setSearch(e.target.value)} />
        <Button size="md" type="submit" icon="search">{t("mainLauncher.searchButton")}</Button>
        {term && <Button size="md" type="button" onClick={() => { setSearch(""); setTerm(""); setShown(12); }}>{t("launch.clear")}</Button>}
      </form>
      {source.isPending && <p role="status">{t("common.loading")}</p>}
      {source.isError && <p role="status" className="text-fg-2">{t("mainLauncher.gamesError")}</p>}
      {!games.length && !source.isPending && !source.isError && <p className="text-fg-2">{t("mainLauncher.noResults")}</p>}
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {games.slice(0, shown).map((game) => {
          const image = game.thumbnail ?? game.icon;
          const saved = mainFavourites.some((f) => f.target.kind === "place" && f.target.placeId === game.rootPlaceId);
          const label = t(saved ? "mainLauncher.unsave" : "mainLauncher.save", { name: game.name });
          return <article key={game.universeId} className="panel overflow-hidden min-w-0 flex flex-col">
            {image ? <img src={image} alt="" loading="lazy" className="w-full aspect-video object-cover" /> : <div className="aspect-video grid place-items-center bg-surface-3"><Icon name="play" size={28} /></div>}
            <div className="p-3 flex flex-col gap-2 flex-1">
              <h3 className="font-semibold line-clamp-2">{game.name}</h3>
              <p className="text-sm text-fg-2">{t("mainLauncher.playing", { count: count(game.playing) })}</p>
              {game.description && <p className="text-sm text-fg-2 line-clamp-3" title={game.description}>{game.description}</p>}
              <div className="flex flex-wrap items-center gap-2 mt-auto pt-1">
                <Button size="md" icon="play" disabled={!ready} aria-label={t("mainLauncher.playGame", { name: game.name })} onClick={() => run(placeTarget(game.rootPlaceId))}>{t("app.nav.launch")}</Button>
                <IconButton icon="settings" label={t("mainPlay.profileFor", { name: game.name })} onClick={() => setEditGame(game)} />
                <IconButton icon="star" label={label} aria-pressed={saved} disabled={favourite.isPending} onClick={() => favourite.mutate(game)} />
                <Button size="md" icon="servers" disabled={!canPlay} onClick={() => { setDraft(draftFor(placeTarget(game.rootPlaceId))); setServers(true); }}>{t("mainLauncher.servers")}</Button>
              </div>
            </div>
          </article>;
        })}
      </div>
      {shown < games.length && <Button size="md" className="self-start" onClick={() => setShown((n) => n + 12)}>{t("mainLauncher.more")}</Button>}
    </section>

    <JoinDialog friendsOnly open={friends} account={account} accounts={[account]} onClose={() => setFriends(false)}
      onPick={(friend) => { setFriends(false); run({ kind: "followUser", userId: friend.userId }); }} />
    <ServerDrawer open={servers} onClose={() => setServers(false)} accounts={[account]} asker={account} count={1} seed={place ?? current?.placeId ?? null} onUse={setDraft} />
    <ConfirmDialog open={!!pendingMove}
      title={t("mainLauncher.switch")} text={t("mainLauncher.switchHint")} confirmLabel={t("app.nav.launch")}
      onClose={() => setPendingMove(null)}
      onConfirm={() => { if (pendingMove && ready) void launchOne(account, pendingMove, null, current?.id); setPendingMove(null); }} safe />
    <ConfirmDialog open={close} title={t("mainLauncher.close")} text={t("mainLauncher.closeHint")} confirmLabel={t("mainLauncher.close")}
      onClose={() => setClose(false)} onConfirm={() => {
        setClose(false);
        if (!current) return;
        setWorking(true);
        void api.instanceClose(current.id, false).catch(toastError).finally(() => setWorking(false));
      }} />
  </>;
}
