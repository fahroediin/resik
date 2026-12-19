import { formatPercent } from "../lib/format";

export const ALMOST_FULL = 85;

export function Meter({ percent, label }: { percent: number; label: string }) {
  return (
    <div
      className="meter"
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(percent)}
      aria-valuetext={formatPercent(percent)}
      data-full={percent > ALMOST_FULL || undefined}
    >
      <div style={{ width: `${percent}%` }} />
    </div>
  );
}
