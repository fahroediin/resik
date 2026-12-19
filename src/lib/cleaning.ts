import type { CleanGroup, CleanItem } from "./api";
import type { Lang } from "./format";

type Text = [id: string, en: string];
const same = (name: string): Text => [name, name];

const BROWSER: Text = [
  "Login, riwayat, dan bookmark tetap ada.",
  "Logins, history and bookmarks stay.",
];
const APP: Text = ["Akun dan data kamu tetap ada.", "Your account and data stay."];
const PACKAGES: Text = [
  "Diunduh lagi saat proyek butuh.",
  "Fetched again when projects need them.",
];
const TRASH: Text = ["File yang kamu buang. Hilang permanen.", "Files you threw away. Gone for good."];

/** Name and one-sentence note for every target id in targets.rs. */
export const TARGET_TEXT: Record<string, { name: Text; note: Text }> = {
  "user-temp": {
    name: ["File sementara", "Temporary files"],
    note: ["Sisa aplikasi yang lebih tua dari 2 hari.", "App leftovers older than 2 days."],
  },
  "windows-temp": {
    name: ["Temp Windows", "Windows Temp"],
    note: ["Sisa sistem yang lebih tua dari 2 hari.", "System leftovers older than 2 days."],
  },
  "windows-update": {
    name: ["Windows Update", "Windows Update"],
    note: ["File update lebih tua dari 10 hari.", "Update installers older than 10 days."],
  },
  "delivery-optimization": {
    name: ["Delivery Optimization", "Delivery Optimization"],
    note: ["Salinan update untuk PC lain.", "Update copies to share with other PCs."],
  },
  "crash-dumps": {
    name: ["Rekaman crash", "App crash dumps"],
    note: ["Untuk mencari penyebab crash.", "For finding the cause of a crash."],
  },
  "error-reports": {
    name: ["Laporan error", "Error reports"],
    note: ["Laporan lama untuk Microsoft.", "Old reports meant for Microsoft."],
  },
  "memory-dump": {
    name: ["Rekaman blue screen", "Blue screen dump"],
    note: ["Untuk mencari penyebab blue screen.", "For finding the cause of a blue screen."],
  },
  thumbnails: {
    name: ["Gambar kecil file", "File thumbnails"],
    note: ["Dibuat lagi saat folder dibuka.", "Made again when a folder is opened."],
  },
  "user-logs": {
    name: ["Log aplikasi", "App logs"],
    note: ["Catatan aplikasi yang lebih tua dari 7 hari.", "App logs older than 7 days."],
  },
  "crash-reports": {
    name: ["Laporan crash", "Crash reports"],
    note: ["Untuk mencari penyebab crash.", "For finding the cause of a crash."],
  },
  apt: { name: ["Paket apt", "apt packages"], note: ["Pemasang paket yang sudah terpasang.", "Installers of installed packages."] },
  dnf: { name: ["Paket dnf", "dnf packages"], note: ["Pemasang paket yang sudah terpasang.", "Installers of installed packages."] },
  journal: {
    name: ["Log systemd", "systemd logs"],
    note: ["Catatan lebih tua dari 2 minggu.", "System logs older than 2 weeks."],
  },
  chrome: { name: same("Chrome"), note: BROWSER },
  chromium: { name: same("Chromium"), note: BROWSER },
  edge: { name: same("Edge"), note: BROWSER },
  brave: { name: same("Brave"), note: BROWSER },
  firefox: { name: same("Firefox"), note: BROWSER },
  opera: { name: same("Opera"), note: BROWSER },
  safari: { name: same("Safari"), note: BROWSER },
  discord: { name: same("Discord"), note: APP },
  teams: { name: same("Teams"), note: APP },
  vscode: { name: same("VS Code"), note: APP },
  slack: { name: same("Slack"), note: APP },
  spotify: {
    name: same("Spotify"),
    note: ["Lagu offline mungkin perlu diunduh lagi.", "Offline songs may need a new download."],
  },
  "steam-shaders": {
    name: ["Shader Steam", "Steam shaders"],
    note: ["Dibuat lagi saat game dijalankan.", "Made again when a game starts."],
  },
  npm: { name: same("npm"), note: PACKAGES },
  pip: { name: same("pip"), note: PACKAGES },
  yarn: { name: same("Yarn"), note: PACKAGES },
  pnpm: { name: same("pnpm"), note: ["Paket yang tak dipakai proyek mana pun.", "Packages that no project uses."] },
  gradle: { name: same("Gradle"), note: PACKAGES },
  nuget: { name: same("NuGet"), note: PACKAGES },
  homebrew: {
    name: same("Homebrew"),
    note: ["Versi lama dan unduhan tak terpakai.", "Old versions and unused downloads."],
  },
  "xcode-derived-data": {
    name: ["Hasil build Xcode", "Xcode build output"],
    note: ["Dibuat lagi saat proyek di-build.", "Made again by the next build."],
  },
  simulators: {
    name: ["Simulator lama", "Old simulators"],
    note: ["Simulator yang tak didukung Xcode lagi.", "Simulators Xcode no longer supports."],
  },
  "recycle-bin": { name: same("Recycle Bin"), note: TRASH },
  trash: { name: ["Sampah", "Trash"], note: TRASH },
};

export function targetText(id: string, lang: Lang): { name: string; note: string } {
  const text = TARGET_TEXT[id];
  const at = lang === "id" ? 0 : 1;
  return text ? { name: text.name[at], note: text.note[at] } : { name: id, note: "" };
}

export const GROUPS: CleanGroup[] = ["system", "browser", "app", "developer", "trash"];

/** Left out at first: what has to be downloaded again, and what asks for admin rights. */
export const defaultChoice = (items: CleanItem[]): string[] =>
  items.filter((i) => i.selectAll && !i.admin && i.group !== "developer").map((i) => i.id);

/** What a click on "clean" would really clean. */
export const picked = (items: CleanItem[], choice: ReadonlySet<string>): CleanItem[] =>
  items.filter((i) => i.state === "ready" && choice.has(i.id));

/** "Select all" never covers the trash and never drops a choice that cannot be seen now. */
export function toggleAll(items: CleanItem[], choice: ReadonlySet<string>, on: boolean): Set<string> {
  const next = new Set(choice);
  for (const item of items) {
    if (item.state !== "ready") continue;
    if (on && item.selectAll) next.add(item.id);
    else if (!on) next.delete(item.id);
  }
  return next;
}

export const totalBytes = (items: CleanItem[]) => items.reduce((sum, i) => sum + (i.bytes ?? 0), 0);

/** Cleaning may free more than `totalBytes` says. */
export const isMinimum = (items: CleanItem[]) => items.some((i) => i.atLeast || i.bytes === null);
