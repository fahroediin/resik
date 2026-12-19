import { useLayoutEffect, useRef, type ReactNode } from "react";
import { useText } from "../lib/i18n";
import { Button } from "./Button";

type Props = {
  title: string;
  text: string;
  action: string;
  onConfirm: () => void;
  onClose: () => void;
  children?: ReactNode;
};

/** The native dialog keeps focus inside, closes on Esc and gives focus back. */
export function Confirm({ title, text, action, onConfirm, onClose, children }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const { t } = useText();
  // A layout effect closes the dialog while it is still in the page; later, the focus would be lost.
  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    // A long list in the dialog would get the focus otherwise.
    dialog?.querySelector("button")?.focus();
    return () => dialog?.close();
  }, []);
  return (
    <dialog ref={ref} aria-labelledby="confirm-title" aria-describedby="confirm-text" onCancel={onClose}>
      <h2 id="confirm-title">{title}</h2>
      <p id="confirm-text">{text}</p>
      {children}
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
