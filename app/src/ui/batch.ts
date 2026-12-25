/** Arka plandaki toplu çıktının gözlenmesi. */
import { useCallback, useEffect, useRef, useState } from "react";
import { formatCount, t } from "../i18n";
import { errorText, fileName, sheetsJob, type BatchState, type Message } from "./api";

const EVERY = 300;

/** `onDone`: biten işin iletisi ve basılamayan paftalar. */
export function useBatch(onDone: (m: Message, failed: string[]) => void) {
  const [state, setState] = useState<BatchState | null>(null);
  const done = useRef(onDone);
  done.current = onDone;
  const running = !!state?.running;
  useEffect(() => {
    if (!running) return;
    let live = true;
    const look = async () => {
      const s = await sheetsJob<BatchState>({ do: "status" }).catch(() => null);
      if (!live || !s) return live && void setTimeout(look, EVERY);
      setState(s);
      if (s.running) return void setTimeout(look, EVERY);
      const failed = s.errors.map((e) => `${e.name}: ${errorText(e)}`);
      const title = s.cancelled ? t("batchCancelled") : s.errors.length ? t("batchPartly", formatCount(s.errors.length)) : t("saved", s.files.length === 1 ? fileName(s.files[0]) : t("batchFiles", formatCount(s.files.length)));
      done.current({ kind: s.errors.length ? "error" : "done", title, text: failed.length ? failed.slice(0, 5).join(" · ") : t("batchDone", formatCount(s.done), formatCount(s.total)) }, failed);
    };
    void look();
    return () => void (live = false);
  }, [running]);
  const watch = useCallback((total: number) => setState({ running: true, total, done: 0, now: "", files: [], errors: [], cancelled: false }), []);
  const stop = useCallback(() => void sheetsJob({ do: "cancel" }), []);
  return { state, watch, stop };
}
