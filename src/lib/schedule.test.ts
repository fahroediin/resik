import { describe, expect, it } from "vitest";
import { hourText, lastText, nextText, weekdays, withEvery } from "./schedule";

describe("schedule", () => {
  it("lists weekdays from Monday", () => {
    expect(weekdays("id")[0]).toBe("Senin");
    expect(weekdays("en")[6]).toBe("Sunday");
  });

  it("never keeps a day that the week does not have", () => {
    expect(withEvery({ every: "monthly", day: 20, hour: 3 }, "weekly")).toEqual({ every: "weekly", day: 7, hour: 3 });
    expect(withEvery({ every: "weekly", day: 3, hour: 3 }, "monthly").day).toBe(3);
    expect(withEvery({ every: "monthly", day: 20, hour: 3 }, "off").day).toBe(20);
  });

  it("writes times in the style of the language", () => {
    expect(hourText(3, "id")).toBe("03.00");
    expect(nextText("2026-12-20T12:00:00", "id")).toBe("Minggu, 20 Des, 12.00");
    expect(nextText("2026-12-20T12:00:00", "en")).toBe("Sunday, Dec 20, 12:00");
  });

  it("tells how the last run ended", () => {
    const last = { time: "", ok: true, freed: null, threats: null };
    expect(lastText("clean", { ...last, freed: 1024 ** 3 }, "id")).toEqual(["lastFreed", { size: "1,0 GB" }]);
    expect(lastText("scan", { ...last, threats: 0 }, "id")[0]).toBe("lastSafe");
    expect(lastText("scan", { ...last, threats: 2 }, "id")).toEqual(["lastThreats", { count: 2 }]);
    expect(lastText("scan", { ...last, ok: false }, "id")[0]).toBe("lastFailed");
  });
});
