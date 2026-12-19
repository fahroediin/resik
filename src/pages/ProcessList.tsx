import { ArrowDown, ArrowUp, Lock, ShieldCheck, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Notice } from "../components/Notice";
import { Switch } from "../components/Switch";
import type { Tone } from "../components/Status";
import { api, type AppInfo, type ProcessRow, type ProcessTarget } from "../lib/api";
import { formatDecimalPercent, formatSize } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import { arrange, ROW_HEIGHT, visibleSlice, type SortKey, type View } from "../lib/processes";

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
  const [scroll, setScroll] = useState({ top: 0, height: 0 });
  const grid = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);

  useEffect(() => api.onProcesses(setRows), []);
  useEffect(() => {
    const el = body.current;
    if (!el) return;
    const update = () => setScroll({ top: el.scrollTop, height: el.clientHeight });
    const watch = new ResizeObserver(update);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  const entries = useMemo(() => arrange(rows ?? [], view), [rows, view]);
  const activeIndex = entries.findIndex((e) => e.key === activeKey);
  const active = entries[activeIndex];
  const slice = visibleSlice(scroll.top, scroll.height, entries.length);

  const lockReason = active?.locked ? t(active.locked === "system" ? "lockedSystem" : "lockedResik") : undefined;

  function sortBy(key: SortKey) {
    const descending = view.sort === key ? !view.descending : key !== "name" && key !== "pid";
    setView({ ...view, sort: key, descending });
  }

  function move(index: number) {
    const next = Math.min(entries.length - 1, Math.max(0, index));
    const el = body.current;
    if (!el || next < 0) return;
    setActiveKey(entries[next].key);
    const top = next * ROW_HEIGHT;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + ROW_HEIGHT > el.scrollTop + el.clientHeight) el.scrollTop = top + ROW_HEIGHT - el.clientHeight;
  }

  function ask() {
    if (active && active.targets.length > 0 && !busy) setAsking({ name: active.name, targets: active.targets });
  }

  function onKeyDown(e: KeyboardEvent) {
    const page = Math.max(1, Math.floor(scroll.height / ROW_HEIGHT) - 1);
    const steps: Record<string, number> = {
      ArrowDown: activeIndex + 1,
      ArrowUp: activeIndex < 0 ? 0 : activeIndex - 1,
      PageDown: activeIndex + page,
      PageUp: activeIndex - page,
      Home: 0,
      End: entries.length - 1,
    };
    const mac = info.capabilities.os === "macos";
    if (e.key in steps) move(steps[e.key]);
    else if (mac ? e.key === "Backspace" && e.metaKey : e.key === "Delete") ask();
    else return;
    e.preventDefault();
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
      <div
        ref={grid}
        className="table process-table"
        role="grid"
        aria-label={t("processes")}
        aria-rowcount={entries.length + 1}
        aria-busy={rows === null}
        aria-activedescendant={activeIndex >= slice.from && activeIndex < slice.to ? `row-${activeIndex}` : undefined}
        tabIndex={0}
        onKeyDown={onKeyDown}
      >
        <div className="table-head" role="row" aria-rowindex={1}>
          {COLUMNS.map(({ key, label }) => (
            <div
              key={key}
              role="columnheader"
              aria-sort={view.sort !== key ? "none" : view.descending ? "descending" : "ascending"}
            >
              <button type="button" onClick={() => sortBy(key)}>
                {t(label)}
                {view.sort === key && (view.descending ? <ArrowDown size={16} /> : <ArrowUp size={16} />)}
              </button>
            </div>
          ))}
        </div>
        <div
          ref={body}
          className="table-body"
          role="rowgroup"
          tabIndex={-1}
          onScroll={(e) => setScroll({ top: e.currentTarget.scrollTop, height: e.currentTarget.clientHeight })}
        >
          <div role="presentation" style={{ height: entries.length * ROW_HEIGHT, position: "relative" }}>
            {entries.slice(slice.from, slice.to).map((entry, i) => {
              const index = slice.from + i;
              return (
                <div
                  key={entry.key}
                  id={`row-${index}`}
                  role="row"
                  className="table-row"
                  aria-rowindex={index + 2}
                  aria-selected={index === activeIndex}
                  style={{ top: index * ROW_HEIGHT }}
                  onClick={() => setActiveKey(entry.key)}
                >
                  <div role="gridcell" className="cell-name" title={entry.name}>
                    <span>{entry.name}</span>
                    {entry.locked && <Lock size={16} role="img" aria-label={t("lockedShort")} />}
                  </div>
                  <div role="gridcell">{entry.count > 1 ? t("processCount", { count: entry.count }) : entry.pid}</div>
                  <div role="gridcell">{formatDecimalPercent(entry.cpu, lang)}</div>
                  <div role="gridcell">{formatSize(entry.memory, lang)}</div>
                  <div role="gridcell">{formatSize(entry.io, lang)}/s</div>
                </div>
              );
            })}
          </div>
          {rows === null && <p className="table-note">{t("loading")}</p>}
          {rows && entries.length === 0 && <p className="table-note">{t("noMatch", { query: view.query.trim() })}</p>}
        </div>
      </div>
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
