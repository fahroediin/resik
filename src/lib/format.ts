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

export function formatPercent(value: number): string {
  const safe = Number.isFinite(value) ? Math.min(100, Math.max(0, value)) : 0;
  return `${Math.round(safe)}%`;
}

/** One decimal, for small shares such as one process: "0,3%". */
export function formatDecimalPercent(value: number, lang: Lang): string {
  const safe = Number.isFinite(value) ? Math.min(100, Math.max(0, value)) : 0;
  const digits = { minimumFractionDigits: 1, maximumFractionDigits: 1 };
  return `${safe.toLocaleString(lang === "id" ? "id-ID" : "en-US", digits)}%`;
}

const TIME_UNITS = [
  [86400, "hari", "day"],
  [3600, "jam", "hour"],
  [60, "menit", "minute"],
] as const;

/** Two largest units: "5 hari 22 jam", "1 hour 1 minute". */
export function formatUptime(seconds: number, lang: Lang): string {
  const parts: string[] = [];
  let rest = Math.max(0, Math.floor(seconds));
  for (const [size, id, en] of TIME_UNITS) {
    const count = Math.floor(rest / size);
    rest %= size;
    if (count > 0) parts.push(lang === "id" ? `${count} ${id}` : `${count} ${en}${count === 1 ? "" : "s"}`);
    else if (parts.length > 0) break;
  }
  return parts.slice(0, 2).join(" ") || (lang === "id" ? "0 menit" : "0 minutes");
}

/** "1 menit 52 detik", "45 seconds". */
export function formatDuration(seconds: number, lang: Lang): string {
  const total = Math.max(0, Math.round(seconds));
  const unit = (n: number, id: string, en: string) => (lang === "id" ? `${n} ${id}` : `${n} ${en}${n === 1 ? "" : "s"}`);
  const [minutes, rest] = [Math.floor(total / 60), total % 60];
  if (minutes === 0) return unit(rest, "detik", "second");
  return [unit(minutes, "menit", "minute"), rest > 0 && unit(rest, "detik", "second")].filter(Boolean).join(" ");
}

export const formatCount = (n: number, lang: Lang) => n.toLocaleString(lang === "id" ? "id-ID" : "en-US");

export const formatDate = (date: Date, lang: Lang) =>
  date.toLocaleDateString(lang === "id" ? "id-ID" : "en-US", { day: "numeric", month: "short", year: "numeric" });

/** Calendar days from `from` to `to`. */
export function daysBetween(from: Date, to: Date): number {
  const day = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000;
  return Math.max(0, day(to) - day(from));
}

/** "hari ini", "kemarin", "12 hari yang lalu". */
export function formatDay(daysAgo: number, lang: Lang): string {
  const locale = lang === "id" ? "id-ID" : "en-US";
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(-daysAgo, "day");
}
