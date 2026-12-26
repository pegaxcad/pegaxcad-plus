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

/** Dünya (yerel, gerçek kot) noktasının ekrandaki yeri, CSS pikseli; bakışın arkasındaysa null. */
export function project(l: Look, scale: number, width: number, height: number, p: V3): { x: number; y: number } | null {
  const { forward, right, up } = axes(l);
  const d = add([p[0], p[1], p[2] * scale], l.eye, -1);
  const [z, h] = [dot(d, forward), Math.tan(l.fov / 2)];
  if (z <= l.near) return null;
  return { x: (width / 2) * (1 + dot(d, right) / (z * h * (width / height))), y: (height / 2) * (1 - dot(d, up) / (z * h)) };
}

/** Kesit düzlemi, yerel: hattın köşeleri ve hat boyunca kotlar (yüzey dışında NaN). */
export interface Plane { path: [number, number][]; ground: Float32Array<ArrayBuffer>; reference: Float32Array<ArrayBuffer>; low: number; high: number; /** imlecin gösterdiği nokta */ mark: V3 | null }

export type Paint = "height" | "slope" | "difference" | "plain";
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
  /** gölgelendirme; kapalıyken renkler ölçektekinin aynısıdır */
  light: boolean;
  /** üçgen kenarları */
  edges: boolean;
  /** çizimdeki 3B yüzler ve kotlu çizgiler */
  objects: boolean;
  buildings: boolean;
  /** kazı–dolgu farkının eşik aralığı, m */
  step: number;
  /** iki noktalı kesit düzleminin bakan tarafı gizlenir */
  clip: boolean;
  /** seyreltilmiş zemin (görünüm dönerken) */
  coarse: boolean;
}
/** Farkın sınıfı: 0–2 kazı (derinden sığa), 3 farksız, 4–6 dolgu. Eşikler `step`'in 1/10, 1 ve 2 katı. */
export const SAME = 0.1;

