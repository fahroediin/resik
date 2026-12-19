import { X } from "lucide-react";
import type { ReactNode } from "react";
import { useText } from "../lib/i18n";
import { Button } from "./Button";
import { Status, type Tone } from "./Status";

type Props = { tone: Tone; text: string; action?: ReactNode; onClose: () => void };

/** The result of an action, kept on the page until closed. */
export function Notice({ tone, text, action, onClose }: Props) {
  const { t } = useText();
  return (
    <div className="notice" role="status">
      <Status tone={tone}>{text}</Status>
      <div className="notice-actions">
        {action}
        <Button icon={X} onClick={onClose}>
          {t("close")}
        </Button>
      </div>
    </div>
  );
}
