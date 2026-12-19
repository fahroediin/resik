import type { ReactNode } from "react";

type Props<T extends string> = {
  label: string;
  tabs: { name: T; label: string }[];
  selected: T;
  onSelect: (name: T) => void;
  /** Buttons at the end of the tab row. */
  actions?: ReactNode;
  children: ReactNode;
};

export function Tabs<T extends string>({ label, tabs, selected, onSelect, actions, children }: Props<T>) {
  function step(index: number) {
    const { name } = tabs[(index + tabs.length) % tabs.length];
    onSelect(name);
    document.getElementById(`tab-${name}`)?.focus();
  }
  return (
    <div className="fill">
      <div className="tabs">
        <div role="tablist" aria-label={label}>
          {tabs.map(({ name, label: text }, i) => (
            <button
              key={name}
              id={`tab-${name}`}
              type="button"
              role="tab"
              aria-selected={selected === name}
              aria-controls="tab-panel"
              tabIndex={selected === name ? 0 : -1}
              onClick={() => onSelect(name)}
              onKeyDown={(e) => {
                if (e.key === "ArrowLeft") step(i - 1);
                else if (e.key === "ArrowRight") step(i + 1);
              }}
            >
              {text}
            </button>
          ))}
        </div>
        {actions && <div className="tabs-actions">{actions}</div>}
      </div>
      <div className="fill" id="tab-panel" role="tabpanel" aria-labelledby={`tab-${selected}`}>
        {children}
      </div>
    </div>
  );
}
