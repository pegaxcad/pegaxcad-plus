/**
 * Kurulan programın kendisi, Windows'ta gerçek pencerede (`canli.mjs`; CI'ın "Kurulan program" işi).
 * `CANLI=<program> node tests/kurulu.mjs [ilk,cikti,olcek,ekran,panik,kapi]`; `kapi` dağıtılan paketle koşar.
 */
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { dxf, line, need, pixels } from "./adim1-arac.mjs";
import { DATA, launch } from "./canli.mjs";
import { all, E, N, problems, same, session } from "./oturum.mjs";

const nap = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (f, what, seconds = 15) => { for (let k = 0; !(await f()); k++) { need(k < seconds * 10, what); await nap(100); } };
/** Dört köşede ve ortada birer çizgi. */
const SPOTS = [[10, 10], [90, 10], [10, 50], [90, 50], [50, 30]];
const sample = () => dxf("kurulu.dxf", [["0", 7], ["A", 3]], SPOTS.map(([x, y]) => line("A", E + x - 4, N + y, E + x + 4, N + y)));
const step = (o, id, title, f) => o.test(id, title, async () => (await f()) ?? { value: "tamam" });
const invoke = (page, cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [cmd, args]);
const count = async (page) => (await invoke(page, "edit", { request: { cmd: "all", visible: Array(40).fill(true) } })).length;
const ready = (page) => page.waitForFunction(() => JSON.parse(document.querySelector(".decor")?.dataset.marks ?? "null")?.[0] && document.querySelector(".files .file .name"), null, { timeout: 60000 });

