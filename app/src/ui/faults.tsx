/**
 * Yakalanmamış hatalar: günlüğe yazılır (`pegax_project::faults`), kısa bir pencereyle söylenir. Düşen parçayı `Guard` yeniden kurar;
 * çizim Rust'ta, arayüzün durumu `App`'te olduğundan ikisi de durur. Pencerenin kökü ayrıdır: `App` düşse de açılır.
 */
import { Component, useEffect, useState, type ErrorInfo, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { t, type MessageKey } from "../i18n";

/** Aynı parça bu süre içinde `MOST` kez düşerse kendiliğinden yeniden kurulmaz. */
const [SPAN, MOST] = [10_000, 3];
/** Zararsız tarayıcı uyarıları. */
const HARMLESS = /ResizeObserver loop/;

interface Fault { id: number; /** kullanıcıya söylenecek */ text: string; part: string; count: number }
let shown: Fault | null = null;
let listen: (f: Fault | null) => void = () => {};
const show = (f: Fault | null) => void ((shown = f), listen(f));
/** `App`'in verdiği iş: çalışmanın kurtarma kopyasını şimdi yazar. */
let copy: (() => Promise<void>) | null = null;
export const rescueWith = (f: () => Promise<void>) => void (copy = f);

/** Günlüğe yazılacak hali: Rust hatasının yalnız kodu, ötekilerin iletisi ve izi. İçeriği Rust ayrıca temizler. */
function described(e: unknown): { message: string; trace: string } {
  if (e instanceof Error) return { message: `${e.name}: ${e.message}`, trace: e.stack ?? "" };
  const { code, detail } = (e ?? {}) as { code?: unknown; detail?: unknown };
  if (typeof code === "string") return { message: `kod: ${code}${code === "edit" && typeof detail === "string" ? ` ${detail}` : ""}`, trace: "" };
  // düz metin iletisi kullanıcıya yazılandır; içinde ad bulunabilir
  return { message: typeof e === "string" ? "metin" : Object.prototype.toString.call(e), trace: "" };
}
let last = { text: "", at: 0 };
/** Hatayı yazar; `quiet` değilse pencereyle de söyler. */
export function report(kind: string, e: unknown, { quiet = false, part = "", stack = "" } = {}) {
  const { message, trace } = described(e);
  if (HARMLESS.test(message)) return;
  const text = `${kind} ${part} ${message}`;
  const now = Date.now();
  // kare başına yinelenen hata bir kez yazılır
  const again = last.text === text && now - last.at < 2000;
  last = { text, at: now };
  if (!again) invoke("fault_write", { kind: part ? `${kind} (${part})` : kind, message, trace: stack ? `${trace}\n${stack}` : trace }).catch(() => {});
  if (!quiet) show({ id: shown?.id ?? now, text: e instanceof Error ? e.message : message, part, count: (shown?.count ?? 0) + (again ? 0 : 1) });
}
export const showFaultFile = () => invoke<void>("fault_show");
/** Çalışan komutun kimliği, günlükte son ellisi durur. */
export const ranCommand = (id: string) => void invoke("fault_command", { id }).catch(() => {});

/** Parçanın adı: hata penceresinde ve günlükte. */
export type Part = "app" | "canvas" | "ribbon" | "properties" | "command" | "dialog" | "panel";
interface GuardProps { part: Part; children: ReactNode; /** düşen parçanın yerinde duracak boş kutu */ className?: string; /** yeniden kurulmadan önce: aynı hatayı açan durum kapanır */ onFall?(): void }
export class Guard extends Component<GuardProps, { broken: boolean; stuck: boolean; round: number }> {
  state = { broken: false, stuck: false, round: 0 };
  falls: number[] = [];
  timer = 0;
  static getDerivedStateFromError() {
    return { broken: true };
  }
  componentDidCatch(e: unknown, info: ErrorInfo) {
    const now = Date.now();
    this.falls = [...this.falls.filter((at) => now - at < SPAN), now];
    report("arayüz", e, { part: this.props.part, stack: info.componentStack ?? "" });
    this.props.onFall?.();
    if (this.falls.length < MOST) this.timer = window.setTimeout(this.again, 50);
    else this.setState({ stuck: true });
  }
  componentWillUnmount() {
    clearTimeout(this.timer);
  }
  again = () => this.setState((s) => ({ broken: false, stuck: false, round: s.round + 1 }));
  render() {
    if (!this.state.broken) return <Round key={this.state.round}>{this.props.children}</Round>;
    return (
      <div className={`fallen ${this.props.className ?? ""}`} role="alert">
        {this.state.stuck && <><p>{t("faultPart", t(`faultPart_${this.props.part}` as MessageKey))}</p><button onClick={this.again}>{t("faultAgain")}</button></>}
      </div>
    );
  }
}
const Round = ({ children }: { children: ReactNode }) => children;

function FaultDialog() {
  const [fault, setFault] = useState(shown);
  const [said, setSaid] = useState("");
  useEffect(() => {
    listen = (f) => (setSaid(""), setFault(f));
    setFault(shown);
    return () => void (listen = () => {});
  }, []);
  useEffect(() => {
    if (!fault) return;
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopImmediatePropagation();
      show(null);
    };
    addEventListener("keydown", key, true);
    return () => removeEventListener("keydown", key, true);
  }, [fault]);
  if (!fault) return null;
  const tell = (f: () => Promise<unknown>, done: string) => void f().then(() => setSaid(done), (e: unknown) => setSaid(t("faultFailed", (e as { detail?: string })?.detail ?? String(e))));
  return (
    <div className="faultbox" role="alertdialog" aria-label={t("faultTitle")}>
      <strong>{t("faultTitle")}</strong>
      <p>{t(fault.part && fault.part !== "app" ? "faultRebuilt" : "faultText", fault.part ? t(`faultPart_${fault.part}` as MessageKey) : "")}</p>
      <p className="what">{fault.text}{fault.count > 1 ? ` (×${fault.count})` : ""}</p>
      {said && <p role="status">{said}</p>}
      <div className="acts">
        <button onClick={() => tell(showFaultFile, t("faultShown"))}>{t("faultShow")}</button>
        <button disabled={!copy} onClick={() => copy && tell(copy, t("faultCopied"))}>{t("faultCopy")}</button>
        <button className="primary" onClick={() => show(null)}>{t("faultGo")}</button>
      </div>
    </div>
  );
}

