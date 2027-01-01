import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { t } from "../i18n";
import { LATER } from "./keymap";
import { named, suggest, type Command } from "./commands";

/** Geçmişteki satır tıklanınca yinelenecek olan. */
export type Again = { command: string } | { input: string };
export interface Line {
  text: string;
  /** result: hesap sonucu, error: yapılamadı */
  kind?: "result" | "error";
  again?: Again;
}
/** Süren komutun istediği: `Sonraki nokta ya da [Yay/Kapat] <5.00>:` */
export interface Prompt { text: string; options: { id: string; letter: string; label: string }[]; /** boş Enter'ın vereceği değer */ value: string }
export const promptText = (p: Prompt) => `${p.text}${p.options.length ? ` ${t("askOr")} [${p.options.map((o) => o.label).join("/")}]` : ""}${p.value ? ` <${p.value}>` : ""}:`;

interface Props {
  log: Line[];
  input: RefObject<HTMLInputElement | null>;
  /** imleçteki ölçü burada yazılır */
  measure: RefObject<HTMLOutputElement | null>;
  prompt: Prompt | null;
  /** anlaşılmayan girdi sayısı: değişince istem yanıp söner */
  fault: number;
  tall: boolean;
  commands: readonly Command[];
  /** komutların kullanım sayısı */
  uses(): Readonly<Record<string, number>>;
  onSubmit(text: string): void;
  onOption(letter: string): void;
  onAgain(a: Again): void;
}
/** Üç satır, piksel; yüksekliğin saklandığı yer. */
const [LOWEST, HEIGHT] = [66, "komutYuksekligi"];
/** Hatırlanan komut sayısı. */
const HISTORY = 50;

