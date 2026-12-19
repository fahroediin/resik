import { useState, type PointerEvent } from "react";
import { formatPercent } from "../lib/format";
import { SAMPLE_SECONDS, WINDOW_SECONDS, sparkline } from "../lib/history";
import { useText } from "../lib/i18n";

const WIDTH = 300;
const HEIGHT = 64;

/** Last 60 seconds of one percentage. Pointing at it reads out a single sample. */
export function Sparkline({ name, values }: { name: string; values: number[] }) {
  const { t } = useText();
  const [ago, setAgo] = useState<number | null>(null);
  const { line, area } = sparkline(values, WIDTH, HEIGHT);

  function point(e: PointerEvent) {
    const box = e.currentTarget.getBoundingClientRect();
    const fromRight = 1 - (e.clientX - box.left) / box.width;
    const samples = Math.round((fromRight * WINDOW_SECONDS) / SAMPLE_SECONDS);
    setAgo(Math.max(0, Math.min(values.length - 1, samples)));
  }

  const picked = ago === null ? undefined : values.at(-1 - ago);
  const seconds = (ago ?? 0) * SAMPLE_SECONDS;
  const left = 100 - (seconds / WINDOW_SECONDS) * 100;
  return (
    <div
      className="spark"
      role="img"
      aria-label={t("chartLabel", { name, value: formatPercent(values.at(-1) ?? 0) })}
      onPointerMove={point}
      onPointerLeave={() => setAgo(null)}
    >
      <svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none" aria-hidden>
        <line className="spark-grid" x1="0" x2={WIDTH} y1={HEIGHT / 2} y2={HEIGHT / 2} />
        <path className="spark-area" d={area} />
        <path className="spark-line" d={line} />
      </svg>
      {picked !== undefined && (
        <>
          <div className="spark-cursor" style={{ left: `${left}%` }} />
          <div className="spark-tip" style={left > 50 ? { right: `${100 - left}%` } : { left: `${left}%` }}>
            <strong>{formatPercent(picked)}</strong> {seconds === 0 ? t("chartNow") : t("chartAgo", { seconds })}
          </div>
        </>
      )}
    </div>
  );
}
