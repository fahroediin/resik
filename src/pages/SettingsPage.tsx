import { ExternalLink, FolderOpen } from "lucide-react";
import { useState } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Status } from "../components/Status";
import { api, type Settings } from "../lib/api";
import { useText, type Key } from "../lib/i18n";

type Props = {
  version: string;
  settings: Settings;
  saveFailed: boolean;
  onChange: (settings: Settings) => void;
  onError: (message: Key) => void;
};

const REPO = "https://github.com/fahroediin/resik";

export function SettingsPage({ version, settings, saveFailed, onChange, onError }: Props) {
  const { t } = useText();
  const [asking, setAsking] = useState(false);
  return (
    <div className="form">
      <label htmlFor="language">{t("language")}</label>
      <select
        id="language"
        value={settings.language ?? ""}
        onChange={(e) => onChange({ ...settings, language: (e.target.value || null) as Settings["language"] })}
      >
        <option value="">{t("langSystem")}</option>
        <option value="id">Bahasa Indonesia</option>
        <option value="en">English</option>
      </select>

      <label htmlFor="theme">{t("theme")}</label>
      <select
        id="theme"
        value={settings.theme}
        onChange={(e) => onChange({ ...settings, theme: e.target.value as Settings["theme"] })}
      >
        <option value="system">{t("themeSystem")}</option>
        <option value="light">{t("themeLight")}</option>
        <option value="dark">{t("themeDark")}</option>
      </select>

      <span>{t("about")}</span>
      <div className="form-row">
        <span>{t("version", { version })}</span>
        <Button icon={ExternalLink} onClick={() => api.openUrl(REPO).catch(() => onError("linkFailed"))}>
          {t("github")}
        </Button>
      </div>

      <span>{t("appData")}</span>
      <div className="form-row">
        <Button icon={FolderOpen} onClick={() => api.openLogs().catch(() => onError("logsFailed"))}>
          {t("openLogs")}
        </Button>
        <Button onClick={() => setAsking(true)}>{t("removeAll")}</Button>
      </div>
      {asking && (
        <Confirm
          title={t("removeAllAsk")}
          text={t("removeAllText")}
          action={t("removeAllAction")}
          onClose={() => setAsking(false)}
          onConfirm={() => {
            setAsking(false);
            api.removeEverything().catch(() => onError("removeAllFailed"));
          }}
        />
      )}
      {saveFailed && <Status tone="danger">{t("saveFailed")}</Status>}
    </div>
  );
}
