import { describe, expect, it } from "vitest";
import type { ProcessRow } from "./api";
import { arrange } from "./processes";
import { visibleSlice } from "./rows";
import { shortcut } from "./shortcuts";

const row = (pid: number, app: string, memory: number, extra: Partial<ProcessRow> = {}): ProcessRow => ({
  pid,
  name: app,
  app,
  cpu: 1,
  memory,
  io: 0,
  started: String(pid),
  locked: null,
  ...extra,
});
const ROWS = [
  row(1, "chrome.exe", 100),
  row(2, "Chrome.exe", 300, { cpu: 5 }),
  row(3, "svchost.exe", 250, { locked: "system" }),
  row(4, "msedgewebview2.exe", 40, { locked: "resik" }),
  row(5, "msedgewebview2.exe", 60),
];
const view = { query: "", grouped: true, sort: "memory", descending: true } as const;

describe("arrange", () => {
  it("adds up processes of one app, biggest memory first", () => {
    const list = arrange(ROWS, view);
    expect(list.map((e) => [e.name, e.count, e.memory])).toEqual([
      ["chrome.exe", 2, 400],
      ["svchost.exe", 1, 250],
      ["msedgewebview2.exe", 2, 100],
    ]);
    expect(list[0].cpu).toBe(6);
  });

  it("targets only processes that may be ended", () => {
    const [chrome, svchost, webview] = arrange(ROWS, view);
    expect(chrome.targets.map((t) => t.pid)).toEqual([1, 2]);
    expect(svchost).toMatchObject({ locked: "system", targets: [] });
    expect(webview).toMatchObject({ locked: null, targets: [{ pid: 5, started: "5" }] });
  });

  it("lists single processes when not grouped, with keys that survive a reused pid", () => {
    const list = arrange(ROWS, { ...view, grouped: false });
    expect(list).toHaveLength(5);
    expect(list[0]).toMatchObject({ key: "2:2", pid: 2, count: 1 });
  });

  it("searches by name or exact pid", () => {
    expect(arrange(ROWS, { ...view, query: " CHROME " }).map((e) => e.name)).toEqual(["chrome.exe"]);
    expect(arrange(ROWS, { ...view, grouped: false, query: "3" }).map((e) => e.pid)).toEqual([3]);
    expect(arrange(ROWS, { ...view, query: "nothing" })).toEqual([]);
  });

  it("sorts by name, and breaks ties by name so rows do not jump", () => {
    expect(arrange(ROWS, { ...view, sort: "name", descending: false }).map((e) => e.name)).toEqual([
      "chrome.exe",
      "msedgewebview2.exe",
      "svchost.exe",
    ]);
    const tied = [row(9, "b", 5), row(8, "a", 5)];
    expect(arrange(tied, view).map((e) => e.name)).toEqual(["a", "b"]);
  });
});

describe("visibleSlice", () => {
  it("covers the rows in view plus a margin and stays inside the list", () => {
    expect(visibleSlice(0, 320, 1000)).toEqual({ from: 0, to: 18 });
    expect(visibleSlice(3200, 320, 1000)).toEqual({ from: 92, to: 118 });
    expect(visibleSlice(99999, 320, 50)).toEqual({ from: 50, to: 50 });
    expect(visibleSlice(0, 320, 3)).toEqual({ from: 0, to: 3 });
  });
});

describe("find shortcut", () => {
  const key = { key: "f", ctrlKey: true, metaKey: false, altKey: false, shiftKey: false };
  it("is Ctrl+F, or Cmd+F on macOS", () => {
    expect(shortcut(key, "windows")).toEqual({ find: true });
    expect(shortcut(key, "macos")).toBeNull();
    expect(shortcut({ ...key, ctrlKey: false, metaKey: true }, "macos")).toEqual({ find: true });
  });
});
