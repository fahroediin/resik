import { ChartPie, ChevronDown, ChevronRight, Copy, FolderOpen, Settings, ShieldCheck, X } from "lucide-react";
import { useMemo, useState, type KeyboardEvent } from "react";
import { Button } from "../components/Button";
import { Meter } from "../components/Meter";
import { Notice } from "../components/Notice";
import { PageState } from "../components/PageState";
import { Tabs } from "../components/Tabs";
import { VirtualTable } from "../components/VirtualTable";
import { api, type AnalysisReport, type AppInfo, type Disk, type FileKind } from "../lib/api";
import { formatCount, formatDecimalPercent, formatDuration, formatSize } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import { fileName, flatten, folderOf, parentKey } from "../lib/tree";
import type { Analysis, Run } from "../lib/useAnalysis";

type Props = { info: AppInfo; disks: Disk[]; analysis: Analysis; onError: (message: Key) => void };

export function AnalysisPage({ info, disks, analysis, onError }: Props) {
  const { t } = useText();
  const { run, report, ended, start } = analysis;
  const [picked, setPicked] = useState<string | null>(null);
  const disk = disks.find((d) => d.mount === (run?.mount ?? picked)) ?? disks[0];
  const canElevate = info.capabilities.elevation && !info.admin && info.capabilities.os !== "macos";

  return (
    <div className="fill">
      <div className="toolbar">
        <select
          aria-label={t("pickDisk")}
          value={disk?.mount ?? ""}
          disabled={!!run || !disk}
          onChange={(e) => setPicked(e.target.value)}
        >
          {disks.map((d) => (
            <option key={d.mount} value={d.mount}>
              {d.name && !d.name.startsWith("/") ? `${d.name} (${d.mount})` : d.mount}
            </option>
          ))}
        </select>
        <Button icon={ChartPie} primary={!report} disabled={!!run || !disk} onClick={() => start(disk.mount, false)}>
          {t(report ? "analyzeAgain" : "analyze")}
        </Button>
        {canElevate && (
          <Button icon={ShieldCheck} disabled={!!run || !disk} onClick={() => start(disk.mount, true)}>
            {t("analyzeAdmin")}
          </Button>
        )}
      </div>
      {ended && (
        <Notice
          tone={ended === "failed" ? "danger" : "muted"}
          text={t(ended === "failed" ? "analysisFailed" : "analysisCancelled")}
          onClose={analysis.dismiss}
        />
      )}
      {run ? (
        <Running run={run} disk={disk} onCancel={analysis.cancel} />
      ) : report ? (
        <Result key={report.summary.finishedAt} report={report} info={info} onError={onError} />
      ) : (
        <PageState icon={ChartPie} title={t("analysisEmpty")} hint={t("analysisEmptyHint")} />
      )}
    </div>
  );
}

function Running({ run, disk, onCancel }: { run: Run; disk?: Disk; onCancel: () => void }) {
  const { t, lang } = useText();
  const { folders, bytes, seconds } = run.progress;
  // Only an estimate: some of the used space can never be read.
  const percent = disk ? Math.min(99, (bytes / Math.max(1, disk.total - disk.free)) * 100) : 0;
  return (
    <div className="panel">
      <h2>{t(run.admin && folders === 0 ? "waitingAdmin" : "analyzing", { disk: run.mount })}</h2>
      <Meter percent={percent} label={t("analyzing", { disk: run.mount })} plain />
      <div className="panel-body">
        <p>
          {t("analysisProgress", {
            folders: formatCount(folders, lang),
            size: formatSize(bytes, lang),
            time: formatDuration(seconds, lang),
          })}
        </p>
        <Button icon={X} onClick={onCancel}>
          {t("cancel")}
        </Button>
      </div>
    </div>
  );
}

const UNCOUNTED: Record<AppInfo["capabilities"]["os"], Key> = {
  windows: "uncountedWindows",
  macos: "uncountedMac",
  linux: "uncountedLinux",
};
const KINDS: Record<FileKind, Key | null> = {
  hibernation: "kindHibernation",
  pageFile: "kindPageFile",
  dockerDisk: "kindDockerDisk",
  virtualDisk: "kindVirtualDisk",
  iosFirmware: "kindIosFirmware",
  diskImage: "kindDiskImage",
  memoryDump: "kindMemoryDump",
  snapPackage: "kindSnapPackage",
  other: null,
};
const WORTH_EXPLAINING = 1024 ** 3;

type ResultProps = { report: AnalysisReport; info: AppInfo; onError: (message: Key) => void };

