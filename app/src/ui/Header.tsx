import { useEffect, useRef, type ReactNode } from "react";
import { t } from "../i18n";
import logo from "../../../tasarim/v2/logo/svg/simge.svg";
import type { Command } from "./commands";
import { Icon } from "./icons";

export const Logo = () => <img className="logo" src={logo} alt="" width={28} height={28} />;

/** Dışına basılınca ya da Escape'te kapanır. */
export function useDismiss(open: boolean, close: () => void) {
  const root = useRef<HTMLDivElement>(null);
  const latest = useRef(close);
  latest.current = close;
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => !root.current?.contains(e.target as Node) && latest.current();
    addEventListener("pointerdown", outside, true);
    return () => removeEventListener("pointerdown", outside, true);
  }, [open]);
  return root;
}

/** Başlık: logo, sabit düğmeler, kullanıcının hızlı erişim çubuğu, açık çizimler, arama. */
export function Header({ search, fixed, quick, children }: { search: Command; /** tasarımdaki sabit düğmeler */ fixed: readonly Command[]; /** kullanıcının hızlı erişim çubuğu */ quick: readonly Command[]; children: ReactNode }) {
  const button = (c: Command) => <span key={c.id} data-tip={c.id}><button data-command={c.id} aria-label={c.title} aria-pressed={c.on} disabled={c.disabled} onClick={c.run}>{c.icon ? <Icon name={c.icon} /> : c.title.replace(/…$/, "")}</button></span>;
  return (
    <header className="top">
      <Logo />
      <strong>PegaXCad+</strong>
      <div className="fixedbar" role="toolbar" aria-label={t("menuFile")}>{fixed.map(button)}</div>
      {quick.length > 0 && <div className="quickbar" role="toolbar" aria-label={t("quickBar")}>{quick.map(button)}</div>}
      <div className="files">{children}</div>
      <button className="search" data-command={search.id} aria-label={t("search")} onClick={search.run}>
        <Icon name="search" />
        <span className="name">{t("search")}</span>
        <kbd>{search.keys?.split(" ")[0].replaceAll("+", " ")}</kbd>
      </button>
    </header>
  );
}