const VERTEX = `#version 300 es
precision highp float;
layout(location = 0) in vec3 p;
layout(location = 1) in float value;
uniform mat4 m; uniform float lift;
out vec3 at; out float depth, gap;
void main() { at = p; gap = value; gl_Position = m * vec4(p.xy, p.z * lift, 1); depth = gl_Position.w; }`;
// yüzeyin normali türevden bulunur: her üçgen kendi düzlemiyle ışıklanır
const FRAGMENT = `#version 300 es
precision highp float;
in vec3 at; in float depth, gap;
uniform int mode; uniform vec4 color; uniform vec3 ramp[4]; uniform vec2 range; uniform float lift, contour, base; uniform vec3 eye;
uniform vec3 bands[7]; uniform float limit; uniform bool light; uniform vec4 cut;
out vec4 c;
const vec3 sun = normalize(vec3(-0.5, 0.6, 0.8));
void main() {
  if (cut.w > 0.0 && dot(cut.xy, at.xy) > cut.z) discard;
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
  if (mode == 4) {
    float d = abs(gap);
    int far = d <= limit * 0.1 ? 0 : d <= limit ? 1 : d <= 2.0 * limit ? 2 : 3;
    k = bands[gap > 0.0 ? 3 - far : 3 + far];
  }
  if (light || (mode != 1 && mode != 4)) k *= 0.45 + 0.55 * max(dot(n, sun), 0.0) + 0.08 * max(n.z, 0.0);
  if ((mode == 1 || mode == 4) && contour > 0.0) {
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
export const RAMP = { height: ["height-0", "height-1", "height-2", "height-3"], slope: ["slope-0", "slope-1", "slope-2", "slope-3"], difference: ["diff-0", "diff-1", "diff-2", "diff-3", "diff-4", "diff-5", "diff-6"], plain: [] } as const;
const COLOR: Record<number, string> = {
  [Part.ground]: "solid-ground", [Part.reference]: "solid-reference", [Part.platform]: "solid-road", [Part.cut]: "solid-cut", [Part.fill]: "solid-fill",
  [Part.sewer]: "solid-sewer", [Part.storm]: "solid-storm", [Part.water]: "solid-water", [Part.manhole]: "solid-manhole", [Part.building]: "solid-building", [Part.difference]: "solid-ground",
};
const THROUGH = 0.35;
/** Bundan çok üçgenli zemin, dönerken seyreltilebilir. */
export const HEAVY = 100_000;
/** Seyreltmenin ızgarası: uzun kenar boyunca hücre. */
const CELLS = 220;

/** Üçgenlerin kenarları, her biri bir kez. */
function edgesOf(index: Uint32Array, n: number): Uint32Array<ArrayBuffer> {
  const keys = new Float64Array(index.length);
  for (let i = 0; i < index.length; i += 3) for (let k = 0; k < 3; k++) {
    const [a, b] = [index[i + k], index[i + ((k + 1) % 3)]];
    keys[i + k] = Math.min(a, b) * n + Math.max(a, b);
  }
  keys.sort();
  const out = new Uint32Array(2 * keys.length);
  let m = 0;
  for (let i = 0; i < keys.length; i++) {
    if (i && keys[i] === keys[i - 1]) continue;
    out[m++] = Math.floor(keys[i] / n);
    out[m++] = keys[i] % n;
  }
  return out.slice(0, m);
}
/** Her hücrenin köşeleri tek köşede toplanır; o köşe yüzeyin gerçek bir köşesidir. */
function thinned({ points, index }: { points: Float32Array; index: Uint32Array }, s: Scene): Uint32Array<ArrayBuffer> {
  const cell = Math.max(s.max[0] - s.min[0], s.max[1] - s.min[1], 1e-6) / CELLS;
  const wide = CELLS + 2;
  const first = new Int32Array(wide * wide).fill(-1);
  const to = new Uint32Array(points.length / 3);
  for (let v = 0; v < to.length; v++) {
    const k = Math.floor((points[3 * v + 1] - s.min[1]) / cell) * wide + Math.floor((points[3 * v] - s.min[0]) / cell);
    if (first[k] < 0) first[k] = v;
    to[v] = first[k];
  }
  const out = new Uint32Array(index.length);
  let m = 0;
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, c] = [to[index[i]], to[index[i + 1]], to[index[i + 2]]];
    if (a !== b && b !== c && c !== a) (out[m++] = a), (out[m++] = b), (out[m++] = c);
  }
  return out.slice(0, m);
}

interface Loaded { part: number; color: number; count: number; vao: WebGLVertexArrayObject; buffers: WebGLBuffer[] }
type PlanePart = Loaded & { kind: "wall" | "sheet" | "ground" | "reference" | "frame" | "mark" };

const isLine = (part: number) => part === Part.lines || part === Part.marks || part === Part.edges;

export class SolidRenderer {
  private readonly at: (name: string) => WebGLUniformLocation | null;
  private meshes: Loaded[] = [];
  /** istenince kurulan ağlar: üçgen kenarları, seyreltilmiş zemin */
  private readonly extra = new Map<"edges" | "coarse", Loaded>();
  private plane: { path: [number, number][]; parts: PlanePart[] } | null = null;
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

  /** `points`: nokta dizisi ya da başka bir ağın nokta tamponu. */
  private upload(part: number, color: number, points: Float32Array<ArrayBuffer> | WebGLBuffer, index: Uint32Array<ArrayBuffer>, values?: Float32Array<ArrayBuffer>): Loaded {
    const { gl } = this;
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const buffers: WebGLBuffer[] = [];
    const attribute = (at: number, size: number, data: Float32Array<ArrayBuffer> | WebGLBuffer) => {
      if (data instanceof Float32Array) {
        buffers.push(gl.createBuffer());
        gl.bindBuffer(gl.ARRAY_BUFFER, buffers[buffers.length - 1]);
        gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      } else gl.bindBuffer(gl.ARRAY_BUFFER, data);
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, size, gl.FLOAT, false, 0, 0);
    };
    attribute(0, 3, points);
    if (values) attribute(1, 1, values);
    buffers.push(gl.createBuffer());
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers[buffers.length - 1]);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    return { part, color, count: index.length, vao, buffers };
  }
  private drop(list: Iterable<Loaded>) {
    for (const m of list) {
      this.gl.deleteVertexArray(m.vao);
      m.buffers.forEach((b) => this.gl.deleteBuffer(b));
    }
  }

  load(s: Scene | null) {
    this.drop(this.meshes);
    this.drop(this.extra.values());
    this.extra.clear();
    this.scene = s;
    this.meshes = (s?.meshes ?? []).filter((m) => m.index.length).map((m) => this.upload(m.part, m.color, m.points, m.index, m.values));
  }

  /** Kesit düzlemi; `null` kaldırır. */
  section(p: Plane | null) {
    this.drop(this.plane?.parts ?? []);
    this.plane = null;
    if (!p || p.path.length < 2) return;
    const { low, high } = p;
    const parts: PlanePart[] = [];
    const push = (kind: PlanePart["kind"], points: number[], index: number[]) => index.length && parts.push({ kind, ...this.upload(Part.lines, 0, Float32Array.from(points), Uint32Array.from(index)) });
    const strip = (v: Float32Array) => {
      const [line, wall, li, wi]: number[][] = [[], [], [], []];
      for (let i = 0; i < v.length / 3; i++) {
        line.push(v[3 * i], v[3 * i + 1], v[3 * i + 2]);
        wall.push(v[3 * i], v[3 * i + 1], v[3 * i + 2], v[3 * i], v[3 * i + 1], low);
        if (!i || Number.isNaN(v[3 * i + 2] + v[3 * i - 1])) continue;
        li.push(i - 1, i);
        wi.push(2 * i - 2, 2 * i - 1, 2 * i, 2 * i, 2 * i - 1, 2 * i + 1);
      }
      return { line, wall, li, wi };
    };
    const g = strip(p.ground);
    push("wall", g.wall, g.wi);
    push("ground", g.line, g.li);
    const r = strip(p.reference);
    push("reference", r.line, r.li);
    const [sheet, si, fi]: number[][] = [[], [], []];
    p.path.forEach(([x, y], i) => {
      sheet.push(x, y, low, x, y, high);
      fi.push(2 * i, 2 * i + 1);
      if (!i) return;
      si.push(2 * i - 2, 2 * i - 1, 2 * i, 2 * i, 2 * i - 1, 2 * i + 1);
      fi.push(2 * i - 2, 2 * i, 2 * i - 1, 2 * i + 1);
    });
    push("sheet", sheet, si);
    push("frame", sheet, fi);
    if (p.mark) push("mark", [p.mark[0], p.mark[1], low, p.mark[0], p.mark[1], high], [0, 1]);
    this.plane = { path: p.path, parts };
  }

  /** İstenince kurulan ağ; zemin yoksa `undefined`. */
  private made(kind: "edges" | "coarse"): Loaded | undefined {
    const [old, s] = [this.extra.get(kind), this.scene];
    const [mesh, loaded] = [s?.meshes.find((m) => m.part === Part.ground), this.meshes.find((m) => m.part === Part.ground)];
    if (old || !s || !mesh || !loaded) return old;
    const m = this.upload(Part.ground, 0, loaded.buffers[0], kind === "edges" ? edgesOf(mesh.index, mesh.points.length / 3) : thinned(mesh, s));
    this.extra.set(kind, m);
    return m;
  }

  private visible(part: number, s: Show) {
    return part === Part.lines ? s.lines : part === Part.reference ? s.reference : part >= Part.sewer && part <= Part.manhole ? s.pipes
      : part === Part.faces || part === Part.edges ? s.objects : part === Part.building ? s.buildings : part === Part.difference ? s.paint === "difference" : true;
  }
  private setup(l: Look, s: Show, aspect: number) {
    const { gl } = this;
    gl.uniformMatrix4fv(this.at("m"), false, matrix(l, aspect));
    gl.uniform1f(this.at("lift"), s.scale);
    gl.uniform3f(this.at("eye"), ...l.eye);
    // bakan taraf gizlenir: kesilen yüz karşıdan görünür
    const line = s.clip && this.plane?.path.length === 2 ? this.plane.path : null;
    if (!line) return gl.uniform4f(this.at("cut"), 0, 0, 0, 0);
    const [[x, y], [x1, y1]] = line;
    const l1 = Math.hypot(x1 - x, y1 - y) || 1;
    const [nx, ny] = [(y1 - y) / l1, (x - x1) / l1];
    const sign = nx * (l.eye[0] - x) + ny * (l.eye[1] - y) < 0 ? -1 : 1;
    gl.uniform4f(this.at("cut"), sign * nx, sign * ny, sign * (nx * x + ny * y), 1);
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
    if (colors.length) gl.uniform3fv(this.at(s.paint === "difference" ? "bands" : "ramp"), colors);
    gl.uniform1i(this.at("light"), Number(s.light));
    gl.uniform1f(this.at("limit"), s.step);
    const [low, high] = [scene.min[2], scene.max[2]];
    // uçları ters aralık: eğim; eşit: tek renk
    gl.uniform2f(this.at("range"), ...((s.paint === "height" ? [low, Math.max(high, low + 1e-3)] : s.paint === "slope" ? [1, 0] : [0, 0]) as [number, number]));
    gl.enable(gl.POLYGON_OFFSET_FILL);
    // saydam zemin derinlik yazmaz; borular ondan sonra kendi renginde çizilir
    const glass = (part: number) => part === Part.reference || (part === Part.ground && s.through);
    const pass = (part: number) => (glass(part) ? 1 : part >= Part.sewer && part <= Part.manhole ? 2 : 0);
    for (let k = 0; k < 3; k++) {
      (k === 1 ? gl.enable : gl.disable).call(gl, gl.BLEND);
      gl.depthMask(k !== 1);
      for (const m of this.meshes) {
        if (!this.visible(m.part, s) || pass(m.part) !== k) continue;
        const line = isLine(m.part);
        // yüzeyler çizgilerin biraz arkasında, zemin de üstündeki fark boyasının arkasında kalır
        gl.polygonOffset(m.part === Part.ground ? 2 : 1, m.part === Part.ground ? 4 : 2);
        gl.uniform1i(this.at("mode"), line ? 2 : m.part === Part.ground ? 1 : m.part === Part.difference ? 4 : 0);
        gl.uniform4f(this.at("color"), ...(m.color ? rgb(m.color) : rgbOf(COLOR[m.part])), k === 1 ? THROUGH : 1);
        const thin = m.part === Part.ground && s.coarse && m.count > 3 * HEAVY ? this.made("coarse") : undefined;
        gl.bindVertexArray((thin ?? m).vao);
        gl.drawElements(line ? gl.LINES : gl.TRIANGLES, (thin ?? m).count, gl.UNSIGNED_INT, 0);
      }
    }
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.enable(gl.BLEND);
    const edges = s.edges && !(s.coarse && scene.meshes.some((m) => m.part === Part.ground && m.index.length > 3 * HEAVY)) && this.made("edges");
    if (edges) {
      gl.uniform1i(this.at("mode"), 2);
      gl.uniform4f(this.at("color"), ...rgbOf("solid-edge"), 0.55);
      gl.bindVertexArray(edges.vao);
      gl.drawElements(gl.LINES, edges.count, gl.UNSIGNED_INT, 0);
    }
    this.drawPlane(s);
    gl.disable(gl.BLEND);
    gl.depthMask(true);
  }
  private drawPlane(s: Show) {
    const { gl } = this;
    gl.uniform4f(this.at("cut"), 0, 0, 0, 0);
    gl.uniform1i(this.at("mode"), 2);
    const clip = s.clip && this.plane?.path.length === 2;
    const look = { wall: ["solid-earth", 1], sheet: ["select", 0.1], ground: ["select-light", 1], reference: ["solid-reference", 1], frame: ["select", 0.8], mark: ["accent", 1] } as const;
    for (const m of this.plane?.parts ?? []) {
      if (m.kind === "wall" && !clip) continue;
      gl.depthMask(m.kind !== "sheet");
      // kesit yüzü ile saydam düzlem aynı yerdedir, kesit çizgileri ikisinin de önünde kalır
      const back = { sheet: 4, wall: 2 }[m.kind as string] ?? 0;
      gl[back ? "enable" : "disable"](gl.POLYGON_OFFSET_FILL);
      gl.polygonOffset(back, back);
      const [name, alpha] = look[m.kind];
      gl.uniform4f(this.at("color"), ...rgbOf(name), alpha);
      gl.bindVertexArray(m.vao);
      gl.drawElements(m.kind === "wall" || m.kind === "sheet" ? gl.TRIANGLES : gl.LINES, m.count, gl.UNSIGNED_INT, 0);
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
      if (isLine(m.part) || m.part === Part.reference || !this.visible(m.part, s)) continue;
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
