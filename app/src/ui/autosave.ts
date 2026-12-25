import { useEffect, useRef } from "react";
import { recoveryClear, recoveryWrite, type WorkState } from "./api";

/** Değişiklikten sonra kopyanın en geç yazılacağı süre, ms. */
const DELAY = 3000;

export interface Snapshot {
  /** açık proje dosyası; yoksa boş */
  project: string;
  work: WorkState;
}

/**
 * Kaydedilmemiş çalışmanın kurtarma kopyası (`pegax_project::recovery`). `content`: yazılacak durumun özeti; geçersiz bir alan varken
 * null (son geçerli kopya kalır). `dirty` düşünce kopya silinir. İstekler sırayla gider: geciken yazma, silmenin ardına kalamaz.
 */
export function useAutosave(dirty: boolean, content: string | null, snapshot: () => Snapshot, onError: (e: unknown) => void) {
  const latest = useRef({ dirty, content, snapshot, onError });
  latest.current = { dirty, content, snapshot, onError };
  const s = useRef({ timer: 0, held: false, adopted: false, failed: false, written: null as string | null, tab: 1, chain: Promise.resolve() });

  const api = useRef({
    /** Çizim değişirken yazılmaz: arayüzdeki çalışma ile çekirdekteki çizim ayrı olabilir. */
    hold() {
      s.current.held = true;
      clearTimeout(s.current.timer);
      s.current.timer = 0;
    },
    release() {
      s.current.held = false;
      api.current.schedule();
    },
    /** Kurtarılan çalışma açıldı: diskteki kopya onundur, ilk değişikliğe kadar yeniden yazılmaz. */
    adopt() {
      s.current.adopted = true;
    },
    schedule() {
      const c = s.current;
      const { dirty, content } = latest.current;
      if (c.held || c.timer || !dirty || content === null || content === c.written) return;
      c.timer = window.setTimeout(api.current.write, DELAY);
    },
    write() {
      const c = s.current;
      c.timer = 0;
      const { dirty, content, snapshot } = latest.current;
      if (!dirty || content === null || content === c.written) return;
      c.written = content;
      const { project, work } = snapshot();
      const { tab } = c;
      c.chain = c.chain
        .then(() => recoveryWrite(tab, project || null, work))
        .then(
          () => void (c.failed = false),
          (e) => {
            // sonraki değişiklikte yeniden denenir; aynı hata her seferinde söylenmez
            if (c.written === content) c.written = "";
            if (!c.failed) latest.current.onError(e);
            c.failed = true;
          },
        );
    },
    /** Sekmeden çıkmadan: bekleyen değişiklik hemen yazılır. Kopyanın içeriği, dönüşte `enter`'e verilir. */
    async leave() {
      api.current.hold();
      api.current.write();
      await s.current.chain;
      return s.current.written;
    },
    /** Sekmeye geçildi; `written`: diskteki kopyanın içeriği. */
    enter(tab: number, written: string | null) {
      Object.assign(s.current, { tab, written, adopted: false, failed: false });
    },
    /** Kopyayı siler; bitince döner. */
    clear() {
      const c = s.current;
      clearTimeout(c.timer);
      c.timer = 0;
      if (c.written !== null) {
        c.written = null;
        // silinemeyen kopya sonraki açılışta önerilir; iş kaybı yok
        const { tab } = c;
        c.chain = c.chain.then(() => recoveryClear(tab)).catch(() => {});
      }
      return c.chain;
    },
  });

  useEffect(() => {
    const c = s.current;
    if (c.adopted) {
      c.adopted = false;
      c.written = content ?? "";
    } else if (!dirty) void api.current.clear();
    else api.current.schedule();
  }, [dirty, content]);
  return api.current;
}
