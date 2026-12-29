import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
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
export type Every = "off" | "daily" | "weekly" | "monthly";
/** Weekly: day 1 = Monday to 7 = Sunday. Monthly: day 1 to 28. */
export type Plan = { every: Every; day: number; hour: number };
export type Schedule = {
  clean: Plan;
  scan: Plan;
  /** Found threats are always told. */
  notify: boolean;
  /** For notifications while the language setting follows the system. */
  language: Lang;
};
export type ScheduleLast = { time: string; ok: boolean; freed: number | null; threats: number | null };
export type ScheduleTask = {
  /** Switched on here, but missing in the scheduler of the OS. */
  broken: boolean;
  next: string | null;
  last: ScheduleLast | null;
};
export type ScheduleStatus = {
  blocked: "no-systemd" | "move-app" | null;
  canScan: boolean;
  clean: ScheduleTask;
  scan: ScheduleTask;
};
export type Settings = {
  language: Lang | null;
  theme: ThemeSetting;
  /** Ids ticked on the cleaner page; null = the default choice. */
  cleanTargets: string[] | null;
  schedule: Schedule;
};
export type Disk = { name: string; mount: string; total: number; free: number; system: boolean };
export type Sample = {
  cpu: number;
  memoryUsed: number;
  memoryTotal: number;
  disks: Disk[];
  uptimeSeconds: number;
};
export type Cleanable = { finishedAt: string; bytes: number; atLeast: boolean };
export type Virus = {
  state: "active" | "passive" | "off" | "installed" | "missing" | "unknown";
  realTime: boolean;
  definitionAgeDays: number | null;
  lastScan: string | null;
};
export type Drive = { name: string; bytes: number; health: "healthy" | "warning" | "failing" | "unknown" };
export type ProcessLock = "system" | "resik";
export type ProcessRow = {
  pid: number;
  name: string;
  app: string;
  cpu: number;
  memory: number;
  /** Bytes per second. */
  io: number;
  started: string;
  locked: ProcessLock | null;
};
export type ProcessTarget = { pid: number; started: string };
export type EndReport = { ended: number; denied: ProcessTarget[]; locked: number; failed: number };
export type StartupItem = {
  id: string;
  name: string;
  command: string;
  enabled: boolean | null;
  allUsers: boolean;
  needsAdmin: boolean;
};
export type FolderNode = { name: string; bytes: number; children: FolderNode[] };
export type FileKind =
  | "hibernation"
  | "pageFile"
  | "dockerDisk"
  | "virtualDisk"
  | "iosFirmware"
  | "diskImage"
  | "memoryDump"
  | "snapPackage"
  | "other";
export type AnalysisSummary = {
  finishedAt: string;
  root: string;
  counted: number;
  uncounted: number | null;
  files: number;
  folders: number;
  unreadable: number;
  topFolders: { name: string; bytes: number }[];
  bigFiles: { path: string; bytes: number; kind: FileKind }[];
  nodeModulesBytes: number;
};
export type AnalysisReport = {
  summary: AnalysisSummary;
  tree: FolderNode;
  nodeModules: { path: string; bytes: number }[];
  seconds: number;
};
export type AnalysisProgress = { folders: number; bytes: number; seconds: number };
export type TrashRefusal = "malformed" | "root" | "system" | "resik" | "parent" | "link" | "missing" | "unreadable";
export type TrashVerdict = { status: "allowed"; warning: "none" | "appData" } | { status: "refused"; reason: TrashRefusal };
export type TrashOutcome =
  | { status: "moved" }
  | { status: "refused"; reason: TrashRefusal }
  | { status: "failed"; detail: string };
