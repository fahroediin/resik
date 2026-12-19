import type { Capabilities } from "./api";

type KeyPress = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

/** Ctrl (Cmd on macOS) with 1..6 opens a page, with R refreshes. */
export function shortcut(e: KeyPress, os: Capabilities["os"]): { page: number } | { refresh: true } | null {
  const [main, other] = os === "macos" ? [e.metaKey, e.ctrlKey] : [e.ctrlKey, e.metaKey];
  if (!main || other || e.altKey || e.shiftKey) return null;
  if (/^[1-6]$/.test(e.key)) return { page: Number(e.key) - 1 };
  return e.key.toLowerCase() === "r" ? { refresh: true } : null;
}
