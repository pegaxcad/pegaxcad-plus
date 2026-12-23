import type { Drawing } from "../drawing/wire";
import { BACKGROUND, eachPage, PAGE_BYTES, plan, POINT_HALF, rgb, sortPoints, splitCenter, STRIDE, type PointRuns } from "./plan";
import { resize, type Renderer } from "./renderer";

const VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec2 p;
uniform vec4 center; uniform vec2 scale; uniform vec2 mark;
const vec2 o[4] = vec2[4](vec2(-1, 0), vec2(1, 0), vec2(0, -1), vec2(0, 1));
void main() { gl_Position = vec4(((p - center.xy) - center.zw) * scale + o[gl_VertexID & 3] * mark, 0, 1); }`;

const FRAGMENT = `#version 300 es
precision mediump float;
uniform vec3 color; out vec4 c;
void main() { c = vec4(color, 1); }`;

export async function createWebGl(canvas: HTMLCanvasElement, onLost: () => void): Promise<Renderer | null> {
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: false, powerPreference: "high-performance" });
  if (!gl) return null;
  const program = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    gl.attachShader(program, s);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? "link");
  gl.useProgram(program);
  gl.enableVertexAttribArray(0);
  const u = (n: string) => gl.getUniformLocation(program, n);
  const [center, scale, mark, color] = [u("center"), u("scale"), u("mark"), u("color")];

  let drawing: Drawing | null = null;
  let points: PointRuns;
  let pages = { fill: [] as WebGLBuffer[], line: [] as WebGLBuffer[], point: [] as WebGLBuffer[] };
  const upload = (a: Float32Array) => {
    const out: WebGLBuffer[] = [];
    for (let at = 0; at < a.length; at += PAGE_BYTES / 4) {
      const b = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.bufferData(gl.ARRAY_BUFFER, a.subarray(at, at + PAGE_BYTES / 4), gl.STATIC_DRAW);
      out.push(b);
    }
    return out;
  };

  const lost = (e: Event) => {
    e.preventDefault();
    onLost();
  };
  canvas.addEventListener("webglcontextlost", lost);

  return {
    kind: "WebGL2",
    load(d) {
      Object.values(pages).flat().forEach((b) => gl.deleteBuffer(b));
      drawing = d;
      if (!d) return void (pages = { fill: [], line: [], point: [] });
      points = sortPoints(d);
      pages = { fill: upload(d.triangles), line: upload(d.segments), point: upload(points.xy) };
    },
    draw(v, visible) {
      resize(canvas, v);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(...BACKGROUND, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      if (!drawing) return;
      const [w, h] = [2 / v.width, 2 / v.height];
      gl.uniform4f(center, ...splitCenter(drawing, v));
      gl.uniform2f(scale, w * v.scale, h * v.scale);
      for (const d of plan(drawing, points, visible, v)) {
        const isPoint = d.kind === "point";
        gl.uniform3f(color, ...rgb(d.color));
        gl.uniform2f(mark, isPoint ? w * POINT_HALF : 0, isPoint ? h * POINT_HALF : 0);
        gl.vertexAttribDivisor(0, isPoint ? 1 : 0);
        eachPage(d.first, d.count, STRIDE[d.kind], (page, first, count) => {
          gl.bindBuffer(gl.ARRAY_BUFFER, pages[d.kind][page]);
          // WebGL2'de ilk örnek (baseInstance) yok: konum tampon başlangıcıyla verilir
          gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 8, isPoint ? first * 8 : 0);
          const n = STRIDE[d.kind] / 8;
          if (isPoint) gl.drawArraysInstanced(gl.LINES, 0, 4, count);
          else gl.drawArrays(d.kind === "line" ? gl.LINES : gl.TRIANGLES, first * n, count * n);
        });
      }
    },
    destroy() {
      canvas.removeEventListener("webglcontextlost", lost);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
      canvas.remove();
    },
  };
}
