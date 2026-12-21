import { describe, expect, it } from "vitest";
import type { AnalysisReport, FolderNode } from "./api";
import { formatDuration } from "./format";
import { fileName, flatten, folderOf, parentKey, withoutPath } from "./tree";

const tree: FolderNode = {
  name: "C:\\",
  bytes: 1000,
  children: [
    { name: "Users", bytes: 700, children: [{ name: "budi", bytes: 700, children: [] }] },
    { name: "Windows", bytes: 200, children: [] },
  ],
};

describe("flatten", () => {
  it("shows only what is open, with paths and shares of the whole disk", () => {
    const rows = flatten(tree, new Set(["C:\\"]), "\\");
    expect(rows.map((r) => [r.path, r.depth, r.percent, r.loose])).toEqual([
      ["C:\\", 0, 100, false],
      ["C:\\Users", 1, 70, false],
      ["C:\\Windows", 1, 20, false],
      ["C:\\", 1, 10, true],
    ]);
    expect(rows.map((r) => r.open)).toEqual([true, false, null, null]);
  });

  it("opens deeper folders and leaves out an empty remainder", () => {
    const rows = flatten(tree, new Set(["C:\\", "C:\\Users"]), "\\");
    expect(rows.map((r) => r.path)).toEqual(["C:\\", "C:\\Users", "C:\\Users\\budi", "C:\\Windows", "C:\\"]);
    expect(new Set(rows.map((r) => r.key)).size).toBe(rows.length);
  });

  it("joins paths on Unix and finds the parent row", () => {
    const unix = { name: "/", bytes: 10, children: [{ name: "home", bytes: 10, children: [] }] };
    const rows = flatten(unix, new Set(["/"]), "/");
    expect(rows[1].path).toBe("/home");
    expect(parentKey(rows, 1)).toBe("/");
    expect(parentKey(rows, 0)).toBeNull();
  });
});

describe("file paths", () => {
  it("splits name and folder", () => {
    expect([fileName("C:\\a\\b.iso"), folderOf("C:\\a\\b.iso")]).toEqual(["b.iso", "C:\\a"]);
    expect([fileName("/swapfile"), folderOf("/swapfile")]).toEqual(["swapfile", "/"]);
    expect(folderOf("C:\\hiberfil.sys")).toBe("C:\\");
  });
});

describe("formatDuration", () => {
  it("uses minutes and seconds", () => {
    expect(formatDuration(112.4, "id")).toBe("1 menit 52 detik");
    expect(formatDuration(45, "en")).toBe("45 seconds");
    expect(formatDuration(61, "en")).toBe("1 minute 1 second");
    expect(formatDuration(120, "id")).toBe("2 menit");
  });
});

describe("withoutPath", () => {
  const report = (): AnalysisReport => ({
    seconds: 1,
    tree: {
      name: "C:\\",
      bytes: 1000,
      children: [
        {
          name: "Users",
          bytes: 700,
          children: [
            {
              name: "budi",
              bytes: 700,
              children: [
                { name: "Downloads", bytes: 300, children: [{ name: "old", bytes: 200, children: [] }] },
                { name: "code", bytes: 150, children: [{ name: "app", bytes: 150, children: [{ name: "node_modules", bytes: 120, children: [] }] }] },
              ],
            },
          ],
        },
        { name: "Windows", bytes: 200, children: [] },
      ],
    },
    nodeModules: [{ path: "C:\\Users\\budi\\code\\app", bytes: 120 }],
    summary: {
      finishedAt: "",
      root: "C:\\",
      counted: 1000,
      uncounted: null,
      files: 9,
      folders: 9,
      unreadable: 0,
      topFolders: [
        { name: "Users", bytes: 700 },
        { name: "Windows", bytes: 200 },
      ],
      bigFiles: [
        { path: "C:\\Users\\budi\\Downloads\\old\\disk.iso", bytes: 150, kind: "diskImage" },
        { path: "C:\\Users\\budi\\Downloads\\film.mkv", bytes: 60, kind: "other" },
      ],
      nodeModulesBytes: 120,
    },
  });

  it("takes a folder out of the tree and from every folder above it", () => {
    const { report: next, bytes, nodeModulesBytes } = withoutPath(report(), "C:\\Users\\budi\\Downloads\\old", "\\");
    expect([bytes, nodeModulesBytes]).toEqual([200, 0]);
    expect(next.tree.bytes).toBe(800);
    const downloads = next.tree.children[0].children[0].children[0];
    expect([downloads.bytes, downloads.children.length]).toEqual([100, 0]);
    expect(next.summary.counted).toBe(800);
    expect(next.summary.topFolders[0].bytes).toBe(500);
    expect(next.summary.bigFiles.map((f) => f.path)).toEqual(["C:\\Users\\budi\\Downloads\\film.mkv"]);
  });

  it("takes out a large file that the tree only counts", () => {
    const { report: next, bytes } = withoutPath(report(), "C:\\Users\\budi\\Downloads\\film.mkv", "\\");
    expect(bytes).toBe(60);
    expect(next.tree.children[0].children[0].children[0].bytes).toBe(240);
    expect(next.summary.bigFiles).toHaveLength(1);
  });

  it("takes out a project's node_modules and its row", () => {
    const { report: next, bytes, nodeModulesBytes } = withoutPath(report(), "C:\\Users\\budi\\code\\app\\node_modules", "\\");
    expect([bytes, nodeModulesBytes]).toEqual([120, 120]);
    expect(next.nodeModules).toEqual([]);
    expect(next.summary.nodeModulesBytes).toBe(0);
    expect(next.tree.children[0].children[0].children[1].children[0].children).toEqual([]);
  });

  it("leaves a folder with a longer name alone and keeps the old report", () => {
    const before = report();
    const { report: next } = withoutPath(before, "C:\\Users\\budi\\Down", "\\");
    expect(next.tree.bytes).toBe(1000);
    expect(before.tree.bytes).toBe(1000);
    const moved = withoutPath(before, "C:\\Users\\budi\\code", "\\");
    expect(moved.nodeModulesBytes).toBe(120);
    expect(before.nodeModules).toHaveLength(1);
  });
});
