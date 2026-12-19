import { createContext, useContext } from "react";
import type { Lang } from "./format";

const id = {
  navMain: "Menu utama",
  overview: "Ringkasan",
  processes: "Proses",
  analysis: "Analisis Disk",
  cleaner: "Pembersih",
  virus: "Pindai Virus",
  optimize: "Optimasi",
  schedule: "Jadwal",
  settings: "Pengaturan",
  adminYes: "Berjalan sebagai admin",
  adminNo: "Berjalan sebagai pengguna biasa",

  cpu: "CPU",
  memory: "RAM",
  systemDisk: "Disk sistem",
  of: "{used} dari {total}",
  diskUsed: "{percent} terpakai",
  diskFree: "Sisa {size}",
  diskAlmostFull: "Hampir penuh",
  chartLabel: "{name}, 60 detik terakhir. Sekarang {value}.",
  chartNow: "sekarang",
  chartAgo: "{seconds} dtk lalu",

  cleanTitle: "Bisa dibersihkan dengan aman",
  cleanNever: "Belum diukur",
  cleanNeverHint: "Resik menghitung ukuran cache dan file sementara. Tidak ada yang dihapus.",
  cleanMeasured: "Cache dan file sementara, diukur {day}",
  measure: "Ukur",
  measureAgain: "Ukur ulang",
  measuring: "Mengukur",
  measureFailed: "Pengukuran gagal. Coba lagi.",

  virusTitle: "Perlindungan virus",
  virusChecking: "Memeriksa status",
  defenderActive: "Microsoft Defender aktif",
  defenderPassive: "Antivirus lain yang bertugas",
  defenderOff: "Microsoft Defender mati",
  defenderUnknown: "Status Defender tidak terbaca",
  defenderPassiveHint: "Defender dalam mode pasif.",
  defenderOffHint: "Nyalakan lewat aplikasi Windows Security.",
  defenderUnknownHint: "Periksa lewat aplikasi Windows Security.",
  realTimeOff: "Perlindungan real-time mati",
  definitionsDay: "Definisi diperbarui {day}",
  definitionsNever: "Definisi belum pernah diperbarui",
  lastScan: "Pindai terakhir {day}",
  lastScanNever: "Belum pernah memindai",
  clamInstalled: "ClamAV terpasang",
  clamMissing: "ClamAV belum terpasang",
  clamInstalledHint: "Resik bisa memakainya untuk memindai folder.",
  clamMissingMac: "macOS punya XProtect yang bekerja sendiri. Pindai manual butuh ClamAV.",
  clamMissingLinux: "Pindai virus butuh ClamAV. Resik tidak memasangnya otomatis.",

  disks: "Disk",
  drives: "Kesehatan drive",
  healthy: "Sehat",
  warning: "Perlu perhatian",
  failing: "Hampir rusak, cadangkan data",
  healthUnknown: "Tidak diketahui",
  uptime: "Menyala",
  uptimeHint: "Sudah lebih dari 7 hari. Restart bisa membuat komputer lebih ringan.",

  notReady: "Halaman {page} belum tersedia",
  notReadyHint: "Bagian ini masih dikerjakan untuk rilis 1.0.0.",
  retry: "Coba lagi",
  connectFailed: "Resik gagal membaca data aplikasi",

  language: "Bahasa",
  langSystem: "Ikut sistem",
  theme: "Tema",
  themeSystem: "Ikut sistem",
  themeLight: "Terang",
  themeDark: "Gelap",
  saveFailed: "Pengaturan gagal disimpan. Pilihan ini hanya berlaku sampai Resik ditutup.",
  about: "Tentang",
  version: "Versi {version}",
  github: "Buka di GitHub",
  linkFailed: "Tautan gagal dibuka",
  copyFailed: "Email gagal disalin",

  donate: "Donasi",
  donateText: "Resik gratis, tanpa iklan, dan tanpa akun. Kalau bermanfaat, kamu bisa mendukung pengembangannya.",
  saweria: "Dukung lewat Saweria",
  sendEmail: "Kirim email",
  copyEmail: "Salin email",
  copied: "Tersalin",
};

