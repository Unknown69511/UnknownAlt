import "./performance.css";
import { useRef } from "react";
import { motion } from "motion/react";
import { fmtNum, t } from "../../i18n";
import { Icon } from "../../ui/Icon";
import { SPRING, TWEEN } from "../../ui/motion";
import { useJumpTarget } from "../settings/jump";

export function PerformanceCard({ title, description, facts, shown = facts.length, active, onPick, jumpId, disabled }: {
  title: string;
  description: string;
  facts: string[];
  shown?: number;
  active: boolean;
  onPick: () => void;
  jumpId?: string;
  disabled?: boolean;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  useJumpTarget(jumpId ?? "", ref, jumpId !== undefined);
  const rest = facts.length - shown;
  return (
    <button ref={ref} type="button" className="btn preset" data-active={active || undefined} aria-haspopup="dialog" disabled={disabled} onClick={onPick}>
      <span className="perf-preset-head">
        <span className="section-title">
          {title}
          {active && <span className="sr-only"> {t("performance.inUse")}</span>}
        </span>
        <span aria-hidden="true" className="tick tick-round">
          <motion.span className="grid" initial={false} animate={active ? { scale: 1, opacity: 1 } : { scale: 0.4, opacity: 0 }} transition={active ? SPRING.snappy : TWEEN.exit}>
            <Icon name="check" size={14} />
          </motion.span>
        </span>
      </span>
      <span className="text-fg-2">{description}</span>
      <span className="perf-preset-facts">
        {facts.slice(0, shown).map((fact) => <span key={fact}>{fact}</span>)}
        {rest > 0 && <>
          <span aria-hidden="true" className="text-fg-3">+{fmtNum(rest)}</span>
          <span className="sr-only">{facts.slice(shown).join(". ")}</span>
        </>}
      </span>
    </button>
  );
}
