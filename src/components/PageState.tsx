import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

type Props = { icon: LucideIcon; title: string; hint?: string; action?: ReactNode };

/** Full-page states: empty, error, not available on this OS. */
export function PageState({ icon: Icon, title, hint, action }: Props) {
  return (
    <div className="page-state" role="status">
      <Icon size={24} aria-hidden />
      <h2>{title}</h2>
      {hint && <p>{hint}</p>}
      {action}
    </div>
  );
}
