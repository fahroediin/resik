import { CircleAlert, RotateCcw, Trash2, Undo2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "../components/Button";
import { Confirm } from "../components/Confirm";
import { Notice } from "../components/Notice";
import { PageState } from "../components/PageState";
import type { Tone } from "../components/Status";
import { VirtualTable } from "../components/VirtualTable";
import { api, type AppInfo, type BinItem } from "../lib/api";
import { biggestFirst, fromPlace, withSizes } from "../lib/bin";
import { formatCount, formatDate, formatSize } from "../lib/format";
import { useText } from "../lib/i18n";

type Props = {
  info: AppInfo;
  stamp: number;
  /** Where the item was that should be selected when the page opens. */
  from: string | null;
};

/** What is in the Recycle Bin or Trash, one item at a time. */
export function BinTab({ info, stamp, from }: Props) {
  const { t, lang } = useText();
  const os = info.capabilities.os;
  const bin = t(os === "windows" ? "binWindows" : "binOther");
  const [items, setItems] = useState<BinItem[] | null>(null);
  const [counting, setCounting] = useState(false);
  const [failed, setFailed] = useState(false);
  const [active, setActive] = useState<string | null>(null);
  const [asking, setAsking] = useState<BinItem | null>(null);
  const [busy, setBusy] = useState<"delete" | "restore" | null>(null);
  const [said, setSaid] = useState<{ tone: Tone; text: string } | null>(null);
  const wanted = useRef(from);
  const turn = useRef(0);

  const load = useCallback(async () => {
    const mine = ++turn.current;
    const current = () => mine === turn.current;
    setFailed(false);
    try {
      const list = await api.binItems();
      if (!current()) return;
      setItems(biggestFirst(list));
      const pick = wanted.current && fromPlace(list, wanted.current, os);
      wanted.current = null;
      setActive((old) => pick || (list.some((i) => i.id === old) ? old : null));
      if (!list.some((i) => i.isFolder)) return setCounting(false);
      setCounting(true);
      // Without the sizes the list is still of use, so that failure stays quiet.
      const sizes = await api.binFolderSizes().catch(() => []);
      if (!current()) return;
      setItems(biggestFirst(withSizes(list, sizes)));
      setCounting(false);
    } catch {
      if (!current()) return;
      setCounting(false);
      setFailed(true);
    }
  }, [os]);
  useEffect(() => {
    void load();
    return () => void turn.current++;
  }, [load, stamp]);

  const picked = items?.find((i) => i.id === active);

  function size(item: BinItem): string {
    if (item.bytes === null) return item.isFolder && counting ? "..." : "-";
    const text = formatSize(item.bytes, lang);
    return item.atLeast ? t("sizeAtLeastShort", { size: text }) : text;
  }

  async function remove(item: BinItem) {
    setAsking(null);
    setSaid(null);
    setBusy("delete");
    try {
      const outcome = await api.binDelete(item.id);
      if (outcome.status === "deleted") setSaid({ tone: "ok", text: t("binDeleted", { name: item.name }) });
      else if (outcome.status === "missing") setSaid({ tone: "muted", text: t("binMissing", { bin }) });
      else if (outcome.status === "kept" && os === "windows") setSaid({ tone: "warn", text: t("binInUse") });
      else setSaid({ tone: "danger", text: t("binDeleteFailed", { detail: outcome.detail }).trim() });
    } catch {
      setSaid({ tone: "danger", text: t("binDeleteFailed", { detail: "" }).trim() });
    }
    await load();
    setBusy(null);
  }

  async function restore(item: BinItem) {
    setSaid(null);
    setBusy("restore");
    try {
      const outcome = await api.binRestore(item.id);
      if (outcome.status === "restored") setSaid({ tone: "ok", text: t("binRestored", { name: item.name, folder: item.folder }) });
      else if (outcome.status === "missing") setSaid({ tone: "muted", text: t("binMissing", { bin }) });
      else if (outcome.status === "occupied") setSaid({ tone: "warn", text: t("binOccupied") });
      else if (outcome.status === "noFolder") setSaid({ tone: "warn", text: t("binNoFolder") });
      else setSaid({ tone: "danger", text: t("binRestoreFailed", { detail: outcome.detail }).trim() });
    } catch {
      setSaid({ tone: "danger", text: t("binRestoreFailed", { detail: "" }).trim() });
    }
    await load();
    setBusy(null);
  }

  const notice = said && <Notice tone={said.tone} text={said.text} onClose={() => setSaid(null)} />;
  if (failed) {
    return (
      <>
        {notice}
        <PageState icon={CircleAlert} title={t("binUnreadable", { bin })} action={<Button onClick={load}>{t("retry")}</Button>} />
      </>
    );
  }
  if (!items) return <PageState icon={Trash2} title={t("binReading", { bin })} />;
  if (items.length === 0) {
    return (
      <>
        {notice}
        <PageState icon={Trash2} title={t("binEmpty", { bin })} />
      </>
    );
  }

  const total = items.reduce((sum, i) => sum + (i.bytes ?? 0), 0);
  return (
    <>
      <div className="toolbar">
        <span>
          {t(items.length === 1 ? "binCountOne" : "binCount", { count: formatCount(items.length, lang) })}
          {!counting && `, ${formatSize(total, lang)}`}
        </span>
        <div className="toolbar-end">
          <Button icon={Undo2} disabled={!picked || !!busy} onClick={() => picked && restore(picked)}>
            {t("binRestore")}
          </Button>
          <Button icon={busy === "delete" ? RotateCcw : Trash2} disabled={!picked || !!busy} onClick={() => picked && setAsking(picked)}>
            {t(busy === "delete" ? "binDeleting" : "binDelete")}
          </Button>
        </div>
      </div>
      {notice}
      {asking && (
        <Confirm
          title={t("binAsk", { name: asking.name })}
          text={
            asking.bytes === null
              ? t("binAskTextNoSize", { folder: asking.folder })
              : t("binAskText", { size: size(asking), folder: asking.folder })
          }
          action={t("binDelete")}
          onConfirm={() => remove(asking)}
          onClose={() => setAsking(null)}
        />
      )}
      <VirtualTable
        label={bin}
        className="bin-table"
        busy={!!busy || counting}
        follow
        columns={[
          { key: "name", head: t("colName") },
          { key: "folder", head: t("colFrom") },
          { key: "date", head: t("colDeleted") },
          { key: "size", head: t("colSize") },
        ]}
        rows={items}
        rowKey={(i) => i.id}
        activeKey={active}
        onActive={setActive}
        cells={(i) => (
          <>
            <div role="gridcell" title={i.name}>
              {i.name}
            </div>
            <div role="gridcell" className="muted" title={i.folder}>
              {i.folder}
            </div>
            <div role="gridcell">{i.deletedAt === null ? "-" : formatDate(new Date(i.deletedAt * 1000), lang)}</div>
            <div role="gridcell">{size(i)}</div>
          </>
        )}
      />
    </>
  );
}
