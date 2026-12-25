import type { Drawing } from "../drawing/wire";
import { rgbOf } from "../ui/theme";
import { Strokes } from "./curves";
import { eachPage, matrix, NOTHING, PAGE_BYTES, patch, plan, POINT_HALF, ready, SCENE, SCENES, splitCenter, STRIDE, stored, STROKES, type Hidden, type Kind, type Ready, type Stored } from "./plan";
import { area, resize, type Renderer } from "./renderer";

const SHADER = /* wgsl */ `
struct View { center: vec4f, turn: vec4f, px: vec2f, mark: vec2f }
@group(0) @binding(0) var<uniform> view: View;
// renk; çizgide kalınlık, dolguda opaklık
@group(1) @binding(0) var<uniform> color: vec4f;

fn project(p: vec2f) -> vec2f {
  let d = (p - view.center.xy) - view.center.zw;
  return vec2f(d.x * view.turn.x + d.y * view.turn.z, d.x * view.turn.y + d.y * view.turn.w);
}

@vertex fn shape(@location(0) p: vec2f) -> @builtin(position) vec4f { return vec4f(project(p), 0, 1); }

@vertex fn mark(@location(0) p: vec2f, @builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  var o = array(vec2f(-1, 0), vec2f(1, 0), vec2f(0, -1), vec2f(0, 1));
  return vec4f(project(p) + o[i] * view.mark, 0, 1);
}

// parça başına dörtgen, uçlarda yarım kalınlık taşar; gizlenen (sıfır boylu) parça çizilmez
@vertex fn wide(@location(0) a: vec2f, @location(1) b: vec2f, @builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  if (all(a == b)) { return vec4f(2, 2, 0, 1); }
  let s = project(a) / view.px;
  let e = project(b) / view.px;
  let l = length(e - s);
  var d = vec2f(1, 0);
  if (l > 0) { d = (e - s) / l; }
  let end = (i & 2) != 0;
  let q = select(s, e, end) + (d * select(-1.0, 1.0, end) + vec2f(-d.y, d.x) * select(-1.0, 1.0, (i & 1) != 0)) * color.w * 0.5;
  return vec4f(q * view.px, 0, 1);
}

@fragment fn paint() -> @location(0) vec4f { return vec4f(color.rgb, 1); }
@fragment fn tint() -> @location(0) vec4f { return vec4f(color.rgb * color.w, color.w); }
`;
const PICTURE = /* wgsl */ `
@group(0) @binding(0) var image: texture_2d<f32>;
@vertex fn full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(f32(i & 1) * 2 - 1, f32(i >> 1) * 2 - 1, 0, 1); }
@group(0) @binding(1) var<uniform> corner: vec2f;
@fragment fn copy(@builtin(position) p: vec4f) -> @location(0) vec4f { return textureLoad(image, vec2i(p.xy - corner), 0); }
`;

interface Loaded { ready: Ready; pages: Record<Stored, GPUBuffer[]> }

/** Dinamik uniform hizası (WebGPU varsayılan sınırı). */
const ALIGN = 256;
const VIEW_SIZE = 48;

