import { describe, expect, it } from "vitest";
import { daysBetween, formatDay, formatPercent, formatSize, formatUptime } from "./format";

describe("formatSize", () => {
  it("uses Indonesian decimal comma by default", () => {
    expect(formatSize(1.5 * 1024 ** 3)).toBe("1,5 GB");
  });

  it("uses English decimal point for en", () => {
    expect(formatSize(1.5 * 1024 ** 3, "en")).toBe("1.5 GB");
  });

  it("shows whole numbers below one gigabyte", () => {
    expect(formatSize(396 * 1024 ** 2)).toBe("396 MB");
    expect(formatSize(753 * 1024)).toBe("753 KB");
    expect(formatSize(12)).toBe("12 B");
  });

  it("switches to terabytes", () => {
    expect(formatSize(2 * 1024 ** 4)).toBe("2,0 TB");
  });

  it("treats negative or invalid input as zero", () => {
    expect(formatSize(-5)).toBe("0 B");
    expect(formatSize(Number.NaN)).toBe("0 B");
  });
});

describe("formatPercent", () => {
  it("rounds and stays within 0 to 100", () => {
    expect(formatPercent(22.6)).toBe("23%");
    expect(formatPercent(120)).toBe("100%");
    expect(formatPercent(Number.NaN)).toBe("0%");
  });
});

describe("formatUptime", () => {
  it("shows the two largest units", () => {
    const s = 5 * 86400 + 22 * 3600 + 59 * 60;
    expect(formatUptime(s, "id")).toBe("5 hari 22 jam");
    expect(formatUptime(s, "en")).toBe("5 days 22 hours");
    expect(formatUptime(3600 + 60, "en")).toBe("1 hour 1 minute");
    expect(formatUptime(30, "id")).toBe("0 menit");
  });
});

describe("days", () => {
  const now = new Date(2026, 11, 19, 8, 0);
  it("counts calendar days, not 24 hour blocks", () => {
    expect(daysBetween(new Date(2026, 11, 18, 23, 0), now)).toBe(1);
    expect(daysBetween(new Date(2026, 11, 19, 1, 0), now)).toBe(0);
  });
  it("names recent days", () => {
    expect(formatDay(0, "id")).toBe("hari ini");
    expect(formatDay(1, "id")).toBe("kemarin");
    expect(formatDay(1, "en")).toBe("yesterday");
    expect(formatDay(12, "en")).toBe("12 days ago");
  });
});
