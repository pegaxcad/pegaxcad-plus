import { useEffect, useImperativeHandle, useRef, useState, type Ref, type RefObject } from "react";
import { denominator, fit, pan, projector, reach, same, scaleOf, toWorld, VIEW, zoomTo, type View } from "../drawing/view";
import type { Box, Drawing } from "../drawing/wire";
import { t } from "../i18n";
import { drawDecor, drawGrid } from "../render/decor";
import { Strokes, trace } from "../render/curves";
import { brighten, needsDetail, NOTHING, rgb, SCENE, type Hidden, type Layered, type Paint, type Show } from "../render/plan";
import { area, createRenderer, resize, type Renderer } from "../render/renderer";
import { TagPainter, type Tag } from "../render/tags";
import { TextPainter } from "../render/texts";
import { drawUnderlays, type References } from "../render/underlay";
import { MapPainter, type Convert, type TileSource } from "../render/tiles";
import { drawGlyph, type GlyphKind } from "./glyphs";
import { settings, useSettings, pxmm } from "./settings";
import { monoFont, rgbOf, theme, uiFont } from "./theme";

/** Araçların geçici çizimi (dünya koordinatı): seçilecek eleman, kesit hattı. */
export interface Sketch {
  shapes: { points: readonly (readonly [number, number])[]; color: string; closed?: boolean; width?: number; dashed?: boolean; /** izleme çizgisi */ dotted?: boolean; /** ARGB değil CSS */ fill?: string }[];
  /** `square`: tutamak, `hot`: imlecin altındaki tutamak; `glyph`: yakalama türünün işareti; `cross`: edinilmiş nokta */
  marks: { at: readonly [number, number]; color: string; square?: boolean; hot?: boolean; glyph?: GlyphKind; cross?: boolean; label?: string; /** işaretsiz, ortalanmış yazı */ plain?: boolean; /** yer doluysa yazının bittiği öteki yer */ other?: readonly [number, number]; /** yazının ekrandaki yeri: x ekseninden dönüklük (rad) ve aşağı kayma (piksel) */ turn?: number; down?: number; /** soldan başlar */ start?: boolean; mono?: boolean; /** önce gelen böyle bir yazının üstüne düşecekse yazılmaz */ sparse?: boolean }[];
}

/** Aracın istediği: nokta, nesne ya da ikisi de. */
export type Want = "any" | "point" | "object";

export interface CanvasHandle {
  zoomAll(): void;
  /** Kutu, ekranın `fill` payını doldurur. */
  zoomBox(b: Box, fill?: number): void;
  /** İki köşesi tıklanacak pencereyle yakınlaştırma; ikinci kez çağrılınca bırakılır. */
  zoomWindow(): void;
  /** Sol sürükleme çizimi kaydırır; Esc, sağ tık ya da yeniden çağırmak bitirir. */
  pan(): void;
  still(): boolean;
  zooming(): boolean;
  /** Ekranı 1/`n` ölçeğine getirir; ortası yerinde kalır. */
  zoomScale(n: number): void;
  /** Önceki (−1) ya da sonraki (1) görünüm. */
  step(by: -1 | 1): void;
  /** Görünümü verilen doğrultuya döndürür, radyan. */
  turn(angle: number): void;
  show(v: Pick<View, "x" | "y" | "scale" | "turn">): void;
  /** `layer`: 0 arazi, 1 çizim araçları, 2 öteki paneller. */
  sketch(s: Sketch, layer?: 0 | 1 | 2 | 3 | 4): void;
  /** Seçilen nesnelerin çizimi. */
  picked(d: Drawing | null): void;
  /** Üzerine gelinen nesnenin çizimi. */
  hover(d: Drawing | null): void;
  /** `danger`: tıklanan silinir */
  want(w: Want, danger?: boolean): void;
  /** İmlecin altındaki yüzey kotu; yoksa boş. */
  level(text: string): void;
  /** İmlecin yanındaki yazı; `locked`: kilit simgesiyle. */
  badge(text: string, locked?: boolean): void;
  /** İmlecin yanındaki kutuların yeri. */
  boxes(): HTMLElement;
  /** Bir CSS pikselinin dünyadaki boyu, m; imlecin bulunduğu pencerede. */
  pixel(): number;
  /** Nokta görünmüyorsa görünümü ona taşır; `center` ise görünse de ortalar. */
  reveal(p: readonly [number, number], center?: boolean): void;
  view(): View;
  /** Görünen yerin sınır kutusu. */
  seen(): [number, number, number, number];
  views(): View[];
  /** Noktaların hepsi görünecek kadar uzaklaşır ya da yaklaşır. */
  frame(points: readonly (readonly [number, number])[]): void;
}

/** Bu kadar pikselden az oynayan basış tıklamadır, kaydırma değil. */
const CLICK_SLOP = 4;
/** Tutulan görünüm sayısı. */
const HISTORY = 20;
/** Yakınlaştırma geçişi, ms. */
const GLIDE = 120;
/** Bu kadar süre ara verilmeden süren kaydırma ve yakınlaştırma, geçmişte tek görünümdür; ms. */
const SAME_MOVE = 500;
/** Bundan kısa sağ tık, ayarı açıksa Enter'dır; ms. */
const QUICK_RIGHT = 200;
/** İmleç kolu, piksel. */
const ARM = 40;
/** Kementin iki noktası arasındaki en az yol, piksel. */
const LASSO_STEP = 3;
/** Kement sayılan en az genişlik: sürüklemenin yolu bundan düzse dikdörtgen penceredir. */
const [LASSO_WIDTH, LASSO_PART] = [12, 0.08];
/** Çift tıklamanın iki tıkı arası, ms. */
const DOUBLE = 400;
export const PANES = 4;

