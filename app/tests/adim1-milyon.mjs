/** Şartname T1.14 ve T3.02: bir milyon nesneli çizimde imleç karesi ve tümünü gösterme süresi. ADET nesne sayısını değiştirir. */
import { cpus, totalmem } from "node:os";
import { dxf, frames, high, line, median, need, table, tools } from "./adim1-arac.mjs";
import { start } from "./ortam.mjs";

const COUNT = Number(process.env.ADET ?? 1_000_000);
const side = Math.ceil(Math.sqrt(COUNT));
function* lines() {
  for (let k = 0; k < COUNT; k++) {
    const [i, j] = [k % side, Math.floor(k / side)];
    const [x, y] = [421000 + i * 5, 4182000 + j * 5];
    yield line(`K${k % 20}`, x, y, x + 3 + (k % 3), y + (k % 7) - 3);
  }
}
let clock = performance.now();
const took = (what) => (console.log(`  ${what}: ${((performance.now() - clock) / 1000).toFixed(1)} s`), (clock = performance.now()));
const file = dxf("milyon.dxf", Array.from({ length: 20 }, (_, k) => [`K${k}`, (k % 7) + 1]), lines());
took("dosya üretildi");
// kare hızı ekranla sınırlanmaz: kareler arası süre, karenin gerçek süresidir
const env = await start({ file, port: Number(process.env.PORT ?? 4381), viewport: { width: 1480, height: 900 }, flags: ["--disable-frame-rate-limit", "--disable-gpu-vsync"] });
const { page } = env;
page.setDefaultTimeout(60000);
const { open, link } = tools(page);
const { test, rows } = table(async (id) => id);
try {
  await open();
  took("açıldı");
  const card = await page.evaluate(() => { const g = document.createElement("canvas").getContext("webgl2"); const e = g.getExtension("WEBGL_debug_renderer_info"); return g.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : g.RENDERER); });
  const machine = `${cpus()[0].model}, ${cpus().length} çekirdek, ${Math.round(totalmem() / 2 ** 30)} GB; ekran kartı: ${card}`;
  console.log(`  donanım: ${machine}`);
  await page.keyboard.press("Home");
  await frames(page, 3);

  const stats = (await page.locator(".properties dl, .properties").first().innerText()).replace(/\s+/g, " ");
  const objects = Number((stats.match(/Nesne ([\d ]+?) Çizgi/) ?? [])[1]?.replaceAll(" ", ""));
  need(objects === COUNT, `çizimde ${objects} nesne: ${stats.slice(0, 200)}`);
  if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/milyon.png` });

  await test("T3.02", "Tümünü göster süresi", async () => {
    const times = await page.evaluate(async () => {
      const gl = [...document.querySelectorAll(".canvas canvas")].map((c) => c.getContext("webgl2")).find((g) => g);
      const px = new Uint8Array(4);
      const settle = () => new Promise((r) => requestAnimationFrame(() => (gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px), r())));
      const el = document.querySelector(".canvas");
      const out = [];
      for (let k = 0; k < 8; k++) {
        const b = el.getBoundingClientRect();
        for (let i = 0; i < 6; i++) el.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, clientX: b.x + 300, clientY: b.y + 300, bubbles: true, cancelable: true }));
        await settle(); await settle();
        await new Promise((r) => setTimeout(r, 100));
        const t = performance.now();
        dispatchEvent(new KeyboardEvent("keydown", { key: "Home", bubbles: true }));
        await settle(); // çizim bitene dek bekler
        out.push(performance.now() - t);
      }
      return out;
    });
    const m = median(times);
    return { ok: Math.max(...times) < 100, value: `ortanca ${m.toFixed(0)} ms, en uzun ${Math.max(...times).toFixed(0)} ms (8 deneme)` };
  });

  await test("T1.14", "Tepki", async () => {
    await page.keyboard.press("Home"); await frames(page, 3);
    const l = await link();
    const gaps = await page.evaluate(async (b) => {
      const el = document.querySelector(".canvas");
      const out = [];
      let last = performance.now();
      for (let k = 0; k < 200; k++) {
        el.dispatchEvent(new PointerEvent("pointermove", { clientX: b.x + 100 + ((k * 7) % (b.width - 200)), clientY: b.y + 100 + ((k * 5) % (b.height - 200)), movementX: 7, movementY: 5, bubbles: true, pointerId: 1 }));
        await new Promise((r) => requestAnimationFrame(r));
        const now = performance.now();
        out.push(now - last);
        last = now;
      }
      return out.slice(5);
    }, l.box);
    const [m, p95] = [median(gaps), high(gaps)];
    need(gaps.length > 100, "ölçü yok");
    return { ok: p95 < 16, value: `ortanca ${m.toFixed(1)} ms, %95'i ${p95.toFixed(1)} ms, en uzun ${Math.max(...gaps).toFixed(1)} ms (${gaps.length} kare)` };
  });
} finally {
  await env.stop();
}
// ekran kartsız makinede süre sınırı bilgi içindir; SINIR=1 verilirse sınanır
process.exitCode = rows.some((r) => !r.ok) && process.env.SINIR ? 1 : 0;
