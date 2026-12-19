import { useState } from "react";
import type { AppInfo } from "../lib/api";
import { useText } from "../lib/i18n";
import { ProcessList } from "./ProcessList";
import { StartupList } from "./StartupList";

const TABS = ["processes", "startup"] as const;

export function Processes({ info, stamp }: { info: AppInfo; stamp: number }) {
  const { t } = useText();
  const [tab, setTab] = useState<(typeof TABS)[number]>("processes");
  return (
    <div className="fill">
      <div className="tabs" role="tablist" aria-label={t("processes")}>
        {TABS.map((name) => (
          <button
            key={name}
            id={`tab-${name}`}
            type="button"
            role="tab"
            aria-selected={tab === name}
            aria-controls="tab-panel"
            tabIndex={tab === name ? 0 : -1}
            onClick={() => setTab(name)}
            onKeyDown={(e) => {
              if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
              const other = TABS[1 - TABS.indexOf(name)];
              setTab(other);
              document.getElementById(`tab-${other}`)?.focus();
            }}
          >
            {t(name)}
          </button>
        ))}
      </div>
      <div className="fill" id="tab-panel" role="tabpanel" aria-labelledby={`tab-${tab}`}>
        {tab === "processes" ? <ProcessList info={info} /> : <StartupList info={info} stamp={stamp} />}
      </div>
    </div>
  );
}