/** Basılı değiştirici tuşlar. */
export interface Keys { shift: boolean; ctrl: boolean }
const keysOf = (e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }): Keys => ({ shift: e.shiftKey, ctrl: e.ctrlKey || e.metaKey });
/** Yol, kementin kendisi ya da (düzse) dikdörtgenin iki köşesi. */
function lasso(path: readonly (readonly [number, number])[], scale: number): [number, number][] {
  const [a, b] = [path[0], path.at(-1)!];
  const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
  const wide = Math.max(...path.map((p) => (l ? Math.abs((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])) / l : 0)), 0);
  const long = Math.max(...path.map((p) => Math.hypot(p[0] - a[0], p[1] - a[1])));
  return (path.length > 2 && wide * scale > LASSO_WIDTH && wide > LASSO_PART * long) || long > 2 * l ? path.map((p) => [p[0], p[1]]) : [[a[0], a[1]], [b[0], b[1]]];
}

/** Pencerenin gösterdikleri. */
export interface PaneState { visible: readonly boolean[]; show: Show; /** yalıtmada soluklaşan katmanlar */ faded?: readonly boolean[]; /** yalıtmadan önce açık olanlar */ before?: readonly boolean[] }

interface Props {
  drawing: Drawing | null;
  /** `opened` değişince gösterilecek yerler; yoksa bütün çizim */
  start: View[] | null;
  /** hata sonrası yeniden kurulunca kaldığı yer */
  kept: RefObject<View[] | null>;
  /** değişince bütün çizim gösterilir; `drawing` yalnız yenilenince görünüm oynamaz */
  opened: number;
  /** düzenlemede eklenenler ve çizimin gizlenen parçaları */
  additions: Drawing | null;
  hidden: Hidden;
  /** sol sürükleme kaydırmaz, pencere çizer */
  selecting: boolean;
  /** çizimin üstündeki hesap sonucu; değişmesi görünümü oynatmaz */
  overlay: Drawing | null;
  /** bindirmenin görünen katmanları; yoksa hepsi */
  overlayLayers?: readonly boolean[] | null;
  /** yan yana pencereler, 1–4 */
  panes: readonly PaneState[];
  active: number;
  onActive(i: number): void;
  locked: readonly boolean[];
  /** ızgara çizgileri */
  grid: boolean;
  /** grid kuzeyinin coğrafi kuzeyden farkı, radyan */
  northTurn: number;
  map: TileSource | null;
  references: References;
  convert: Convert;
  /** çok yakın bakışta kutunun kesin çizimi */
  detail(b: Box): Promise<Drawing | null>;
  ref: Ref<CanvasHandle>;
  /** İmlecin dünya koordinatı. React'i her fare olayında çizdirmemek için doğrudan çağrılır. */
  onCursor(p: { x: number; y: number } | null): void;
  /** Geçerli pencerenin görünümü değişti. */
  onView(v: View): void;
  /** ekran etiketleri; etkin pencerededir */
  tags: readonly Tag[];
  onRenderer(kind: string): void;
  /** Sol tık (sürüklemeden); `turn`: görünümün dönüklüğü. */
  onClick(p: { x: number; y: number }, keys: Keys, turn: number): void;
  onDouble(p: { x: number; y: number }): void;
  /** Sürüklenen seçim: iki nokta dikdörtgenin köşeleri, çoğu kementtir. */
  onWindow(path: [number, number][], done: boolean, keys: Keys, turn: number): void;
  /** Sağ tık bırakıldı; `quick`: kısa basış. Yer, pencere pikseli. */
  onMenu(p: { x: number; y: number }, shift: boolean, quick: boolean): void;
  /** hesap sonucu güncel değil: soluk çizilir */
  outdated: boolean;
}

/** Pencerelerin yeri: iki yan yana, üçte solda büyük, dörtte ikişerli. */
function split(n: number, width: number, height: number) {
  const [x, y] = [Math.round(width / 2), Math.round(height / 2)];
  const at = (left: number, top: number, right: number, bottom: number) => ({ left, top, width: Math.max(1, right - left), height: Math.max(1, bottom - top) });
  if (n <= 1) return [at(0, 0, width, height)];
  if (n === 2) return [at(0, 0, x, height), at(x, 0, width, height)];
  if (n === 3) return [at(0, 0, x, height), at(x, 0, width, y), at(x, y, width, height)];
  return [at(0, 0, x, y), at(x, 0, width, y), at(0, y, x, height), at(x, y, width, height)];
}

interface Glide { from: View; to: View; /** yerinde kalan piksel */ at: readonly [number, number] | null; start: number }

