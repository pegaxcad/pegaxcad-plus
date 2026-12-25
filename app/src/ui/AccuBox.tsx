import { useImperativeHandle, useRef, type KeyboardEvent, type Ref } from "react";
import { evaluate } from "../calc";
import { t } from "../i18n";
import { Icon } from "./icons";

/** İmlecin yanındaki iki kutu: uzaklık ve açı ya da ΔE ve ΔN (geçici eksende ileri ve sağ). */
export interface BoxView {
  labels: [string, string];
  /** imlecin gösterdiği değerler */
  values: [string, string];
  /** kilitli kutular */
  held: [boolean, boolean];
}
export interface BoxHandle {
  /** null: gizli */
  show(v: BoxView | null): void;
  /** Kutuya geçer; içindeki seçilir. */
  focus(k: 0 | 1): void;
  shown(): boolean;
}
interface Props {
  ref: Ref<BoxHandle>;
  /** Yazılan değer; sayı değilse kilit kalkar (null). */
  onHold(k: 0 | 1, text: string | null): void;
  /** Enter: nokta alınır; `text`: kutulara sığmayan giriş (koordinat, nokta no). */
  onAccept(text: string | null): void;
  onCancel(): void;
  /** Boşluk: uzaklık–açı ile dik koordinat arasında geçer. */
  onSwap(): void;
  /** `align`: ekseni imleçteki kenara hizalar, `move`: imleçteki noktaya taşır. */
  onAxis(what: "align" | "move"): void;
}
/** Kutuya yazılan sayı ya da açı. */
const plain = (s: string) => !Number.isNaN(evaluate(s.trim().replace(/[g°]$/i, "")));

export function AccuBox({ ref, onHold, onAccept, onCancel, onSwap, onAxis }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const typed = useRef<[boolean, boolean]>([false, false]);
  const inputs = () => [...root.current!.querySelectorAll("input")];
  const focus = (k: number) => {
    const i = inputs()[k];
    i.focus();
    i.select();
  };
  const leave = () => {
    typed.current = [false, false];
    if (root.current!.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
  };
  useImperativeHandle(ref, () => ({
    show(v) {
      const r = root.current!;
      if (!v) {
        if (!r.hidden) leave();
        r.hidden = true;
        return;
      }
      r.hidden = false;
      r.querySelectorAll("label").forEach((l, k) => {
        l.toggleAttribute("data-held", v.held[k]);
        const [name, input] = [l.querySelector("span")!, l.querySelector("input")!];
        if (name.textContent !== v.labels[k]) input.setAttribute("aria-label", (name.textContent = v.labels[k]));
        // yazılan silinmez; kilit başka yoldan çözüldüyse (nokta alındı) kutu imleci gösterir
        if (typed.current[k] && !v.held[k] && document.activeElement !== input) typed.current[k] = false;
        if (!typed.current[k]) input.value = v.values[k];
      });
    },
    focus: (k) => focus(k),
    shown: () => !!root.current && !root.current.hidden,
  }));
  const key = (e: KeyboardEvent<HTMLInputElement>, k: 0 | 1) => {
    const field = e.currentTarget;
    const done = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    if (e.key === "Tab") done(), focus(1 - k);
    else if (e.key === "Enter") {
      done();
      const text = field.value;
      const other = typed.current[k] && !!text.trim() && !plain(text);
      leave();
      onAccept(other ? text : null);
    } else if (e.key === "Escape") done(), leave(), onCancel();
    else if (e.key === " " && plain(field.value) && !/^-?\d+\+\d{3}/.test(field.value)) done(), (typed.current = [false, false]), onSwap(), focus(0);
    else if (!e.ctrlKey && !e.altKey && !e.metaKey && /^[eo]$/i.test(e.key) && (plain(field.value) || !field.value)) done(), onAxis(e.key.toLowerCase() === "e" ? "align" : "move");
  };
  return (
    <div ref={root} className="accu" hidden>
      {([0, 1] as const).map((k) => (
        <label key={k}>
          <span />
          <input autoComplete="off" spellCheck={false} title={t("accuHint")} onKeyDown={(e) => key(e, k)} onChange={(e) => {
            const s = e.target.value;
            typed.current[k] = !!s.trim();
            onHold(k, s.trim() && plain(s) ? s.trim() : null);
          }} />
          <Icon name="lock" size={10} width={2} />
        </label>
      ))}
    </div>
  );
}
