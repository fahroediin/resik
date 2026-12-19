import {
  Brush,
  CalendarClock,
  ChartPie,
  Gauge,
  ListTree,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  type LucideIcon,
} from "lucide-react";
import type { Key } from "../lib/i18n";

export type Page = Extract<
  Key,
  "overview" | "processes" | "analysis" | "cleaner" | "virus" | "optimize" | "schedule" | "settings"
>;
export type NavItem = { page: Page; icon: LucideIcon };

/** Order is also the Ctrl/Cmd+1..6 order. */
export const MAIN: NavItem[] = [
  { page: "overview", icon: Gauge },
  { page: "processes", icon: ListTree },
  { page: "analysis", icon: ChartPie },
  { page: "cleaner", icon: Brush },
  { page: "virus", icon: ShieldCheck },
  { page: "optimize", icon: SlidersHorizontal },
];

export const FOOT: NavItem[] = [
  { page: "schedule", icon: CalendarClock },
  { page: "settings", icon: Settings },
];