/** Aç, çiz, kaydet, kapat; kaydedilen dosyayla yeniden aç; kaydedilmemişken öldür, kurtar. */
async function first() {
  const keep = mkdtempSync(join(tmpdir(), "pegax-k-"));
  const saved = join(keep, "iş dosyası.pegax");
  let n = 0;
  await session({ file: sample(), plain: true }, async (o) => {
    const { page } = o;
    // kayıt, oturumun geçici klasörünün dışına: program kapandıktan sonra açılacak
    await step(o, "W.01", "aç, çiz, kaydet", async () => {
      await o.type("L"); await o.type(`${E + 20},${N + 20}`); await o.type("@15,5"); await o.calm();
      n = await count(page);
      same(n, SPOTS.length + 1, "nesne");
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\is.pegax"));
      await page.keyboard.press("Control+s");
      const file = o.env.projectFile("is.pegax");
      await until(() => existsSync(file) && statSync(file).size > 500, "dosya yazılmadı");
      await nap(500);
      (await import("node:fs")).copyFileSync(file, saved);
      return { value: `${n} nesne, ${statSync(file).size} bayt` };
    });
  });
  const rows = [];
  const check = async (id, title, f) => {
    try { rows.push({ id, title, ok: true, value: await f() }); } catch (e) { rows.push({ id, title, ok: false, value: String(e.message ?? e) }); }
    console.log(`${rows.at(-1).ok ? "✓" : "✗"} ${id} ${title}: ${rows.at(-1).value}`);
  };
  let p;
  await check("W.02", "dosyasıyla yeniden açılınca aynı nesneler; pencere kapatınca program biter", async () => {
    p = await launch({ args: [saved] });
    await ready(p.page);
    same(await count(p.page), n, "nesne");
    const s = p.seconds;
    const { execFileSync } = await import("node:child_process");
    execFileSync("taskkill", ["/PID", String(p.child.pid)], { stdio: "ignore" }); // pencereye "kapan" iletisi
    await p.gone();
    return `${n} nesne, ${s.toFixed(1)} sn'de açıldı`;
  });
  await p?.kill();
  await check("W.03", "kaydedilmemişken öldürülünce kurtarma kopyası önerilir ve eksiksiz açılır", async () => {
    p = await launch({ args: [saved] });
    await ready(p.page);
    const box = p.page.getByLabel("Komut satırı", { exact: true });
    for (const s of ["L", `${E + 30},${N + 5}`, "@5,5", ""]) { await box.fill(s); await box.press("Enter"); await nap(200); }
    same(await count(p.page), n + 1, "çizilen");
    const copies = () => (existsSync(join(DATA, "kurtarma")) ? readdirSync(join(DATA, "kurtarma")).filter((f) => f.endsWith(".pegax")) : []);
    await until(() => copies().length, "kopya yazılmadı");
    await nap(300);
    await p.kill();
    p = await launch();
    await p.page.locator(".recovery li").first().locator("button.primary").click();
    await ready(p.page);
    same(await count(p.page), n + 1, "kurtarılan");
    return `${n + 1} nesne`;
  });
  await p?.kill();
  all.push(...rows);
  rmSync(join(DATA, "kurtarma"), { recursive: true, force: true });
  rmSync(keep, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}

/** PDF ve DWG gerçek dosyaya. */
async function output() {
  await session({ file: "yuzey/vadi.dxf", base: [421000, 4182000], plain: true }, async (o) => {
    const { page } = o;
    const write = async (name, press) => {
      const file = o.env.projectFile(name);
      await page.evaluate((p) => (window.kayitYolu = p), name);
      await press();
      await until(() => existsSync(file) && statSync(file).size > 500, `${name} yazılmadı`, 40);
      await nap(300);
      return readFileSync(file).toString("latin1");
    };
    await step(o, "W.04", "PDF", async () => {
      await o.type("PLOT");
      const dialog = page.locator(".printdialog");
      await dialog.waitFor();
      await dialog.locator("select").first().selectOption("pdf");
      const pdf = await write("plan.pdf", () => dialog.locator("button.primary").click());
      need(pdf.startsWith("%PDF-1.") && pdf.trimEnd().endsWith("%%EOF"), "PDF değil");
      return { value: `${pdf.length} bayt` };
    });
    await step(o, "W.05", "DWG'ye dışa aktar ve yeniden oku", async () => {
      const n = await count(page);
      const dwg = await write("plan.dwg", async () => {
        await page.getByRole("button", { name: "Dosya", exact: true }).click();
        await page.getByRole("menu", { name: "Dosya" }).getByText("Dışa aktar", { exact: true }).click();
        await page.locator(".menu.fixed").locator("button", { has: page.getByText("Çizimi farklı kaydet…", { exact: true }) }).click();
      });
      same(dwg.slice(0, 6), "AC1015", "DWG sürümü");
      const r = await invoke(page, "task", { task: { module: "check", path: o.env.projectFile("plan.dwg") } });
      same(r.objects, n, "nesne sayısı");
      return { value: `${n} nesne, ${dwg.length} bayt` };
    });
  });
}

/** Windows ekran ölçeği: açılış, tuvalin piksel sıklığı ve tıklanan yerin koordinatı. */
async function scales() {
  for (const k of [1, 1.25, 1.5]) {
    await session({ file: sample(), plain: true, viewport: process.env.CANLI ? null : { width: 1280, height: 720 }, scale: k, flags: [`--force-device-scale-factor=${k}`] }, (o) =>
      step(o, `W.06-${k * 100}`, `%${k * 100} ölçekte tıklanan yer nesnenin yeri`, async () => {
        const { page } = o;
        need(Math.abs((await page.evaluate(() => devicePixelRatio)) - k) < 0.01, "ölçek uygulanmadı");
        await o.run("Tümünü göster");
        await nap(500);
        const view = await o.link(); // yazılan koordinat, çizilen görünümle aynı
        const ids = [];
        for (const [x, y] of SPOTS) {
          const [px, py] = view.screen(E + x + 1, N + y);
          await page.mouse.move(px, py);
          await nap(120);
          const out = page.locator("footer .coord output");
          const seen = [o.num(await out.nth(0).innerText()), o.num(await out.nth(1).innerText())];
          need(Math.hypot(seen[0] - E - x - 1, seen[1] - N - y) < 1.5 / view.scale, `imleç ${seen}, nesne ${[E + x + 1, N + y]}`);
          await page.mouse.click(px, py);
          await nap(250);
          const at = (await o.edit({ cmd: "outline", ids: await o.chosen() }))[0];
          need(at && Math.abs(at[0][0] - E - x + 4) < 1e-6 && Math.abs(at[0][1] - N - y) < 1e-6, `seçilen ${JSON.stringify(at)}`);
          ids.push(...(await o.chosen()));
          await o.calm();
        }
        // çizilen piksel de orada: çizginin kendi yeri boyalı, 10 piksel yanı boş
        await page.mouse.move(view.box.x + 5, view.box.y + 5);
        const [px, py] = view.screen(E + 50, N + 30).map(Math.round);
        const p = await pixels(page, { x: px - 12, y: py - 12, width: 25, height: 25 }, ".decor{visibility:hidden!important}");
        const bright = (x, y) => Math.max(...p.at(x, y).slice(0, 3));
        need(Math.max(...[-1, 0, 1].map((d) => bright(px, py + d))) > bright(px, py + 10) + 40, "çizgi yerinde çizilmemiş");
        return { value: `${ids.length} nesne, ${await page.evaluate(() => `${innerWidth}×${innerHeight}`)}` };
      }));
  }
}

/** Ekran kartı yok, çizim bağlamı ya da grafik süreci kopar, bilgisayar uyur: çizim kendiliğinden geri gelir. */
async function display() {
  const look = async (o) => {
    await o.page.mouse.move(700, 5);
    await nap(400);
    const b = (await o.glance()).box;
    const p = await pixels(o.page, { x: Math.round(b.x), y: Math.round(b.y), width: Math.floor(b.width), height: Math.floor(b.height) }, ".decor,.quickplace,.notice{visibility:hidden!important}");
    let n = 0;
    for (let i = 0; i < p.raw.length; i += 4) n += p.raw[i + 1] > 120; // yeşil çizgiler
    return n;
  };
  const back = async (o, before, what) => {
    let now = 0;
    await until(async () => Math.abs((now = await look(o)) / before - 1) < 0.02, `${what}: çizim geri gelmedi`, 20).catch((e) => { throw new Error(`${e.message} (${now} / ${before} piksel)`); });
    return now;
  };
  const scene = async (o) => { await o.run("Tümünü göster"); await nap(600); const n = await look(o); need(n > 300, `çizim görünmüyor: ${n}`); return n; };
  await session({ file: sample(), plain: true }, async (o) => {
    const { page } = o;
    await step(o, "W.07", "çizim bağlamı kopunca çizim geri gelir", async () => {
      const before = await scene(o);
      const n = await page.evaluate(() => [...document.querySelectorAll(".canvas canvas")].filter((c) => { const g = c.getContext("webgl2"); g?.getExtension("WEBGL_lose_context")?.loseContext(); return g; }).length);
      need(n > 0, "WebGL tuvali yok");
      await nap(800);
      return { value: `${before} → ${await back(o, before, "bağlam")} piksel` };
    });
    await step(o, "W.08", "grafik süreci çökünce çizim geri gelir", async () => {
      const before = await scene(o);
      const cdp = await page.context().browser().newBrowserCDPSession();
      await cdp.send("Browser.crashGpuProcess").catch(() => {});
      await nap(1500);
      const now = await back(o, before, "grafik süreci");
      await o.type("L"); await o.type(`${E + 20},${N + 20}`); await o.type("@15,5"); await o.calm();
      need((await look(o)) > now, "yeni çizgi görünmüyor");
      return { value: `${before} → ${now} piksel` };
    });
    await step(o, "W.09", "uyku ve uyanma: sayfa donar, çözülür", async () => {
      const before = await scene(o);
      const cdp = await page.context().newCDPSession(page);
      await cdp.send("Page.setWebLifecycleState", { state: "frozen" });
      await nap(3000);
      await cdp.send("Page.setWebLifecycleState", { state: "active" });
      await page.evaluate(() => [...document.querySelectorAll(".canvas canvas")].forEach((c) => c.getContext("webgl2")?.getExtension("WEBGL_lose_context")?.loseContext()));
      return { value: `${before} → ${await back(o, before, "uyku")} piksel` };
    });
  });
  await session({ file: sample(), plain: true, flags: ["--disable-gpu"] }, (o) =>
    step(o, "W.10", "ekran kartı hızlandırması kapalıyken çizim ve seçim çalışır", async () => {
      const n = await scene(o);
      await o.type("L"); await o.type(`${E + 20},${N + 20}`); await o.type("@15,5"); await o.calm();
      same(await count(o.page), SPOTS.length + 1, "nesne");
      return { value: `${n} piksel, ${await o.page.locator("footer").getAttribute("data-renderer")}` };
    }));
}

/** Rust paniği programı kapatmaz; günlükte sürüm, ekran kartı ve komutlar vardır, içerik yoktur. */
async function panics() {
  const log = join(DATA, "hata", "hata.txt");
  rmSync(log, { force: true });
  await session({ file: sample(), plain: true }, (o) =>
    step(o, "W.11", "Rust paniği: program sürer, günlüğe yazılır", async () => {
      await o.type("L"); await o.calm();
      for (const here of [true, false]) {
        const r = await o.page.evaluate((here) => window.__TAURI_INTERNALS__.invoke("fault_try", { here }).then(() => null, (e) => e), here);
        same(r.code, "internal", "hata kodu");
      }
      await until(() => existsSync(log), "günlük yok");
      const text = readFileSync(log, "utf8");
      same(text.match(/^==== .* panik$/gm)?.length, 2, "kayıt");
      for (const k of ["PegaXCad+ ", "Windows 1", "WebView2", "main.rs:", "editLine"]) need(text.includes(k), `günlükte yok: ${k}\n${text.slice(0, 1500)}`);
      need(!/gizli|[A-Z]:\\/.test(text), `içerik ya da yol yazıldı:\n${text.slice(0, 3000)}`);
      await o.type("L"); await o.type(`${E + 20},${N + 20}`); await o.type("@15,5"); await o.calm();
      same(await count(o.page), SPOTS.length + 1, "panikten sonra çizim");
      rmSync(log, { force: true });
      return { value: `${text.length} bayt` };
    }));
}

/** Dağıtılan programda hata ayıklama kapısı hiçbir değişkenle açılmaz. */
async function door() {
  const port = 9377;
  const flag = `--remote-debugging-port=${port}`;
  const child = spawn(process.env.CANLI, [], { env: { ...process.env, PEGAX_DENEME: flag, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: flag }, stdio: "ignore" });
  let code = null;
  child.on("exit", (c) => void (code = c));
  let open = false;
  for (let k = 0; k < 40 && !open; k++) {
    await nap(500);
    open = await fetch(`http://127.0.0.1:${port}/json/version`, { signal: AbortSignal.timeout(1000) }).then(() => true, () => false);
  }
  const alive = code === null;
  if (alive) (await import("node:child_process")).execFileSync("taskkill", ["/F", "/T", "/PID", String(child.pid)], { stdio: "ignore" });
  const bare = !readFileSync(process.env.CANLI).includes("PEGAX_DENEME");
  all.push({ id: "W.12", title: "dağıtılan programda kapı açılmaz", ok: alive && !open && bare, value: `program ${alive ? "çalışıyor" : `kapandı: ${code}`}, kapı ${open ? "AÇIK" : "kapalı"}, test kodu ${bare ? "yok" : "VAR"}` });
  console.log(all.at(-1));
}

const PARTS = { ilk: first, cikti: output, olcek: scales, ekran: display, panik: panics, kapi: door };
for (const k of (process.argv[2] ?? "ilk,cikti,olcek,ekran,panik").split(",")) await PARTS[k]();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exit(problems.length || all.some((r) => !r.ok) ? 1 : 0);
