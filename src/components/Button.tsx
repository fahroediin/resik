import type { LucideIcon } from "lucide-react";
import type { ComponentProps } from "react";

type Props = ComponentProps<"button"> & { icon?: LucideIcon; primary?: boolean };

export function Button({ icon: Icon, primary, children, ...rest }: Props) {
  return (
    <button type="button" className={primary ? "btn btn-primary" : "btn"} {...rest}>
      {Icon && <Icon size={16} aria-hidden />}
      {children}
    </button>
  );
}
