import type { Drawing } from "../drawing/wire";
import { rgbOf } from "../ui/theme";
import { Strokes } from "./curves";
import { eachPage, matrix, NOTHING, PAGE_BYTES, patch, plan, POINT_HALF, ready, SCENE, SCENES, splitCenter, STRIDE, stored, STROKES, type Hidden, type Ready, type Stored } from "./plan";
import { area, resize, type Renderer } from "./renderer";

const PROJECT = `uniform vec4 center; uniform vec4 turn;
vec2 project(vec2 p) { vec2 d = (p - center.xy) - center.zw; return vec2(d.x * turn.x + d.y * turn.z, d.x * turn.y + d.y * turn.w); }`;
const VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec2 p;
uniform vec2 mark;
${PROJECT}
const vec2 o[4] = vec2[4](vec2(-1, 0), vec2(1, 0), vec2(0, -1), vec2(0, 1));
void main() { gl_Position = vec4(project(p) + o[gl_VertexID & 3] * mark, 0, 1); }`;
/** Kalın çizgi: parça başına dörtgen, uçlarda yarım kalınlık taşar. Gizlenen (sıfır boylu) parça çizilmez. */
const WIDE = `#version 300 es
precision highp float;
layout(location = 0) in vec2 a;
layout(location = 1) in vec2 b;
uniform vec2 px; uniform float width;
${PROJECT}
void main() {
  vec2 s = project(a) / px, e = project(b) / px, d = e - s;
  float l = length(d);
  if (a == b) { gl_Position = vec4(2, 2, 0, 1); return; }
  d = l > 0.0 ? d / l : vec2(1, 0);
  bool end = (gl_VertexID & 2) != 0;
  vec2 q = (end ? e : s) + (d * (end ? 1.0 : -1.0) + vec2(-d.y, d.x) * ((gl_VertexID & 1) != 0 ? 1.0 : -1.0)) * width * 0.5;
  gl_Position = vec4(q * px, 0, 1);
}`;
const FRAGMENT = `#version 300 es
precision mediump float;
uniform vec4 color; out vec4 c;
void main() { c = vec4(color.rgb * color.a, color.a); }`;
const PICTURE = `#version 300 es
out vec2 t;
void main() { t = vec2(gl_VertexID & 1, gl_VertexID >> 1); gl_Position = vec4(t * 2.0 - 1.0, 0, 1); t.y = 1.0 - t.y; }`;
const SAMPLE = `#version 300 es
precision mediump float;
in vec2 t; uniform sampler2D image; out vec4 c;
void main() { c = texture(image, t); }`;

interface Loaded { ready: Ready; pages: Record<Stored, WebGLBuffer[]> }

export async function createWebGl(canvas: HTMLCanvasElement, onLost: () => void): Promise<Renderer | null> {
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: false, powerPreference: "high-performance" });
  if (!gl) return null;
  const link = (vertex: string, fragment: string) => {
    const program = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      gl.attachShader(program, s);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? "link");
    const u = (n: string) => gl.getUniformLocation(program, n);
    return { program, center: u("center"), turn: u("turn"), mark: u("mark"), color: u("color"), px: u("px"), width: u("width") };
  };
  const [thin, wide, picture] = [link(VERTEX, FRAGMENT), link(WIDE, FRAGMENT), link(PICTURE, SAMPLE)];
  const texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, texture);
  for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]] as const) gl.texParameteri(gl.TEXTURE_2D, k, v);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  const strokeBuffer = gl.createBuffer();

  const scenes: (Loaded | null)[] = Array.from({ length: SCENES }, () => null);
  let hidden: Hidden = NOTHING;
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
  const write = (kind: Stored, page: number, first: number, data: Float32Array) => {
    gl.bindBuffer(gl.ARRAY_BUFFER, scenes[SCENE.drawing]!.pages[kind][page]);
    gl.bufferSubData(gl.ARRAY_BUFFER, first * STRIDE[kind], data);
  };

  const lost = (e: Event) => {
    e.preventDefault();
    onLost();
  };
  canvas.addEventListener("webglcontextlost", lost);

  return {
    kind: "WebGL2",
    load(k, d: Drawing | null) {
      const old = scenes[k];
      if (old) Object.values(old.pages).flat().forEach((b) => gl.deleteBuffer(b));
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
      const strokes = new Strokes();
      const list = scenes.map((s) => s?.ready ?? null);
      const draws = p.panes.map((_, i) => plan(list, i, p, rgbOf("select"), strokes));
      if (strokes.count) {
        gl.bindBuffer(gl.ARRAY_BUFFER, strokeBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, strokes.data.subarray(0, strokes.count * 4), gl.STREAM_DRAW);
      }
      gl.clearColor(...p.ground, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enableVertexAttribArray(0);
      p.panes.forEach(({ view: v }, i) => {
        const [x, y, w, h] = area(v);
        gl.viewport(x, canvas.height - y - h, w, h);
        const px = [2 / v.width, 2 / v.height] as const;
        for (const u of [thin, wide]) {
          gl.useProgram(u.program);
          gl.uniform4f(u.turn, ...matrix(v));
          gl.uniform2f(u.px, ...px);
        }
        let used = "";
        for (const d of draws[i]) {
          if (d.kind === "image") {
            gl.useProgram(picture.program);
            gl.disableVertexAttribArray(0);
            gl.disableVertexAttribArray(1);
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, d.canvas);
            gl.enable(gl.BLEND);
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
            gl.disable(gl.BLEND);
            gl.enableVertexAttribArray(0);
            used = "";
            continue;
          }
          const u = d.kind === "wide" ? wide : thin;
          const key = `${d.kind === "wide"} ${d.scene}`;
          if (key !== used) {
            used = key;
            gl.useProgram(u.program);
            gl.uniform4f(u.center, ...splitCenter(d.scene === STROKES ? null : scenes[d.scene]!.ready.drawing, v));
            if (u === wide) gl.enableVertexAttribArray(1);
            else gl.disableVertexAttribArray(1);
          }
          gl.uniform4f(u.color, ...d.color, d.alpha);
          if (d.alpha < 1) gl.enable(gl.BLEND);
          const pages = d.scene === STROKES ? [strokeBuffer] : scenes[d.scene]!.pages[stored(d.kind)];
          if (u === wide) gl.uniform1f(u.width, d.px);
          else gl.uniform2f(u.mark, d.kind === "point" ? px[0] * POINT_HALF : 0, d.kind === "point" ? px[1] * POINT_HALF : 0);
          eachPage(d.first, d.count, STRIDE[d.kind], (page, first, count) => {
            gl.bindBuffer(gl.ARRAY_BUFFER, pages[page]);
            // WebGL2'de ilk örnek (baseInstance) yok: konum tampon başlangıcıyla verilir
            if (d.kind === "wide") {
              gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 16, first * 16);
              gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 16, first * 16 + 8);
              gl.vertexAttribDivisor(0, 1);
              gl.vertexAttribDivisor(1, 1);
              gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
              return;
            }
            const isPoint = d.kind === "point";
            gl.vertexAttribDivisor(0, isPoint ? 1 : 0);
            gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 8, isPoint ? first * 8 : 0);
            const n = STRIDE[d.kind] / 8;
            if (isPoint) gl.drawArraysInstanced(gl.LINES, 0, 4, count);
            else gl.drawArrays(d.kind === "line" ? gl.LINES : gl.TRIANGLES, first * n, count * n);
          });
          if (d.alpha < 1) gl.disable(gl.BLEND);
        }
      });
    },
    destroy() {
      canvas.removeEventListener("webglcontextlost", lost);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
      canvas.remove();
    },
  };
}
