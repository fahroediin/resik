type Props = {
  on: boolean;
  /** Read out with the state; also shown next to the switch unless `state` is given. */
  label: string;
  /** Visible text when the label is already elsewhere in the row. */
  state?: string;
  disabled?: boolean;
  onChange: (on: boolean) => void;
};

export function Switch({ on, label, state, disabled, onChange }: Props) {
  return (
    <button
      type="button"
      role="switch"
      className="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
    >
      <span className="switch-track" aria-hidden />
      {state ?? label}
    </button>
  );
}
