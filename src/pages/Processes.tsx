import { useState } from "react";
import { Tabs } from "../components/Tabs";
import type { AppInfo } from "../lib/api";
import { useText } from "../lib/i18n";
import { ProcessList } from "./ProcessList";
import { StartupList } from "./StartupList";

export function Processes({ info, stamp }: { info: AppInfo; stamp: number }) {
  const { t } = useText();
  const [tab, setTab] = useState<"processes" | "startup">("processes");
  return (
    <Tabs
      label={t("processes")}
      tabs={[
        { name: "processes", label: t("processes") },
        { name: "startup", label: t("startup") },
      ]}
      selected={tab}
      onSelect={setTab}
    >
      {tab === "processes" ? <ProcessList info={info} /> : <StartupList info={info} stamp={stamp} />}
    </Tabs>
  );
}
