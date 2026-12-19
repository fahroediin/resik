/** Sample data for layout work in a browser: ?os=linux, ?case=bad or ?case=empty. */
import type { Api, Capabilities, Details, ProcessRow, Settings, StartupItem } from "./api";

const params = new URLSearchParams(location.search);
const os = (params.get("os") ?? "windows") as Capabilities["os"];
const scenario = params.get("case");
const GB = 1024 ** 3;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const daysAgo = (n: number) => new Date(Date.now() - n * 86_400_000).toISOString();

let settings: Settings = { language: null, theme: "system" };
let tick = 0;

const defender = { realTime: true, definitionAgeDays: 0, lastScan: daysAgo(1) };
const clam = { state: "missing", realTime: false, definitionAgeDays: null, lastScan: null } as const;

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

export const mock: Api = {
  appInfo: async () => ({
    version: "1.0.0",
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
      virus: os === "windows" ? { ...defender, state: bad ? "off" : "active" } : clam,
      drives:
        scenario === "empty"
          ? []
          : [{ name: "KBG50ZNV512G KIOXIA", bytes: 512e9, health: bad ? "failing" : "healthy" }],
    };
  },
  lastCleanable: async () => (scenario === "empty" ? null : { finishedAt: daysAgo(1), bytes: 8.1 * GB }),
  measureCleanable: async () => {
    await wait(1500);
    if (scenario === "bad") throw new Error("mock");
    return { finishedAt: new Date().toISOString(), bytes: 8.3 * GB };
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
  openLoginItems: async () => {},
  setWindowTheme: async () => {},
  openUrl: async (url) => void window.open(url, "_blank", "noopener"),
};
