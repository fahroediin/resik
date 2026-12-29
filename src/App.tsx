import { CircleAlert } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import "./App.css";
import { Button } from "./components/Button";
import { Donate } from "./components/Donate";
import { PageState } from "./components/PageState";
import { Status } from "./components/Status";
import { api, type AppInfo, type Details, type Settings } from "./lib/api";
import { pushHistory } from "./lib/history";
import { LangContext, resolveLang, translate, type Key, type Values } from "./lib/i18n";
import { DEFAULT_SCHEDULE } from "./lib/schedule";
import { shortcut } from "./lib/shortcuts";
import { applyTheme } from "./lib/theme";
import { useAnalysis } from "./lib/useAnalysis";
import { useCleaning } from "./lib/useCleaning";
import { useOptimize } from "./lib/useOptimize";
import { useVirus } from "./lib/useVirus";
import { AnalysisPage } from "./pages/AnalysisPage";
import { CleanerPage } from "./pages/CleanerPage";
import { FOOT, MAIN, type NavItem, type Page } from "./pages/nav";
import { OptimizePage } from "./pages/OptimizePage";
import { Overview, type Live } from "./pages/Overview";
import { Processes } from "./pages/Processes";
import { SchedulePage } from "./pages/SchedulePage";
import { SettingsPage } from "./pages/SettingsPage";
import { VirusPage } from "./pages/VirusPage";

const NO_DETAILS: Details = {
  virus: { state: "unknown", realTime: false, definitionAgeDays: null, lastScan: null },
  drives: [],
};

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [failed, setFailed] = useState(false);
  const [settings, setSettings] = useState<Settings>({ language: null, theme: "system", cleanTargets: null, schedule: DEFAULT_SCHEDULE });
  const [saveFailed, setSaveFailed] = useState(false);
  const [error, setError] = useState<Key | null>(null);
  const [page, setPage] = useState<Page>("overview");
  /** Where the item was that the Recycle Bin should open with. */
  const [binFrom, setBinFrom] = useState<string | null>(null);
  const open = useCallback((next: Page, from: string | null = null) => {
    setBinFrom(from);
    setPage(next);
  }, []);
  const [live, setLive] = useState<Live | null>(null);
  const [details, setDetails] = useState<Details | null>(null);
  const [stamp, setStamp] = useState(0);
  const analysis = useAnalysis();
  const cleaning = useCleaning();
  const optimizing = useOptimize();
  const [virusStamp, setVirusStamp] = useState(0);
  // After a scan or an update the old status stays in view until the new one is here.
  const scanning = useVirus(
    useCallback(() => {
      setVirusStamp((n) => n + 1);
      api.systemDetails().then(setDetails, () => {});
    }, []),
  );
  const lang = resolveLang(settings.language, navigator.language);
  const t = (key: Key, values?: Values) => translate(lang, key, values);

  const load = useCallback(() => {
    setFailed(false);
    Promise.all([api.appInfo(), api.getSettings()]).then(
      ([nextInfo, nextSettings]) => {
        setInfo(nextInfo);
        setSettings(nextSettings);
      },
      () => setFailed(true),
    );
  }, []);

  const refresh = useCallback(() => {
    setDetails(null);
    setStamp((n) => n + 1);
    api.systemDetails().then(setDetails, () => setDetails(NO_DETAILS));
  }, []);

  useEffect(load, [load]);
  useEffect(refresh, [refresh]);
  useEffect(
    () =>
      api.onSample((sample) =>
        setLive((old) => ({
          sample,
          cpu: pushHistory(old?.cpu ?? [], sample.cpu),
          memory: pushHistory(old?.memory ?? [], (sample.memoryUsed / sample.memoryTotal) * 100),
        })),
      ),
    [],
  );

  useEffect(() => {
    api.setWindowTheme(settings.theme).catch(() => {});
    return applyTheme(settings.theme);
  }, [settings.theme]);
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const os = info?.capabilities.os;
  useEffect(() => {
    if (!os) return;
    const onKey = (e: KeyboardEvent) => {
      const action = shortcut(e, os);
      if (!action) return;
      // Also keeps Ctrl+R from reloading the web view.
      e.preventDefault();
      if ("page" in action) open(MAIN[action.page].page);
      else if ("refresh" in action) refresh();
      else document.getElementById("search")?.focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [os, refresh, open]);

  useEffect(() => {
    if (!error) return;
    const timer = setTimeout(() => setError(null), 5000);
    return () => clearTimeout(timer);
  }, [error]);

  function change(next: Settings) {
    setSettings(next);
    api.saveSettings(next).then(
      () => setSaveFailed(false),
      () => setSaveFailed(true),
    );
  }

  if (failed) {
    return (
      <PageState icon={CircleAlert} title={t("connectFailed")} action={<Button onClick={load}>{t("retry")}</Button>} />
    );
  }
  if (!info || !os) return null;

  const item = ({ page: target, icon: Icon }: NavItem) => (
    <button
      key={target}
      type="button"
      className="nav-item"
      aria-current={page === target ? "page" : undefined}
      onClick={() => open(target)}
    >
      <Icon size={16} aria-hidden />
      {t(target)}
    </button>
  );

  return (
    <LangContext value={lang}>
      <div className="app">
        <nav aria-label={t("navMain")}>
          <div className="brand">Resik</div>
          {MAIN.map(item)}
          <div className="nav-foot">
            {FOOT.map(item)}
            <Donate onError={setError} />
          </div>
        </nav>
        <main>
          <header>
            <h1>{t(page)}</h1>
            <span>{t(info.admin ? "adminYes" : "adminNo")}</span>
          </header>
          {page === "overview" ? (
            <Overview live={live} os={os} details={details} onOpenCleaner={() => open("cleaner")} />
          ) : page === "processes" ? (
            <Processes info={info} stamp={stamp} />
          ) : page === "analysis" ? (
            <AnalysisPage
              info={info}
              disks={live?.sample.disks ?? []}
              analysis={analysis}
              onError={setError}
              onOpenBin={(from) => open("cleaner", from)}
            />
          ) : page === "cleaner" ? (
            <CleanerPage
              info={info}
              binFrom={binFrom}
              cleaning={cleaning}
              stamp={stamp}
              saved={settings.cleanTargets}
              onSave={(cleanTargets) => change({ ...settings, cleanTargets })}
            />
          ) : page === "virus" ? (
            <VirusPage
              info={info}
              virus={details?.virus}
              scanning={scanning}
              stamp={stamp + virusStamp}
              onRefresh={refresh}
              onError={setError}
            />
          ) : page === "optimize" ? (
            <OptimizePage info={info} optimizing={optimizing} stamp={stamp} onError={setError} />
          ) : page === "schedule" ? (
            <SchedulePage
              info={info}
              schedule={settings.schedule}
              stamp={stamp}
              onSaved={(schedule) => setSettings((old) => ({ ...old, schedule }))}
              onError={setError}
            />
          ) : (
            <SettingsPage
              version={info.version}
              settings={settings}
              saveFailed={saveFailed}
              onChange={change}
              onError={setError}
            />
          )}
        </main>
        {error && (
          <div className="toast" role="alert">
            <Status tone="danger">{t(error)}</Status>
          </div>
        )}
      </div>
    </LangContext>
  );
}
