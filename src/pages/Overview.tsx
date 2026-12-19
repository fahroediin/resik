import { Brush, RotateCcw } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "../components/Button";
import { ALMOST_FULL, Meter } from "../components/Meter";
import { Sparkline } from "../components/Sparkline";
import { Status, type Tone } from "../components/Status";
import type { AnalysisSummary, AppInfo, Cleanable, Details, Disk, Drive, Sample, Virus } from "../lib/api";
import { api } from "../lib/api";
import { daysBetween, formatDay, formatPercent, formatSize, formatUptime } from "../lib/format";
import { useText, type Key } from "../lib/i18n";

export type Live = { sample: Sample; cpu: number[]; memory: number[] };
type Os = AppInfo["capabilities"]["os"];

const RESTART_AFTER = 7 * 86400;
const used = (d: Disk) => ((d.total - d.free) / d.total) * 100;

type Props = { live: Live | null; os: Os; details: Details | null; onOpenCleaner: () => void };

export function Overview({ live, os, details, onOpenCleaner }: Props) {
  const { t, lang } = useText();
  const sample = live?.sample;
  const disk = sample?.disks.find((d) => d.system);
  return (
    <>
      <section className="metrics">
        <Metric name={t("cpu")} figure={sample && formatPercent(sample.cpu)}>
          <Sparkline name={t("cpu")} values={live?.cpu ?? []} />
        </Metric>
        <Metric
          name={t("memory")}
          figure={sample && formatPercent((sample.memoryUsed / sample.memoryTotal) * 100)}
          note={
            sample &&
            t("of", { used: formatSize(sample.memoryUsed, lang), total: formatSize(sample.memoryTotal, lang) })
          }
        >
          <Sparkline name={t("memory")} values={live?.memory ?? []} />
        </Metric>
        <Metric
          name={t("systemDisk")}
          figure={disk && formatPercent(used(disk))}
          note={disk && t("diskFree", { size: formatSize(disk.free, lang) })}
        >
          {disk && <Meter percent={used(disk)} label={t("systemDisk")} />}
          {disk && used(disk) > ALMOST_FULL && <Status tone="warn">{t("diskAlmostFull")}</Status>}
        </Metric>
      </section>

      <section className="panels">
        <CleanPanel onOpen={onOpenCleaner} />
        <VirusPanel virus={details?.virus} os={os} />
      </section>

      <section className="facts">
        {sample && sample.disks.length > 1 && (
          <Fact name={t("disks")}>
            <div className="rows disk-rows">
              {sample.disks.map((d) => (
                <DiskRow key={d.mount} disk={d} />
              ))}
            </div>
          </Fact>
        )}
        {details && details.drives.length > 0 && (
          <Fact name={t("drives")}>
            <div className="rows drive-rows">
              {details.drives.map((d, i) => (
                <DriveRow key={i} drive={d} />
              ))}
            </div>
          </Fact>
        )}
        <LastAnalysis />
        {sample && (
          <Fact name={t("uptime")}>
            <div className="fact-row">
              <span>{formatUptime(sample.uptimeSeconds, lang)}</span>
              {sample.uptimeSeconds > RESTART_AFTER && <Status tone="warn">{t("uptimeHint")}</Status>}
            </div>
          </Fact>
        )}
      </section>
    </>
  );
}

type MetricProps = { name: string; figure?: string; note?: string; children: ReactNode };

function Metric({ name, figure, note, children }: MetricProps) {
  return (
    <div className="metric">
      <h2>{name}</h2>
      <div className="metric-figure">
        <strong>{figure ?? "-"}</strong>
        {note && <span>{note}</span>}
      </div>
      {children}
    </div>
  );
}

function CleanPanel({ onOpen }: { onOpen: () => void }) {
  const { t, lang } = useText();
  const [last, setLast] = useState<Cleanable | null>(null);
  const [state, setState] = useState<"idle" | "busy" | "failed">("idle");

  useEffect(() => {
    api.lastCleanable().then(setLast, () => {});
  }, []);

  async function measure() {
    setState("busy");
    try {
      setLast(await api.measureCleanable());
      setState("idle");
    } catch {
      setState("failed");
    }
  }

  const day = last && formatDay(daysBetween(new Date(last.finishedAt), new Date()), lang);
  return (
    <div className="panel">
      <h2>{t("cleanTitle")}</h2>
      <div className="panel-body">
        <div>
          <strong className={last ? "panel-figure" : "panel-empty"}>
            {last ? (last.atLeast ? t("sizeAtLeastShort", { size: formatSize(last.bytes, lang) }) : formatSize(last.bytes, lang)) : t("cleanNever")}
          </strong>
          {state === "failed" ? (
            <Status tone="danger">{t("measureFailed")}</Status>
          ) : (
            <p>{day ? t("cleanMeasured", { day }) : t("cleanNeverHint")}</p>
          )}
        </div>
        {last ? (
          <Button icon={Brush} onClick={onOpen}>
            {t("openCleaner")}
          </Button>
        ) : (
          <Button icon={RotateCcw} disabled={state === "busy"} onClick={measure}>
            {t(state === "busy" ? "measuring" : "measure")}
          </Button>
        )}
      </div>
    </div>
  );
}

