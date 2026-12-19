import { describe, expect, it } from "vitest";
import type { Virus } from "./api";
import { formatDate } from "./format";
import { blocked, choices, fileOf } from "./virus";

const virus = (state: Virus["state"], definitionAgeDays: number | null = 0): Virus => ({
  state,
  definitionAgeDays,
  realTime: true,
  lastScan: null,
});

describe("virus page", () => {
  it("offers only the scans an engine has", () => {
    expect(choices("defender").map((c) => c.kind)).toEqual(["quick", "folder", "full", "offline"]);
    expect(choices("clamav").map((c) => c.kind)).toEqual(["downloads", "home", "folder"]);
  });

  it("blocks scans that cannot work", () => {
    expect(blocked(virus("active"))).toBeNull();
    expect(blocked(virus("unknown", null))).toBeNull();
    expect(blocked(virus("passive"))).toBe("scanBlockedPassive");
    expect(blocked(virus("off"))).toBe("scanBlockedOff");
    expect(blocked(virus("installed", 3))).toBeNull();
    expect(blocked(virus("installed", null))).toBe("scanBlockedDefinitions");
  });

  it("finds the file to show", () => {
    expect(fileOf("C:\\a.zip->b\\test.com")).toBe("C:\\a.zip");
    expect(fileOf("/home/budi/a b.txt")).toBe("/home/budi/a b.txt");
    expect(fileOf("HKCU\\Run")).toBeNull();
    expect(fileOf("")).toBeNull();
  });

  it("writes dates in both languages", () => {
    const day = new Date(2026, 11, 9, 8);
    expect(formatDate(day, "id")).toBe("9 Des 2026");
    expect(formatDate(day, "en")).toBe("Dec 9, 2026");
  });
});
