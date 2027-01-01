/**
 * Canlı ortam: kurulan program (test derlemesi) gerçek WebView2 penceresinde, hata ayıklama kapısından sürülür. `ortam.mjs`'nin `start`'ı
 * ile aynı yüzü verir; yalnız sistemin dosya pencereleri yanıtlanır, gerisi programın kendisidir.
 * `CANLI`: programın yolu. Kapı ancak `deneme` özelliğiyle derlenen programda açılır.
 */
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { chromium } from "playwright";

const root = join(import.meta.dirname, "../..");
export const DATA = join(process.env.LOCALAPPDATA ?? tmpdir(), "com.pegaxcad.plus");
const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const answers = async (port) => fetch(`http://127.0.0.1:${port}/json/version`, { signal: AbortSignal.timeout(1000) }).then((r) => r.ok, () => false);

/** Programı başlatır ve penceresine bağlanır. `args`: açılacak dosya; `flags`: tarayıcı bayrakları. */
export async function launch({ port = 9333, args = [], flags = [], env = {} } = {}) {
  for (let k = 0; await answers(port); k++) {
    assert.ok(k < 60, "önceki program kapanmadı");
    await nap(250);
  }
  const began = Date.now();
  const child = spawn(process.env.CANLI, args, { env: { ...process.env, ...env, PEGAX_DENEME: [`--remote-debugging-port=${port}`, ...flags].join(" ") }, stdio: "inherit" });
  let code = null;
  child.on("exit", (c) => void (code = c ?? -1));
  for (let k = 0; !(await answers(port)); k++) {
    assert.ok(code === null, `program kapandı: ${code}`);
    assert.ok(k < 240, "pencere açılmadı");
    await nap(250);
  }
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const context = browser.contexts()[0];
  let page;
  for (let k = 0; !(page = context.pages().find((p) => /tauri/.test(p.url()))); k++) {
    assert.ok(k < 100, `sayfa yok: ${context.pages().map((p) => p.url())}`);
    await nap(100);
  }
  await page.waitForSelector(".ribbon", { timeout: 60000 });
  const gone = async () => {
    for (let k = 0; code === null; k++) {
      assert.ok(k < 200, "program kapanmadı");
      await nap(100);
    }
  };
  return {
    browser, page, child, seconds: (Date.now() - began) / 1000, gone,
    /** Görev yöneticisinden öldürür gibi. */
    async kill() {
      await browser.close().catch(() => {});
      if (code === null) execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" });
      await gone();
    },
  };
}

/** Sayfaya girecek kısım: dosya pencerelerinin yanıtı, hesaba giden ayarların kaydı, testlerin çekirdeğe sorduğu sorular. */
function inject([next, settings, folder]) {
  // yeniden yüklemede değil, programın her başlatılışında bir kez
  if (!sessionStorage.canli) {
    localStorage.clear();
    sessionStorage.canli = "1";
    localStorage.ayarlar = JSON.stringify({ animate: false, follow: false, quickRight: true, clickNew: true, hiddenLayer: "keep", watch: false, pxmm: 96 / 25.4, ...settings });
  }
  window.sonraki = next;
  Object.defineProperty(navigator, "clipboard", { value: { writeText: async (s) => void (window.pano = s) } });
  // testlerin verdiği yer (`C:\x\ad.pegax`) geçici klasöre düşer
  const place = (p) => p && `${folder}\\${p.split(/[\\/]/).pop()}`;
  const real = window.fetch.bind(window);
  const reply = (v) => new Response(JSON.stringify(v ?? null), { headers: { "Tauri-Response": "ok", "content-type": "application/json" } });
  window.fetch = async (url, init) => {
    const at = /^(?:ipc:\/\/localhost|https?:\/\/ipc\.localhost)\/(.*)$/.exec(String(url));
    if (!at) return real(url, init);
    const cmd = decodeURIComponent(at[1]);
    const args = typeof init?.body === "string" ? JSON.parse(init.body) : {};
    if (cmd === "plugin:dialog|open") return (window.acmaBasligi = args.options.title), reply(place(args.options.title ? window.cizimYeri : window.sonraki));
    if (cmd === "plugin:dialog|save") return (window.onerilen = args.options.defaultPath), reply(place(window.kayitYolu));
    if (cmd === "plugin:dialog|message") return (window.soruldu = (window.soruldu ?? 0) + 1), reply(window.cevap);
    if (cmd === "show_output") return (window.gosterilen = args.path), reply(null);
    if (cmd === "terrain_update") (window.ayarlar ??= []).push(args.settings);
    if (cmd === "fault_write" && !window.hataBekleniyor) console.error("hata günlüğü", init.body.slice(0, 2000));
    return real(url, init);
  };
  const call = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
  const caught = (f) => f.catch((e) => (e && typeof e === "object" && "code" in e ? e : Promise.reject(e)));
  const own = { edit: (q) => ["edit", { request: q.request }], update: (q) => ["terrain_update", { settings: q.settings }], choices: () => ["terrain_choices"], at: ({ x, y }) => ["terrain_at", { x, y }], heights: ({ points }) => ["terrain_heights", { points }], notes: () => ["drawing_notes"] };
  window.arazi = ({ cmd, ...q }) => caught(call(...own[cmd](q)));
  window.gorev = (task) => caught(call("task", { task }));
  window.araziTampon = async (cmd) => {
    const b = new Uint8Array(await call(`terrain_${cmd}`));
    let s = "";
    for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768));
    return btoa(s);
  };
}

export async function start({ file, viewport, settings = {}, flags = [], args = [] }) {
  const folder = mkdtempSync(join(tmpdir(), "pegax-"));
  const source = resolve(root, "testdata", file);
  const drawing = join(folder, basename(file));
  if (resolve(drawing) !== source) copyFileSync(source, drawing);
  const program = await launch({ flags, args });
  const { page } = program;
  const problems = [];
  page.on("pageerror", (e) => problems.push(String(e)));
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
  page.on("crash", () => problems.push("sayfa çöktü"));
  await page.addInitScript(inject, [drawing, settings, folder]);
  await page.reload();
  await page.waitForSelector(".ribbon", { timeout: 60000 });
  if (viewport) await page.setViewportSize(viewport);
  const projectFile = (path) => join(folder, path.split(/[\\/]/).pop());
  let asks = null;
  /** Çekirdeğin örnek programı: yazılan projenin içeriğini okumak için. */
  const ask = async (q) => {
    if (!asks) {
      const p = spawn(join(root, "target/release/examples/arazi"), [drawing, join(folder, "k")], { stdio: ["pipe", "pipe", "inherit"] });
      const { createInterface } = await import("node:readline");
      const lines = createInterface({ input: p.stdout })[Symbol.asyncIterator]();
      let line = Promise.resolve();
      asks = { p, ask: (q) => (line = line.then(async () => (p.stdin.write(`${JSON.stringify(q)}\n`), JSON.parse((await lines.next()).value)))) };
    }
    return asks.ask(q);
  };
  return {
    page, problems, program, folder, drawing, projectFile, ask,
    readProject: (path) => ask({ cmd: "projectJson", path: projectFile(path) }),
    async stop() {
      const log = join(DATA, "hata", "hata.txt");
      if (existsSync(log) && /==== .* panik/.test(readFileSync(log, "utf8"))) problems.push(`panik: ${readFileSync(log, "utf8").slice(-3000)}`);
      asks?.p.kill();
      await program.kill();
      rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
    },
  };
}
