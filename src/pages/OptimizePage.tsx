import { CircleAlert, SlidersHorizontal } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Notice } from "../components/Notice";
import { PageState } from "../components/PageState";
import { Status } from "../components/Status";
import { api, type AppInfo, type OptimizeAction, type OptimizeStatus, type RestorePoints } from "../lib/api";
import { daysBetween, formatCount, formatDay, formatDuration, formatPercent, formatSize } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import { ASK, canTrim, freeChange, HIBERNATION, trimState } from "../lib/optimize";
import type { OptimizeEnd, OptimizeRun, Optimizing } from "../lib/useOptimize";

type Props = { info: AppInfo; optimizing: Optimizing; stamp: number; onError: (message: Key) => void };

const RUNNING: Record<OptimizeAction, Key> = {
  trim: "runningTrim",
  "component-cleanup": "runningComponents",
  "hibernate-full": "runningHibernation",
  "hibernate-reduced": "runningHibernation",
  "hibernate-off": "runningHibernation",
  "restore-points": "runningRestore",
};

export function OptimizePage({ info, optimizing, stamp, onError }: Props) {
  const { t, lang } = useText();
  const { os } = info.capabilities;
  const { run, ended, restorePoints, finished, start } = optimizing;
  const [status, setStatus] = useState<OptimizeStatus | "failed" | null>(null);
  const [asking, setAsking] = useState<OptimizeAction | null>(null);
  useEffect(() => {
    let current = true;
    const show = (next: OptimizeStatus | "failed") => current && setStatus(next);
    api.optimizeStatus().then(show, () => show("failed"));
    return () => {
      current = false;
    };
  }, [stamp, finished]);

  if (!status) return <PageState icon={SlidersHorizontal} title={t("optimizeReading")} />;
  if (status === "failed") return <PageState icon={CircleAlert} title={t("optimizeUnread")} hint={t("optimizeUnreadHint")} />;

  const { trim, hibernation, swap, snapshots } = status;
  const day = (date: string) => formatDay(daysBetween(new Date(date), new Date()), lang);
  const size = (bytes: number) => formatSize(bytes, lang);
  const choose = (action: OptimizeAction) => (ASK[action] ? setAsking(action) : start(action));
  const button = (name: Key, action: OptimizeAction, label: Key) => (
    <Button key={action} disabled={!!run} aria-label={`${t(label)}: ${t(name)}`} onClick={() => choose(action)}>
      {t(label)}
    </Button>
  );
  const ssd = trimState(trim);
  const ask = asking && ASK[asking];

  return (
    <div className="fill">
      {run && <Running run={run} />}
      {ended && <EndNotice ended={ended} onClose={optimizing.dismiss} />}
      <ul className="table scan-list optimize-list">
        <Row
          name="trim"
          state={
            <Status tone={ssd.tone}>
              {trim.last ? `${t(ssd.text)}. ${t("trimLast", { day: day(trim.last) })}` : t(ssd.text)}
            </Status>
          }
          note={t("trimNote")}
        >
          {os !== "macos" && canTrim(trim) && button("trim", "trim", "runNow")}
        </Row>
        {hibernation && (
          <Row
            name="hibernation"
            state={t(HIBERNATION[hibernation.state].text, { size: size(hibernation.bytes) })}
            note={t(HIBERNATION[hibernation.state].note)}
          >
            {HIBERNATION[hibernation.state].steps.map((s) => button("hibernation", s.action, s.label))}
          </Row>
        )}
        {os === "windows" && (
          <>
            <Row name="components" state={t("componentsState")} note={t("componentsNote")}>
              {button("components", "component-cleanup", "clean")}
            </Row>
            <Row name="restore" state={restoreText(restorePoints)} note={t("restoreNote")}>
              {button("restore", "restore-points", restorePoints ? "checkAgain" : "check")}
              <Button onClick={() => api.openSystemProtection().catch(() => onError("protectionFailed"))}>
                {t("openProtection")}
              </Button>
            </Row>
          </>
        )}
        {swap && (
          <Row
            name="swap"
            state={swap.total > 0 ? t("swapUsed", { used: size(swap.used), total: size(swap.total) }) : t("swapNone")}
            note={t(swap.total === 0 ? "swapNoneNote" : swap.zram ? "swapZramNote" : "swapNote")}
          />
        )}
        {os === "macos" && (
          <Row
            name="snapshots"
            state={
              !snapshots
                ? t("snapshotsUnknown")
                : snapshots.count === 0
                  ? t("snapshotsNone")
                  : snapshots.newest
                    ? t("snapshotsCount", { count: formatCount(snapshots.count, lang), day: day(snapshots.newest) })
                    : t("snapshotsOnly", { count: formatCount(snapshots.count, lang) })
            }
            note={t("snapshotsNote")}
          />
        )}
      </ul>
      {asking && ask && (
        <Confirm
          title={t(ask.title)}
          text={t(ask.text)}
          action={t(ask.action)}
          onClose={() => setAsking(null)}
          onConfirm={() => {
            setAsking(null);
            start(asking);
          }}
        />
      )}
    </div>
  );

  function restoreText(points: RestorePoints | null): string {
    if (!points) return t("restoreUnknown");
    if (points.count === 0 && points.used === 0) return t("restoreNone");
    const parts = [t("restoreUsed", { count: formatCount(points.count, lang), size: size(points.used) })];
    if (points.limit !== null) parts.push(t("restoreLimit", { size: size(points.limit) }));
    if (points.newest) parts.push(t("restoreNewest", { day: day(points.newest) }));
    return parts.join(" ");
  }
}

