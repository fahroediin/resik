import { describe, expect, it } from "vitest";
import { STRINGS, resolveLang, translate } from "./i18n";
import { pushHistory, sparkline } from "./history";
import { shortcut } from "./shortcuts";
import { resolveTheme } from "./theme";

const key = (k: string, mods: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }> = {}) => ({
  key: k, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...mods,
});

describe("language", () => {
  it("follows the setting, then the system", () => {
    expect(resolveLang("en", "id-ID")).toBe("en");
    expect(resolveLang(null, "id-ID")).toBe("id");
    expect(resolveLang(null, "in")).toBe("id");
    expect(resolveLang(null, "fr-FR")).toBe("en");
  });

  it("fills placeholders", () => {
    expect(translate("id", "diskFree", { size: "47 GB" })).toContain("47 GB");
  });

  it("uses the same placeholders in both languages", () => {
    const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    for (const k of Object.keys(STRINGS.id) as (keyof typeof STRINGS.id)[]) {
      expect(names(STRINGS.en[k]), k).toEqual(names(STRINGS.id[k]));
      expect(STRINGS.en[k].trim(), k).not.toBe("");
    }
  });
});

describe("theme", () => {
  it("follows the system unless set", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
  });
});

describe("history", () => {
  it("keeps the last 60 seconds", () => {
    let h: number[] = [];
    for (let i = 0; i < 40; i++) h = pushHistory(h, i);
    expect(h).toHaveLength(31);
    expect(h.at(-1)).toBe(39);
  });

  it("draws the newest sample at the right edge", () => {
    const { line, area } = sparkline([0, 100], 300, 40);
    expect(line).toBe("M290 40L300 0");
    expect(area).toBe("M290 40L300 0L300 40L290 40Z");
    expect(sparkline([5], 300, 40).line).toBe("");
  });
});

describe("shortcuts", () => {
  it("uses Ctrl on Windows and Linux, Cmd on macOS", () => {
    expect(shortcut(key("2", { ctrlKey: true }), "windows")).toEqual({ page: 1 });
    expect(shortcut(key("6", { metaKey: true }), "macos")).toEqual({ page: 5 });
    expect(shortcut(key("2", { ctrlKey: true }), "macos")).toBeNull();
    expect(shortcut(key("7", { ctrlKey: true }), "linux")).toBeNull();
  });
  it("refreshes with R and ignores other modifiers", () => {
    expect(shortcut(key("r", { ctrlKey: true }), "linux")).toEqual({ refresh: true });
    expect(shortcut(key("r", { ctrlKey: true, altKey: true }), "linux")).toBeNull();
    expect(shortcut(key("1"), "windows")).toBeNull();
  });
});