export function Canvas(props: Props) {
  const { drawing, start, opened, additions, hidden, overlay, panes, active, locked, grid, northTurn, map, references, ref, onRenderer } = props;
  const host = useRef<HTMLDivElement>(null);
  const textCanvas = useRef<HTMLCanvasElement>(null);
  const overlayTexts = useRef<HTMLCanvasElement>(null);
  const sketchCanvas = useRef<HTMLCanvasElement>(null);
  const decor = useRef<HTMLCanvasElement>(null);
  const tagCanvas = useRef<HTMLCanvasElement>(null);
  const level = useRef<HTMLSpanElement>(null);
  const cursor = useRef<SVGSVGElement>(null);
  const badge = useRef<HTMLSpanElement>(null);
  /** sağ tuşa basıldığı an */
  const right = useRef(-Infinity);
  const boxes = useRef<HTMLDivElement>(null);
  /** `path`: sürüklenen yol, dünyada */
  const press = useRef<{ x: number; y: number; moved: boolean; pane: number; path: [number, number][] } | null>(null);
  const lastClick = useRef({ at: -Infinity, x: 0, y: 0 });
  const [failed, setFailed] = useState(false);
  const chosen = useSettings();
  // çizim durumu React dışında: kaydırma/yakınlaştırma yeniden render etmez
  const s = useRef({
    props,
    size: { width: 1, height: 1 },
    views: Array.from({ length: PANES }, () => VIEW),
    glides: [] as (Glide | null)[],
    back: Array.from({ length: PANES }, () => [] as View[]),
    ahead: Array.from({ length: PANES }, () => [] as View[]),
    /** geçmişe son yazılan hareketin zamanı */
    moved: Array.from({ length: PANES }, () => -Infinity),
    over: 0,
    frame: 0, stale: false,
    renderer: null as Renderer | null, texts: null as TextPainter | null, overlayTexts: null as TextPainter | null,
    tiles: null as MapPainter | null,
    grounds: [] as HTMLCanvasElement[],
    picked: null as Drawing | null, hover: null as Drawing | null,
    /** pencerenin yakın bakış parçası: kutusu, geldi mi */
    detail: Array.from({ length: PANES }, () => ({ box: null as Box | null, ready: false, asked: 0 })),
    /** pencereyle yakınlaştırmanın köşeleri, piksel */
    zoom: null as { a: readonly [number, number] | null; b: readonly [number, number]; pane: number } | null,
    /** sol sürükleme çizimi kaydırır (Kaydır komutu) */
    pan: false,
    want: "any" as Want,
    danger: false,
    tagger: null as TagPainter | null,
    /** görünümün son oynadığı an: durunca etiketler yeniden yazılır */
    settle: 0,
    sketches: [{ shapes: [], marks: [] }, { shapes: [], marks: [] }, { shapes: [], marks: [] }, { shapes: [], marks: [] }, { shapes: [], marks: [] }] as [Sketch, Sketch, Sketch, Sketch, Sketch],
  });
  const c = s.current;
  c.props = props;

  const count = () => Math.min(PANES, Math.max(1, c.props.panes.length));
  const act = () => Math.min(c.props.active, count() - 1);
  const target = (i: number) => c.glides[i]?.to ?? c.views[i];

  const paint = (): Paint => {
    const { panes, locked } = c.props;
    return {
      ...c.size, locked, references: c.props.references.visible, outdated: c.props.outdated, overlay: c.props.overlayLayers, fade: settings().fade / 100, pxmm: pxmm(), thick: settings().thick ? settings().thickPx - 1 : 1, ground: rgbOf("canvas"),
      panes: panes.slice(0, PANES).map((p, i) => ({ view: c.views[i], visible: p.visible, show: p.show, faded: p.faded, images: [], detail: c.detail[i].ready && !!c.detail[i].box && inside(c.views[i], c.detail[i].box!) && needsDetail(c.props.drawing, c.views[i]) })),
    };
  };
  /** Izgara ve harita: çizgilerin altındaki resim. */
  const ground = (i: number, v: View): Layered[] => {
    const { grid } = c.props;
    const { pictures } = c.props.references;
    if (!c.tiles && !grid && !pictures.length) return [];
    const canvas = (c.grounds[i] ??= document.createElement("canvas"));
    const [, , w, h] = area(v);
    [canvas.width, canvas.height] = [w, h];
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
    const own = { ...v, left: 0, top: 0 };
    c.tiles?.draw(ctx, own, i);
    drawUnderlays(ctx, own, pictures);
    if (grid) drawGrid(ctx, own);
    return [{ level: -Infinity, canvas }];
  };

  /** Döndürülmüş görünümde imlecin kolları çizimin eksenlerine uyar. */
  const turned = () => {
    const turn = settings().cursorTurn ? c.views[act()].turn : 0;
    cursor.current!.querySelector("path")!.style.transform = turn ? `rotate(${turn}rad)` : "";
  };
  const tick = (now: number) => {
    c.frame = 0;
    let running = false;
    for (let i = 0; i < count(); i++) {
      const g = c.glides[i];
      if (!g) continue;
      const k = Math.min(1, (now - g.start) / GLIDE);
      const e = 1 - (1 - k) ** 3;
      const place = { left: c.views[i].left, top: c.views[i].top, width: c.views[i].width, height: c.views[i].height };
      if (k >= 1) {
        c.views[i] = { ...g.to, ...place };
        c.glides[i] = null;
      } else {
        const scale = g.from.scale * (g.to.scale / g.from.scale) ** e;
        c.views[i] = g.at ? { ...zoomTo(g.from, ...g.at, scale), ...place } : { ...g.from, x: g.from.x + (g.to.x - g.from.x) * e, y: g.from.y + (g.to.y - g.from.y) * e, scale, turn: g.to.turn, ...place };
        running = true;
      }
      c.stale = true;
    }
    if (c.stale) {
      c.stale = false;
      turned();
      const p = paint();
      const drawn = !!c.props.drawing;
      p.panes.forEach((q, i) => (q.images = [...ground(i, q.view), ...(c.texts?.under(p, i) ?? [])]));
      c.renderer?.draw(p);
      if (drawn) drawDecor(decor.current!, p, { letter: t("northLetter"), turn: c.props.northTurn });
      c.texts?.draw({ ...p, outdated: false });
      c.overlayTexts?.draw({ ...p, locked: [], references: [], panes: p.panes.map((q) => ({ ...q, visible: c.props.overlayLayers ?? [], faded: undefined })) });
      c.props.onView(c.views[act()]);
      if (c.tagger && drawn) {
        c.tagger.draw(c.size, c.views[act()], c.props.tags, settings().tagSize, true);
        clearTimeout(c.settle);
        if (c.props.tags.length) c.settle = window.setTimeout(() => c.tagger?.draw(c.size, c.views[act()], c.props.tags, settings().tagSize, false), 80);
      }
      if (!running) p.panes.forEach((_, i) => void fetchDetail(i));
    }
    drawSketch(sketchCanvas.current!, c.size, c.views.slice(0, count()), c.sketches, c.hover, c.zoom);
    if (running) c.frame ||= requestAnimationFrame(tick);
  };
  const resketch = () => void (c.frame ||= requestAnimationFrame(tick));
  const redraw = () => {
    c.stale = true;
    resketch();
  };

  const inside = (v: View, b: Box) => {
    const [hw, hh] = reach(v);
    return v.x - hw >= b.x0 && v.x + hw <= b.x1 && v.y - hh >= b.y0 && v.y + hh <= b.y1;
  };
  /** Yuvarlama görünecek kadar yakınsa pencerenin kesin parçasını getirir. */
  const fetchDetail = async (i: number) => {
    const [d, v] = [c.detail[i], c.views[i]];
    if (!needsDetail(c.props.drawing, v)) return;
    const [hw, hh] = reach(v);
    // uzaklaşınca eski kutu dar, yaklaşınca başlangıcı uzak kalır
    if (d.box && inside(v, d.box) && d.box.x1 - d.box.x0 < 40 * hw) return;
    d.box = { x0: v.x - 2 * hw, y0: v.y - 2 * hh, x1: v.x + 2 * hw, y1: v.y + 2 * hh };
    d.ready = false;
    const mine = ++d.asked;
    const got = await c.props.detail(d.box).catch(() => null);
    if (mine !== d.asked) return;
    c.renderer?.load(SCENE.detail + i, got);
    d.ready = !!got;
    if (got) redraw();
  };
  const dropDetail = () => {
    for (const d of c.detail) [d.box, d.ready, d.asked] = [null, false, d.asked + 1];
  };

  /** Görünümü değiştirir; bulunulan görünüm geçmişe girer. `at`: yerinde kalan piksel. */
  const go = (i: number, to: View, { glide = true, at = null as readonly [number, number] | null, keep = true } = {}) => {
    const now = performance.now();
    if (keep && !same(target(i), to)) {
      if (now - c.moved[i] > SAME_MOVE) {
        c.back[i].push(target(i));
        if (c.back[i].length > HISTORY) c.back[i].shift();
        c.ahead[i] = [];
      }
      c.moved[i] = now;
    }
    if (glide && settings().animate) c.glides[i] = { from: c.views[i], to, at, start: now };
    else {
      c.glides[i] = null;
      c.views[i] = to;
    }
    redraw();
  };
  /** Sonraki hareket geçmişte ayrı bir görünümdür. */
  const jump = (i: number, to: View) => {
    c.moved[i] = -Infinity;
    go(i, to);
    c.moved[i] = -Infinity;
  };

  const place = () => {
    // ölçü doğrudan alınır: katman paneli yeni açıldıysa ResizeObserver henüz haber vermemiştir
    const { width, height } = host.current!.getBoundingClientRect();
    c.size = { width: Math.max(1, width), height: Math.max(1, height) };
    return split(count(), c.size.width, c.size.height);
  };
  const box = (): Box | null => {
    const boxes = [c.props.drawing?.view, c.props.additions?.view, c.props.references.box].filter((b) => !!b);
    if (!boxes.length) return null;
    const b = boxes.reduce((a, b) => ({ x0: Math.min(a.x0, b.x0), y0: Math.min(a.y0, b.y0), x1: Math.max(a.x1, b.x1), y1: Math.max(a.y1, b.y1) }));
    // tek nokta: çevresiyle
    const pad = Math.max(b.x1 - b.x0, b.y1 - b.y0) < 1e-3 ? 10 : 0;
    return { x0: b.x0 - pad, y0: b.y0 - pad, x1: b.x1 + pad, y1: b.y1 + pad };
  };
  const whole = (v: View): View => {
    const b = box();
    return b ? fit(v, b) : { ...v, x: 0, y: 0, scale: v.width / 200 };
  };
  const zoomAll = () => {
    place().forEach((r, i) => (c.views[i] = { ...c.views[i], ...r }));
    jump(act(), whole(target(act())));
  };

  useImperativeHandle(ref, () => ({
    zoomAll,
    zoomBox: (b, fill) => jump(act(), fit(target(act()), b, fill)),
    zoomWindow() {
      c.zoom = c.zoom ? null : { a: null, b: [0, 0], pane: act() };
      c.pan = false;
      point();
      resketch();
    },
    pan() {
      c.pan = !c.pan;
      c.zoom = null;
      point();
      resketch();
    },
    /** Süren görünüm işini bırakır; yoksa yanlış. */
    still: () => idle(),
    zooming: () => !!c.zoom,
    zoomScale: (n) => jump(act(), { ...target(act()), scale: scaleOf(n, pxmm()) }),
    step(by) {
      const i = act();
      const [from, to] = by < 0 ? [c.back[i], c.ahead[i]] : [c.ahead[i], c.back[i]];
      const v = from.pop();
      if (!v) return;
      to.push(target(i));
      const { left, top, width, height } = c.views[i];
      go(i, { ...v, left, top, width, height }, { keep: false });
      c.moved[i] = -Infinity;
    },
    turn: (turn) => jump(act(), { ...target(act()), turn }),
    show: ({ x, y, scale, turn }) => jump(act(), { ...target(act()), x, y, scale, turn }),
    sketch(sketch, layer = 0) {
      c.sketches[layer] = sketch;
      resketch();
    },
    picked(d) {
      if (!d && !c.picked) return;
      c.picked = d;
      c.renderer?.load(SCENE.picked, d);
      c.texts?.load(d, 2);
      redraw();
    },
    hover(d) {
      if (!d && !c.hover) return;
      c.hover = d;
      resketch();
    },
    want(w, danger = false) {
      if (c.want === w && c.danger === danger) return;
      [c.want, c.danger] = [w, danger];
      point();
    },
    level(text) {
      if (level.current!.textContent !== text) level.current!.textContent = text;
    },
    badge(text, locked = false) {
      const b = badge.current!;
      if (b.textContent !== text) b.textContent = text;
      cursor.current!.toggleAttribute("data-locked", locked);
    },
    boxes: () => boxes.current!,
    pixel: () => 1 / c.views[Math.min(c.over, count() - 1)].scale,
    view: () => target(act()),
    seen() {
      const v = target(act());
      const [hw, hh] = reach(v);
      return [v.x - hw, v.y - hh, v.x + hw, v.y + hh];
    },
    views: () => c.views.slice(0, count()).map((_, i) => target(i)),
    frame(points) {
      if (!points.length) return;
      const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
      const b = { x0: Math.min(...xs), y0: Math.min(...ys), x1: Math.max(...xs), y1: Math.max(...ys) };
      const pad = Math.max(b.x1 - b.x0, b.y1 - b.y0, 1) * 0.05;
      jump(act(), fit(target(act()), { x0: b.x0 - pad, y0: b.y0 - pad, x1: b.x1 + pad, y1: b.y1 + pad }));
    },
    reveal([x, y], center) {
      const v = target(act());
      const [px, py] = projector(v)(x, y);
      if (!center && px > v.left && py > v.top && px < v.left + v.width && py < v.top + v.height) return;
      jump(act(), { ...v, x, y });
    },
  }));

  /** İmlecin biçimi: araç nokta istiyorsa artı, nesne istiyorsa kutu. */
  const point = () => {
    const svg = cursor.current!;
    const want = c.zoom ? "point" : c.want;
    const look = settings();
    // sonsuz imleç istenirse yalnız komut sürerken
    const percent = look.cursorQuiet && look.cursor >= 100 && want === "any" ? 0 : look.cursor;
    const arm = percent >= 100 ? 2 * Math.max(c.size.width, c.size.height) : percent ? (Math.max(c.size.width, c.size.height) * percent) / 100 : ARM;
    const box = look.pickBox;
    const from = want === "any" ? box : 0;
    svg.dataset.want = c.pan ? "pan" : want;
    svg.toggleAttribute("data-danger", c.danger);
    svg.style.opacity = c.pan ? "" : String(look.cursorOpacity / 100);
    svg.style.strokeWidth = String(look.cursorWidth);
    const path = svg.querySelector("path")!;
    path.setAttribute("d", want === "object" ? "" : `M${-arm} 0H${-from}M${from} 0H${arm}M0 ${-arm}V${-from}M0 ${from}V${arm}`);
    path.style.stroke = look.cursorColor;
    turned();
    const rect = svg.querySelector("rect")!;
    rect.style.display = want === "point" ? "none" : "";
    rect.style.stroke = look.pickColor;
    for (const [k, v] of [["x", -box], ["y", -box], ["width", 2 * box], ["height", 2 * box]] as const) rect.setAttribute(k, String(v));
  };
  useEffect(point, [chosen, drawing]);
  useEffect(redraw, [props.tags, chosen]);

  useEffect(() => {
    let live = true;
    c.texts = new TextPainter(textCanvas.current!);
    c.overlayTexts = new TextPainter(overlayTexts.current!);
    c.tagger = new TagPainter(tagCanvas.current!);
    const el = host.current!;
    let attempt = 0;
    const start = async () => {
      const mine = ++attempt; // kurulum sürerken yeniden kopabilir: yalnız son deneme geçerli
      c.renderer?.destroy();
      c.renderer = null;
      let r: Renderer | null = null;
      // grafik süreci yeniden başlarken bağlam birkaç yüz ms verilmeyebilir
      for (let k = 0; k < 6 && !r && live && mine === attempt; k++) {
        if (k) await new Promise((done) => setTimeout(done, 250 * k));
        r = await createRenderer(el, () => live && mine === attempt && void start());
      }
      if (!live || mine !== attempt) return r?.destroy();
      c.renderer = r;
      setFailed(!r);
      onRenderer(r?.kind ?? "");
      r?.load(SCENE.drawing, c.props.drawing);
      r?.load(SCENE.additions, c.props.additions);
      if (c.props.hidden !== NOTHING) r?.hide(c.props.hidden);
      r?.load(SCENE.overlay, c.props.overlay);
      r?.load(SCENE.picked, c.picked);
      r?.load(SCENE.references, c.props.references.drawing);
      dropDetail();
      redraw();
    };
    void start();
    // ekran kartı süreci çökerse yazı tuvali de silinir (donuk beyaz); tarayıcı geri verene kadar gizlenir
    const texts = [decor.current!, textCanvas.current!, overlayTexts.current!, sketchCanvas.current!];
    const textLost = (e: Event) => void ((e.target as HTMLElement).style.visibility = "hidden");
    const textRestored = (e: Event) => {
      (e.target as HTMLElement).style.visibility = "";
      redraw();
    };
    for (const x of texts) {
      x.addEventListener("contextlost", textLost);
      x.addEventListener("contextrestored", textRestored);
    }
    const size = new ResizeObserver(() => {
      const from = c.size;
      const rects = place();
      if (from.width === c.size.width && from.height === c.size.height) return;
      // sol üst köşe yerinde kalır: panel ya da kesit açılınca çizim kaymaz
      rects.forEach((r, i) => (c.views[i] = cornered(target(i), r)));
      c.glides = [];
      point();
      redraw();
    });
    size.observe(host.current!);
    return () => {
      live = false;
      c.props.kept.current = c.views.slice();
      size.disconnect();
      for (const x of texts) {
        x.removeEventListener("contextlost", textLost);
        x.removeEventListener("contextrestored", textRestored);
      }
      cancelAnimationFrame(c.frame);
      c.frame = 0;
      c.renderer?.destroy();
      c.renderer = null;
    };
    // yalnız kurulumda
  }, []);

  useEffect(() => {
    c.renderer?.load(SCENE.drawing, drawing);
    c.texts?.load(drawing);
    dropDetail();
    redraw();
  }, [drawing]);

  const shown = useRef<Drawing | null>(null);
  useEffect(() => {
    const [first, b] = [!drawing?.view && !shown.current?.view, additions?.view];
    shown.current = additions;
    // boş çizimin ilk nesnesi (açılan proje, yazılan koordinat) ekranın dışında kalmasın
    if (first && b) {
      const v = target(act());
      const [hw, hh] = reach(v);
      if (Math.max(v.x - b.x0, b.x1 - v.x) > hw || Math.max(v.y - b.y0, b.y1 - v.y) > hh) zoomAll();
    }
    c.renderer?.load(SCENE.additions, additions);
    c.texts?.load(additions, 1);
    dropDetail();
    redraw();
  }, [additions]);

  // çizim yüklendikten sonra
  useEffect(() => {
    c.renderer?.hide(hidden);
    c.texts?.hide(hidden.texts);
    dropDetail();
    redraw();
  }, [drawing, hidden]);

  useEffect(() => {
    const at = props.kept.current ?? start;
    props.kept.current = null;
    place().forEach((r, i) => {
      const from = at?.[i] ?? at?.[0];
      c.views[i] = from ? { ...from, ...r } : whole({ ...VIEW, ...r });
      [c.back[i], c.ahead[i], c.moved[i], c.glides[i]] = [[], [], -Infinity, null];
    });
    c.picked = c.hover = null;
    c.renderer?.load(SCENE.picked, null);
    c.texts?.load(null, 2);
    c.zoom = null;
    redraw();
  }, [opened]);

  const before = useRef(panes.length);
  useEffect(() => {
    if (before.current === panes.length) return;
    // yeni pencere geçerli görünümle açılır; eskiler ortalarını korur
    const old = Math.max(1, before.current);
    const from = c.views[Math.min(active, old - 1)];
    before.current = panes.length;
    c.glides = [];
    place().forEach((r, i) => {
      c.views[i] = { ...(i < old ? c.views[i] : from), ...r };
      if (i >= old) [c.back[i], c.ahead[i], c.moved[i]] = [[], [], -Infinity];
    });
    dropDetail();
    redraw();
  }, [panes.length]);

  useEffect(() => {
    c.renderer?.load(SCENE.overlay, overlay);
    c.overlayTexts?.load(overlay);
    redraw();
  }, [overlay]);

  useEffect(() => {
    c.renderer?.load(SCENE.references, references.drawing);
    c.texts?.load(references.drawing, 3);
    redraw();
  }, [references.drawing]);

  useEffect(() => {
    if (!map) return;
    c.tiles = new MapPainter(map, (...a) => c.props.convert(...a), redraw);
    redraw();
    return () => {
      c.tiles?.destroy();
      c.tiles = null;
      redraw();
    };
  }, [map?.url, props.convert]);

  useEffect(redraw, [references, panes, active, locked, grid, northTurn, chosen, props.outdated, props.overlayLayers]);

  const idle = () => {
    if (!c.zoom && !c.pan) return false;
    c.zoom = null;
    c.pan = false;
    point();
    resketch();
    return true;
  };
  /** Olayın tuvaldeki yeri ve penceresi. */
  const spot = (e: { clientX: number; clientY: number }) => {
    const r = host.current!.getBoundingClientRect();
    const [x, y] = [e.clientX - r.left, e.clientY - r.top];
    const i = c.views.slice(0, count()).findIndex((v) => x >= v.left && y >= v.top && x < v.left + v.width && y < v.top + v.height);
    return { x, y, i: Math.max(0, i) };
  };

  const worldOf = (i: number, e: { clientX: number; clientY: number }): [number, number] => {
    const { x, y } = spot(e);
    const p = toWorld(c.views[i], x, y);
    return [p.x, p.y];
  };

  // React'in wheel dinleyicisi pasif; sayfa kaymasını önlemek için doğrudan bağlanır
  useEffect(() => {
    const el = host.current!;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const { x, y, i } = spot(e);
      const step = settings().zoomStep;
      // çentikli tekerlek 100–120 piksel ya da satır bildirir; dokunmatik yüzey küçük ve sürekli değerler verir
      const notch = e.deltaMode !== 0 || Math.abs(e.deltaY) >= 100;
      const factor = notch ? step ** -Math.sign(e.deltaY) : step ** (-e.deltaY / 100);
      // geçiş sürerken gelen çentik hedefin üstüne eklenir
      go(i, zoomTo(target(i), x, y, target(i).scale * factor), { glide: notch, at: [x, y] });
    };
    const key = (e: KeyboardEvent) => {
      // süren çizim komutu Escape'i görmez
      if (e.key === "Escape" && idle()) e.preventDefault();
    };
    el.addEventListener("wheel", wheel, { passive: false });
    addEventListener("keydown", key);
    return () => {
      el.removeEventListener("wheel", wheel);
      removeEventListener("keydown", key);
    };
  }, []);

  const lastMiddle = useRef(-Infinity);
  /** Pencereyle yakınlaştırmanın tıkladığı köşe. */
  const corner = (x: number, y: number) => {
    const z = c.zoom!;
    if (!z.a) z.a = z.b = [x, y];
    else {
      const [v, [ax, ay]] = [target(z.pane), z.a];
      const [w, h] = [Math.abs(x - ax), Math.abs(y - ay)];
      if (w < 2 && h < 2) return;
      const mid = toWorld(v, (ax + x) / 2, (ay + y) / 2);
      c.zoom = null;
      point();
      jump(z.pane, { ...v, ...mid, scale: v.scale * Math.min(v.width / Math.max(w, 1), v.height / Math.max(h, 1)) });
    }
    resketch();
  };

  return (
    <div
      ref={host}
      className="canvas dark"
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        const { i } = spot(e);
        press.current = e.button === 0 ? { x: e.clientX, y: e.clientY, moved: false, pane: i, path: [worldOf(i, e)] } : null;
        if (i !== c.props.active && !c.zoom) c.props.onActive(i);
        c.over = i;
        if (e.button === 2) right.current = e.timeStamp;
        if (e.button === 1) {
          if (e.timeStamp - lastMiddle.current < 400) zoomAll();
          lastMiddle.current = e.timeStamp;
        }
      }}
      onPointerMove={(e) => {
        const p = press.current;
        const { x, y, i } = spot(e);
        if (p && Math.hypot(e.clientX - p.x, e.clientY - p.y) > CLICK_SLOP) p.moved = true;
        const dragging = e.currentTarget.hasPointerCapture(e.pointerId);
        const pane = p?.pane ?? (dragging ? c.over : i);
        c.over = pane;
        const v = c.views[pane];
        const g = cursor.current!;
        g.style.transform = `translate(${x}px, ${y}px)`;
        g.style.visibility = "visible";
        badge.current!.style.transform = `translate(${x + 12}px, ${y + 12}px)`;
        boxes.current!.style.transform = `translate(${x + 14}px, ${y + 30}px)`;
        badge.current!.hidden = !settings().badge || !c.props.drawing;
        level.current!.style.transform = `translate(${x + 12}px, ${y - 30}px)`;
        level.current!.hidden = !settings().cursorLevel || !c.props.drawing;
        if (c.zoom) {
          c.zoom.b = [x, y];
          if (!c.zoom.a) c.zoom.pane = pane;
          resketch();
        }
        // tıklamanın el titremesi çizimi kaydırmaz
        if (p?.moved && c.props.selecting && !c.zoom && !c.pan) {
          const at = worldOf(pane, e);
          const last = p.path.at(-1)!;
          if (Math.hypot(at[0] - last[0], at[1] - last[1]) * v.scale >= LASSO_STEP) p.path.push(at);
          c.props.onWindow(lasso([...p.path, at], v.scale), false, keysOf(e), v.turn);
        } else if (dragging && e.buttons !== 2 && (!p || (p.moved && !c.zoom))) {
          // kaydıran basış çift tıklamaya sayılmaz
          if (e.movementX || e.movementY) lastMiddle.current = -Infinity;
          go(pane, pan(target(pane), e.movementX, e.movementY), { glide: false });
        }
        c.props.onCursor(c.props.drawing ? toWorld(c.views[pane], x, y) : null);
      }}
      onPointerUp={(e) => {
        const p = press.current;
        press.current = null;
        if (e.button === 2 && right.current > -Infinity) {
          const quick = e.timeStamp - right.current < QUICK_RIGHT;
          right.current = -Infinity;
          return void (idle() || c.props.onMenu({ x: e.clientX, y: e.clientY }, e.shiftKey, quick));
        }
        if (!p || e.button !== 0 || !c.props.drawing) return;
        const { x, y } = spot(e);
        if (c.zoom) return corner(x, y);
        if (c.pan) return;
        const v = c.views[p.pane];
        const at = toWorld(v, x, y);
        if (p.moved) {
          if (c.props.selecting) c.props.onWindow(lasso([...p.path, [at.x, at.y]], v.scale), true, keysOf(e), v.turn);
          return;
        }
        const l = lastClick.current;
        const twice = e.timeStamp - l.at < DOUBLE && Math.hypot(x - l.x, y - l.y) <= CLICK_SLOP && !e.shiftKey && !e.ctrlKey;
        lastClick.current = { at: twice ? -Infinity : e.timeStamp, x, y };
        if (twice && c.props.selecting) c.props.onDouble(at);
        else c.props.onClick(at, keysOf(e), v.turn);
      }}
      onPointerCancel={() => void (press.current = null)}
      onContextMenu={(e) => {
        // menü, tuş bırakılınca açılır (`onPointerUp`)
        e.preventDefault();
      }}
      onPointerLeave={() => {
        cursor.current!.style.visibility = "hidden";
        badge.current!.hidden = true;
        level.current!.hidden = true;
        c.props.onCursor(null);
      }}
    >
      <canvas ref={decor} className="texts decor" />
      <canvas ref={textCanvas} className="texts" />
      <canvas ref={overlayTexts} className="texts" />
      <canvas ref={tagCanvas} className="texts tags" width="0" height="0" aria-hidden="true" />
      <canvas ref={sketchCanvas} className="texts" />
      {panes.length > 1 && split(Math.min(PANES, panes.length), 100, 100).map((r, i) => (
        <div key={i} className="pane" aria-current={i === active || undefined} style={{ left: `${r.left}%`, top: `${r.top}%`, width: `${r.width}%`, height: `${r.height}%` }} />
      ))}
      {map && <span className="credit">{map.credit}</span>}
      <svg ref={cursor} className="cursor" aria-hidden="true" width="1" height="1"><path /><rect /><g className="lock"><rect x="10" y="-16" width="9" height="7" /><path d="M12 -16v-2.5a2.5 2.5 0 0 1 5 0v2.5" /></g></svg>
      <div ref={boxes} className="boxes" />
      <span ref={badge} className="badge" aria-hidden="true" hidden />
      <span ref={level} className="atlevel" aria-hidden="true" hidden />
      {failed && <p className="notice">{t("error_renderer")}</p>}
    </div>
  );
}

