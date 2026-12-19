import { describe, expect, it } from "vitest";
import type { FolderNode } from "./api";
import { formatDuration } from "./format";
import { fileName, flatten, folderOf, parentKey } from "./tree";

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
