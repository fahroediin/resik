import { Check, Copy, FolderOpen, RotateCcw, ShieldAlert, X } from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Notice } from "../components/Notice";
import { PageState } from "../components/PageState";
import { Status, type Tone } from "../components/Status";
import { VirtualTable } from "../components/VirtualTable";
import { api, type AppInfo, type ClamInfo, type ScanRequest, type Threat, type ThreatState, type Virus } from "../lib/api";
import { daysBetween, formatCount, formatDate, formatDay, formatDuration } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import type { Ended, ScanRun, Scanning } from "../lib/useVirus";
import { blocked, choices, fileOf, isUnhandled, type ScanKind } from "../lib/virus";
import { VIRUS } from "./Overview";

type Props = {
  info: AppInfo;
  virus?: Virus;
  scanning: Scanning;
  /** Changes when the status and the history should be read again. */
  stamp: number;
  onRefresh: () => void;
  onError: (message: Key) => void;
};

const RUNNING: Record<ScanRequest["kind"], Key> = {
  quick: "runningQuick",
  full: "runningFull",
  downloads: "runningDownloads",
  home: "runningHome",
  folder: "runningFolder",
};

export function VirusPage({ info, virus, scanning, stamp, onRefresh, onError }: Props) {
  const { t } = useText();
  const { os, virusEngine } = info.capabilities;
  const { run, updating, ended, start } = scanning;
  const [clam, setClam] = useState<ClamInfo | null>(null);
  const [asking, setAsking] = useState(false);
  useEffect(() => {
    if (virusEngine === "clamav") api.clamavInfo().then(setClam, () => setClam({ guide: [], autoUpdate: false }));
  }, [virusEngine, stamp]);

  if (!virus) return <PageState icon={ShieldAlert} title={t("virusChecking")} />;
  if (virus.state === "missing") return <Guide os={os} clam={clam} onRefresh={onRefresh} onError={onError} />;

  const reason = blocked(virus);
  const openSecurity = () => api.openWindowsSecurity().catch(() => onError("securityFailed"));

  function choose(kind: ScanKind) {
    if (kind === "offline") setAsking(true);
    else if (kind !== "folder") start({ kind });
    else {
      api.pickFolder().then(
        (path) => path && start({ kind: "folder", path }),
        () => onError("pickFailed"),
      );
    }
  }

  return (
    <div className="fill">
      <Protection
        virus={virus}
        autoUpdate={!!clam?.autoUpdate}
        reason={reason}
        updating={updating}
        busy={!!run}
        onUpdate={scanning.update}
        onSecurity={openSecurity}
      />
      {ended && <EndNotice ended={ended} clam={virusEngine === "clamav"} onClose={scanning.dismiss} />}
      {run ? (
        <Running run={run} counts={virusEngine === "clamav"} onCancel={scanning.cancel} />
      ) : (
        <ul className="table scan-list">
          {choices(virusEngine).map((c, i) => (
            <li key={c.kind}>
              <strong>{t(c.name)}</strong>
              <span className="muted">{t(c.note)}</span>
              <Button
                primary={i === 0}
                disabled={!!reason || updating}
                aria-label={`${t(c.action)}: ${t(c.name)}`}
                onClick={() => choose(c.kind)}
              >
                {t(c.action)}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <History defender={virusEngine === "defender"} stamp={stamp} onSecurity={openSecurity} onError={onError} />
      {asking && (
        <Confirm
          title={t("offlineAsk")}
          text={t("offlineAskText")}
          action={t("scanRestart")}
          onClose={() => setAsking(false)}
          onConfirm={() => {
            setAsking(false);
            scanning.offline();
          }}
        />
      )}
    </div>
  );
}

type ProtectionProps = {
  virus: Virus;
  autoUpdate: boolean;
  reason: Key | null;
  updating: boolean;
  busy: boolean;
  onUpdate: () => void;
  onSecurity: () => void;
};

function Protection({ virus, autoUpdate, reason, updating, busy, onUpdate, onSecurity }: ProtectionProps) {
  const { t, lang } = useText();
  const day = (date: string) => formatDay(daysBetween(new Date(date), new Date()), lang);
  const unprotected = virus.state === "active" && !virus.realTime;
  const defender = virus.state !== "installed";
  const facts = [
    virus.definitionAgeDays === null
      ? t("definitionsNever")
      : t("definitionsDay", { day: formatDay(virus.definitionAgeDays, lang) }),
    virus.lastScan ? t("lastScan", { day: day(virus.lastScan) }) : t("lastScanNever"),
  ];
  if (autoUpdate) facts.push(t("definitionsAuto"));
  const needsSecurity = defender && (virus.state !== "active" || unprotected);
  return (
    <div className="panel">
      <div className="panel-body">
        <div className="panel-lines">
          <Status tone={unprotected ? "danger" : VIRUS[virus.state].tone}>
            {t(unprotected ? "realTimeOff" : VIRUS[virus.state].title)}
          </Status>
          <p>{reason ? t(reason) : `${facts.join(". ")}.`}</p>
        </div>
        <div className="toolbar-end">
          {needsSecurity && <Button onClick={onSecurity}>{t("openSecurity")}</Button>}
          {virus.state !== "passive" && virus.state !== "off" && !autoUpdate && (
            <Button icon={RotateCcw} disabled={updating || busy} onClick={onUpdate}>
              {t(updating ? "updating" : "updateDefinitions")}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

function Running({ run, counts, onCancel }: { run: ScanRun; counts: boolean; onCancel: () => void }) {
  const { t, lang } = useText();
  const { files, seconds } = run.progress;
  const time = formatDuration(seconds, lang);
  return (
    <div className="panel">
      <h2>{t(RUNNING[run.request.kind])}</h2>
      {run.request.kind === "folder" && (
        <p className="fact-name" title={run.request.path}>
          {run.request.path}
        </p>
      )}
      <div className="panel-body">
        <p>
          {counts ? t("scanProgress", { files: formatCount(files, lang), time }) : t("scanTime", { time })}{" "}
          {t("scanKeepsGoing")}
        </p>
        <Button icon={X} onClick={onCancel}>
          {t("cancel")}
        </Button>
      </div>
    </div>
  );
}

const ENDED: Record<Exclude<Ended["what"], "scan">, { tone: Tone; text: Key }> = {
  scanCancelled: { tone: "muted", text: "scanCancelled" },
  scanFailed: { tone: "danger", text: "scanFailed" },
  updated: { tone: "ok", text: "updated" },
  updateCancelled: { tone: "muted", text: "adminCancelled" },
  updateFailed: { tone: "danger", text: "updateFailed" },
  restarting: { tone: "warn", text: "offlineRestarting" },
  offlineCancelled: { tone: "muted", text: "adminCancelled" },
  offlineFailed: { tone: "danger", text: "offlineFailed" },
};

function EndNotice({ ended, clam, onClose }: { ended: Ended; clam: boolean; onClose: () => void }) {
  const { t, lang } = useText();
  if (ended.what !== "scan") {
    const { tone, text } = ENDED[ended.what];
    return <Notice tone={tone} text={t(text)} onClose={onClose} />;
  }
  const { files, unreadable, threats } = ended.report;
  const time = formatDuration(ended.seconds, lang);
  const parts = [
    threats.length > 0
      ? t(clam ? "scanFoundClam" : "scanFound", { count: threats.length })
      : t("scanClean"),
    files === null ? t("scanTook", { time }) : t("scanTookFiles", { files: formatCount(files, lang), time }),
  ];
  if (unreadable > 0) parts.push(t("scanUnreadable", { count: formatCount(unreadable, lang) }));
  const tone = threats.some((x) => isUnhandled(x.state)) ? "danger" : threats.length > 0 ? "warn" : "ok";
  return <Notice tone={tone} text={parts.join(" ")} onClose={onClose} />;
}

const STATES: Record<ThreatState, { tone: Tone; text: Key }> = {
  open: { tone: "danger", text: "threatOpen" },
  found: { tone: "danger", text: "threatFound" },
  cleaned: { tone: "ok", text: "threatCleaned" },
  quarantined: { tone: "ok", text: "threatQuarantined" },
  removed: { tone: "ok", text: "threatRemoved" },
  blocked: { tone: "ok", text: "threatBlocked" },
  allowed: { tone: "warn", text: "threatAllowed" },
  closed: { tone: "ok", text: "threatClosed" },
};
const SEVERITY: Record<Threat["severity"], Key | null> = {
  low: "severityLow",
  moderate: "severityModerate",
  high: "severityHigh",
  severe: "severitySevere",
  unknown: null,
};

type HistoryProps = { defender: boolean; stamp: number; onSecurity: () => void; onError: (message: Key) => void };

function History({ defender, stamp, onSecurity, onError }: HistoryProps) {
  const { t, lang } = useText();
  const [threats, setThreats] = useState<Threat[] | "failed" | null>(null);
  const [active, setActive] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    const show = (next: Threat[] | "failed") => current && setThreats(next);
    api.virusHistory().then(show, () => show("failed"));
    return () => {
      current = false;
    };
  }, [stamp]);

  const rows = (Array.isArray(threats) ? threats : []).map((threat, i) => ({ key: String(i), threat }));
  const picked = rows.find((r) => r.key === active)?.threat;
  const file = picked && fileOf(picked.path);
  const columns = [
    { key: "name", head: t("colThreat") },
    ...(defender ? [{ key: "severity", head: t("colSeverity") }] : []),
    { key: "state", head: t("colState") },
    { key: "time", head: t("colFoundOn") },
    { key: "path", head: t("colLocation") },
  ];
  return (
    <>
      <div className="toolbar">
        <h2>{t("threatHistory")}</h2>
        <div className="toolbar-end">
          {defender && rows.some((r) => r.threat.state === "open") && (
            <Button icon={ShieldAlert} onClick={onSecurity}>
              {t("openSecurity")}
            </Button>
          )}
          <Button
            icon={FolderOpen}
            disabled={!file}
            onClick={() => file && api.reveal(file).catch(() => onError("revealFailed"))}
          >
            {t("reveal")}
          </Button>
        </div>
      </div>
      <VirtualTable
        label={t("threatHistory")}
        className={defender ? "threat-table" : "threat-table threat-table-clam"}
        columns={columns}
        rows={rows}
        rowKey={(r) => r.key}
        activeKey={active}
        onActive={setActive}
        busy={!threats}
        note={rows.length === 0 && t(!threats ? "readingHistory" : threats === "failed" ? "historyFailed" : "noThreats")}
        cells={({ threat }) => {
          const severity = SEVERITY[threat.severity];
          const state = STATES[threat.state];
          return (
            <>
              <div role="gridcell" title={threat.name}>
                {threat.name}
              </div>
              {defender && <div role="gridcell">{severity ? t(severity) : "-"}</div>}
              <div role="gridcell" title={t(state.text)}>
                <Status tone={state.tone}>{t(state.text)}</Status>
              </div>
              <div role="gridcell">{threat.time ? formatDate(new Date(threat.time), lang) : "-"}</div>
              <div role="gridcell" className="muted" title={threat.path}>
                {threat.path || "-"}
              </div>
            </>
          );
        }}
      />
    </>
  );
}

type GuideProps = {
  os: AppInfo["capabilities"]["os"];
  clam: ClamInfo | null;
  onRefresh: () => void;
  onError: (message: Key) => void;
};

/** Resik never installs anything; it shows the commands and lets the user decide. */
function Guide({ os, clam, onRefresh, onError }: GuideProps) {
  const { t } = useText();
  const [copied, setCopied] = useState<string | null>(null);
  const copy = (command: string) =>
    navigator.clipboard.writeText(command).then(
      () => setCopied(command),
      () => onError("commandCopyFailed"),
    );
  return (
    <div className="panel">
      <Status tone="muted">{t("clamMissing")}</Status>
      <p>{t(os === "macos" ? "guideMac" : "guideLinux")}</p>
      {clam && (
        <>
          <p>{t(clam.guide.length > 0 ? "guideSteps" : "guideUnknown")}</p>
          <ol className="commands">
            {clam.guide.map((command) => (
              <li key={command}>
                <code>
                  {/* Breaks only between words, never inside an option such as --prefix. */}
                  {command.split(" ").map((word, i) => (
                    <Fragment key={i}>
                      {i > 0 && " "}
                      <span>{word}</span>
                    </Fragment>
                  ))}
                </code>
                <Button icon={copied === command ? Check : Copy} onClick={() => copy(command)}>
                  {t(copied === command ? "copied" : "copyCommand")}
                </Button>
              </li>
            ))}
          </ol>
        </>
      )}
      <div className="panel-body">
        <p>{t("guideAfter")}</p>
        <Button icon={RotateCcw} onClick={onRefresh}>
          {t("checkAgain")}
        </Button>
      </div>
    </div>
  );
}
