import type { Drawing } from "../drawing/wire";
import { rgbOf } from "../ui/theme";
import { eachPage, NOTHING, PAGE_BYTES, patch, plan, POINT_HALF, rgb, sortPoints, splitCenter, STRIDE, type Draw, type Hidden, type PointRuns } from "./plan";
import { resize, type Renderer } from "./renderer";

const SHADER = /* wgsl */ `
struct View { center: vec4f, scale: vec2f, mark: vec2f }
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var<uniform> color: vec4f;

fn project(p: vec2f) -> vec2f { return ((p - view.center.xy) - view.center.zw) * view.scale; }

@vertex fn shape(@location(0) p: vec2f) -> @builtin(position) vec4f { return vec4f(project(p), 0, 1); }

@vertex fn mark(@location(0) p: vec2f, @builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  var o = array(vec2f(-1, 0), vec2f(1, 0), vec2f(0, -1), vec2f(0, 1));
  return vec4f(project(p) + o[i] * view.mark, 0, 1);
}

@fragment fn paint() -> @location(0) vec4f { return color; }
`;

interface Scene { drawing: Drawing; points: PointRuns; pages: Record<Draw["kind"], GPUBuffer[]> }

/** Dinamik uniform hizası (WebGPU varsayılan sınırı). */
const ALIGN = 256;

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
  const pipeline = (entryPoint: string, topology: GPUPrimitiveTopology, stepMode: GPUVertexStepMode) =>
    device.createRenderPipelineAsync({
      layout: device.createPipelineLayout({ bindGroupLayouts: layouts }),
      vertex: { module, entryPoint, buffers: [{ arrayStride: 8, stepMode, attributes: [{ shaderLocation: 0, offset: 0, format: "float32x2" }] }] },
      fragment: { module, entryPoint: "paint", targets: [{ format }] },
      primitive: { topology },
      multisample: { count: 4 },
    });
  const [fill, line, point] = await Promise.all([
    pipeline("shape", "triangle-list", "vertex"),
    pipeline("shape", "line-list", "vertex"),
    pipeline("mark", "line-list", "instance"),
  ]);
  const pipelines = { fill, line, point };

  const uniform = (size: number) => device.createBuffer({ size, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const bind = (k: number, buffer: GPUBuffer, size: number) =>
    device.createBindGroup({ layout: layouts[k], entries: [{ binding: 0, resource: { buffer, size } }] });
  /** sahne başına bir görünüm: başlangıçları ayrı olabilir */
  const viewBuffer = uniform(3 * ALIGN);
  const viewGroup = bind(0, viewBuffer, 32);
  let colorData = new Float32Array(0);
  let colorBuffer: GPUBuffer | null = null;
  let colorGroup: GPUBindGroup;
  let msaa: GPUTexture | null = null;

  /** çizim, düzenlemede eklenenler, bindirme (arazi) */
  const scenes: (Scene | null)[] = [null, null, null];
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

  const load = (k: number, d: Drawing | null) => {
    const old = scenes[k];
    if (old) Object.values(old.pages).flat().forEach((b) => b.destroy());
    const points = d && sortPoints(d);
    scenes[k] = d && points && { drawing: d, points, pages: { fill: upload(d.triangles), line: upload(d.segments), point: upload(points.xy) } };
  };

  const write = (kind: Draw["kind"], page: number, first: number, data: Float32Array<ArrayBuffer>) =>
    device.queue.writeBuffer(scenes[0]!.pages[kind][page], first * STRIDE[kind], data.buffer, data.byteOffset, data.byteLength);

  let alive = true;
  void device.lost.then((e) => {
    if (!alive) return;
    console.warn("WebGPU", e.reason, e.message);
    onLost();
  });

  return {
    kind: "WebGPU",
    load(d) {
      load(0, d);
      hidden = NOTHING;
    },
    hide(h) {
      const s = scenes[0];
      if (s) patch(s.drawing, s.points, hidden, h, write);
      hidden = h;
    },
    additions: (d) => load(1, d),
    overlay: (d) => load(2, d),
    draw(v, visible) {
      resize(canvas, v);
      if (msaa?.width !== canvas.width || msaa.height !== canvas.height) {
        msaa?.destroy();
        msaa = device.createTexture({ size: [canvas.width, canvas.height], format, sampleCount: 4, usage: GPUTextureUsage.RENDER_ATTACHMENT });
      }
      const enc = device.createCommandEncoder();
      const [r, g, b] = rgbOf("canvas");
      const pass = enc.beginRenderPass({
        colorAttachments: [{
          view: msaa.createView(), resolveTarget: ctx.getCurrentTexture().createView(),
          loadOp: "clear", storeOp: "discard", clearValue: { r, g, b, a: 1 },
        }],
      });
      if (scenes.some(Boolean)) {
        const draws = scenes.flatMap((s, k) => (s ? plan(s.drawing, s.points, k === 2 ? null : visible, v).map((d) => ({ ...d, k, pages: s.pages })) : []));
        const need = Math.max(1, draws.length) * ALIGN;
        if (!colorBuffer || colorBuffer.size < need) {
          colorBuffer?.destroy();
          colorBuffer = uniform(need * 2);
          colorGroup = bind(1, colorBuffer, 16);
          colorData = new Float32Array((need * 2) / 4);
        }
        draws.forEach((d, i) => colorData.set([...rgb(d.color), 1], (i * ALIGN) / 4));
        device.queue.writeBuffer(colorBuffer, 0, colorData, 0, need / 4);
        const [w, h] = [2 / v.width, 2 / v.height];
        scenes.forEach((s, k) => s && device.queue.writeBuffer(viewBuffer, k * ALIGN, new Float32Array([...splitCenter(s.drawing, v), w * v.scale, h * v.scale, w * POINT_HALF, h * POINT_HALF])));
        let [scene, current] = [-1, ""];
        draws.forEach((d, i) => {
          if (d.kind !== current) pass.setPipeline(pipelines[(current = d.kind) as typeof d.kind]);
          if (d.k !== scene) pass.setBindGroup(0, viewGroup, [(scene = d.k) * ALIGN]);
          pass.setBindGroup(1, colorGroup, [i * ALIGN]);
          eachPage(d.first, d.count, STRIDE[d.kind], (page, first, count) => {
            pass.setVertexBuffer(0, d.pages[d.kind][page]);
            if (d.kind === "point") pass.draw(4, count, 0, first);
            else {
              const n = STRIDE[d.kind] / 8;
              pass.draw(count * n, 1, first * n);
            }
          });
        });
      }
      pass.end();
      device.queue.submit([enc.finish()]);
    },
    destroy() {
      alive = false;
      device.destroy();
      canvas.remove();
    },
  };
}
