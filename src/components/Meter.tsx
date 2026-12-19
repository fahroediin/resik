import { formatPercent } from "../lib/format";

export const ALMOST_FULL = 85;

type Props = {
  percent: number;
  label: string;
  /** A share or progress, where a high number is no warning. */
  plain?: boolean;
};

export function Meter({ percent, label, plain }: Props) {
  return (
    <div
      className="meter"
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(percent)}
      aria-valuetext={formatPercent(percent)}
      data-full={(!plain && percent > ALMOST_FULL) || undefined}
    >
      <div style={{ width: `${percent}%` }} />
    </div>
  );
}