const en: Record<keyof typeof id, string> = {
  navMain: "Main menu",
  overview: "Overview",
  processes: "Processes",
  analysis: "Disk Analysis",
  cleaner: "Cleaner",
  virus: "Virus Scan",
  optimize: "Optimize",
  schedule: "Schedule",
  settings: "Settings",
  adminYes: "Running as admin",
  adminNo: "Running as a standard user",

  cpu: "CPU",
  memory: "RAM",
  systemDisk: "System disk",
  of: "{used} of {total}",
  diskUsed: "{percent} used",
  diskFree: "{size} free",
  diskAlmostFull: "Almost full",
  chartLabel: "{name}, last 60 seconds. Now {value}.",
  chartNow: "now",
  chartAgo: "{seconds} s ago",

  cleanTitle: "Safe to clean",
  cleanNever: "Not measured yet",
  cleanNeverHint: "Resik adds up caches and temporary files. Nothing is deleted.",
  cleanMeasured: "Caches and temporary files, measured {day}",
  measure: "Measure",
  measureAgain: "Measure again",
  measuring: "Measuring",
  measureFailed: "Measuring failed. Try again.",

  virusTitle: "Virus protection",
  virusChecking: "Checking status",
  defenderActive: "Microsoft Defender is on",
  defenderPassive: "Another antivirus is in charge",
  defenderOff: "Microsoft Defender is off",
  defenderUnknown: "Defender status could not be read",
  defenderPassiveHint: "Defender is in passive mode.",
  defenderOffHint: "Turn it on in the Windows Security app.",
  defenderUnknownHint: "Check it in the Windows Security app.",
  realTimeOff: "Real-time protection is off",
  definitionsDay: "Definitions updated {day}",
  definitionsNever: "Definitions were never updated",
  lastScan: "Last scan {day}",
  lastScanNever: "Never scanned",
  clamInstalled: "ClamAV is installed",
  clamMissing: "ClamAV is not installed",
  clamInstalledHint: "Resik can use it to scan folders.",
  clamMissingMac: "macOS has XProtect, which works on its own. Manual scans need ClamAV.",
  clamMissingLinux: "Virus scans need ClamAV. Resik does not install it for you.",

  disks: "Disks",
  drives: "Drive health",
  healthy: "Healthy",
  warning: "Needs attention",
  failing: "Failing, back up your data",
  healthUnknown: "Unknown",
  uptime: "Uptime",
  uptimeHint: "More than 7 days. A restart can make the computer feel lighter.",

  notReady: "The {page} page is not available yet",
  notReadyHint: "This part is still being built for the 1.0.0 release.",
  retry: "Try again",
  connectFailed: "Resik could not read its app data",

  language: "Language",
  langSystem: "Follow system",
  theme: "Theme",
  themeSystem: "Follow system",
  themeLight: "Light",
  themeDark: "Dark",
  saveFailed: "Settings could not be saved. This choice lasts until Resik closes.",
  about: "About",
  version: "Version {version}",
  github: "Open on GitHub",
  linkFailed: "The link could not be opened",
  copyFailed: "The email could not be copied",

  donate: "Donate",
  donateText: "Resik is free, with no ads and no account. If it helps you, you can support its development.",
  saweria: "Support on Saweria",
  sendEmail: "Send email",
  copyEmail: "Copy email",
  copied: "Copied",
};

export const STRINGS = { id, en };
export type Key = keyof typeof id;
export type Values = Record<string, string | number>;

export function translate(lang: Lang, key: Key, values: Values = {}): string {
  return STRINGS[lang][key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? ""));
}

/** The setting wins; otherwise Indonesian on Indonesian systems, English elsewhere. */
export function resolveLang(setting: Lang | null, system: string): Lang {
  if (setting) return setting;
  return /^(id|in)\b/i.test(system) ? "id" : "en";
}

export const LangContext = createContext<Lang>("id");

export function useText() {
  const lang = useContext(LangContext);
  return { lang, t: (key: Key, values?: Values) => translate(lang, key, values) };
}