/** One thing in the Recycle Bin or Trash; `path` is where it was. */
export type BinItem = {
  id: string;
  name: string;
  folder: string;
  path: string;
  /** Seconds since 1970. */
  deletedAt: number | null;
  /** null for a folder that is not counted yet, or when it cannot be read. */
  bytes: number | null;
  atLeast?: boolean;
  isFolder: boolean;
};
export type BinFolderSize = { id: string; bytes: number; atLeast: boolean };
export type BinDeletion = { status: "deleted" } | { status: "missing" } | { status: "kept" | "failed"; detail: string };
export type BinRestoration =
  | { status: "restored" }
  | { status: "missing" }
  | { status: "occupied" }
  | { status: "noFolder" }
  | { status: "failed"; detail: string };
/** How an action ended that may need admin rights. */
export type Answer<T> =
  | { status: "done"; result: T }
  | { status: "denied" | "cancelled" }
  | { status: "failed"; detail: string };
export type CleanGroup = "system" | "browser" | "app" | "developer" | "trash";
export type CleanItem = {
  id: string;
  group: CleanGroup;
  /** null when only an admin or the tool itself can tell. */
  bytes: number | null;
  /** Only an admin can see all of it, so `bytes` is a minimum. */
  atLeast: boolean;
  admin: boolean;
  selectAll: boolean;
  state: "ready" | "empty" | "running";
};
export type CleanOutcome = {
  id: string;
  status: "cleaned" | "running" | "cancelled" | "failed";
  freed: number | null;
  deleted: number;
  skipped: number;
  detail?: string;
};
export type CleanReport = { targets: CleanOutcome[]; adminCancelled: boolean };
export type CleanProgress = { files: number; bytes: number; seconds: number };
export type ScanRequest = { kind: "quick" | "full" | "downloads" | "home" } | { kind: "folder"; path: string };
export type ThreatState =
  | "open"
  | "cleaned"
  | "quarantined"
  | "removed"
  | "allowed"
  | "blocked"
  | "closed"
  /** ClamAV only reports; the file is where it was. */
  | "found";
export type Threat = {
  name: string;
  severity: "low" | "moderate" | "high" | "severe" | "unknown";
  state: ThreatState;
  time: string | null;
  path: string;
};
export type ScanReport = { files: number | null; unreadable: number; threats: Threat[] };
export type ScanProgress = { files: number; seconds: number };
/** Install commands, and whether a system service already updates the definitions. */
export type ClamInfo = { guide: string[]; autoUpdate: boolean };
export type Details = { virus: Virus; drives: Drive[] };
export type Trim = {
  supported: boolean | null;
  enabled: boolean | null;
  automatic: boolean | null;
  last: string | null;
};
export type OptimizeStatus = {
  trim: Trim;
  hibernation: { state: "full" | "reduced" | "off"; bytes: number } | null;
  swap: { total: number; used: number; zram: boolean } | null;
  snapshots: { count: number; newest: string | null } | null;
};
export type OptimizeAction =
  | "trim"
  | "component-cleanup"
  | "hibernate-full"
  | "hibernate-reduced"
  | "hibernate-off"
  | "restore-points";
export type RestorePoints = { count: number; newest: string | null; used: number; limit: number | null };
export type Optimized = {
  restartNeeded: boolean;
  restorePoints: RestorePoints | null;
  freeBefore: number | null;
  freeAfter: number | null;
};
/** The percentage stays 0 for tools that do not tell one. */
export type OptimizeProgress = { percent: number; seconds: number };

function subscribe<T>(event: string, handler: (payload: T) => void): () => void {
  const stop = listen<T>(event, (e) => handler(e.payload));
  return () => {
    stop.then((f) => f());
  };
}

