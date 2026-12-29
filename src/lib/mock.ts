/** Sample data for layout work in a browser: ?os=linux, ?case=bad or ?case=empty; ?virus=passive and so on. */
import type { AnalysisReport, Api, BinItem, Capabilities, CleanItem, Details, ProcessRow, Schedule, ScheduleStatus, Settings, StartupItem, Threat, Virus } from "./api";
import { DEFAULT_SCHEDULE } from "./schedule";

const params = new URLSearchParams(location.search);
const os = (params.get("os") ?? "windows") as Capabilities["os"];
const scenario = params.get("case");
const GB = 1024 ** 3;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const daysAgo = (n: number) => new Date(Date.now() - n * 86_400_000).toISOString();

/** ?schedule=on, ?schedule=broken, ?schedule=no-systemd or ?schedule=move-app */
const scheduleCase = params.get("schedule");
function mockSchedule(): Schedule {
  if (scheduleCase !== "on" && scheduleCase !== "broken") return DEFAULT_SCHEDULE;
  return {
    clean: { every: "monthly", day: 28, hour: 12 },
    scan: { every: "weekly", day: 7, hour: 20 },
    notify: true,
    language: "id",
  };
}
function scheduleStatus(schedule: Schedule): ScheduleStatus {
  const task = (name: "clean" | "scan"): ScheduleStatus["clean"] => ({
    broken: scheduleCase === "broken" && schedule[name].every !== "off" && !repaired,
    next: schedule[name].every === "off" ? null : "2026-12-27T12:00:00",
    last:
      scenario === "empty" || !scheduleCase
        ? null
        : { time: daysAgo(6), ok: scenario !== "bad", freed: name === "clean" ? 1.2 * GB : null, threats: name === "scan" ? 0 : null },
  });
  const blocked = scheduleCase === "no-systemd" || scheduleCase === "move-app" ? scheduleCase : null;
  return { blocked, canScan: os === "windows" || virusState === "installed", clean: task("clean"), scan: task("scan") };
}
let repaired = false;

let settings: Settings = { language: null, theme: "system", cleanTargets: null, schedule: mockSchedule() };
let tick = 0;

const defender = { realTime: true, definitionAgeDays: 0, lastScan: daysAgo(1) };
const virusState = params.get("virus") as Virus["state"] | null;
const clam = { realTime: false, definitionAgeDays: scenario === "bad" ? null : 1, lastScan: null };

const MB = 1024 ** 2;
const APPS: [name: string, count: number, memory: number, locked?: ProcessRow["locked"]][] = [
  ["brave.exe", 34, 2900],
  ["Code.exe", 18, 2100],
  ["msedgewebview2.exe", 6, 110, "resik"],
  ["svchost.exe", 92, 780, "system"],
  ["MsMpEng.exe", 1, 310, "system"],
  ["explorer.exe", 1, 190],
  ["Microsoft.SharePoint.SyncEngine.BackgroundHelper.exe", 2, 85],
  ["lsass.exe", 1, 22, "system"],
  ["node.exe", 7, 640],
  ["Spotify.exe", 5, 410],
  ...Array.from({ length: 60 }, (_, i): [string, number, number] => [`Layanan${i + 1}.exe`, 1, 40 - i / 2]),
];
let rows: ProcessRow[] = APPS.flatMap(([app, count, memory, locked], a) =>
  Array.from({ length: count }, (_, i) => ({
    pid: 1000 + a * 200 + i * 4,
    name: app,
    app,
    cpu: 0,
    memory: (memory * MB) / count,
    io: 0,
    started: String(a * 1000 + i),
    locked: locked ?? null,
  })),
);
let startup: StartupItem[] = [
  { name: "OneDrive", command: '"C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe" /background', enabled: true },
  { name: "Steam", command: '"C:\\Program Files (x86)\\Steam\\steam.exe" -silent', enabled: false },
  { name: "SecurityHealth", command: "%windir%\\system32\\SecurityHealthSystray.exe", enabled: true, allUsers: true },
].map((item, i) => ({ allUsers: false, ...item, id: String(i), needsAdmin: !!item.allUsers && os === "windows" }));

