import { describe, expect, it } from "vitest";
import rust from "../../src-tauri/src/cleaner/targets.rs?raw";
import type { CleanItem } from "./api";
import { TARGET_TEXT, defaultChoice, isMinimum, picked, toggleAll, totalBytes } from "./cleaning";

const item = (id: string, more: Partial<CleanItem> = {}): CleanItem => ({
  id, group: "system", bytes: 10, atLeast: false, admin: false, selectAll: true, state: "ready", ...more,
});
const items = [
  item("temp"),
  item("update", { admin: true }),
  item("chrome", { group: "browser", state: "running" }),
  item("npm", { group: "developer", bytes: null }),
  item("bin", { group: "trash", selectAll: false }),
];

describe("cleaner choice", () => {
  it("starts with caches that cost nothing to lose", () => {
    expect(defaultChoice(items)).toEqual(["temp", "chrome"]);
  });

  it("only counts what can be cleaned now", () => {
    const now = picked(items, new Set(["temp", "chrome", "npm"]));
    expect(now.map((i) => i.id)).toEqual(["temp", "npm"]);
    expect(totalBytes(now)).toBe(10);
  });

  it("calls the total a minimum when a part cannot be read", () => {
    expect(isMinimum([item("temp")])).toBe(false);
    expect(isMinimum([item("temp"), item("reports", { atLeast: true })])).toBe(true);
    expect(isMinimum([item("temp"), item("npm", { bytes: null })])).toBe(true);
  });

  it("never selects the trash with the rest and keeps a blocked choice", () => {
    expect([...toggleAll(items, new Set(), true)]).toEqual(["temp", "update", "npm"]);
    expect([...toggleAll(items, new Set(["temp", "chrome", "bin"]), false)]).toEqual(["chrome"]);
  });
});

it("has a text for exactly the targets that Rust knows", () => {
  const code = rust.split("#[cfg(test)]\nmod tests")[0].split("#[cfg(test)]\r\nmod tests")[0];
  const lists = code.slice(code.indexOf("const WINDOWS"));
  const ids = [...lists.matchAll(/(?:folder|command)\(\s*"([a-z-]+)"|\bid: "([a-z-]+)"/g)].map((m) => m[1] ?? m[2]);
  expect(new Set(ids)).toEqual(new Set(Object.keys(TARGET_TEXT)));
});
