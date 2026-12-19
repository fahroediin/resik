import { useCallback, useEffect, useState } from "react";
import { api, type OptimizeAction, type Optimized, type OptimizeProgress, type RestorePoints } from "./api";

export type OptimizeRun = { action: OptimizeAction; progress: OptimizeProgress };
export type OptimizeEnd = { action: OptimizeAction } & (
  | { status: "done"; result: Optimized; seconds: number }
  | { status: "cancelled" | "failed" }
);
export type Optimizing = {
  run: OptimizeRun | null;
  ended: OptimizeEnd | null;
  restorePoints: RestorePoints | null;
  /** Counts finished actions; the status should be read again after each. */
  finished: number;
  start: (action: OptimizeAction) => void;
  dismiss: () => void;
};

/** Lives above the pages, so an action goes on while another page is open. */
export function useOptimize(): Optimizing {
  const [run, setRun] = useState<OptimizeRun | null>(null);
  const [ended, setEnded] = useState<OptimizeEnd | null>(null);
  const [restorePoints, setRestorePoints] = useState<RestorePoints | null>(null);
  const [finished, setFinished] = useState(0);

  useEffect(() => api.onOptimize((progress) => setRun((old) => old && { ...old, progress })), []);

  const start = useCallback((action: OptimizeAction) => {
    const started = Date.now();
    setEnded(null);
    setRun({ action, progress: { percent: 0, seconds: 0 } });
    api
      .optimize(action)
      .then(
        (answer) => {
          if (answer.status !== "done") {
            setEnded({ action, status: answer.status === "cancelled" ? "cancelled" : "failed" });
          } else if (answer.result.restorePoints) setRestorePoints(answer.result.restorePoints);
          else setEnded({ action, status: "done", result: answer.result, seconds: (Date.now() - started) / 1000 });
        },
        () => setEnded({ action, status: "failed" }),
      )
      .finally(() => {
        setRun(null);
        setFinished((n) => n + 1);
      });
  }, []);

  const dismiss = useCallback(() => setEnded(null), []);
  return { run, ended, restorePoints, finished, start, dismiss };
}
