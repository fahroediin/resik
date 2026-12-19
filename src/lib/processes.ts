import type { ProcessLock, ProcessRow, ProcessTarget } from "./api";

export type SortKey = "name" | "pid" | "cpu" | "memory" | "io";
export type View = { query: string; grouped: boolean; sort: SortKey; descending: boolean };

/** One line of the table: a process, or all processes of one app. */
export type Entry = {
  key: string;
  name: string;
  pid: number;
  count: number;
  cpu: number;
  memory: number;
  io: number;
  /** Set when nothing in this entry may be ended. */
  locked: ProcessLock | null;
  targets: ProcessTarget[];
};

export function arrange(rows: ProcessRow[], { query, grouped, sort, descending }: View): Entry[] {
  const wanted = query.trim().toLowerCase();
  const entries = new Map<string, Entry>();
  for (const row of rows) {
    const found = `${row.app}\n${row.name}`.toLowerCase().includes(wanted) || String(row.pid) === wanted;
    if (!found) continue;
    const key = grouped ? row.app.toLowerCase() : `${row.pid}:${row.started}`;
    let entry = entries.get(key);
    if (!entry) {
      const name = grouped ? row.app : row.name;
      entry = { key, name, pid: row.pid, count: 0, cpu: 0, memory: 0, io: 0, locked: row.locked, targets: [] };
      entries.set(key, entry);
    }
    entry.count++;
    entry.cpu += row.cpu;
    entry.memory += row.memory;
    entry.io += row.io;
    if (!row.locked) {
      entry.locked = null;
      entry.targets.push({ pid: row.pid, started: row.started });
    }
  }
  const direction = descending ? -1 : 1;
  const byName = (a: Entry, b: Entry) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
  return [...entries.values()].sort((a, b) => {
    const order = sort === "name" ? byName(a, b) : a[sort] - b[sort];
    return order * direction || byName(a, b) || a.pid - b.pid;
  });
}

export const ROW_HEIGHT = 32;
const MARGIN = 8;

/** Which rows to draw; a busy computer has hundreds and they change every 2 s. */
export function visibleSlice(scrollTop: number, height: number, count: number): { from: number; to: number } {
  const from = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - MARGIN);
  const to = Math.ceil((scrollTop + height) / ROW_HEIGHT) + MARGIN;
  return { from: Math.min(from, count), to: Math.min(to, count) };
}
