import { useCallback, useEffect, useState } from "react";
import { api, type ScanProgress, type ScanReport, type ScanRequest } from "./api";

export type ScanRun = { request: ScanRequest; progress: ScanProgress };
/** The last thing that ended, shown until closed. */
export type Ended =
  | { what: "scan"; report: ScanReport; seconds: number }
  | { what: "scanCancelled" | "scanFailed" | "updated" | "updateCancelled" | "updateFailed" }
  | { what: "restarting" | "offlineCancelled" | "offlineFailed" };
export type Scanning = {
  run: ScanRun | null;
  updating: boolean;
  ended: Ended | null;
  start: (request: ScanRequest) => void;
  cancel: () => void;
  update: () => void;
  offline: () => void;
  dismiss: () => void;
};

/** Lives above the pages, so a scan goes on while another page is open. */
export function useVirus(onChange: () => void): Scanning {
  const [run, setRun] = useState<ScanRun | null>(null);
  const [updating, setUpdating] = useState(false);
  const [ended, setEnded] = useState<Ended | null>(null);

  useEffect(() => api.onVirus((progress) => setRun((old) => old && { ...old, progress })), []);

  const start = useCallback(
    (request: ScanRequest) => {
      const started = Date.now();
      setEnded(null);
      setRun({ request, progress: { files: 0, seconds: 0 } });
      api
        .scanVirus(request)
        .then(
          (answer) => {
            if (answer.status === "done") {
              setEnded({ what: "scan", report: answer.result, seconds: (Date.now() - started) / 1000 });
            } else setEnded({ what: answer.status === "cancelled" ? "scanCancelled" : "scanFailed" });
          },
          () => setEnded({ what: "scanFailed" }),
        )
        .finally(() => {
          setRun(null);
          onChange();
        });
    },
    [onChange],
  );

  const update = useCallback(() => {
    setEnded(null);
    setUpdating(true);
    api
      .updateDefinitions()
      .then(
        ({ status }) =>
          setEnded({ what: status === "done" ? "updated" : status === "cancelled" ? "updateCancelled" : "updateFailed" }),
        () => setEnded({ what: "updateFailed" }),
      )
      .finally(() => {
        setUpdating(false);
        onChange();
      });
  }, [onChange]);

  const offline = useCallback(() => {
    setEnded(null);
    api.offlineScan().then(
      ({ status }) =>
        setEnded({ what: status === "done" ? "restarting" : status === "cancelled" ? "offlineCancelled" : "offlineFailed" }),
      () => setEnded({ what: "offlineFailed" }),
    );
  }, []);

  const cancel = useCallback(() => void api.cancelVirus().catch(() => {}), []);
  const dismiss = useCallback(() => setEnded(null), []);
  return { run, updating, ended, start, cancel, update, offline, dismiss };
}
