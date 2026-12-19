import { useEffect, useRef } from "react";
import { useText } from "../lib/i18n";
import { Button } from "./Button";

type Props = { title: string; text: string; action: string; onConfirm: () => void; onClose: () => void };

/** The native dialog keeps focus inside, closes on Esc and gives focus back. */
export function Confirm({ title, text, action, onConfirm, onClose }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const { t } = useText();
  useEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  return (
    <dialog ref={ref} aria-labelledby="confirm-title" aria-describedby="confirm-text" onCancel={onClose}>
      <h2 id="confirm-title">{title}</h2>
      <p id="confirm-text">{text}</p>
      <div className="dialog-actions">
        {/* First, so Enter on an open dialog does nothing harmful. */}
        <Button onClick={onClose}>{t("cancel")}</Button>
        <Button className="btn btn-danger" onClick={onConfirm}>
          {action}
        </Button>
      </div>
    </dialog>
  );
}
