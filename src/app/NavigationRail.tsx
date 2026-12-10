import { useCallback, useId, useLayoutEffect, useRef, useState, type Ref } from "react";
import type { MoreToolsDisplay } from "../bindings/MoreToolsDisplay";
import { byOrder } from "../features/dashboard/homeLayout";
import { isRtl } from "../i18n";
import { Icon } from "../ui/Icon";
import type { IslandGroup, IslandLeaf, IslandModel } from "../ui/island/model";
import { MenuItem, Popover, useAnchor } from "../ui/Popover";
import { useNavigationSwap } from "./useNavigationSwap";

export function NavigationRail({ model, moreToolsDisplay, ref }: { model: IslandModel; moreToolsDisplay: MoreToolsDisplay; ref: Ref<HTMLElement> }) {
  const scrollArea = useRef<HTMLDivElement>(null);
  const [fitsInline, setFitsInline] = useState(false);
  const baseRows = model.main.length + model.groups.length;
  const toolRows = model.groups.reduce((count, group) => count + group.children.length, 0);

  useLayoutEffect(() => {
    const list = scrollArea.current;
    const shell = list?.closest<HTMLElement>(".shell");
    const button = list?.querySelector<HTMLElement>(".navigation-rail-item");
    if (!list || !shell || !button) return;
    const measure = () => {
      const { rowGap } = getComputedStyle(list);
      const rows = baseRows + toolRows;
      const height = rows * button.offsetHeight + (rows - 1) * parseFloat(rowGap);
      // Leave enough room for the account list and page beside the navigation rail.
      setFitsInline(shell.clientWidth >= 1024 && list.clientHeight >= Math.ceil(height));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(list);
    observer.observe(shell);
    return () => observer.disconnect();
  }, [baseRows, toolRows]);

  const inline = moreToolsDisplay === "inline" || (moreToolsDisplay === "auto" && fitsInline);
  return (
    <nav ref={ref} className="navigation-rail" aria-label={model.label}>
      <div ref={scrollArea} className="navigation-rail-scroll">
        {byOrder(model.main, model.mainOrder.ids).map((leaf) => <RailPage key={leaf.id} leaf={leaf} />)}
        {model.groups.map((group) => <RailGroup key={group.id} group={group} inline={inline} />)}
      </div>
      <div className="navigation-rail-end">
        {model.end.map((leaf) => <RailPage key={leaf.id} leaf={leaf} />)}
      </div>
    </nav>
  );
}

function RailPage({ leaf }: { leaf: IslandLeaf }) {
  return (
    <button type="button" className="wc navigation-rail-item" aria-label={leaf.label} data-tip={leaf.label}
      data-tip-kbd={leaf.shortcut} aria-current={leaf.current ? "page" : undefined} onClick={leaf.onSelect}>
      <Icon name={leaf.icon} />
    </button>
  );
}

const toolsEnterFrom = (mode: "inline" | "menu") =>
  mode === "inline" ? "0 -4px" : isRtl() ? "5px 0" : "-5px 0";

function RailGroup({ group, inline: prefersInline }: { group: IslandGroup; inline: boolean }) {
  const id = useId();
  const anchor = useAnchor();
  const trigger = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const active = group.children.find((leaf) => leaf.current);
  const items = byOrder(group.children, group.order?.ids ?? []);
  const getList = useCallback(() => document.getElementById(id), [id]);
  const { shown, changed } = useNavigationSwap(prefersInline ? "inline" : "menu", getList, toolsEnterFrom, open);
  const inline = shown === "inline";

  useLayoutEffect(() => {
    if (!changed || !open) return;
    if (inline) trigger.current?.focus({ preventScroll: true });
    else document.getElementById(id)?.showPopover({ source: trigger.current ?? undefined });
  }, [changed, id, inline, open]);

  return (
    <div className="navigation-rail-group">
      <button ref={trigger} type="button" className="wc navigation-rail-item" aria-label={group.label} data-tip={group.label}
        aria-current={active && !open ? "page" : undefined} aria-haspopup={inline ? undefined : "menu"}
        aria-expanded={open} aria-controls={id} popoverTarget={inline ? undefined : id} style={anchor.style}
        onClick={inline ? () => setOpen((wasOpen) => !wasOpen) : undefined}>
        <Icon name={open ? group.icon : active?.icon ?? group.icon} />
      </button>
      {inline ? (
        <div key="inline" id={id} className="navigation-rail-expansion" data-open={open || undefined} inert={!open}
          style={open && changed ? { transition: "none" } : undefined}>
          <div className="navigation-rail-expansion-clip">
            <div className="navigation-rail-tool-list">
              {items.map((leaf) => <RailPage key={leaf.id} leaf={leaf} />)}
            </div>
          </div>
        </div>
      ) : (
        <Popover key="menu" id={id} anchor={anchor.name} placement="beside" role="menu" label={group.label} onToggle={setOpen} className="navigation-tools-menu"
          style={open && changed ? { transition: "none", scale: 1 } : undefined}>
          {items.map((leaf) => (
            <MenuItem key={leaf.id} icon={leaf.icon} kbd={leaf.shortcut} current={leaf.current} onSelect={leaf.onSelect}>{leaf.label}</MenuItem>
          ))}
        </Popover>
      )}
    </div>
  );
}
