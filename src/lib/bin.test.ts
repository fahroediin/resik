import { describe, expect, it } from "vitest";
import type { BinItem } from "./api";
import { biggestFirst, fromPlace, withSizes } from "./bin";

const item = (id: string, bytes: number | null, more: Partial<BinItem> = {}): BinItem => ({
  id,
  name: id,
  folder: "C:\\Users\\budi",
  path: `C:\\Users\\budi\\${id}`,
  deletedAt: 100,
  bytes,
  isFolder: bytes === null,
  ...more,
});
const ids = (items: BinItem[]) => items.map((i) => i.id);

describe("the Recycle Bin list", () => {
  it("puts the biggest first and unknown sizes last, by name", () => {
    expect(ids(biggestFirst([item("b", null), item("small", 1), item("a", null), item("big", 9)]))).toEqual(["big", "small", "a", "b"]);
  });

  it("fills in the folder sizes that were counted and leaves the rest", () => {
    const list = withSizes([item("folder", null), item("other", null), item("file", 5)], [{ id: "folder", bytes: 70, atLeast: true }]);
    expect(list.map((i) => [i.bytes, i.atLeast ?? false])).toEqual([[70, true], [null, false], [5, false]]);
  });

  it("finds what was just moved, the newest when its name was binned before", () => {
    const old = item("1", 5, { path: "C:\\Users\\budi\\old.iso", deletedAt: 100 });
    const fresh = item("2", 5, { path: "C:\\Users\\Budi\\old.iso", deletedAt: 200 });
    expect(fromPlace([old, fresh], "C:\\Users\\budi\\old.iso", "windows")).toBe("2");
    expect(fromPlace([old, fresh], "C:\\Users\\budi\\new.iso", "windows")).toBeNull();
  });

  it("minds the case of a name on Linux", () => {
    expect(fromPlace([item("1", 5, { path: "/home/budi/Old" })], "/home/budi/old", "linux")).toBeNull();
  });
});