/** Üstte geçmişin son satırları, altta istem ve girdi; yüksekliği üst kenarından çekilir, F2 bütün geçmişi açar. Yazdıkça öneriler çıkar; satır boşken ok tuşları önceki komutları getirir. */
export function CommandLine({ log, input, measure, prompt, fault, tall, commands, uses, onSubmit, onOption, onAgain }: Props) {
  const [text, setText] = useState("");
  const [height, setHeight] = useState(() => Number(localStorage.getItem(HEIGHT)) || LOWEST);
  const [active, setActive] = useState(-1);
  /** ok tuşu geçmişi mi gezer */
  const [recalled, setRecalled] = useState(false);
  const past = useRef({ list: [] as string[], at: 0 });
  const box = useRef<HTMLDivElement>(null);
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => void (box.current!.scrollTop = box.current!.scrollHeight), [log, tall, height]);
  useEffect(() => {
    if (fault) form.current?.animate?.([{ color: "var(--bad)" }, { color: "var(--accent)" }], { duration: 250, iterations: 4 });
  }, [fault]);
  const typed = text.trim();
  // koordinat, sayı ve seçenek harfi komut adı değildir
  const open = !recalled && /^[\p{L}\d]/u.test(typed) && /\p{L}/u.test(typed) && !prompt?.options.some((o) => o.letter.toLowerCase() === typed.toLowerCase());
  const { list, sure } = useMemo(() => (open ? suggest(commands, typed, uses()) : { list: [], sure: false }), [open, typed, commands]);
  const put = (s: string) => {
    setText(s);
    setActive(-1);
    setRecalled(false);
  };
  const send = (s: string) => {
    const p = past.current;
    if (s && p.list.at(-1) !== s) p.list = [...p.list, s].slice(-HISTORY);
    p.at = p.list.length;
    put("");
    onSubmit(s);
  };
  const choose = (c: Command) => {
    put("");
    c.run();
  };
  const recall = (d: number) => {
    const p = past.current;
    p.at = Math.max(0, Math.min(p.list.length, p.at + d));
    setText(p.list[p.at] ?? "");
    setRecalled(true);
  };
  /** Çalışan komutun satırı şimdiki dilde yazılır. */
  const title = ({ text, again }: Line) => {
    const c = again && "command" in again && text.startsWith("› ") && commands.find((c) => c.id === again.command);
    return c ? `› ${c.title}` : text;
  };
  const drag = (e: ReactPointerEvent<HTMLDivElement>) => {
    const [y, from] = [e.clientY, e.currentTarget.parentElement!.offsetHeight];
    const knob = e.currentTarget;
    knob.setPointerCapture(e.pointerId);
    const put = (h: number) => {
      const next = Math.round(Math.max(LOWEST, Math.min(innerHeight / 2, h)));
      setHeight(next);
      localStorage.setItem(HEIGHT, String(next));
    };
    knob.onpointermove = (m) => put(from + y - m.clientY);
    knob.onpointerup = () => (knob.onpointermove = null);
  };
  const nudge = (d: number) => setHeight((h) => {
    const next = Math.max(LOWEST, Math.min(innerHeight / 2, h + d));
    localStorage.setItem(HEIGHT, String(next));
    return next;
  });
  return (
    <div className={tall ? "command tall" : "command"} style={tall ? undefined : { height }}>
      <div className="sizer" role="separator" aria-orientation="horizontal" aria-label={t("commandHeight")} aria-valuenow={height} tabIndex={-1} onPointerDown={drag} onKeyDown={(e) => (e.key === "ArrowUp" || e.key === "ArrowDown") && (e.preventDefault(), e.stopPropagation(), nudge(e.key === "ArrowUp" ? 21 : -21))} />
      {list.length > 0 && (
        <div className="menu suggest" role="listbox" id="oneriler" aria-label={t("commandSuggest")}>
          {list.map((c, i) => (
            <button key={c.id} id={`oneri-${i}`} role="option" data-command={c.id} aria-selected={i === active} tabIndex={-1} onPointerDown={(e) => e.preventDefault()} onClick={() => choose(c)}>
              <span className="name">{c.title}</span><small>{c.other}</small>{c.short && <kbd>{c.short.split(" ")[0].toUpperCase()}</kbd>}
            </button>
          ))}
        </div>
      )}
      <div className="log" ref={box} role="log" aria-label={t("commandLog")} title={t("commandLogTitle")}>
        {log.map((l, i) => l.again
          ? <button key={i} className={l.kind} title={t("commandAgain")} onClick={() => onAgain(l.again!)}>{title(l)}</button>
          : <div key={i} className={l.kind}>{l.text}</div>)}
      </div>
      <form ref={form} onSubmit={(e) => {
        e.preventDefault();
        if (active >= 0 && list[active]) return choose(list[active]);
        // yarım yazılmış ad ilk öneriyi çalıştırır; yazım yanlışı yalnız önerilir
        if (sure && !prompt && !LATER[typed.toLowerCase()] && list[0] && !named(commands, typed)) return choose(list[0]);
        send(typed);
      }}>
        {!prompt && <b aria-hidden="true">{t("commandLabel")}</b>}
        {prompt && (
          <span className="ask" role="status" aria-label={t("commandPrompt")}>
            {prompt.text}
            {prompt.options.length > 0 && <> {t("askOr")} [{prompt.options.map((o, i) => <span key={o.id}>{i > 0 && "/"}<button type="button" data-command={`option:${o.id}`} title={o.letter} onPointerDown={(e) => e.preventDefault()} onClick={() => onOption(o.letter)}>{o.label}</button></span>)}]</>}
            {prompt.value && ` <${prompt.value}>`}:
          </span>
        )}
        <input ref={input} aria-label={t("command")} title={t("editInputTitle")} placeholder={prompt ? "" : t("commandHint")} value={text} spellCheck={false} autoComplete="off" role="combobox" aria-expanded={list.length > 0} aria-controls="oneriler" aria-activedescendant={active >= 0 ? `oneri-${active}` : undefined}
          onChange={(e) => put(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") put("");
            else if (e.key === " " && (!typed || !!named(commands, typed)?.short?.split(" ").includes(typed.toLowerCase()))) {
              // boşluk, boş satırda ve kısa addan sonra Enter'dır
              e.preventDefault();
              send(typed);
            } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
              e.preventDefault();
              const d = e.key === "ArrowUp" ? -1 : 1;
              if (list.length) setActive((active + d + list.length + (d < 0 && active < 0 ? 1 : 0)) % list.length);
              else recall(d);
            } else if (e.key === "Home" && text) e.stopPropagation();
          }} />
        <output ref={measure} aria-label={t("editMeasured")} />
      </form>
    </div>
  );
}