/** Ekran kartı ve işletim sisteminin sürümü. */
async function machine(): Promise<string> {
  const gl = document.createElement("canvas").getContext("webgl2");
  const info = gl?.getExtension("WEBGL_debug_renderer_info");
  const card = gl ? String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER)) : "WebGL yok";
  gl?.getExtension("WEBGL_lose_context")?.loseContext();
  type Agent = { platform: string; brands: { brand: string; version: string }[]; getHighEntropyValues(k: string[]): Promise<{ platformVersion?: string }> };
  const agent = (navigator as { userAgentData?: Agent }).userAgentData;
  if (!agent) return `${navigator.userAgent} · ${card}`;
  const { platformVersion: v = "" } = await agent.getHighEntropyValues(["platformVersion"]).catch(() => ({ platformVersion: "" }));
  // Windows 11'in platform sürümü 13'ten başlar
  const name = agent.platform === "Windows" ? `Windows ${Number(v.split(".")[0]) >= 13 ? "11" : "10"}` : agent.platform;
  return `${name} (${v}) · ${agent.brands.map((b) => `${b.brand} ${b.version}`).join(", ")} · ${card}`;
}

/** Program açılırken bir kez: dinleyiciler ve hata penceresi. */
export function watchFaults() {
  addEventListener("error", (e) => report("arayüz", e.error ?? new Error(e.message)));
  addEventListener("unhandledrejection", (e) => report("söz", e.reason));
  void machine().then((text) => invoke("fault_screen", { text })).catch(() => {});
  const at = document.body.appendChild(document.createElement("div"));
  createRoot(at, { onUncaughtError: () => {} }).render(<FaultDialog />);
}
