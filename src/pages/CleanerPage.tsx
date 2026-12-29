import { Brush, Check, CircleAlert, RotateCcw, X } from "lucide-react";
import { useEffect, useState, type KeyboardEvent } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Meter } from "../components/Meter";
import { Notice } from "../components/Notice";
import { PageState } from "../components/PageState";
import { Status, type Tone } from "../components/Status";
import { Tabs } from "../components/Tabs";
import type { AppInfo, CleanGroup, CleanItem, CleanOutcome, CleanReport } from "../lib/api";
import { GROUPS, defaultChoice, isMinimum, picked, targetText, toggleAll, totalBytes } from "../lib/cleaning";
import { formatCount, formatDuration, formatSize, type Lang } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import type { CleanRun, Cleaning } from "../lib/useCleaning";
import { BinTab } from "./BinTab";

const GROUP_NAME: Record<CleanGroup, Key> = {
  system: "groupSystem",
  browser: "groupBrowser",
  app: "groupApp",
  developer: "groupDeveloper",
  trash: "groupTrash",
};

type Props = {
  info: AppInfo;
  cleaning: Cleaning;
  stamp: number;
  /** Saved choice; null = never changed. The trash is never saved. */
  saved: string[] | null;
  onSave: (ids: string[]) => void;
};

/** `binFrom` opens the Recycle Bin with the item selected that was at that place. */
export function CleanerPage({ binFrom, ...props }: Props & { binFrom: string | null }) {
  const { t } = useText();
  const { info, stamp } = props;
  const [tab, setTab] = useState<"clean" | "bin">(binFrom ? "bin" : "clean");
  // macOS offers no list of its Trash.
  if (info.capabilities.os === "macos") return <CleanTab {...props} />;
  return (
    <Tabs
      label={t("cleaner")}
      tabs={[
        { name: "clean", label: t("tabCleanable") },
        { name: "bin", label: t(info.capabilities.os === "windows" ? "binWindows" : "binOther") },
      ]}
      selected={tab}
      onSelect={setTab}
    >
      {tab === "clean" ? <CleanTab {...props} /> : <BinTab info={info} stamp={stamp} from={binFrom} />}
    </Tabs>
  );
}

function CleanTab({ info, cleaning, stamp, saved, onSave }: Props) {
  const { t, lang } = useText();
  const { items, measuring, run, report, failed, measure, start } = cleaning;
  const [trash, setTrash] = useState<ReadonlySet<string>>(new Set());
  const [asking, setAsking] = useState(false);
  useEffect(measure, [measure, stamp]);

  if (run) return <Running run={run} onCancel={cleaning.cancel} />;
  if (report) return <Result report={report} onClose={cleaning.dismiss} />;
  if (!items) {
    return failed ? (
      <PageState icon={CircleAlert} title={t("measureFailed")} action={<Button onClick={measure}>{t("retry")}</Button>} />
    ) : (
      <PageState icon={Brush} title={t("measuring")} hint={t("cleanNeverHint")} />
    );
  }

  const choice = new Set([...(saved ?? defaultChoice(items)), ...trash]);
  const now = picked(items, choice);
  const total = totalBytes(now);
  const everything = items.filter((i) => i.selectAll && i.state === "ready");
  const all = everything.length > 0 && everything.every((i) => choice.has(i.id));
  const size = (bytes: number) => formatSize(bytes, lang);
  const totalText = isMinimum(now) ? t("sizeAtLeast", { size: size(total) }) : size(total);

  function choose(next: Set<string>) {
    const isTrash = (id: string) => items!.some((i) => i.id === id && i.group === "trash");
    setTrash(new Set([...next].filter(isTrash)));
    onSave([...next].filter((id) => !isTrash(id)));
  }

  function toggle(id: string) {
    const next = new Set(choice);
    if (!next.delete(id)) next.add(id);
    choose(next);
  }

  return (
    <div className="fill">
      <div className="toolbar">
        <label className="check">
          <input
            type="checkbox"
            checked={all}
            disabled={everything.length === 0}
            ref={(el) => {
              if (el) el.indeterminate = !all && now.some((i) => i.selectAll);
            }}
            onChange={() => choose(toggleAll(items, choice, !all))}
          />
          {t("selectAll")}
        </label>
        <div className="toolbar-end">
          <Button icon={RotateCcw} disabled={measuring} onClick={measure}>
            {t(measuring ? "measuring" : "measureAgain")}
          </Button>
          <Button icon={Brush} primary disabled={now.length === 0 || measuring} onClick={() => setAsking(true)}>
            {total > 0 ? t("cleanSize", { size: totalText }) : t("clean")}
          </Button>
        </div>
      </div>
      {failed && (
        <Notice tone="danger" text={t(failed === "clean" ? "cleanFailed" : "measureFailed")} onClose={cleaning.dismiss} />
      )}
      <div className="table clean-table" aria-busy={measuring} onKeyDown={moveBetweenBoxes}>
        <div className="table-body">
          {GROUPS.map((group) => {
            const rows = items.filter((i) => i.group === group);
            if (rows.length === 0) return null;
            return (
              <div key={group} role="group" aria-label={t(GROUP_NAME[group])}>
                <h2 className="clean-group">{t(GROUP_NAME[group])}</h2>
                {rows.map((item) => (
                  <Row key={item.id} item={item} checked={choice.has(item.id)} onToggle={() => toggle(item.id)} />
                ))}
              </div>
            );
          })}
        </div>
      </div>
      {asking && (
        <Confirm
          title={total > 0 ? t("cleanAskSize", { size: totalText }) : t("cleanAsk")}
          text={askText()}
          action={t("clean")}
          onClose={() => setAsking(false)}
          onConfirm={() => {
            setAsking(false);
            setTrash(new Set());
            start(now.map((i) => i.id), total);
          }}
        >
          <ul className="clean-list">
            {now.map((item) => (
              <li key={item.id}>
                <span>{targetText(item.id, lang).name}</span>
                <span>{itemSize(item, t, lang)}</span>
              </li>
            ))}
          </ul>
        </Confirm>
      )}
    </div>
  );

  function askText(): string {
    const parts = [t("cleanAskText")];
    if (now.some((i) => i.group === "trash")) parts.push(t("cleanAskTrash"));
    if (!info.admin && now.some((i) => i.admin)) parts.push(t("cleanAskAdmin"));
    return parts.join(" ");
  }
}

