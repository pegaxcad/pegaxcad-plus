import { useEffect, useRef, useState, type Ref } from "react";
import { t } from "../i18n";

export interface Line {
  text: string;
  /** result: hesap sonucu, error: yapılamadı */
  kind?: "result" | "error";
}
interface Props {
  log: Line[];
  input: Ref<HTMLInputElement>;
  /** imleçteki ölçü burada yazılır */
  measure: Ref<HTMLOutputElement>;
  onSubmit(text: string): void;
}
/** Hatırlanan komut sayısı. */
const HISTORY = 50;

/** Komut geçmişi ve satırı. F2: uzun geçmiş; ok tuşları önceki komutları getirir. */
export function CommandLine({ log, input, measure, onSubmit }: Props) {
  const [text, setText] = useState("");
  const [tall, setTall] = useState(false);
  const past = useRef({ list: [] as string[], at: 0 });
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "F2") return;
      e.preventDefault();
      setTall((v) => !v);
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
  useEffect(() => void (box.current!.scrollTop = box.current!.scrollHeight), [log, tall]);
  const recall = (d: number) => {
    const p = past.current;
    p.at = Math.max(0, Math.min(p.list.length, p.at + d));
    setText(p.list[p.at] ?? "");
  };
  return (
    <div className={tall ? "command tall" : "command"}>
      <div className="log" ref={box} role="log" aria-label={t("commandLog")} title={t("commandLogTitle")}>
        {log.map((l, i) => <div key={i} className={l.kind}>{l.text}</div>)}
      </div>
      <form onSubmit={(e) => {
        e.preventDefault();
        const p = past.current;
        if (text.trim() && p.list.at(-1) !== text) p.list = [...p.list, text].slice(-HISTORY);
        p.at = p.list.length;
        setText("");
        onSubmit(text.trim());
      }}>
        ›
        <input ref={input} aria-label={t("command")} title={t("editInputTitle")} placeholder={t("commandHint")} value={text} spellCheck={false} autoComplete="off"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") setText("");
            else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
              e.preventDefault();
              recall(e.key === "ArrowUp" ? -1 : 1);
            } else if (e.key === "Home") e.stopPropagation();
          }} />
        <output ref={measure} aria-label={t("editMeasured")} />
      </form>
    </div>
  );
}
