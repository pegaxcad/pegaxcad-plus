/**
 * Yazılan istasyon ile kesintisiz istasyon (başlangıç + yol boyu) arasında çeviri. Ayarlar, rapor ve çizimler kesintisizdir;
 * kullanıcı yalnız yazılanı görür. Çekirdekteki karşılığı `pegax_calc::station`.
 */
import { formatExact, parseNumber } from "../i18n";

export interface Equation { at: number; ahead: number }
/** `from`'dan sonraki bölüm; yazılan = kesintisiz + `shift` */
export interface Region { from: number; to: number; shift: number }

const SAME = 1e-6;
/** Toplamanın son basamakları görünmesin. */
const round = (v: number) => Math.round(v * 1e6) / 1e6;

export class Stations {
  readonly regions: Region[];
  /** `length` bilinmiyorsa sonsuz; uçlardaki ve dışarıdaki eşitlik hiçbir yeri değiştirmez */
  constructor(readonly start: number, length: number, equations: Equation[]) {
    const end = start + length;
    const inside = equations.filter((e) => Number.isFinite(e.ahead) && e.at > start + SAME && e.at < end - SAME).sort((a, b) => a.at - b.at);
    const list = inside.filter((e, i) => !(inside[i + 1]?.at - e.at < SAME));
    this.regions = [{ from: start, to: end, shift: 0 }];
    for (const e of list) {
      this.regions[this.regions.length - 1].to = e.at;
      this.regions.push({ from: e.at, to: end, shift: e.ahead - e.at });
    }
  }
  private indexAt(at: number): number {
    const i = this.regions.findLastIndex((r) => at >= r.from - SAME);
    return Math.max(0, i);
  }
  /** Yazılan istasyon; eşitliğin kendisinde ileri istasyon. */
  shown = (at: number) => round(at + this.regions[this.indexAt(at)].shift);
  /** Eşitliğin yerindeyse geri istasyon, değilse null. */
  back(at: number): number | null {
    const i = this.indexAt(at);
    return i > 0 && Math.abs(this.regions[i].from - at) < 0.005 ? round(this.regions[i].from + this.regions[i - 1].shift) : null;
  }
  /** Yazılan istasyonun kesintisiz yerleri, bölüm numarasıyla (1'den). */
  private places(v: number): { at: number; region: number }[] {
    const out: { at: number; region: number }[] = [];
    this.regions.forEach((r, i) => {
      const at = round(v - r.shift);
      if (at >= r.from - SAME && at <= r.to + SAME) out.push({ at, region: i + 1 });
    });
    return out;
  }
  /** Giriş alanındaki yazı: yolda iki kez geçen istasyona bölümü eklenir, "12400/2". Çevrilemeyen yazı olduğu gibi kalır. */
  text(form: string): string {
    if (form.startsWith("!")) return form.slice(1);
    const at = parseNumber(form);
    if (at === null || !Number.isFinite(at)) return form;
    const v = this.shown(at);
    return formatExact(v) + (this.places(v).length > 1 ? `/${this.indexAt(at) + 1}` : "");
  }
  /** `text`'in tersi. Yolda olmayan (eşitlikte atlanan) istasyon geçersizdir: "!" ile başlar, sayı sayılmaz. */
  parse(text: string): string {
    if (this.regions.length < 2) return text;
    const [number, region, more] = text.split("/");
    const v = parseNumber(number);
    if (more !== undefined || (region !== undefined && !/^\s*\d+\s*$/.test(region))) return `!${text}`;
    if (v === null || !Number.isFinite(v)) return region === undefined ? text : `!${text}`;
    const found = this.places(v);
    const at = region === undefined ? found[0]?.at : found.find((p) => p.region === Number(region))?.at;
    if (at !== undefined) return formatExact(at);
    // başlangıçtan önceki ve sondan sonraki yerler eşitlikten etkilenmez
    const last = this.regions[this.regions.length - 1];
    if (region === undefined && v < this.start) return formatExact(v);
    if (region === undefined && v - last.shift > last.to) return formatExact(round(v - last.shift));
    return `!${text}`;
  }
}
