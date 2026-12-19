import { ArrowDown, ArrowUp, Lock, ShieldCheck, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Notice } from "../components/Notice";
import { Switch } from "../components/Switch";
import { VirtualTable } from "../components/VirtualTable";
import type { Tone } from "../components/Status";
import { api, type AppInfo, type ProcessRow, type ProcessTarget } from "../lib/api";
import { formatDecimalPercent, formatSize } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import { arrange, type SortKey, type View } from "../lib/processes";

const COLUMNS: { key: SortKey; label: Key }[] = [
  { key: "name", label: "colName" },
  { key: "pid", label: "colPid" },
  { key: "cpu", label: "cpu" },
  { key: "memory", label: "memory" },
  { key: "io", label: "colDisk" },
];

type Choice = { name: string; targets: ProcessTarget[] };
type Result = { tone: Tone; text: string; retry?: Choice };

export function ProcessList({ info }: { info: AppInfo }) {
  const { lang, t } = useText();
  const [rows, setRows] = useState<ProcessRow[] | null>(null);
  const [view, setView] = useState<View>({ query: "", grouped: true, sort: "memory", descending: true });
  const [activeKey, setActiveKey] = useState<string | null>(null);
  const [asking, setAsking] = useState<Choice | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Result | null>(null);
  const grid = useRef<HTMLDivElement>(null);

  useEffect(() => api.onProcesses(setRows), []);
  const entries = useMemo(() => arrange(rows ?? [], view), [rows, view]);
  const active = entries.find((e) => e.key === activeKey);
  const lockReason = active?.locked ? t(active.locked === "system" ? "lockedSystem" : "lockedResik") : undefined;

  function sortBy(key: SortKey) {
    const descending = view.sort === key ? !view.descending : key !== "name" && key !== "pid";
    setView({ ...view, sort: key, descending });
  }

  function ask() {
    if (active && active.targets.length > 0 && !busy) setAsking({ name: active.name, targets: active.targets });
  }

  function onKey(e: KeyboardEvent): boolean {
    const mac = info.capabilities.os === "macos";
    const wanted = mac ? e.key === "Backspace" && e.metaKey : e.key === "Delete";
    if (wanted) ask();
    return wanted;
  }

  async function end({ name, targets }: Choice, admin: boolean) {
    setAsking(null);
    setResult(null);
    setBusy(true);
    try {
      const answer = await api.endProcesses(name, targets, admin);
      if (answer.status === "cancelled") setResult({ tone: "muted", text: t("adminCancelled") });
      else if (answer.status !== "done") setResult({ tone: "danger", text: t("endFailed", { name }) });
      else {
        const { ended, denied, locked, failed } = answer.result;
        const canRetry = !admin && !info.admin && info.capabilities.elevation;
        if (denied.length > 0) {
          setResult({
            tone: "warn",
            text: t("endDenied", { name }),
            retry: canRetry ? { name, targets: denied } : undefined,
          });
        } else if (failed + locked > 0) {
          setResult({ tone: "danger", text: t("endPartly", { name, ended, failed: failed + locked }) });
        } else setResult({ tone: "ok", text: t("endDone", { name }) });
      }
    } catch {
      setResult({ tone: "danger", text: t("endFailed", { name }) });
    } finally {
      setBusy(false);
      // The button or dialog that had the focus is gone or disabled.
      grid.current?.focus();
    }
  }

  const retry = result?.retry;
  return (
    <>
      <div className="toolbar">
        <input
          id="search"
          type="search"
          placeholder={t("searchProcess")}
          aria-label={t("searchProcess")}
          value={view.query}
          onChange={(e) => setView({ ...view, query: e.target.value })}
        />
        <Switch on={view.grouped} label={t("group")} onChange={(grouped) => setView({ ...view, grouped })} />
        <span className="toolbar-end" title={lockReason}>
          <Button icon={X} disabled={!active || active.targets.length === 0 || busy} onClick={ask}>
            {t("endProcess")}
          </Button>
        </span>
      </div>
      {result && (
        <Notice
          tone={result.tone}
          text={result.text}
          onClose={() => setResult(null)}
          action={
            retry && (
              <Button icon={ShieldCheck} onClick={() => end(retry, true)}>
                {t("tryAdmin")}
              </Button>
            )
          }
        />
      )}
      <VirtualTable
        ref={grid}
        label={t("processes")}
        className="process-table"
        busy={rows === null}
        columns={COLUMNS.map(({ key, label }) => ({
          key,
          sort: view.sort !== key ? "none" : view.descending ? "descending" : "ascending",
          head: (
            <button type="button" onClick={() => sortBy(key)}>
              {t(label)}
              {view.sort === key && (view.descending ? <ArrowDown size={16} /> : <ArrowUp size={16} />)}
            </button>
          ),
        }))}
        rows={entries}
        rowKey={(e) => e.key}
        activeKey={activeKey}
        onActive={setActiveKey}
        onKey={onKey}
        note={rows === null ? t("loading") : entries.length === 0 && t("noMatch", { query: view.query.trim() })}
        cells={(entry) => (
          <>
            <div role="gridcell" className="cell-name" title={entry.name}>
              <span>{entry.name}</span>
              {entry.locked && <Lock size={16} role="img" aria-label={t("lockedShort")} />}
            </div>
            <div role="gridcell">{entry.count > 1 ? t("processCount", { count: entry.count }) : entry.pid}</div>
            <div role="gridcell">{formatDecimalPercent(entry.cpu, lang)}</div>
            <div role="gridcell">{formatSize(entry.memory, lang)}</div>
            <div role="gridcell">{formatSize(entry.io, lang)}/s</div>
          </>
        )}
      />
      <p className="caption">{lockReason ?? (rows ? t("processTotal", { count: rows.length }) : "\u00a0")}</p>
      {asking && (
        <Confirm
          title={t("endTitle", { name: asking.name })}
          text={t(asking.targets.length > 1 ? "endTextMany" : "endText", { count: asking.targets.length })}
          action={t("endProcess")}
          onConfirm={() => end(asking, false)}
          onClose={() => setAsking(null)}
        />
      )}
    </>
  );
}
