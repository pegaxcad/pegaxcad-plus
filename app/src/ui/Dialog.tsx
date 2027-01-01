import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { Icon } from "./icons";

interface DialogProps { title: string; onClose(): void; children: ReactNode; wide?: boolean }
/** Ortada açılan pencere; Esc ve dışına basmak kapatır. Açanı gizli dursa da görünsün diye sayfanın köküne konur. */
export function Dialog(props: DialogProps) {
  const mark = useRef<HTMLSpanElement>(null);
  const [root, setRoot] = useState<HTMLElement | null>(null);
  useLayoutEffect(() => setRoot(mark.current!.ownerDocument.body), []);
  return root ? createPortal(<Box {...props} />, root) : <span ref={mark} hidden />;
}
function Box({ title, onClose, children, wide }: DialogProps) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const from = document.activeElement as HTMLElement | null;
    (box.current!.querySelector<HTMLElement>("[autofocus], input, select") ?? box.current!).focus();
    return () => from?.focus?.();
  }, []);
  // odaktaki düğme kapanınca odak belgeye düşer, kapanan menü de odağı düğmesine verir; tuşlar yine pencerenindir
  useEffect(() => {
    const back = (e: KeyboardEvent) => {
      if (document.activeElement?.closest("[role=dialog], .menu")) return;
      e.stopImmediatePropagation();
      box.current!.focus();
      if (e.key === "Escape") onClose();
    };
    addEventListener("keydown", back, true);
    return () => removeEventListener("keydown", back, true);
  });
  return (
    <div className="veil" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div ref={box} className={wide ? "dialog wide" : "dialog"} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} onKeyDown={(e) => {
        // çizimin kısayolları pencere açıkken çalışmaz
        e.stopPropagation();
        if (e.key === "Escape") onClose();
      }}>
        <header><h2>{title}</h2><button aria-label={t("closePanel", title)} onClick={onClose}><Icon name="kapat" /></button></header>
        {children}
      </div>
    </div>
  );
}

/** Ad (ve istenirse kısayol rakamı) soran küçük pencere. */
export function NameDialog({ title, label, start = "", keyed, onSave, onClose }: { title: string; label?: string; start?: string; keyed?: readonly string[]; onSave(name: string, key: string): void; onClose(): void }) {
  return (
    <Dialog title={title} onClose={onClose}>
      <form onSubmit={(e) => {
        e.preventDefault();
        const f = new FormData(e.currentTarget);
        const name = String(f.get("name")).trim();
        if (!name) return;
        onSave(name, String(f.get("key") ?? ""));
        onClose();
      }}>
        <label className="field">{label ?? t("dialogName")}<input name="name" defaultValue={start} autoFocus autoComplete="off" /></label>
        {keyed && (
          <label className="field">{t("viewKey")}
            <select name="key" defaultValue="">
              <option value="">{t("viewKeyNone")}</option>
              {keyed.map((k) => <option key={k} value={k}>Alt+{k}</option>)}
            </select>
          </label>
        )}
        <div className="acts"><button type="button" onClick={onClose}>{t("dialogCancel")}</button><button className="primary">{t("dialogSave")}</button></div>
      </form>
    </Dialog>
  );
}