const folder = (name: string, gb: number, ...children: AnalysisReport["tree"][]) => ({ name, bytes: gb * GB, children });
const slash = os === "windows" ? "\\" : "/";
const base = os === "windows" ? "C:\\" : "/";
const at = (...parts: string[]) => base + parts.join(slash);
function report(): AnalysisReport {
  const many = Array.from({ length: 120 }, (_, i) => folder(`proyek-dengan-nama-yang-lumayan-panjang-${i + 1}`, 0.3 - i / 800));
  const tree = folder(
    base,
    425.3,
    folder("Users", 251, folder("budi", 248, folder("AppData", 121, folder("Local", 98)), folder("Documents", 52, ...many))),
    folder("Windows", 38.2, folder("WinSxS", 12.1)),
    folder("Program Files", 61.4),
  );
  const empty = scenario === "empty";
  const bigFiles: AnalysisReport["summary"]["bigFiles"] = [
    { path: at("Users", "budi", "AppData", "Local", "Docker", "wsl", "disk", "docker_data.vhdx"), bytes: 37.8 * GB, kind: "dockerDisk" },
    { path: at("pagefile.sys"), bytes: 13 * GB, kind: "pageFile" },
    { path: at("Users", "budi", "Music", "iPhone17,1_26.1_23B85_Restore.ipsw"), bytes: 10.3 * GB, kind: "iosFirmware" },
    { path: at("hiberfil.sys"), bytes: 6.3 * GB, kind: "hibernation" },
    { path: at("Users", "budi", "Videos", "liburan.mkv"), bytes: 2.2 * GB, kind: "other" },
  ];
  return {
    tree,
    seconds: 112,
    nodeModules: empty ? [] : many.map((p) => ({ path: at("Users", "budi", "Documents", p.name), bytes: p.bytes })),
    summary: {
      finishedAt: daysAgo(0),
      root: base,
      counted: tree.bytes,
      uncounted: 16.2 * GB,
      files: 2_412_338,
      folders: 476_120,
      unreadable: 312,
      topFolders: tree.children,
      bigFiles: empty ? [] : bigFiles,
      nodeModulesBytes: 16.9 * GB,
    },
  };
}
const target = (id: string, group: CleanItem["group"], mb: number | null, more: Partial<CleanItem> = {}): CleanItem => ({
  id,
  group,
  bytes: mb === null ? null : mb * MB,
  atLeast: false,
  admin: false,
  selectAll: group !== "trash",
  state: mb === 0 || scenario === "empty" ? "empty" : "ready",
  ...more,
});
const shared = [
  target("chrome", "browser", 1467, scenario === "empty" ? {} : { state: "running" }),
  target("edge", "browser", 304),
  target("firefox", "browser", 512),
  target("vscode", "app", 366),
  target("spotify", "app", 1210),
  target("npm", "developer", 213),
  target("pnpm", "developer", null),
  target("gradle", "developer", 3791),
];
const admin = { admin: true };
let cleanable: CleanItem[] =
  os === "windows"
    ? [
        target("user-temp", "system", 1528),
        target("windows-temp", "system", null, admin),
        target("windows-update", "system", 263, admin),
        target("delivery-optimization", "system", null, admin),
        target("crash-dumps", "system", 0),
        target("error-reports", "system", 795, { ...admin, atLeast: true }),
        target("memory-dump", "system", 912, admin),
        target("thumbnails", "system", 432),
        ...shared,
        target("recycle-bin", "trash", 2048),
      ]
    : os === "macos"
      ? [target("user-logs", "system", 85), ...shared, target("xcode-derived-data", "developer", 9211), target("trash", "trash", 2048)]
      : [target("thumbnails", "system", 120), target("apt", "system", 640, admin), target("journal", "system", null, admin), ...shared, target("trash", "trash", 2048)];
let binned: BinItem[] =
  scenario === "empty"
    ? []
    : (
        [
          ["ubuntu-24.04-desktop.iso", ["Users", "budi", "Downloads"], 2, 6114, false],
          ["proyek-lama", ["Users", "budi", "code"], 5, null, true],
          ["rekaman-rapat.mp4", ["Users", "budi", "Videos"], 12, 812, false],
          ["catatan.txt", ["Users", "budi", "Desktop"], 40, 0.01, false],
        ] as const
      ).map(([name, folder, days, mb, isFolder], i) => ({
        id: `bin-${i}`,
        name,
        folder: at(...folder),
        path: at(...folder, name),
        deletedAt: Date.parse(daysAgo(days)) / 1000,
        bytes: mb === null ? null : mb * 1024 ** 2,
        isFolder,
      }));
let sweeping = false;
let cleanHandler: Parameters<Api["onCleaning"]>[0] = () => {};