export const VIRUS: Record<Virus["state"], { tone: Tone; title: Key }> = {
  active: { tone: "ok", title: "defenderActive" },
  passive: { tone: "ok", title: "defenderPassive" },
  off: { tone: "danger", title: "defenderOff" },
  unknown: { tone: "muted", title: "defenderUnknown" },
  installed: { tone: "ok", title: "clamInstalled" },
  missing: { tone: "muted", title: "clamMissing" },
};

function VirusPanel({ virus, os }: { virus?: Virus; os: Os }) {
  const { t, lang } = useText();

  function notes(v: Virus): string[] {
    switch (v.state) {
      case "active": {
        const scanned = v.lastScan && formatDay(daysBetween(new Date(v.lastScan), new Date()), lang);
        return [
          v.definitionAgeDays === null
            ? t("definitionsNever")
            : t("definitionsDay", { day: formatDay(v.definitionAgeDays, lang) }),
          scanned ? t("lastScan", { day: scanned }) : t("lastScanNever"),
        ];
      }
      case "passive":
        return [t("defenderPassiveHint")];
      case "off":
        return [t("defenderOffHint")];
      case "unknown":
        return [t("defenderUnknownHint")];
      case "installed":
        return [t("clamInstalledHint")];
      case "missing":
        return [t(os === "macos" ? "clamMissingMac" : "clamMissingLinux")];
    }
  }

  const unprotected = virus?.state === "active" && !virus.realTime;
  return (
    <div className="panel">
      <h2>{t("virusTitle")}</h2>
      {virus ? (
        <div className="panel-lines">
          <Status tone={unprotected ? "danger" : VIRUS[virus.state].tone}>
            {t(unprotected ? "realTimeOff" : VIRUS[virus.state].title)}
          </Status>
          {notes(virus).map((note) => (
            <p key={note}>{note}</p>
          ))}
        </div>
      ) : (
        <p>{t("virusChecking")}</p>
      )}
    </div>
  );
}

function LastAnalysis() {
  const { t, lang } = useText();
  const [last, setLast] = useState<AnalysisSummary | null>(null);
  useEffect(() => {
    api.lastAnalysis().then(setLast, () => {});
  }, []);
  if (!last) return null;
  const day = formatDay(daysBetween(new Date(last.finishedAt), new Date()), lang);
  const top = last.topFolders[0];
  return (
    <Fact name={t("lastAnalysis")}>
      <div className="fact-row">
        <span>{t("lastAnalysisText", { size: formatSize(last.counted, lang), disk: last.root, day })}</span>
        {top && <p>{t("lastAnalysisTop", { name: top.name, size: formatSize(top.bytes, lang) })}</p>}
      </div>
    </Fact>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="fact">
      <h2>{name}</h2>
      <div>{children}</div>
    </div>
  );
}

function DiskRow({ disk }: { disk: Disk }) {
  const { t, lang } = useText();
  const percent = used(disk);
  const label = disk.name && !disk.name.startsWith("/") ? `${disk.name} (${disk.mount})` : disk.mount;
  return (
    <div className="row">
      <span className="fact-name" title={label}>
        {label}
      </span>
      <Meter percent={percent} label={label} />
      <span>{t("diskUsed", { percent: formatPercent(percent) })}</span>
      <span>{t("diskFree", { size: formatSize(disk.free, lang) })}</span>
      {percent > ALMOST_FULL && <Status tone="warn">{t("diskAlmostFull")}</Status>}
    </div>
  );
}

const HEALTH: Record<Drive["health"], { tone: Tone; text: Key }> = {
  healthy: { tone: "ok", text: "healthy" },
  warning: { tone: "warn", text: "warning" },
  failing: { tone: "danger", text: "failing" },
  unknown: { tone: "muted", text: "healthUnknown" },
};

function DriveRow({ drive }: { drive: Drive }) {
  const { t, lang } = useText();
  return (
    <div className="row">
      <span className="fact-name" title={drive.name}>
        {drive.name}
      </span>
      <span>{formatSize(drive.bytes, lang)}</span>
      <Status tone={HEALTH[drive.health].tone}>{t(HEALTH[drive.health].text)}</Status>
    </div>
  );
}
