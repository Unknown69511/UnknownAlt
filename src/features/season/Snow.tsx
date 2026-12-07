import type { CSSProperties } from "react";
import { useReducedMotionFlag } from "../../ui/motion/reduced";
import "./snow.css";

const flakes = Array.from({ length: 16 }, (_, i) => ({
  "--x": `${(((i + 1) * 61.8) % 100).toFixed(1)}%`,
  "--size": `${2 + i % 4}px`,
  "--fall": `${13 + ((i * 7) % 17)}s`,
  "--delay": `-${(i * 11) % 27}s`,
  "--drift": `${i % 2 ? 24 : -24}px`,
  "--opacity": 0.2 + (i % 3) * 0.13,
}) as CSSProperties);

export function Snow({ moving }: { moving: boolean }) {
  const reduced = useReducedMotionFlag();
  if (reduced) return null;
  return <div className="season-snow" data-hold={!moving || undefined} aria-hidden="true">
    {flakes.map((style, i) => <i key={i} style={style} />)}
  </div>;
}

export function Snowflake() {
  return <svg className="season-logo" viewBox="0 0 64 64" width="120" height="120" aria-hidden="true">
    <g fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
      {[0, 60, 120, 180, 240, 300].map((angle) =>
        <path key={angle} transform={`rotate(${angle} 32 32)`} d="M32 25V6M25 12l7 7 7-7" />)}
      <path d="M32 25l6 3.5v7L32 39l-6-3.5v-7z" />
    </g>
  </svg>;
}
