export type Lang = "id" | "en";

const UNITS = ["B", "KB", "MB", "GB", "TB"] as const;

/** Format a byte count. One decimal from GB upward, whole numbers below. */
export function formatSize(bytes: number, lang: Lang = "id"): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  let unit = 0;
  let value = bytes;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit++;
  }
  const decimals = unit >= 3 ? 1 : 0;
  const text = value.toLocaleString(lang === "id" ? "id-ID" : "en-US", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
    useGrouping: false,
  });
  return `${text} ${UNITS[unit]}`;
}
