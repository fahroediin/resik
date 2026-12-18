import { describe, expect, it } from "vitest";
import { formatSize } from "./format";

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