/** Görünüm, sol üst köşesindeki dünya noktası yerinde kalacak biçimde yeni yerine oturur. */
function cornered(v: View, r: { left: number; top: number; width: number; height: number }): View {
  const p = toWorld(v, v.left + r.width / 2, v.top + r.height / 2);
  return { ...v, ...r, x: p.x, y: p.y };
}

/** Ekranın ölçeği: 1/`n`. */
export const screenScale = (v: View) => denominator(v, pxmm());

/** Üzerine gelinen nesne: kendi renginde, %20 parlak, bir piksel kalın. */
function drawHover(ctx: CanvasRenderingContext2D, d: Drawing, v: View) {
  const at = projector(v);
  const [hw, hh] = reach(v);
  const [cx, cy] = [v.x - d.origin.x, v.y - d.origin.y];
  ctx.lineWidth = 2;
  const bright = (argb: number) => `rgb(${brighten(rgb(argb)).map((k) => Math.round(k * 255)).join(" ")})`;
  const exact = new Map<number, Strokes>();
  for (let i = 0; i < d.curveRuns.length; i += 4) {
    const [curve, bucket] = [d.curveRuns[i], d.curveRuns[i + 1]];
    if (i && d.curveRuns[i - 4] === curve) continue;
    let k = exact.get(bucket);
    if (!k) exact.set(bucket, (k = new Strokes()));
    trace(d.curves, curve, cx, cy, hw, hh, v.scale, k);
  }
  const arc = new Uint8Array(d.segments.length / 4);
  for (let i = 0; i < d.curveRuns.length; i += 4) arc.fill(1, d.curveRuns[i + 2], d.curveRuns[i + 2] + d.curveRuns[i + 3]);
  d.buckets.forEach((b, n) => {
    ctx.strokeStyle = bright(b.color);
    ctx.beginPath();
    const line = (a: Float32Array, i: number, ox: number, oy: number) => {
      ctx.moveTo(...at(a[4 * i] + ox, a[4 * i + 1] + oy));
      ctx.lineTo(...at(a[4 * i + 2] + ox, a[4 * i + 3] + oy));
    };
    for (let i = b.first; i < b.first + b.count; i++) if (!arc[i]) line(d.segments, i, d.origin.x, d.origin.y);
    const k = exact.get(n);
    for (let i = 0; k && i < k.count; i++) line(k.data, i, v.x, v.y);
    ctx.stroke();
  });
  for (let i = 0; i < d.pointLayers.length; i++) {
    const [x, y] = at(d.points[2 * i] + d.origin.x, d.points[2 * i + 1] + d.origin.y);
    ctx.strokeStyle = bright(d.layers[d.pointLayers[i]].color);
    ctx.beginPath();
    ctx.moveTo(x - 4, y);
    ctx.lineTo(x + 4, y);
    ctx.moveTo(x, y - 4);
    ctx.lineTo(x, y + 4);
    ctx.stroke();
  }
}

