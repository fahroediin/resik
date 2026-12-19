import { CircleAlert, ExternalLink, Power } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Button } from "../components/Button";
import { Notice } from "../components/Notice";
import { PageState } from "../components/PageState";
import type { Tone } from "../components/Status";
import { Switch } from "../components/Switch";
import { api, type AppInfo, type StartupItem } from "../lib/api";
import { useText } from "../lib/i18n";

export function StartupList({ info, stamp }: { info: AppInfo; stamp: number }) {
  const { t } = useText();
  const [items, setItems] = useState<StartupItem[] | "failed" | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ tone: Tone; text: string } | null>(null);
  const canSwitch = info.capabilities.startupToggle;

  const load = useCallback(() => api.startupItems().then(setItems, () => setItems("failed")), []);
  useEffect(() => void load(), [load, stamp]);

  async function change(item: StartupItem, enabled: boolean) {
    setBusy(true);
    setResult(null);
    try {
      const answer = await api.setStartup(item.id, enabled, item.needsAdmin && !info.admin);
      if (answer.status === "cancelled") setResult({ tone: "muted", text: t("adminCancelled") });
      else if (answer.status === "denied") setResult({ tone: "warn", text: t("startupDenied", { name: item.name }) });
      else if (answer.status === "failed") setResult({ tone: "danger", text: t("startupFailed", { name: item.name }) });
    } catch {
      setResult({ tone: "danger", text: t("startupFailed", { name: item.name }) });
    }
    // The OS has the last word on what is on.
    await load();
    setBusy(false);
  }

  if (items === null) return <p className="caption">{t("loading")}</p>;
  if (items === "failed") {
    return (
      <PageState icon={CircleAlert} title={t("startupLoadFailed")} action={<Button onClick={load}>{t("retry")}</Button>} />
    );
  }
  return (
    <>
      <div className="toolbar">
        <p>{t(canSwitch ? "startupHint" : "startupHintMac")}</p>
        {!canSwitch && (
          <span className="toolbar-end">
            <Button
              icon={ExternalLink}
              onClick={() => api.openMacSettings("login-items").catch(() => setResult({ tone: "danger", text: t("settingsFailed") }))}
            >
              {t("openLoginItems")}
            </Button>
          </span>
        )}
      </div>
      {result && <Notice {...result} onClose={() => setResult(null)} />}
      {items.length === 0 ? (
        <PageState icon={Power} title={t("startupEmpty")} />
      ) : (
        <div className="table startup-table" role="table" aria-label={t("startup")}>
          <div className="table-head" role="row">
            <div role="columnheader">{t("colName")}</div>
            <div role="columnheader">{t("colCommand")}</div>
            <div role="columnheader">{t("colFor")}</div>
            {canSwitch && <div role="columnheader">{t("colState")}</div>}
          </div>
          <div className="table-body" role="rowgroup">
            {items.map((item) => (
              <div key={item.id} role="row" className="table-row">
                <div role="cell" className="cell-name" title={item.name}>
                  <span>{item.name}</span>
                </div>
                <div role="cell" className="cell-command" title={item.command}>
                  {item.command}
                </div>
                <div role="cell">
                  {t(item.allUsers ? "allUsers" : "justYou")}
                  {item.needsAdmin && !info.admin && `, ${t("needsAdmin")}`}
                </div>
                {canSwitch && (
                  <div role="cell">
                    <Switch
                      on={item.enabled ?? false}
                      label={item.name}
                      state={t(item.enabled ? "stateOn" : "stateOff")}
                      disabled={busy}
                      onChange={(enabled) => change(item, enabled)}
                    />
                  </div>
                )}
              </div>
            ))}
          </div>
        </div>
      )}
    </>
  );
}