let threats: Threat[] =
  scenario === "empty"
    ? []
    : os === "windows"
      ? [
          { name: "Trojan:Win32/Wacatac.B!ml", severity: "severe", state: scenario === "bad" ? "open" : "quarantined", time: daysAgo(3), path: at("Users", "budi", "Downloads", "pemasang-gratis-versi-lengkap.zip->setup.exe") },
          { name: "PUA:Win32/InstallCore", severity: "low", state: "closed", time: daysAgo(580), path: at("Users", "budi", "Downloads", "player.exe") },
        ]
      : [{ name: "Win.Test.EICAR_HDB-1", severity: "unknown", state: "found", time: daysAgo(3), path: at("home", "budi", "Downloads", "eicar.com") }];
let scan = { on: false };
let virusHandler: Parameters<Api["onVirus"]>[0] = () => {};

let hibernation = (params.get("hib") ?? "full") as "full" | "reduced" | "off";
let optimizeHandler: Parameters<Api["onOptimize"]>[0] = () => {};

let running = { on: false, seconds: 0 };
let analysisHandler: Parameters<Api["onAnalysis"]>[0] = () => {};

export const mock: Api = {
  appInfo: async () => ({
    version: "1.1.0",
    admin: false,
    capabilities: {
      os,
      elevation: true,
      virusEngine: os === "windows" ? "defender" : "clamav",
      scheduler: true,
      startupToggle: os !== "macos",
    },
  }),
  getSettings: async () => settings,
  saveSettings: async (next) => {
    settings = next;
  },
  systemDetails: async (): Promise<Details> => {
    await wait(600);
    const bad = scenario === "bad";
    return {
      virus:
        os === "windows"
          ? { ...defender, state: virusState ?? (bad ? "off" : "active") }
          : { ...clam, state: virusState ?? "missing" },
      drives:
        scenario === "empty"
          ? []
          : [{ name: "KBG50ZNV512G KIOXIA", bytes: 512e9, health: bad ? "failing" : "healthy" }],
    };
  },
  lastCleanable: async () => (scenario === "empty" ? null : { finishedAt: daysAgo(1), bytes: 8.1 * GB, atLeast: true }),
  measureCleanable: async () => {
    await wait(1500);
    if (scenario === "bad") throw new Error("mock");
    return { finishedAt: new Date().toISOString(), bytes: 8.3 * GB, atLeast: true };
  },
  cleanItems: async () => {
    await wait(700);
    if (scenario === "bad" && tick % 2) throw new Error("mock");
    return cleanable;
  },
  onCleaning: (handler) => {
    cleanHandler = handler;
    return () => {};
  },
  clean: async (ids) => {
    sweeping = true;
    const targets: Awaited<ReturnType<Api["clean"]>>["targets"] = [];
    let files = 0;
    let bytes = 0;
    for (const [i, id] of ids.entries()) {
      const item = cleanable.find((c) => c.id === id)!;
      if (sweeping) await wait(400);
      const status = !sweeping || (scenario === "bad" && item.admin) ? "cancelled" : scenario === "bad" && i === 1 ? "failed" : "cleaned";
      const done = status === "cleaned";
      targets.push({ id, status, freed: done ? item.bytes : 0, deleted: done ? 900 : 0, skipped: done && i === 0 ? 1234 : 0 });
      if (done) {
        files += 900;
        bytes += item.bytes ?? 0;
        cleanable = cleanable.map((c) => (c.id === id ? { ...c, bytes: 0, state: "empty" } : c));
      }
      cleanHandler({ files, bytes, seconds: i + 1 });
    }
    return { targets, adminCancelled: scenario === "bad" && targets.some((r) => r.status === "cancelled") };
  },
  cancelClean: async () => {
    sweeping = false;
  },
  onSample: (handler) => {
    const win = os === "windows";
    const send = () => {
      tick++;
      handler({
        cpu: 35 + 25 * Math.sin(tick / 3) + 8 * Math.sin(tick * 1.7),
        memoryUsed: (12.6 + 0.5 * Math.sin(tick / 6)) * GB,
        memoryTotal: 15.7 * GB,
        disks: [
          { name: "Windows", mount: win ? "C:\\" : "/", total: 475 * GB, free: 41 * GB, system: true },
          {
            name: "Arsip foto dan video keluarga",
            mount: win ? "D:\\" : "/media/budi/ARSIP",
            total: 931 * GB,
            free: 610 * GB,
            system: false,
          },
        ],
        uptimeSeconds: (scenario === "bad" ? 9 : 5) * 86400 + 22 * 3600,
      });
    };
    for (let i = 0; i < 24; i++) send();
    const timer = setInterval(send, 2000);
    return () => clearInterval(timer);
  },
  onProcesses: (handler) => {
    const send = () =>
      handler(rows.map((r, i) => ({ ...r, cpu: (i * 7 + tick) % 11 ? 0 : 1.4, io: i % 9 ? 0 : 180 * 1024 })));
    const first = setTimeout(send, 500);
    const timer = setInterval(send, 2000);
    return () => {
      clearTimeout(first);
      clearInterval(timer);
    };
  },
  endProcesses: async (_, targets, admin) => {
    await wait(400);
    if (scenario === "bad" && !admin) {
      return { status: "done", result: { ended: 0, denied: targets, locked: 0, failed: 0 } };
    }
    if (scenario === "bad") return { status: "cancelled" };
    const gone = new Set(targets.map((t) => t.pid));
    rows = rows.filter((r) => !gone.has(r.pid));
    return { status: "done", result: { ended: targets.length, denied: [], locked: 0, failed: 0 } };
  },
  startupItems: async () => {
    if (scenario === "bad") throw new Error("mock");
    if (scenario === "empty") return [];
    return os === "macos" ? startup.map((s) => ({ ...s, enabled: null })) : startup;
  },
  setStartup: async (id, enabled, admin) => {
    await wait(300);
    if (admin) return { status: "cancelled" };
    startup = startup.map((s) => (s.id === id ? { ...s, enabled } : s));
    return { status: "done", result: null };
  },
  openMacSettings: async () => {},
  onAnalysis: (handler) => {
    analysisHandler = handler;
    return () => {};
  },
  analyze: async (_, admin) => {
    running = { on: true, seconds: 0 };
    for (let i = 0; i < 6 && running.on; i++) {
      await wait(500);
      running.seconds += 19;
      analysisHandler({ folders: admin && i < 2 ? 0 : i * 79_000, bytes: admin && i < 2 ? 0 : i * 70 * GB, seconds: running.seconds });
    }
    if (!running.on) return { status: "cancelled" };
    running.on = false;
    if (scenario === "bad") return { status: "failed", detail: "mock" };
    return { status: "done", result: report() };
  },
  cancelAnalysis: async () => {
    running.on = false;
  },
  lastAnalysis: async () => (scenario === "empty" ? null : { ...report().summary, finishedAt: daysAgo(1) }),
  pickFolder: async () => at("Users", "budi", "Documents", "Folder dengan nama yang panjang sekali", "Arsip proyek lama tahun 2024"),
  onVirus: (handler) => {
    virusHandler = handler;
    return () => {};
  },
  scanVirus: async () => {
    scan = { on: true };
    for (let i = 1; i <= 6 && scan.on; i++) {
      await wait(500);
      virusHandler({ files: i * 2311, seconds: i * 31 });
    }
    if (!scan.on) return { status: "cancelled" };
    scan.on = false;
    if (scenario === "bad") return { status: "failed", detail: "mock" };
    const found = scenario === "empty" ? [] : threats.slice(0, 1).map((x) => ({ ...x, time: daysAgo(0) }));
    threats = [...found, ...threats];
    const clamav = os !== "windows";
    return { status: "done", result: { files: clamav ? 13_866 : null, unreadable: clamav ? 12 : 0, threats: found } };
  },
  cancelVirus: async () => {
    scan.on = false;
  },
  virusHistory: async () => {
    await wait(500);
    return threats;
  },
  updateDefinitions: async () => {
    await wait(1500);
    return scenario === "bad" ? { status: "failed", detail: "mock" } : { status: "done", result: null };
  },
  scheduleStatus: async () => {
    await wait(300);
    return scheduleStatus(settings.schedule);
  },
  setSchedule: async (schedule) => {
    await wait(300);
    if (params.get("save") === "failed") throw new Error("mock");
    settings = { ...settings, schedule };
    repaired = true;
    return scheduleStatus(schedule);
  },
  openLogs: async () => {},
  removeEverything: async () => {
    throw new Error("mock");
  },
  offlineScan: async () => ({ status: "cancelled" }),
  openWindowsSecurity: async () => {
    if (scenario === "bad") throw new Error("mock");
  },
  clamavInfo: async () => ({
    guide:
      os === "macos"
        ? [
            "brew install clamav",
            `sed '/^Example/d' "$(brew --prefix)/etc/clamav/freshclam.conf.sample" > "$(brew --prefix)/etc/clamav/freshclam.conf"`,
            "freshclam",
          ]
        : scenario === "empty"
          ? []
          : ["sudo apt install clamav"],
    autoUpdate: os === "linux" && scenario !== "bad",
  }),
  optimizeStatus: async () => {
    await wait(700);
    if (params.get("optimize") === "failed") throw new Error("mock");
    const bad = scenario === "bad";
    const none = scenario === "empty";
    const unknown = { supported: null, enabled: null, automatic: null, last: null };
    return {
      trim: none ? unknown : { ...unknown, supported: os === "macos" ? null : true, enabled: os === "linux" ? null : !bad, automatic: os === "macos" ? null : !bad, last: os === "macos" || bad ? null : daysAgo(7) },
      hibernation: os === "windows" && !none ? { state: hibernation, bytes: { full: 6.3, reduced: 3.2, off: 0 }[hibernation] * GB } : null,
      swap: os === "linux" ? { total: none ? 0 : 8 * GB, used: none ? 0 : 1.4 * GB, zram: bad } : null,
      snapshots: os !== "macos" || bad ? null : { count: none ? 0 : 12, newest: none ? null : daysAgo(0) },
    };
  },
  onOptimize: (handler) => {
    optimizeHandler = handler;
    return () => {};
  },
  optimize: async (action) => {
    for (let i = 1; i <= 4; i++) {
      await wait(900);
      optimizeHandler({ percent: action === "component-cleanup" ? i * 21 : 0, seconds: i * 73 });
    }
    if (scenario === "bad") return action === "trim" ? { status: "cancelled" } : { status: "failed", detail: "mock" };
    const freeBefore = 23.1 * GB;
    if (action.startsWith("hibernate")) hibernation = action.slice("hibernate-".length) as typeof hibernation;
    return {
      status: "done",
      result: {
        restartNeeded: action === "component-cleanup",
        restorePoints:
          action === "restore-points"
            ? { count: scenario === "empty" ? 0 : 3, newest: daysAgo(2), used: scenario === "empty" ? 0 : 8.4 * GB, limit: 9.5 * GB }
            : null,
        freeBefore,
        freeAfter: freeBefore + (action === "hibernate-off" ? 6.3 * GB : action === "component-cleanup" ? 2.7 * GB : 0),
      },
    };
  },
  openSystemProtection: async () => {
    if (scenario === "bad") throw new Error("mock");
  },
  trashCheck: async (path) => {
    const p = path.toLowerCase();
    if (/(^c:\\windows|program files|pagefile|hiberfil|^\/system|^\/usr)/.test(p)) return { status: "refused", reason: "system" };
    if (/(\\|\/)(users|home)((\\|\/)[^\\/]+)?$|appdata$|appdata.local$|documents$/.test(p)) return { status: "refused", reason: "parent" };
    return { status: "allowed", warning: p.includes("appdata") ? "appData" : "none" };
  },
  moveToTrash: async (path, bytes) => {
    await new Promise((done) => setTimeout(done, 400));
    if (scenario === "bad") return { status: "failed", detail: "The item is in use by another program." };
    const cut = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
    const [folder, name] = [path.slice(0, cut), path.slice(cut + 1)];
    binned = [...binned, { id: `bin-${path}`, name, folder, path, deletedAt: Date.now() / 1000, bytes, isFolder: false }];
    return { status: "moved" };
  },
  binItems: async () => binned,
  binFolderSizes: async () => {
    await new Promise((done) => setTimeout(done, 1200));
    return binned.filter((i) => i.isFolder).map((i) => ({ id: i.id, bytes: 1900 * 1024 ** 2, atLeast: false }));
  },
  binDelete: async (id) => {
    await new Promise((done) => setTimeout(done, 600));
    if (scenario === "bad") return { status: "kept", detail: "in use" };
    binned = binned.filter((i) => i.id !== id);
    return { status: "deleted" };
  },
  binRestore: async (id) => {
    if (scenario === "bad") return { status: "occupied" };
    binned = binned.filter((i) => i.id !== id);
    return { status: "restored" };
  },
  reveal: async () => {
    if (scenario === "bad") throw new Error("mock");
  },
  setWindowTheme: async () => {},
  openUrl: async (url) => void window.open(url, "_blank", "noopener"),
};
