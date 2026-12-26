/** `tema.css`'teki değerlerin tuvale çizen koddaki karşılığı. */
function value(name: string): string {
  // çizim alanı açık temada da koyudur
  const probe = document.body.appendChild(document.createElement("i"));
  probe.className = "dark";
  const v = getComputedStyle(probe).getPropertyValue(`--${name}`).trim();
  probe.remove();
  return v;
}
const read = new Map<string, string>();

/** Tema değişkeni: `color("select")` → `--select`. */
export function theme(name: string): string {
  let v = read.get(name);
  if (v === undefined) read.set(name, (v = value(name)));
  return v;
}
/** `#rrggbb` tema rengi, 0–1 arası bileşenleriyle. */
export function rgbOf(name: string): [number, number, number] {
  const n = parseInt(theme(name).slice(1), 16);
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}
export const uiFont = (px: number, weight = 400) => `${weight} ${px}px ${theme("font")}`;
export const monoFont = (px: number, weight = 400) => `${weight} ${px}px ${theme("mono")}`;

/** Tuval yazıları yazı tipi gelmeden ölçülmesin: arayüz bundan sonra kurulur. */
export const fontsReady = () =>
  Promise.all(["Inter Variable", "JetBrains Mono Variable"].map((f) => document.fonts.load(`12px "${f}"`, "aĞşİ0"))).then(() => {}, () => {});