function Result({ report, info, onError }: ResultProps) {
  const { t, lang } = useText();
  const { summary, tree, nodeModules } = report;
  const os = info.capabilities.os;
  const [tab, setTab] = useState<"folders" | "bigFiles" | "nodeModules">("folders");
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set([tree.name]));
  const [active, setActive] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const rows = useMemo(() => flatten(tree, open, os === "windows" ? "\\" : "/"), [tree, open, os]);

  // Keys are paths; the row for loose files stands for its folder.
  const path = active?.replace("\0", "");
  const size = (bytes: number) => formatSize(bytes, lang);
  const pick = (key: string) => {
    setActive(key);
    setCopied(false);
  };

  function toggle(key: string) {
    const next = new Set(open);
    if (!next.delete(key)) next.add(key);
    setOpen(next);
  }

  function onTreeKey(e: KeyboardEvent): boolean {
    const index = rows.findIndex((r) => r.key === active);
    const row = rows[index];
    if (!row) return false;
    if (e.key === "ArrowRight") {
      if (row.open === false) toggle(row.key);
    } else if (e.key === "ArrowLeft") {
      const parent = parentKey(rows, index);
      if (row.open) toggle(row.key);
      else if (parent) pick(parent);
    } else if (e.key === "Enter" || e.key === " ") {
      if (row.open !== null) toggle(row.key);
    } else return false;
    return true;
  }

  const actions = (
    <>
      <Button icon={FolderOpen} disabled={!path} onClick={() => path && api.reveal(path).catch(() => onError("revealFailed"))}>
        {t("reveal")}
      </Button>
      <Button
        icon={Copy}
        disabled={!path}
        onClick={() => path && navigator.clipboard.writeText(path).then(() => setCopied(true), () => onError("pathCopyFailed"))}
      >
        {t(copied ? "copied" : "copyPath")}
      </Button>
    </>
  );
  const modulesTotal = size(summary.nodeModulesBytes);
  return (
    <>
      <p>
        {t("analysisDone", {
          size: size(summary.counted),
          files: formatCount(summary.files, lang),
          time: formatDuration(report.seconds, lang),
        })}{" "}
        {(summary.uncounted ?? 0) >= WORTH_EXPLAINING && t(UNCOUNTED[os], { size: size(summary.uncounted ?? 0) })}
      </p>
      {os === "macos" && summary.unreadable > 0 && (
        <div className="notice">
          <span>{t("fullDiskAccess", { count: formatCount(summary.unreadable, lang) })}</span>
          <Button icon={Settings} onClick={() => api.openMacSettings("full-disk-access").catch(() => onError("settingsFailed"))}>
            {t("openPrivacy")}
          </Button>
        </div>
      )}
      <Tabs
        label={t("analysis")}
        tabs={[
          { name: "folders", label: t("folders") },
          { name: "bigFiles", label: t("bigFiles", { count: summary.bigFiles.length }) },
          { name: "nodeModules", label: t("nodeModules", { count: nodeModules.length }) },
        ]}
        selected={tab}
        onSelect={(name) => {
          setTab(name);
          setActive(null);
        }}
        actions={actions}
      >
        {tab === "folders" ? (
          <VirtualTable
            key={tab}
            role="treegrid"
            label={t("folders")}
            className="tree-table"
            columns={[
              { key: "name", head: t("colName") },
              { key: "share", head: t("colShare") },
              { key: "percent", head: "%" },
              { key: "size", head: t("colSize") },
            ]}
            rows={rows}
            rowKey={(r) => r.key}
            activeKey={active}
            onActive={pick}
            onKey={onTreeKey}
            rowProps={(r) => ({
              "aria-level": r.depth + 1,
              "aria-expanded": r.open ?? undefined,
              onDoubleClick: () => r.open !== null && toggle(r.key),
            })}
            cells={(r) => (
              <>
                <div role="gridcell" className="cell-name" title={r.path} style={{ paddingLeft: Math.min(r.depth, 20) * 16 }}>
                  {r.open === null ? (
                    <span className="tree-gap" />
                  ) : (
                    <button
                      type="button"
                      className="tree-toggle"
                      tabIndex={-1}
                      aria-label={t(r.open ? "collapse" : "expand", { name: r.name })}
                      onClick={() => toggle(r.key)}
                      onDoubleClick={(e) => e.stopPropagation()}
                    >
                      {r.open ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
                    </button>
                  )}
                  <span className={r.loose ? "muted" : undefined}>{r.loose ? t("looseFiles") : r.name}</span>
                </div>
                <div role="gridcell">
                  <Meter percent={r.percent} label={t("colShare")} plain />
                </div>
                <div role="gridcell">{formatDecimalPercent(r.percent, lang)}</div>
                <div role="gridcell">{size(r.bytes)}</div>
              </>
            )}
          />
        ) : tab === "bigFiles" ? (
          <VirtualTable
            key={tab}
            label={t("bigFiles", { count: summary.bigFiles.length })}
            className="files-table"
            columns={[
              { key: "name", head: t("colName") },
              { key: "kind", head: t("colKind") },
              { key: "folder", head: t("colFolder") },
              { key: "size", head: t("colSize") },
            ]}
            rows={summary.bigFiles}
            rowKey={(f) => f.path}
            activeKey={active}
            onActive={pick}
            note={summary.bigFiles.length === 0 && t("noBigFiles")}
            cells={(f) => {
              const kind = KINDS[f.kind];
              return (
                <>
                  <div role="gridcell" title={f.path}>
                    {fileName(f.path)}
                  </div>
                  <div role="gridcell" title={kind ? t(kind) : undefined}>
                    {kind ? t(kind) : "-"}
                  </div>
                  <div role="gridcell" className="muted" title={folderOf(f.path)}>
                    {folderOf(f.path)}
                  </div>
                  <div role="gridcell">{size(f.bytes)}</div>
                </>
              );
            }}
          />
        ) : (
          <>
            {nodeModules.length > 0 && (
              <p>{t("nodeModulesTotal", { size: modulesTotal, count: formatCount(nodeModules.length, lang) })}</p>
            )}
            <VirtualTable
              key={tab}
              label="node_modules"
              className="modules-table"
              columns={[
                { key: "project", head: t("colProject") },
                { key: "size", head: t("colSize") },
              ]}
              rows={nodeModules}
              rowKey={(p) => p.path}
              activeKey={active}
              onActive={pick}
              note={nodeModules.length === 0 && t("noNodeModules")}
              cells={(p) => (
                <>
                  <div role="gridcell" title={p.path}>
                    {p.path}
                  </div>
                  <div role="gridcell">{size(p.bytes)}</div>
                </>
              )}
            />
          </>
        )}
      </Tabs>
    </>
  );
}
