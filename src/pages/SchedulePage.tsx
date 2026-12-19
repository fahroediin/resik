import { CalendarClock, CircleAlert } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "../components/Button";
import { PageState } from "../components/PageState";
import { Status } from "../components/Status";
import { Switch } from "../components/Switch";
import { api, type AppInfo, type Every, type Plan, type Schedule, type ScheduleStatus } from "../lib/api";
import { daysBetween, formatDay } from "../lib/format";
import { useText, type Key } from "../lib/i18n";
import { CHOICES, EVERY_TEXT, hourText, lastText, nextText, weekdays, withEvery, type Task } from "../lib/schedule";

type Props = {
  info: AppInfo;
  schedule: Schedule;
  stamp: number;
  onSaved: (schedule: Schedule) => void;
  onError: (message: Key) => void;
};

const range = (length: number, from = 0) => Array.from({ length }, (_, i) => i + from);

export function SchedulePage({ info, schedule, stamp, onSaved, onError }: Props) {
  const { t, lang } = useText();
  const { os } = info.capabilities;
  const [status, setStatus] = useState<ScheduleStatus | "failed" | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let current = true;
    api.scheduleStatus().then(
      (next) => current && setStatus(next),
      () => current && setStatus("failed"),
    );
    return () => {
      current = false;
    };
  }, [stamp]);

  if (!status) return <PageState icon={CalendarClock} title={t("scheduleReading")} />;
  if (status === "failed") return <PageState icon={CircleAlert} title={t("scheduleUnread")} hint={t("scheduleUnreadHint")} />;
  if (status.blocked) {
    const moved = status.blocked === "move-app";
    return (
      <PageState
        icon={CalendarClock}
        title={t("scheduleBlocked")}
        hint={t(moved ? "scheduleMoveApp" : "scheduleNoSystemd")}
      />
    );
  }

  function save(change: Partial<Schedule>) {
    const next = { ...schedule, ...change, language: lang };
    setSaving(true);
    api
      .setSchedule(next)
      .then(
        (answer) => {
          setStatus(answer);
          onSaved(next);
        },
        () => onError("scheduleFailed"),
      )
      .finally(() => setSaving(false));
  }

  const row = (task: Task, note: Key, available = true) => {
    const plan = schedule[task];
    const { next, last, broken } = status[task];
    return (
      <Row
        name={task === "clean" ? "autoClean" : "autoScan"}
        note={t(note)}
        controls={
          <>
            {broken && (
              <Button disabled={saving} onClick={() => save({})}>
                {t("scheduleRepair")}
              </Button>
            )}
            <PlanFields
              task={task}
              plan={plan}
              short={broken}
              disabled={saving || (!available && plan.every === "off")}
              onChange={(next) => save({ [task]: next })}
            />
          </>
        }
      >
        {broken ? (
          <Status tone="warn">{t("scheduleBroken")}</Status>
        ) : (
          <div>{next ? t("nextRun", { time: nextText(next, lang) }) : t("everyOff")}</div>
        )}
        {last && (
          <div>
            {t("lastRun", { day: formatDay(daysBetween(new Date(last.time), new Date()), lang) })}{" "}
            {t(...lastText(task, last, lang))}
          </div>
        )}
      </Row>
    );
  };

  return (
    <div className="fill">
      <ul className="table scan-list optimize-list schedule-list">
        {row("clean", "autoCleanNote")}
        {row(
          "scan",
          !status.canScan ? "autoScanNoEngine" : os === "windows" ? "autoScanNote" : "autoScanFolderNote",
          status.canScan,
        )}
        <Row
          name="notifications"
          note={t("notificationsNote")}
          controls={
            <Switch
              on={schedule.notify}
              label={t("notifications")}
              state={t(schedule.notify ? "notifyOn" : "notifyOff")}
              disabled={saving}
              onChange={(notify) => save({ notify })}
            />
          }
        >
          <div>{t(schedule.notify ? "notificationsOn" : "notificationsOff")}</div>
        </Row>
      </ul>
      <p className="muted">{t(os === "macos" ? "scheduleCatchUpMac" : "scheduleCatchUp")}</p>
    </div>
  );
}

type RowProps = { name: Key; note: string; controls: ReactNode; children: ReactNode };

function Row({ name, note, controls, children }: RowProps) {
  const { t } = useText();
  return (
    <li>
      <strong>{t(name)}</strong>
      <div className="panel-lines">
        {children}
        <p className="muted">{note}</p>
      </div>
      <div className="toolbar-end">{controls}</div>
    </li>
  );
}

type FieldProps = {
  task: Task;
  plan: Plan;
  /** Only how often: the other fields make no sense before the schedule works again. */
  short: boolean;
  disabled: boolean;
  onChange: (plan: Plan) => void;
};

function PlanFields({ task, plan, short, disabled, onChange }: FieldProps) {
  const { t, lang } = useText();
  const of = (label: Key) => `${t(label)}: ${t(task === "clean" ? "autoClean" : "autoScan")}`;
  return (
    <>
      <select
        aria-label={of("howOften")}
        value={plan.every}
        disabled={disabled}
        onChange={(e) => onChange(withEvery(plan, e.target.value as Every))}
      >
        {CHOICES[task].map((every) => (
          <option key={every} value={every}>
            {t(EVERY_TEXT[every])}
          </option>
        ))}
      </select>
      {!short && (plan.every === "weekly" || plan.every === "monthly") && (
        <select
          aria-label={of("day")}
          value={plan.day}
          disabled={disabled}
          onChange={(e) => onChange({ ...plan, day: Number(e.target.value) })}
        >
          {plan.every === "weekly"
            ? weekdays(lang).map((name, i) => (
                <option key={name} value={i + 1}>
                  {name}
                </option>
              ))
            : range(28, 1).map((day) => (
                <option key={day} value={day}>
                  {t("dayOfMonth", { day })}
                </option>
              ))}
        </select>
      )}
      {!short && plan.every !== "off" && (
        <select
          aria-label={of("hour")}
          value={plan.hour}
          disabled={disabled}
          onChange={(e) => onChange({ ...plan, hour: Number(e.target.value) })}
        >
          {range(24).map((hour) => (
            <option key={hour} value={hour}>
              {hourText(hour, lang)}
            </option>
          ))}
        </select>
      )}
    </>
  );
}
