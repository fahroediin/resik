import { describe, expect, it } from "vitest";
import type { Optimized, Trim } from "./api";
import { ASK, canTrim, freeChange, HIBERNATION, trimState } from "./optimize";

const trim = (more: Partial<Trim>): Trim => ({ supported: null, enabled: null, automatic: null, last: null, ...more });

describe("trimState", () => {
  it.each([
    [{ supported: false, enabled: true, automatic: true }, "trimUnsupported"],
    [{ supported: true, enabled: false, automatic: true }, "trimOff"],
    [{ supported: true, enabled: true, automatic: true }, "trimAuto"],
    [{ supported: true, enabled: true, automatic: false }, "trimManual"],
    [{ enabled: true }, "trimOn"],
    [{}, "trimUnknown"],
  ])("%o is %s", (given, text) => expect(trimState(trim(given)).text).toBe(text));

  it("is only offered where it can work", () => {
    expect(canTrim(trim({}))).toBe(true);
    expect(canTrim(trim({ supported: false }))).toBe(false);
    expect(canTrim(trim({ enabled: false }))).toBe(false);
  });
});

describe("hibernation", () => {
  it("always offers a way back to full", () => {
    for (const state of ["reduced", "off"] as const) {
      expect(HIBERNATION[state].steps.map((s) => s.action)).toContain("hibernate-full");
    }
  });

  it("asks before anything that takes a feature away", () => {
    expect(Object.keys(ASK).sort()).toEqual(["component-cleanup", "hibernate-off", "hibernate-reduced"]);
  });
});

describe("freeChange", () => {
  const free = (freeBefore: number | null, freeAfter: number | null): Optimized => ({
    restartNeeded: false,
    restorePoints: null,
    freeBefore,
    freeAfter,
  });
  it("ignores small differences and unknown sizes", () => {
    expect(freeChange(free(10e9, 16e9))).toBe("changed");
    expect(freeChange(free(16e9, 10e9))).toBe("changed");
    expect(freeChange(free(10e9, 10.01e9))).toBe("same");
    expect(freeChange(free(null, 10e9))).toBeNull();
  });
});
