import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Lang } from "./format";
import type { ThemeSetting } from "./theme";

export type Capabilities = {
  os: "windows" | "macos" | "linux";
  elevation: boolean;
  virusEngine: "defender" | "clamav";
  scheduler: boolean;
  startupToggle: boolean;
};
export type AppInfo = { version: string; admin: boolean; capabilities: Capabilities };
export type Settings = { language: Lang | null; theme: ThemeSetting };
export type Disk = { name: string; mount: string; total: number; free: number; system: boolean };
export type Sample = {
  cpu: number;
  memoryUsed: number;
  memoryTotal: number;
  disks: Disk[];
  uptimeSeconds: number;
};
export type Cleanable = { finishedAt: string; bytes: number };
export type Virus = {
  state: "active" | "passive" | "off" | "installed" | "missing" | "unknown";
  realTime: boolean;
  definitionAgeDays: number | null;
  lastScan: string | null;
};
export type Drive = { name: string; bytes: number; health: "healthy" | "warning" | "failing" | "unknown" };
export type Details = { virus: Virus; drives: Drive[] };

const tauri = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  systemDetails: () => invoke<Details>("system_details"),
  lastCleanable: () => invoke<Cleanable | null>("last_cleanable"),
  measureCleanable: () => invoke<Cleanable>("measure_cleanable"),
  /** Returns the function that stops listening. */
  onSample: (handler: (sample: Sample) => void): (() => void) => {
    const stop = listen<Sample>("sample", (e) => handler(e.payload));
    return () => {
      stop.then((f) => f());
    };
  },
  /** Title bar and form controls follow the chosen theme. */
  setWindowTheme: (theme: ThemeSetting) => getCurrentWindow().setTheme(theme === "system" ? null : theme),
  openUrl: (url: string) => openUrl(url),
};

export type Api = typeof tauri;

export let api: Api = tauri;

/** `npm run dev` in a plain browser gets sample data; release builds drop this branch. */
export async function prepareApi() {
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    api = (await import("./mock")).mock;
  }
}
