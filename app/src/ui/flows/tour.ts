/** Bulunanları gezdiren akış: hepsi çizimde işaretlidir, sıradaki yakınlaştırılır. Onaylanmadan hiçbir şey değişmez. */
import { formatCount, t } from "../../i18n";
import type { P2 } from "../api";
import type { Sketch } from "../Canvas";
import type { FlowOption, Io } from "../flow";
import type { Site } from "./site";

export interface Stop {
  at: P2;
  /** ne olduğu, komut satırında */
  text: string;
  color: string;
  /** işaretin yanındaki çizgi ya da alan */
  shape?: Sketch["shapes"];
  /** düzeltme yolları: birden çoksa hangisi diye sorulur */
  fixes?: readonly { id: string; label: string; run(): Promise<unknown> }[];
}
interface Options {
  /** sorun yokken yazılan */
  clean: string;
  /** hepsini birden düzeltir; önce ne yapacağını yazıp sorar. Vazgeçilirse yanlış döner. */
  all?(): Promise<boolean>;
  more?: readonly FlowOption[];
  /** `more`'daki seçenek; doğru dönerse komut biter */
  on?(option: string): Promise<boolean>;
}
const MOST = 2000;
/** `load` her değişiklikten sonra yeniden çağrılır. Geri alma (`U`) son düzeltmeyi bırakır. */
export async function tour(io: Io, site: Site, load: () => Promise<Stop[]>, o: Options): Promise<void> {
  let list = await io.wait(load());
  let i = 0;
  let changed = false;
  for (;;) {
    if (!list.length) {
      io.draw(null);
      io.log(o.clean);
      if (!o.more?.length) return;
    }
    i = Math.min(i, Math.max(0, list.length - 1));
    const now = list[i] as Stop | undefined;
    const on = i;
    io.draw(() => ({
      shapes: list.slice(0, MOST).flatMap((s, k) => (k === on ? (s.shape ?? []).map((q) => ({ ...q, width: 3 })) : (s.shape ?? []))),
      marks: list.slice(0, MOST).map((s, k) => ({ at: s.at, color: s.color, hot: k === on, sparse: k !== on, ...(k === on ? { label: String(k + 1) } : {}) })),
    }));
    if (now) site.reveal(now.at);
    const options: FlowOption[] = [
      ...(list.length > 1 ? [{ id: "next", label: t("flNext") }, { id: "previous", label: t("flPrevious") }] : []),
      ...(now?.fixes?.length ? [{ id: "fix", label: t("flFix") }] : []),
      ...(o.all && list.length ? [{ id: "all", label: t("flFixAll") }] : []),
      ...(o.more ?? []),
      { id: "done", label: t("flDone") },
    ];
    const a = await io.choice(now ? t("flStop", formatCount(i + 1), formatCount(list.length), now.text) : t("flNone"), options, i < list.length - 1 ? "next" : "done");
    if (a === "done") return io.draw(null);
    if (a === "next" || a === "previous") i = (i + (a === "next" ? 1 : list.length - 1)) % list.length;
    else if (a === "fix") {
      const fixes = now!.fixes!;
      const id = fixes.length > 1 ? await io.choice(t("flFixHow"), [...fixes, { id: "back", label: t("flBack") }], fixes[0].id) : fixes[0].id;
      const fix = fixes.find((f) => f.id === id);
      if (!fix) continue;
      await fix.run();
      changed = true;
    } else if (a === "all") changed = await o.all!();
    else if (await o.on!(a)) return io.draw(null);
    else changed = true;
    if (changed) list = await io.wait(load());
    changed = false;
  }
}
