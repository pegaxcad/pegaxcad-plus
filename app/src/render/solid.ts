import { Part, type Scene } from "../drawing/scene";
import { rgbOf } from "../ui/theme";
import { rgb } from "./plan";

export type V3 = [number, number, number];
const add = (a: V3, b: V3, k = 1): V3 => [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: V3): V3 => {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/** Bakış: `eye` noktasından `to` noktasına. Yükseklikler abartılmış, yerel koordinattadır; yukarı +z. */
export interface Look { eye: V3; to: V3; fov: number; near: number; far: number }
/** Bakışın birim eksenleri. */
export function axes(l: Look): { forward: V3; right: V3; up: V3 } {
  const forward = unit(add(l.to, l.eye, -1));
  const right = unit(cross(forward, [0, 0, 1]));
  return { forward, right, up: cross(right, forward) };
}
/** Ekrandaki (−1…1) yerden geçen ışının, `forward` boyunca birim ilerleyen yönü. */
export function ray(l: Look, aspect: number, x: number, y: number): V3 {
  const { forward, right, up } = axes(l);
  const h = Math.tan(l.fov / 2);
  return add(add(forward, right, x * h * aspect), up, y * h);
}
/** Sütun sıralı izdüşüm × bakış matrisi. */
export function matrix(l: Look, aspect: number): Float32Array<ArrayBuffer> {
  const { forward: f, right: r, up: u } = axes(l);
  const [sy, k] = [1 / Math.tan(l.fov / 2), 1 / (l.near - l.far)];
  const sx = sy / aspect;
  const [a, b] = [(l.far + l.near) * k, 2 * l.far * l.near * k];
  const m = new Float32Array(16);
  for (let i = 0; i < 3; i++) m.set([sx * r[i], sy * u[i], -a * f[i], f[i]], 4 * i);
  m.set([-sx * dot(r, l.eye), -sy * dot(u, l.eye), a * dot(f, l.eye) + b, -dot(f, l.eye)], 12);
  return m;
}

/** Yörünge bakışı: bakılan yer (yerel, gerçek kot), uzaklık, kuzeyden saat yönünde bakış yönü ve yataydan aşağı açı (derece). */
export interface Orbit { to: V3; far: number; turn: number; tilt: number }
/** `scale`: düşey abartma, `reach`: sahnenin boyu. */
export function orbitLook(o: Orbit, scale: number, reach: number): Look {
  const [turn, tilt] = [(o.turn * Math.PI) / 180, (o.tilt * Math.PI) / 180];
  const to: V3 = [o.to[0], o.to[1], o.to[2] * scale];
  const flat = Math.cos(tilt) * o.far;
  const eye: V3 = [to[0] - Math.sin(turn) * flat, to[1] - Math.cos(turn) * flat, to[2] + Math.sin(tilt) * o.far];
  return { eye, to, fov: Math.PI / 4, near: Math.max(o.far / 200, 0.1), far: o.far + reach * scale };
}

export type Paint = "height" | "slope" | "plain";
export interface Show {
  paint: Paint;
  /** düşey abartma */
  scale: number;
  /** eşyükselti aralığı; 0 ise yok */
  contour: number;
  lines: boolean;
  reference: boolean;
  pipes: boolean;
  /** zemin saydam: altındaki borular görünür */
  through: boolean;
}

const VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec3 p;
uniform mat4 m; uniform float lift;
out vec3 at; out float depth;
void main() { at = p; gl_Position = m * vec4(p.xy, p.z * lift, 1); depth = gl_Position.w; }`;
// yüzeyin normali türevden bulunur: her üçgen kendi düzlemiyle ışıklanır
const FRAGMENT = `#version 300 es
precision highp float;
in vec3 at; in float depth;
uniform int mode; uniform vec4 color; uniform vec3 ramp[4]; uniform vec2 range; uniform float lift, contour, base; uniform vec3 eye;
out vec4 c;
const vec3 sun = normalize(vec3(-0.5, 0.6, 0.8));
void main() {
  if (mode == 3) { uint v = floatBitsToUint(depth); c = vec4(uvec4(v, v >> 8, v >> 16, v >> 24) & 255u) / 255.0; return; }
  if (mode == 2) { c = color; return; }
  vec3 q = vec3(at.xy, at.z * lift);
  vec3 n = normalize(cross(dFdx(q), dFdy(q)));
  if (dot(n, eye - q) < 0.0) n = -n;
  vec3 k = color.rgb;
  if (mode == 1) {
    if (range.y > range.x) {
      float f = clamp((at.z - range.x) / (range.y - range.x), 0.0, 1.0) * 3.0;
      k = mix(ramp[int(min(f, 2.0))], ramp[int(min(f, 2.0)) + 1], f - min(floor(f), 2.0));
    } else if (range.y < range.x) {
      vec3 g = cross(dFdx(at), dFdy(at));
      float s = length(g.xy) / max(abs(g.z), 1e-9);
      k = ramp[s < 0.05 ? 0 : s < 0.15 ? 1 : s < 0.3 ? 2 : 3];
    }
  }
  k *= 0.45 + 0.55 * max(dot(n, sun), 0.0) + 0.08 * max(n.z, 0.0);
  if (mode == 1 && contour > 0.0) {
    float v = (at.z + base) / contour, w = max(fwidth(v), 1e-9);
    float gap = abs(fract(v - 0.5) - 0.5) / w;
    float major = abs(fract(v / 5.0 - 0.5) - 0.5) * 5.0 / w;
    // çizgiler birbirine girecek kadar sıksa solar
    float fade = clamp(1.5 - 3.0 * w, 0.0, 1.0);
    k = mix(k, vec3(0.04), fade * max(0.35 * (1.0 - smoothstep(0.4, 1.2, gap)), 0.6 * (1.0 - smoothstep(0.8, 1.8, major))));
  }
  c = vec4(k, color.a);
}`;

/** Zeminin yükseklik (koyudan açığa) ve eğim renkleri, sırayla. */
export const RAMP = { height: ["height-0", "height-1", "height-2", "height-3"], slope: ["slope-0", "slope-1", "slope-2", "slope-3"], plain: [] } as const;
const COLOR: Record<number, string> = {
  [Part.ground]: "solid-ground", [Part.reference]: "solid-reference", [Part.platform]: "solid-road", [Part.cut]: "solid-cut", [Part.fill]: "solid-fill",
  [Part.sewer]: "solid-sewer", [Part.storm]: "solid-storm", [Part.water]: "solid-water", [Part.manhole]: "solid-manhole",
};
const THROUGH = 0.35;

export class SolidRenderer {
  private readonly at: (name: string) => WebGLUniformLocation | null;
  private meshes: { part: number; color: number; count: number; vao: WebGLVertexArrayObject; buffers: WebGLBuffer[] }[] = [];
  private scene: Scene | null = null;
  private readonly probe: WebGLFramebuffer;

  static create(canvas: HTMLCanvasElement): SolidRenderer | null {
    const gl = canvas.getContext("webgl2", { antialias: true, alpha: false, powerPreference: "high-performance" });
    return gl && new SolidRenderer(gl, canvas);
  }
  private constructor(private readonly gl: WebGL2RenderingContext, private readonly canvas: HTMLCanvasElement) {
    const program = gl.createProgram();
    for (const [type, src] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      gl.attachShader(program, s);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(program) ?? "link");
    gl.useProgram(program);
    const names = new Map<string, WebGLUniformLocation | null>();
    this.at = (n) => (names.has(n) || names.set(n, gl.getUniformLocation(program, n)), names.get(n)!);
    // imlecin altındaki uzaklık tek piksellik hedefe yazılıp okunur
    this.probe = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.probe);
    const [color, depth] = [gl.createRenderbuffer(), gl.createRenderbuffer()];
    gl.bindRenderbuffer(gl.RENDERBUFFER, color);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, 1, 1);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, color);
    gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, 1, 1);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.disable(gl.DITHER);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  load(s: Scene | null) {
    const { gl } = this;
    for (const m of this.meshes) {
      gl.deleteVertexArray(m.vao);
      m.buffers.forEach((b) => gl.deleteBuffer(b));
    }
    this.scene = s;
    this.meshes = (s?.meshes ?? []).filter((m) => m.index.length).map(({ part, color, points, index }) => {
      const vao = gl.createVertexArray();
      gl.bindVertexArray(vao);
      const buffers = [gl.createBuffer(), gl.createBuffer()];
      gl.bindBuffer(gl.ARRAY_BUFFER, buffers[0]);
      gl.bufferData(gl.ARRAY_BUFFER, points, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers[1]);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW);
      return { part, color, count: index.length, vao, buffers };
    });
    gl.bindVertexArray(null);
  }

  private visible(part: number, s: Show) {
    return part === Part.lines ? s.lines : part === Part.reference ? s.reference : part >= Part.sewer && part <= Part.manhole ? s.pipes : true;
  }
  private setup(l: Look, s: Show, aspect: number) {
    const { gl } = this;
    gl.uniformMatrix4fv(this.at("m"), false, matrix(l, aspect));
    gl.uniform1f(this.at("lift"), s.scale);
    gl.uniform3f(this.at("eye"), ...l.eye);
  }

  draw(l: Look, s: Show, width: number, height: number, ratio: number) {
    const { gl, canvas, scene } = this;
    const [w, h] = [Math.max(1, Math.round(width * ratio)), Math.max(1, Math.round(height * ratio))];
    if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
    gl.viewport(0, 0, w, h);
    gl.clearColor(...rgbOf("canvas"), 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (!scene) return;
    this.setup(l, s, w / h);
    gl.uniform1f(this.at("contour"), s.contour);
    gl.uniform1f(this.at("base"), s.contour ? scene.origin[2] % (5 * s.contour) : 0);
    const colors = RAMP[s.paint].flatMap(rgbOf);
    if (colors.length) gl.uniform3fv(this.at("ramp"), colors);
    const [low, high] = [scene.min[2], scene.max[2]];
    // uçları ters aralık: eğim; eşit: tek renk
    gl.uniform2f(this.at("range"), ...((s.paint === "height" ? [low, Math.max(high, low + 1e-3)] : s.paint === "slope" ? [1, 0] : [0, 0]) as [number, number]));
    // yüzeyler çizgilerin biraz arkasında kalır
    gl.polygonOffset(1, 2);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    // saydam zemin derinlik yazmaz; borular ondan sonra kendi renginde çizilir
    const glass = (part: number) => part === Part.reference || (part === Part.ground && s.through);
    const pass = (part: number) => (glass(part) ? 1 : part >= Part.sewer && part <= Part.manhole ? 2 : 0);
    for (let k = 0; k < 3; k++) {
      (k === 1 ? gl.enable : gl.disable).call(gl, gl.BLEND);
      gl.depthMask(k !== 1);
      for (const m of this.meshes) {
        if (!this.visible(m.part, s) || pass(m.part) !== k) continue;
        const line = m.part >= Part.lines;
        gl.uniform1i(this.at("mode"), line ? 2 : m.part === Part.ground ? 1 : 0);
        gl.uniform4f(this.at("color"), ...(m.color ? rgb(m.color) : rgbOf(COLOR[m.part])), k === 1 ? THROUGH : 1);
        gl.bindVertexArray(m.vao);
        gl.drawElements(line ? gl.LINES : gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0);
      }
    }
    gl.disable(gl.POLYGON_OFFSET_FILL);
  }

  /** Ekrandaki (CSS pikseli) yerde görünen yüzeyin noktası, gerçek kotuyla yerel; boşlukta null. */
  pick(l: Look, s: Show, width: number, height: number, x: number, y: number): V3 | null {
    const { gl, scene } = this;
    if (!scene || !width || !height) return null;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.probe);
    gl.viewport(-Math.floor(x), -Math.floor(height - y), width, height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    this.setup(l, s, width / height);
    gl.uniform1i(this.at("mode"), 3);
    for (const m of this.meshes) {
      if (m.part >= Part.lines || m.part === Part.reference || !this.visible(m.part, s)) continue;
      gl.bindVertexArray(m.vao);
      gl.drawElements(gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0);
    }
    const out = new Uint8Array(4);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, out);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const depth = new Float32Array(out.buffer)[0];
    if (!(depth > 0)) return null;
    // okunan pikselin ortası
    const d = ray(l, width / height, (2 * (Math.floor(x) + 0.5)) / width - 1, (2 * (Math.floor(height - y) + 0.5)) / height - 1);
    const p = add(l.eye, d, depth);
    return [p[0], p[1], p[2] / s.scale];
  }

  destroy() {
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
}
