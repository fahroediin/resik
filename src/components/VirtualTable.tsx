import { useEffect, useRef, useState, type HTMLAttributes, type KeyboardEvent, type ReactNode, type Ref } from "react";
import { ROW_HEIGHT, visibleSlice } from "../lib/rows";

type Column = { key: string; head: ReactNode; sort?: "none" | "ascending" | "descending" };
type Props<T> = {
  ref?: Ref<HTMLDivElement>;
  role?: "grid" | "treegrid";
  label: string;
  className: string;
  columns: Column[];
  rows: T[];
  rowKey: (row: T) => string;
  activeKey: string | null;
  onActive: (key: string) => void;
  /** Cells with role "gridcell", one per column. */
  cells: (row: T) => ReactNode;
  rowProps?: (row: T) => HTMLAttributes<HTMLDivElement>;
  /** Keys beyond moving; returns whether the key was used. */
  onKey?: (e: KeyboardEvent) => boolean;
  busy?: boolean;
  /** Keep the active row in view when the rows change places. */
  follow?: boolean;
  /** Shown inside the empty table. */
  note?: ReactNode;
};

/** A keyboard-driven table that draws only the rows in view. */
export function VirtualTable<T>(props: Props<T>) {
  const { ref, role = "grid", label, className, columns, rows, rowKey, activeKey, onActive, cells } = props;
  const body = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState({ top: 0, height: 0 });
  const active = rows.findIndex((row) => rowKey(row) === activeKey);
  const slice = visibleSlice(scroll.top, scroll.height, rows.length);

  useEffect(() => {
    const el = body.current;
    if (!el) return;
    const watch = new ResizeObserver(() => setScroll({ top: el.scrollTop, height: el.clientHeight }));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  useEffect(() => {
    if (props.follow && active >= 0) show(active);
  }, [props.follow, active]);

  function show(index: number) {
    const el = body.current;
    if (!el) return;
    const top = index * ROW_HEIGHT;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + ROW_HEIGHT > el.scrollTop + el.clientHeight) el.scrollTop = top + ROW_HEIGHT - el.clientHeight;
  }

  function move(index: number) {
    const next = Math.min(rows.length - 1, Math.max(0, index));
    if (next < 0) return;
    onActive(rowKey(rows[next]));
    show(next);
  }

  function onKeyDown(e: KeyboardEvent) {
    const page = Math.max(1, Math.floor(scroll.height / ROW_HEIGHT) - 1);
    const steps: Record<string, number> = {
      ArrowDown: active + 1,
      ArrowUp: active < 0 ? 0 : active - 1,
      PageDown: active + page,
      PageUp: active - page,
      Home: 0,
      End: rows.length - 1,
    };
    if (e.key in steps) move(steps[e.key]);
    else if (!props.onKey?.(e)) return;
    e.preventDefault();
  }

  return (
    <div
      ref={ref}
      className={`table virtual-table ${className}`}
      role={role}
      aria-label={label}
      aria-rowcount={rows.length + 1}
      aria-busy={props.busy}
      aria-activedescendant={active >= slice.from && active < slice.to ? `row-${active}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
    >
      <div className="table-head" role="row" aria-rowindex={1}>
        {columns.map(({ key, head, sort }) => (
          <div key={key} role="columnheader" aria-sort={sort}>
            {head}
          </div>
        ))}
      </div>
      <div
        ref={body}
        className="table-body"
        role="rowgroup"
        tabIndex={-1}
        onScroll={(e) => setScroll({ top: e.currentTarget.scrollTop, height: e.currentTarget.clientHeight })}
      >
        <div role="presentation" style={{ height: rows.length * ROW_HEIGHT, position: "relative" }}>
          {rows.slice(slice.from, slice.to).map((row, i) => {
            const index = slice.from + i;
            return (
              <div
                key={rowKey(row)}
                id={`row-${index}`}
                role="row"
                className="table-row"
                aria-rowindex={index + 2}
                aria-selected={index === active}
                style={{ top: index * ROW_HEIGHT }}
                onClick={() => onActive(rowKey(row))}
                {...props.rowProps?.(row)}
              >
                {cells(row)}
              </div>
            );
          })}
        </div>
        {props.note && <p className="table-note">{props.note}</p>}
      </div>
    </div>
  );
}
