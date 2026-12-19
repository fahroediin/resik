import { Check, Copy, HandHeart, Mail } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import saweria from "../assets/saweria.png";
import { api } from "../lib/api";
import { useText, type Key } from "../lib/i18n";
import { Button } from "./Button";

const email = () => ["imam.fahrudin.work", "gmail.com"].join("@");
const gmail = () =>
  `https://mail.google.com/mail/?view=cm&fs=1&to=${encodeURIComponent(email())}&su=${encodeURIComponent("Donasi Resik")}`;

export function Donate({ onError }: { onError: (message: Key) => void }) {
  const { t } = useText();
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const outside = (e: globalThis.PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setOpen(false);
      trigger.current?.focus();
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", escape);
    };
  }, [open]);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);

  const visit = (url: string) => api.openUrl(url).catch(() => onError("linkFailed"));
  const copy = () =>
    navigator.clipboard.writeText(email()).then(
      () => setCopied(true),
      () => onError("copyFailed"),
    );
  return (
    <div className="donate" ref={box}>
      <button ref={trigger} type="button" className="nav-item" aria-expanded={open} onClick={() => setOpen(!open)}>
        <HandHeart size={16} aria-hidden />
        {t("donate")}
      </button>
      {open && (
        <div className="donate-panel" role="group" aria-label={t("donate")}>
          <p>{t("donateText")}</p>
          <Button primary onClick={() => visit("https://saweria.co/ifahrudin")}>
            <img src={saweria} alt="" width={16} height={16} />
            {t("saweria")}
          </Button>
          <div className="donate-row">
            <Button icon={Mail} onClick={() => visit(gmail())}>
              {t("sendEmail")}
            </Button>
            <Button icon={copied ? Check : Copy} onClick={copy}>
              {copied ? t("copied") : t("copyEmail")}
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