type RowProps = { name: Key; state: ReactNode; note: string; children?: ReactNode };

function Row({ name, state, note, children }: RowProps) {
  const { t } = useText();
  return (
    <li>
      <strong>{t(name)}</strong>
      <div className="panel-lines">
        <div>{state}</div>
        <p className="muted">{note}</p>
      </div>
      {children && <div className="toolbar-end">{children}</div>}
    </li>
  );
}

function Running({ run }: { run: OptimizeRun }) {
  const { t, lang } = useText();
  const { percent, seconds } = run.progress;
  const time = formatDuration(seconds, lang);
  return (
    <div className="panel" role="status">
      <h2>{t(RUNNING[run.action])}</h2>
      <p>
        {percent > 0 ? t("percentTime", { percent: formatPercent(percent), time }) : t("scanTime", { time })}{" "}
        {t("scanKeepsGoing")}
      </p>
    </div>
  );
}

function EndNotice({ ended, onClose }: { ended: OptimizeEnd; onClose: () => void }) {
  const { t, lang } = useText();
  if (ended.status !== "done") {
    const cancelled = ended.status === "cancelled";
    const failed = ended.action === "restore-points" ? "restoreFailed" : "optimizeFailed";
    return (
      <Notice
        tone={cancelled ? "muted" : "danger"}
        text={t(cancelled ? "adminCancelled" : failed)}
        onClose={onClose}
      />
    );
  }
  const { action, result, seconds } = ended;
  const time = formatDuration(seconds, lang);
  const parts = [
    t(action === "trim" ? "trimDone" : action === "component-cleanup" ? "componentsDone" : "hibernationDone", { time }),
  ];
  // TRIM never changes the free space.
  const change = action === "trim" ? null : freeChange(result);
  if (change === "same") parts.push(t("freeSame"));
  if (change === "changed") {
    parts.push(
      t("freeChanged", { before: formatSize(result.freeBefore ?? 0, lang), after: formatSize(result.freeAfter ?? 0, lang) }),
    );
  }
  if (result.restartNeeded) parts.push(t("restartNeeded"));
  return <Notice tone="ok" text={parts.join(" ")} onClose={onClose} />;
}
