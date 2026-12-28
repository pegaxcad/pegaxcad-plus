/** Nesne göstererek katman işleri: dondur, kilitle, eşle. */
import { formatCount, t } from "../../i18n";
import { chose } from "../flow";
import { Rounds, type SiteFlow } from "./site";

/** Tıklanan nesnenin katmanına bitirilene kadar uygulanır. */
const onPicked = (what: "frozen" | "locked", said: (name: string) => string): SiteFlow => async (io, site) => {
  const done = new Rounds<string>();
  for (;;) {
    const a = await io.object(t(what === "frozen" ? "flFreezePick" : "flLockPick"), { fresh: done.some, options: done.some ? [{ id: "undo", label: t("option_undo") }] : [] });
    if (!a) return;
    if (chose(a)) {
      await site.edit({ cmd: "layer", name: done.pop()!, [what]: false });
      continue;
    }
    await site.edit({ cmd: "layer", name: a.layer, [what]: true });
    done.push(a.layer);
    io.log(said(a.layer));
  }
};
export const LAYER_FLOWS: Record<string, SiteFlow> = {
  layerFreezePick: onPicked("frozen", (n) => t("flFrozen", n)),
  layerLockPick: onPicked("locked", (n) => t("flLocked", n)),
  layerMatch: async (io, site) => {
    const { ids } = await io.objects(t("flPickAny"));
    if (!ids.length) throw t("flNothing");
    const a = await io.object(t("flMatchTo"), { fresh: true, options: [{ id: "current", label: t("flCurrentLayer", site.layer()) }] });
    if (!a) throw t("flNothing");
    const layer = chose(a) ? site.layer() : a.layer;
    await site.edit({ cmd: "props", ids, layer });
    io.log(t("flMatched", formatCount(ids.length), layer));
  },
};