function drawSketch(canvas: HTMLCanvasElement, size: { width: number; height: number }, views: readonly View[], sketches: readonly Sketch[], hover: Drawing | null, zoom: { a: readonly [number, number] | null; b: readonly [number, number] } | null) {
  // kimi (yazılım) ekran kartında Chromium, yalnız temizlenen tuvalin eski karesini göstermeyi sürdürür: boşsa ekrandan kalkar
  const empty = !hover && !zoom?.a && sketches.every((s) => !s.shapes.length && !s.marks.length);
  canvas.style.display = empty ? "none" : "";
  const ctx = canvas.getContext("2d")!;
  resize(canvas, size);
  ctx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0);
  ctx.clearRect(0, 0, size.width, size.height);
  for (const v of views) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(v.left, v.top, v.width, v.height);
    ctx.clip();
    if (hover) drawHover(ctx, hover, v);
    sketchPane(ctx, v, sketches);
    ctx.restore();
  }
  if (!zoom?.a) return;
  ctx.setLineDash([]);
  ctx.lineWidth = 1;
  ctx.strokeStyle = theme("accent");
  ctx.strokeRect(zoom.a[0] + 0.5, zoom.a[1] + 0.5, zoom.b[0] - zoom.a[0], zoom.b[1] - zoom.a[1]);
}

