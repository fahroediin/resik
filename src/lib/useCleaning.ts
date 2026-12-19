import { useCallback, useEffect, useState } from "react";
import { api, type CleanItem, type CleanProgress, type CleanReport } from "./api";

export type CleanRun = { total: number; progress: CleanProgress };
export type Cleaning = {
  items: CleanItem[] | null;
  measuring: boolean;
  run: CleanRun | null;
  report: CleanReport | null;
  failed: "measure" | "clean" | null;
  measure: () => void;
  start: (ids: string[], total: number) => void;
  cancel: () => void;
  dismiss: () => void;
};

/** Lives above the pages, so a clean-up goes on while another page is open. */
export function useCleaning(): Cleaning {
  const [items, setItems] = useState<CleanItem[] | null>(null);
  const [measuring, setMeasuring] = useState(false);
  const [run, setRun] = useState<CleanRun | null>(null);
  const [report, setReport] = useState<CleanReport | null>(null);
  const [failed, setFailed] = useState<Cleaning["failed"]>(null);

  useEffect(() => api.onCleaning((progress) => setRun((old) => old && { ...old, progress })), []);

  const measure = useCallback(() => {
    setMeasuring(true);
    api
      .cleanItems()
      .then(
        (list) => {
          setItems(list);
          setFailed((old) => (old === "measure" ? null : old));
        },
        () => setFailed("measure"),
      )
      .finally(() => setMeasuring(false));
  }, []);

  const start = useCallback(
    (ids: string[], total: number) => {
      setFailed(null);
      setRun({ total, progress: { files: 0, bytes: 0, seconds: 0 } });
      api
        .clean(ids)
        .then(setReport, () => setFailed("clean"))
        .finally(() => {
          setRun(null);
          measure();
        });
    },
    [measure],
  );
  const cancel = useCallback(() => void api.cancelClean().catch(() => {}), []);
  const dismiss = useCallback(() => {
    setReport(null);
    setFailed(null);
  }, []);
  return { items, measuring, run, report, failed, measure, start, cancel, dismiss };
}
