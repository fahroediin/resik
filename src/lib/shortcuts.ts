import type { Capabilities } from "./api";

type KeyPress = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

export type Shortcut = { page: number } | { refresh: true } | { find: true };

/** Ctrl (Cmd on macOS) with 1..6 opens a page, with R refreshes, with F searches. */
export function shortcut(e: KeyPress, os: Capabilities["os"]): Shortcut | null {
  const [main, other] = os === "macos" ? [e.metaKey, e.ctrlKey] : [e.ctrlKey, e.metaKey];
  if (!main || other || e.altKey || e.shiftKey) return null;
  if (/^[1-6]$/.test(e.key)) return { page: Number(e.key) - 1 };
  const key = e.key.toLowerCase();
  return key === "r" ? { refresh: true } : key === "f" ? { find: true } : null;
}