function sketchPane(ctx: CanvasRenderingContext2D, v: View, sketches: readonly Sketch[]) {
  const project = projector(v);
  const at = ([x, y]: readonly [number, number]) => project(x, y);
  for (const s of sketches) {
    for (const { points, color, closed, width = 2, dashed, dotted, fill } of s.shapes) {
      ctx.lineWidth = width;
      ctx.strokeStyle = color;
      ctx.setLineDash(dashed ? [6, 4] : dotted ? [1, 4] : []);
      ctx.beginPath();
      points.forEach((p) => ctx.lineTo(...at(p)));
      if (closed) ctx.closePath();
      if (fill) {
        ctx.fillStyle = fill;
        ctx.fill();
      }
      ctx.stroke();
    }
    ctx.setLineDash([]);
    ctx.lineWidth = 2;
    ctx.font = uiFont(12);
    const taken: [number, number, number][] = [];
    for (const m of s.marks) {
      ctx.strokeStyle = m.color;
      let [x, y] = at(m.at);
      if (m.plain) {
        if (m.sparse) {
          const w = 7 * (m.label?.length ?? 0) + 6;
          const full = () => taken.some(([a, b, l]) => x < a + l && a < x + w && Math.abs(y - b) < 14);
          if (m.other) {
            const [[x0, y0], [x1, y1]] = [[x, y], at(m.other)];
            for (const p of [[x1 - w, y1], [x0, y0 + 15], [x1 - w, y1 - 15], [x0, y0 + 30]]) if (full()) [x, y] = p;
          }
          if (full()) continue;
          taken.push([x, y, w]);
        }
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(m.turn === undefined ? 0 : v.turn - m.turn);
        ctx.textAlign = m.start ? "start" : "center";
        if (m.mono) ctx.font = monoFont(11);
        ctx.lineJoin = "round";
        ctx.lineWidth = 3;
        ctx.strokeStyle = theme("canvas");
        ctx.strokeText(m.label ?? "", 0, m.down ?? 4);
        ctx.fillStyle = m.color;
        ctx.fillText(m.label ?? "", 0, m.down ?? 4);
        ctx.restore();
        continue;
      }
      ctx.beginPath();
      if (m.square) {
        ctx.fillStyle = m.hot ? theme("accent") : theme("canvas");
        ctx.strokeStyle = m.hot ? theme("accent") : m.color;
        ctx.lineWidth = 1;
        // 8 piksellik kare, kenarı içinde
        const [l, u] = [Math.round(x) - 4, Math.round(y) - 4];
        ctx.fillRect(l, u, 8, 8);
        ctx.rect(l + 0.5, u + 0.5, 7, 7);
      }
      else if (m.glyph) {
        ctx.strokeStyle = settings().snapColor || m.color;
        drawGlyph(ctx, m.glyph, x, y, settings().snapMark);
      }
      else if (m.cross) {
        ctx.lineWidth = 1;
        ctx.moveTo(x - 4, y);
        ctx.lineTo(x + 4, y);
        ctx.moveTo(x, y - 4);
        ctx.lineTo(x, y + 4);
      } else ctx.arc(x, y, 6, 0, 2 * Math.PI);
      ctx.stroke();
      ctx.lineWidth = 2;
      if (m.label) {
        ctx.fillStyle = m.color;
        ctx.fillText(m.label, x + 12, y - 10);
      }
    }
  }
}
