import { useCallback, useEffect, useState } from "react";
import { api, type AnalysisProgress, type AnalysisReport } from "./api";

export type Run = { mount: string; admin: boolean; progress: AnalysisProgress };
export type Analysis = {
  run: Run | null;
  report: AnalysisReport | null;
  /** How the last run ended when it gave no result. */
  ended: "failed" | "cancelled" | null;
  start: (mount: string, admin: boolean) => void;
  cancel: () => void;
  dismiss: () => void;
  /** After an item went to the Recycle Bin or Trash. */
  replace: (report: AnalysisReport) => void;
};

/** Lives above the pages, so an analysis goes on while another page is open. */
export function useAnalysis(): Analysis {
  const [run, setRun] = useState<Run | null>(null);
  const [report, setReport] = useState<AnalysisReport | null>(null);
  const [ended, setEnded] = useState<Analysis["ended"]>(null);

  useEffect(() => api.onAnalysis((progress) => setRun((old) => old && { ...old, progress })), []);

  const start = useCallback((mount: string, admin: boolean) => {
    setEnded(null);
    setRun({ mount, admin, progress: { folders: 0, bytes: 0, seconds: 0 } });
    api
      .analyze(mount, admin)
      .then(
        (answer) => {
          if (answer.status === "done") setReport(answer.result);
          else setEnded(answer.status === "cancelled" ? "cancelled" : "failed");
        },
        () => setEnded("failed"),
      )
      .finally(() => setRun(null));
  }, []);
  const cancel = useCallback(() => void api.cancelAnalysis().catch(() => {}), []);
  const dismiss = useCallback(() => setEnded(null), []);
  return { run, report, ended, start, cancel, dismiss, replace: setReport };
}