function itemSize(item: CleanItem, t: ReturnType<typeof useText>["t"], lang: Lang): string {
  if (item.bytes === null) return "-";
  const size = formatSize(item.bytes, lang);
  return item.atLeast ? t("sizeAtLeastShort", { size }) : size;
}

/** Up and down move between the boxes; Tab and space work as everywhere. */
function moveBetweenBoxes(e: KeyboardEvent<HTMLDivElement>) {
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (!step) return;
  const boxes = [...e.currentTarget.querySelectorAll<HTMLInputElement>("input:not(:disabled)")];
  const next = boxes[boxes.indexOf(e.target as HTMLInputElement) + step];
  next?.focus();
  e.preventDefault();
}

function Row({ item, checked, onToggle }: { item: CleanItem; checked: boolean; onToggle: () => void }) {
  const { t, lang } = useText();
  const { name, note } = targetText(item.id, lang);
  const ready = item.state === "ready";
  const status: { tone: Tone; text: string } =
    item.state === "running"
      ? { tone: "warn", text: t("closeFirst", { name }) }
      : item.state === "empty"
        ? { tone: "ok", text: t("alreadyClean") }
        : item.admin
          ? { tone: "muted", text: t("asksAdmin") }
          : { tone: "ok", text: t("ready") };
  return (
    <label className="table-row" data-off={!ready || undefined}>
      <input type="checkbox" checked={ready && checked} disabled={!ready} onChange={onToggle} />
      <div title={name}>{name}</div>
      <div className="muted" title={note}>
        {note}
      </div>
      <div title={status.text}>
        <Status tone={status.tone}>{status.text}</Status>
      </div>
      <div>{itemSize(item, t, lang)}</div>
    </label>
  );
}

function Running({ run, onCancel }: { run: CleanRun; onCancel: () => void }) {
  const { t, lang } = useText();
  const { files, bytes, seconds } = run.progress;
  const percent = run.total > 0 ? Math.min(99, (bytes / run.total) * 100) : 0;
  return (
    <div className="panel">
      <h2>{t("cleaning")}</h2>
      <Meter percent={percent} label={t("cleaning")} plain />
      <div className="panel-body">
        <p>
          {t("cleanProgress", {
            files: formatCount(files, lang),
            size: formatSize(bytes, lang),
            time: formatDuration(seconds, lang),
          })}
        </p>
        <Button icon={X} onClick={onCancel}>
          {t("stop")}
        </Button>
      </div>
    </div>
  );
}

function Result({ report, onClose }: { report: CleanReport; onClose: () => void }) {
  const { t, lang } = useText();
  const freed = report.targets.reduce((sum, r) => sum + (r.freed ?? 0), 0);

  function outcome(r: CleanOutcome): { tone: Tone; text: string } {
    const name = targetText(r.id, lang).name;
    switch (r.status) {
      case "running":
        return { tone: "warn", text: t("closeFirst", { name }) };
      case "cancelled":
        return { tone: "muted", text: t("outcomeCancelled") };
      case "failed":
        return { tone: "danger", text: t("outcomeFailed") };
      case "cleaned":
        return r.skipped > 0
          ? { tone: "ok", text: t("outcomeSkipped", { count: formatCount(r.skipped, lang) }) }
          : { tone: "ok", text: t("outcomeCleaned") };
    }
  }

  return (
    <div className="fill">
      <div className="panel">
        <div className="panel-body">
          <div>
            <strong className="panel-figure">{t("freed", { size: formatSize(freed, lang) })}</strong>
            {report.adminCancelled && <p>{t("cleanAdminCancelled")}</p>}
          </div>
          <Button icon={Check} primary onClick={onClose}>
            {t("done")}
          </Button>
        </div>
      </div>
      <div className="table result-table" role="table" aria-label={t("cleanResult")}>
        <div className="table-body" role="rowgroup">
          {report.targets.map((r) => {
            const { tone, text } = outcome(r);
            return (
              <div key={r.id} className="table-row" role="row">
                <div role="cell">{targetText(r.id, lang).name}</div>
                <div role="cell" title={r.detail ?? text}>
                  <Status tone={tone}>{text}</Status>
                </div>
                <div role="cell">{r.freed === null ? "-" : formatSize(r.freed, lang)}</div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
