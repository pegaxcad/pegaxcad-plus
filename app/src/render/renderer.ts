import type { Drawing } from "../drawing/wire";
import type { Hidden, Paint } from "./plan";
import { createWebGl } from "./webgl";
import { createWebGpu } from "./webgpu";

export interface Renderer {
  readonly kind: "WebGPU" | "WebGL2";
  /** Çizimi ekran kartına yükler; `scene`: `SCENE`'deki yeri. */
  load(scene: number, d: Drawing | null): void;
  /** Yüklenen çizimin gizlenecek parçaları (silinen, değişen nesneler). */
  hide(h: Hidden): void;
  draw(p: Paint): void;
  destroy(): void;
}

let webGpuLost = false;

/**
 * WebGPU, yoksa WebGL2. Bir tuval yalnız tek tür bağlam alabildiğinden tuvali çizici oluşturur ve `host`'a ekler.
 * `onLost`: ekran kartı bağlantısı koptu (sürücü yenilendi, uyku); çizici yeniden kurulmalı. Kopan WebGPU
 * oturum boyunca yeniden denenmez, WebGL2'ye geçilir: sürücüsü WebGPU'da çöken makinede kopma döngüsü olmaz.
 */
export async function createRenderer(host: HTMLElement, onLost: () => void): Promise<Renderer | null> {
  const forced = localStorage.getItem("cizici"); // sınama ve sorun giderme: "webgl2" WebGPU'yu atlar
  for (const [name, create] of [["webgpu", createWebGpu], ["webgl2", createWebGl]] as const) {
    if (name === "webgpu" && (webGpuLost || forced === "webgl2")) continue;
    const canvas = document.createElement("canvas");
    const r = await create(canvas, () => {
      webGpuLost ||= name === "webgpu";
      onLost();
    }).catch((e) => {
      console.warn(name, e);
      return null;
    });
    if (r) {
      host.prepend(canvas);
      return r;
    }
  }
  return null;
}

/** Tuvalin piksel boyunu CSS boyuna uydurur. */
export function resize(canvas: HTMLCanvasElement, size: { width: number; height: number }) {
  const w = Math.max(1, Math.round(size.width * devicePixelRatio));
  const h = Math.max(1, Math.round(size.height * devicePixelRatio));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
}

/** Pencerenin tuvaldeki yeri, aygıt pikseli: sol, üst, en, boy. */
export function area(v: { left: number; top: number; width: number; height: number }): [number, number, number, number] {
  const k = devicePixelRatio;
  const [x, y] = [Math.round(v.left * k), Math.round(v.top * k)];
  return [x, y, Math.max(1, Math.round((v.left + v.width) * k) - x), Math.max(1, Math.round((v.top + v.height) * k) - y)];
}