export async function createWebGpu(canvas: HTMLCanvasElement, onLost: () => void): Promise<Renderer | null> {
  const adapter = await navigator.gpu?.requestAdapter({ powerPreference: "high-performance" });
  const device = await adapter?.requestDevice();
  const ctx = device && canvas.getContext("webgpu");
  if (!device || !ctx) return null;
  const format = navigator.gpu.getPreferredCanvasFormat();
  ctx.configure({ device, format, alphaMode: "opaque" });

  const module = device.createShaderModule({ code: SHADER });
  const layouts = [0, 1].map(() =>
    device.createBindGroupLayout({
      entries: [{ binding: 0, visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, buffer: { hasDynamicOffset: true } }],
    }),
  );
  const over = { srcFactor: "one", dstFactor: "one-minus-src-alpha", operation: "add" } as const;
  const blend = { color: over, alpha: over };
  const pipeline = (entryPoint: string, topology: GPUPrimitiveTopology, stepMode: GPUVertexStepMode) =>
    device.createRenderPipelineAsync({
      layout: device.createPipelineLayout({ bindGroupLayouts: layouts }),
      vertex: { module, entryPoint, buffers: [entryPoint === "wide"
        ? { arrayStride: 16, stepMode, attributes: [{ shaderLocation: 0, offset: 0, format: "float32x2" }, { shaderLocation: 1, offset: 8, format: "float32x2" }] }
        : { arrayStride: 8, stepMode, attributes: [{ shaderLocation: 0, offset: 0, format: "float32x2" }] }] },
      fragment: topology === "triangle-list" ? { module, entryPoint: "tint", targets: [{ format, blend }] } : { module, entryPoint: "paint", targets: [{ format }] },
      primitive: { topology },
      multisample: { count: 4 },
    });
  const pictures = device.createShaderModule({ code: PICTURE });
  const [fill, line, point, wide, picture] = await Promise.all([
    pipeline("shape", "triangle-list", "vertex"),
    pipeline("shape", "line-list", "vertex"),
    pipeline("mark", "line-list", "instance"),
    pipeline("wide", "triangle-strip", "instance"),
    device.createRenderPipelineAsync({
      layout: "auto",
      vertex: { module: pictures, entryPoint: "full" },
      fragment: { module: pictures, entryPoint: "copy", targets: [{ format, blend }] },
      primitive: { topology: "triangle-strip" },
      multisample: { count: 4 },
    }),
  ]);
  const pipelines: Record<Kind, GPURenderPipeline> = { fill, line, point, wide };

  const uniform = (size: number) => device.createBuffer({ size, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const bind = (k: number, buffer: GPUBuffer, size: number) =>
    device.createBindGroup({ layout: layouts[k], entries: [{ binding: 0, resource: { buffer, size } }] });
  /** pencere ve sahne başına bir görünüm: başlangıçları ayrı olabilir; sonuncusu kesin yaylarındır */
  const PER = SCENES + 1;
  const viewBuffer = uniform(4 * PER * ALIGN);
  const viewGroup = bind(0, viewBuffer, VIEW_SIZE);
  let colorData = new Float32Array(0);
  let colorBuffer: GPUBuffer | null = null;
  let colorGroup: GPUBindGroup;
  let strokeBuffer: GPUBuffer | null = null;
  let msaa: GPUTexture | null = null;

  const scenes: (Loaded | null)[] = Array.from({ length: SCENES }, () => null);
  let hidden: Hidden = NOTHING;

  const upload = (a: Float32Array<ArrayBuffer>) => {
    const out: GPUBuffer[] = [];
    for (let at = 0; at < a.byteLength; at += PAGE_BYTES) {
      const size = Math.min(PAGE_BYTES, a.byteLength - at);
      const b = device.createBuffer({ size, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
      device.queue.writeBuffer(b, 0, a.buffer, a.byteOffset + at, size);
      out.push(b);
    }
    return out;
  };
  const write = (kind: Stored, page: number, first: number, data: Float32Array<ArrayBuffer>) =>
    device.queue.writeBuffer(scenes[SCENE.drawing]!.pages[kind][page], first * STRIDE[kind], data.buffer, data.byteOffset, data.byteLength);

  let alive = true;
  void device.lost.then((e) => {
    if (!alive) return;
    console.warn("WebGPU", e.reason, e.message);
    onLost();
  });

  return {
    kind: "WebGPU",
    load(k, d: Drawing | null) {
      const old = scenes[k];
      if (old) Object.values(old.pages).flat().forEach((b) => b.destroy());
      const r = d && ready(d);
      scenes[k] = r && { ready: r, pages: { fill: upload(r.drawing.triangles), line: upload(r.drawing.segments), point: upload(r.points.xy) } };
      if (k === SCENE.drawing) hidden = NOTHING;
    },
    hide(h) {
      const s = scenes[SCENE.drawing];
      if (s) patch(s.ready, hidden, h, write);
      hidden = h;
    },
    draw(p) {
      resize(canvas, p);
      if (msaa?.width !== canvas.width || msaa.height !== canvas.height) {
        msaa?.destroy();
        msaa = device.createTexture({ size: [canvas.width, canvas.height], format, sampleCount: 4, usage: GPUTextureUsage.RENDER_ATTACHMENT });
      }
      const strokes = new Strokes();
      const list = scenes.map((s) => s?.ready ?? null);
      const draws = p.panes.map((_, i) => plan(list, i, p, rgbOf("select"), strokes));
      if (strokes.count) {
        const size = strokes.count * 16;
        if (!strokeBuffer || strokeBuffer.size < size) {
          strokeBuffer?.destroy();
          strokeBuffer = device.createBuffer({ size: size * 2, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
        }
        device.queue.writeBuffer(strokeBuffer, 0, strokes.data, 0, strokes.count * 4);
      }
      const need = Math.max(1, draws.reduce((n, d) => n + d.length, 0)) * ALIGN;
      if (!colorBuffer || colorBuffer.size < need) {
        colorBuffer?.destroy();
        colorBuffer = uniform(need * 2);
        colorGroup = bind(1, colorBuffer, 16);
        colorData = new Float32Array((need * 2) / 4);
      }
      draws.flat().forEach((d, i) => d.kind !== "image" && colorData.set([...d.color, d.kind === "fill" ? d.alpha : d.px], (i * ALIGN) / 4));
      device.queue.writeBuffer(colorBuffer, 0, colorData, 0, need / 4);

      const spent: GPUTexture[] = [];
      const enc = device.createCommandEncoder();
      const [r, g, b] = p.ground;
      const pass = enc.beginRenderPass({
        colorAttachments: [{
          view: msaa.createView(), resolveTarget: ctx.getCurrentTexture().createView(),
          loadOp: "clear", storeOp: "discard", clearValue: { r, g, b, a: 1 },
        }],
      });
      let at = 0;
      p.panes.forEach(({ view: v }, i) => {
        const [x, y, w, h] = area(v);
        const [right, bottom] = [Math.min(canvas.width, x + w), Math.min(canvas.height, y + h)];
        pass.setViewport(x, y, Math.max(1, right - x), Math.max(1, bottom - y), 0, 1);
        pass.setScissorRect(x, y, Math.max(0, right - x), Math.max(0, bottom - y));
        const px = [2 / v.width, 2 / v.height];
        [...scenes, null].forEach((s, k) => {
          if (s || k === SCENES) device.queue.writeBuffer(viewBuffer, (i * PER + k) * ALIGN, new Float32Array([...splitCenter(s?.ready.drawing ?? null, v), ...matrix(v), ...px, px[0] * POINT_HALF, px[1] * POINT_HALF]));
        });
        let [scene, current] = [-2, ""];
        for (const d of draws[i]) {
          const slot = at++ * ALIGN;
          if (d.kind === "image") {
            const { width, height } = d.canvas;
            const texture = device.createTexture({ size: [width, height], format: "rgba8unorm", usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT });
            device.queue.copyExternalImageToTexture({ source: d.canvas }, { texture, premultipliedAlpha: true }, [width, height]);
            const corner = uniform(16);
            device.queue.writeBuffer(corner, 0, new Float32Array([x, y]));
            pass.setPipeline(picture);
            pass.setBindGroup(0, device.createBindGroup({ layout: picture.getBindGroupLayout(0), entries: [{ binding: 0, resource: texture.createView() }, { binding: 1, resource: { buffer: corner } }] }));
            pass.draw(4);
            spent.push(texture);
            [scene, current] = [-2, ""];
            continue;
          }
          if (d.kind !== current) pass.setPipeline(pipelines[(current = d.kind) as Kind]);
          if (d.scene !== scene) pass.setBindGroup(0, viewGroup, [(i * PER + ((scene = d.scene) === STROKES ? SCENES : d.scene)) * ALIGN]);
          pass.setBindGroup(1, colorGroup, [slot]);
          const pages = d.scene === STROKES ? [strokeBuffer!] : scenes[d.scene]!.pages[stored(d.kind)];
          eachPage(d.first, d.count, STRIDE[d.kind], (page, first, count) => {
            pass.setVertexBuffer(0, pages[page]);
            if (d.kind === "point" || d.kind === "wide") pass.draw(4, count, 0, first);
            else {
              const n = STRIDE[d.kind] / 8;
              pass.draw(count * n, 1, first * n);
            }
          });
        }
      });
      pass.end();
      device.queue.submit([enc.finish()]);
      spent.forEach((t) => t.destroy());
    },
    destroy() {
      alive = false;
      device.destroy();
      canvas.remove();
    },
  };
}
