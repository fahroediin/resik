import type { Every, Plan, Schedule, ScheduleLast } from "./api";
import { formatSize, type Lang } from "./format";
import type { Key, Values } from "./i18n";

export type Task = "clean" | "scan";

export const CHOICES: Record<Task, Every[]> = {
  clean: ["off", "weekly", "monthly"],
  scan: ["off", "daily", "weekly"],
};

export const EVERY_TEXT: Record<Every, Key> = {
  off: "everyOff",
  daily: "everyDay",
  weekly: "everyWeek",
  monthly: "everyMonth",
};

export const DEFAULT_SCHEDULE: Schedule = {
  clean: { every: "off", day: 7, hour: 12 },
  scan: { every: "off", day: 7, hour: 12 },
  notify: true,
  language: "id",
};

const locale = (lang: Lang) => (lang === "id" ? "id-ID" : "en-US");

/** Monday first, as in the plan: 1 = Monday. The 1st of January 2024 was a Monday. */
export const weekdays = (lang: Lang): string[] =>
  Array.from({ length: 7 }, (_, i) => new Date(2024, 0, i + 1).toLocaleDateString(locale(lang), { weekday: "long" }));

/** "12.00" in Indonesian, "12:00" in English. */
export const hourText = (hour: number, lang: Lang) => `${String(hour).padStart(2, "0")}${lang === "id" ? "." : ":"}00`;

/** A day of the month above 7 is no weekday, so it falls back to Sunday. */
export const withEvery = (plan: Plan, every: Every): Plan => ({
  ...plan,
  every,
  day: every === "weekly" ? Math.min(plan.day, 7) : plan.day,
});

/** "Minggu, 20 Des, 12.00" */
export function nextText(next: string, lang: Lang): string {
  const date = new Date(next);
  const day = date.toLocaleDateString(locale(lang), { weekday: "long", day: "numeric", month: "short" });
  return `${day}, ${hourText(date.getHours(), lang)}`;
}

export function lastText(task: Task, last: ScheduleLast, lang: Lang): [Key, Values] {
  if (!last.ok) return ["lastFailed", {}];
  if (task === "clean") return ["lastFreed", { size: formatSize(last.freed ?? 0, lang) }];
  return last.threats ? ["lastThreats", { count: last.threats }] : ["lastSafe", {}];
}
