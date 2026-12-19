/** Sample data for layout work in a browser: ?os=linux, ?case=bad or ?case=empty. */
import type { Api, Capabilities, Details, Settings } from "./api";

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
  setWindowTheme: async () => {},
  openUrl: async (url) => void window.open(url, "_blank", "noopener"),
};
