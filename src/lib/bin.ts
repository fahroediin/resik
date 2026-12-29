import type { BinItem, BinFolderSize, Capabilities } from "./api";

/** Biggest first; sizes nobody knows yet go last, by name. */
export const biggestFirst = (items: BinItem[]): BinItem[] =>
  [...items].sort((a, b) => (b.bytes ?? -1) - (a.bytes ?? -1) || a.name.localeCompare(b.name));

export function withSizes(items: BinItem[], sizes: BinFolderSize[]): BinItem[] {
  const known = new Map(sizes.map((s) => [s.id, s]));
  return items.map((item) => {
    const size = known.get(item.id);
    return size ? { ...item, bytes: size.bytes, atLeast: size.atLeast } : item;
  });
}

/** The item that was at `path`, the newest if more than one was. */
export function fromPlace(items: BinItem[], path: string, os: Capabilities["os"]): string | null {
  const same = (p: string) => (os === "windows" ? p.toLowerCase() : p);
  const found = items.filter((i) => same(i.path) === same(path)).sort((a, b) => (b.deletedAt ?? 0) - (a.deletedAt ?? 0));
  return found[0]?.id ?? null;
}
