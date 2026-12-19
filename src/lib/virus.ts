import type { Capabilities, ScanRequest, ThreatState, Virus } from "./api";
import type { Key } from "./i18n";

export type ScanKind = ScanRequest["kind"] | "offline";
export type Choice = { kind: ScanKind; name: Key; note: Key; action: Key };

const FOLDER: Choice = { kind: "folder", name: "scanFolder", note: "scanFolderNote", action: "pickFolder" };
const DEFENDER: Choice[] = [
  { kind: "quick", name: "scanQuick", note: "scanQuickNote", action: "scan" },
  FOLDER,
  { kind: "full", name: "scanFull", note: "scanFullNote", action: "scan" },
  { kind: "offline", name: "scanOffline", note: "scanOfflineNote", action: "scanRestart" },
];
const CLAMAV: Choice[] = [
  { kind: "downloads", name: "scanDownloads", note: "scanDownloadsNote", action: "scan" },
  { kind: "home", name: "scanHome", note: "scanHomeNote", action: "scan" },
  FOLDER,
];
export const choices = (engine: Capabilities["virusEngine"]) => (engine === "defender" ? DEFENDER : CLAMAV);

/** Why this computer cannot scan right now; null when it can. */
export function blocked(virus: Virus): Key | null {
  if (virus.state === "passive") return "scanBlockedPassive";
  if (virus.state === "off") return "scanBlockedOff";
  if (virus.state === "installed" && virus.definitionAgeDays === null) return "scanBlockedDefinitions";
  return null;
}

export const isUnhandled = (state: ThreatState) => state === "open" || state === "found";

/** The file to show in the file manager: a find inside an archive is shown as the archive. */
export function fileOf(path: string): string | null {
  const file = path.split("->")[0];
  return /^([A-Za-z]:\\|\/)/.test(file) ? file : null;
}