const tauri = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  systemDetails: () => invoke<Details>("system_details"),
  lastCleanable: () => invoke<Cleanable | null>("last_cleanable"),
  measureCleanable: () => invoke<Cleanable>("measure_cleanable"),
  cleanItems: () => invoke<CleanItem[]>("clean_items"),
  clean: (ids: string[]) => invoke<CleanReport>("clean", { ids }),
  cancelClean: () => invoke<void>("cancel_clean"),
  onCleaning: (handler: (progress: CleanProgress) => void): (() => void) => subscribe("cleaning", handler),
  /** Returns the function that stops listening. */
  onSample: (handler: (sample: Sample) => void): (() => void) => subscribe("sample", handler),
  /** The list is only read while someone listens. */
  onProcesses: (handler: (rows: ProcessRow[]) => void): (() => void) => {
    const stop = subscribe("processes", handler);
    invoke("watch_processes", { on: true });
    return () => {
      stop();
      invoke("watch_processes", { on: false });
    };
  },
  endProcesses: (name: string, targets: ProcessTarget[], admin: boolean) =>
    invoke<Answer<EndReport>>("end_processes", { name, targets, admin }),
  startupItems: () => invoke<StartupItem[]>("startup_items"),
  setStartup: (id: string, enabled: boolean, admin: boolean) =>
    invoke<Answer<null>>("set_startup", { id, enabled, admin }),
  openMacSettings: (page: "login-items" | "full-disk-access") => invoke<void>("open_mac_settings", { page }),
  analyze: (mount: string, admin: boolean) => invoke<Answer<AnalysisReport>>("analyze", { mount, admin }),
  cancelAnalysis: () => invoke<void>("cancel_analysis"),
  lastAnalysis: () => invoke<AnalysisSummary | null>("last_analysis"),
  onAnalysis: (handler: (progress: AnalysisProgress) => void): (() => void) => subscribe("analysis", handler),
  /** Whether the item may go to the Recycle Bin or Trash; nothing moves. */
  trashCheck: (path: string) => invoke<TrashVerdict>("trash_check", { path }),
  /** Never deletes for good; `bytes` is what the analysis counted in it. */
  moveToTrash: (path: string, bytes: number, nodeModulesBytes: number) =>
    invoke<TrashOutcome>("move_to_trash", { path, bytes, nodeModulesBytes }),
  /** Not on macOS, which offers no list of its Trash. */
  binItems: () => invoke<BinItem[]>("bin_items"),
  binFolderSizes: () => invoke<BinFolderSize[]>("bin_folder_sizes"),
  /** Deletes for good, and only what is in the Recycle Bin or Trash. */
  binDelete: (id: string) => invoke<BinDeletion>("bin_delete", { id }),
  binRestore: (id: string) => invoke<BinRestoration>("bin_restore", { id }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  scanVirus: (request: ScanRequest) => invoke<Answer<ScanReport>>("scan_virus", { request }),
  cancelVirus: () => invoke<void>("cancel_virus"),
  onVirus: (handler: (progress: ScanProgress) => void): (() => void) => subscribe("virus", handler),
  virusHistory: () => invoke<Threat[]>("virus_history"),
  updateDefinitions: () => invoke<Answer<null>>("update_definitions"),
  offlineScan: () => invoke<Answer<null>>("offline_scan"),
  openWindowsSecurity: () => invoke<void>("open_windows_security"),
  clamavInfo: () => invoke<ClamInfo>("clamav_info"),
  optimizeStatus: () => invoke<OptimizeStatus>("optimize_status"),
  optimize: (action: OptimizeAction) => invoke<Answer<Optimized>>("optimize", { action }),
  onOptimize: (handler: (progress: OptimizeProgress) => void): (() => void) => subscribe("optimize", handler),
  openSystemProtection: () => invoke<void>("open_system_protection"),
  scheduleStatus: () => invoke<ScheduleStatus>("schedule_status"),
  /** Also saves the schedule in the settings. */
  setSchedule: (schedule: Schedule) => invoke<ScheduleStatus>("set_schedule", { schedule }),
  openLogs: () => invoke<void>("open_logs"),
  /** Takes out the schedules and Resik's own files, then closes the app. */
  removeEverything: () => invoke<void>("remove_everything"),
  /** Shows the item in the file manager. */
  reveal: (path: string) => revealItemInDir(path),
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
