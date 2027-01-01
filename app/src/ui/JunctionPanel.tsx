import type { Layer } from "../drawing/wire";
import { t, type MessageKey } from "../i18n";
import type { JunctionSettings } from "./api";
import { Check, Choice, Num } from "./form";

/** `pegax_project::JunctionSettings::default` */
export const JUNCTION_DEFAULTS: JunctionSettings = {
  layer: "", half: 3.5, radius: 10, reach: 30, outer: 18, ring: 7, apron: 0, entry: 20, exit: 25, splitter: [3, 12], leftHand: false, speed: 50, gap: 7.5, junctions: [],
};
interface Props { layers: readonly Layer[]; settings: JunctionSettings | undefined; onChange(s: JunctionSettings): void }

/** Kavşak ağının ortak ölçüleri; tek kavşağın değerleri Özellikler'dedir. */
export function JunctionPanel({ layers, settings: given, onChange }: Props) {
  const s = { ...JUNCTION_DEFAULTS, ...given };
  const set = (c: Partial<JunctionSettings>) => onChange({ ...s, ...c });
  const number = (label: MessageKey, value: number, min: number, max: number, change: (v: number) => void, title?: MessageKey, list?: readonly number[]) => (
    <Num label={t(label)} title={title && t(title)} value={value} min={min} max={max} list={list} onChange={(v) => v !== null && change(v)} />
  );
  const names = layers.map((l) => l.name);
  return (
    <section className="jobform survey" aria-label={t("junction")}>
      <Choice label={t("junAxes")} value={s.layer} options={[["", t("cadChoose")], ...[...new Set(s.layer ? [...names, s.layer] : names)].map((n) => [n, n] as const)]} onChange={(layer) => set({ layer })} />
      {!s.layer && <p className="hint">{t("junHint")}</p>}
      <div className="pair">
        {number("junHalf", s.half, 0.1, 100, (half) => set({ half }), "junHalfTitle", [2.5, 3, 3.5, 5, 7])}
        {number("junRadius", s.radius, 0, 1000, (radius) => set({ radius }), undefined, [6, 8, 10, 12, 15])}
        {number("junReach", s.reach, 0, 1000, (reach) => set({ reach }), "junReachTitle")}
      </div>
      <details>
        <summary>{t("junRound")}</summary>
        <div className="pair">
          {number("junOuter", s.outer, 1, 500, (outer) => set({ outer }), "junOuterTitle")}
          {number("junRing", s.ring, 1, 100, (ring) => set({ ring }))}
          {number("junApron", s.apron, 0, 50, (apron) => set({ apron }), "junApronTitle")}
          {number("junEntry", s.entry, 0.5, 1000, (entry) => set({ entry }))}
          {number("junExit", s.exit, 0.5, 1000, (exit) => set({ exit }))}
          {number("junSplitWidth", s.splitter[0], 0, 50, (v) => set({ splitter: [v, s.splitter[1]] }))}
          {number("junSplitLength", s.splitter[1], 0, 200, (v) => set({ splitter: [s.splitter[0], v] }))}
        </div>
        <Check label={t("junLeftHand")} value={s.leftHand} onChange={(leftHand) => set({ leftHand })} />
      </details>
      <details>
        <summary>{t("junSight")}</summary>
        <div className="pair">
          {number("junSpeed", s.speed, 0, 200, (speed) => set({ speed }))}
          {number("junGap", s.gap, 0, 60, (v) => set({ gap: v }), "junGapTitle", [6.5, 7.5, 9.5, 11.5])}
        </div>
      </details>
    </section>
  );
}
