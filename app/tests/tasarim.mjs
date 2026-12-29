/**
 * Ana ekranı tasarımdaki çizimle açıp görüntüsünü yazar: node tests/tasarim.mjs <klasör>
 * Klasöre ana.png (1920 × 1080, tasarımla aynı) ve karsilastirma.png (solda tasarım, sağda uygulama) gelir.
 */
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { start } from "./ortam.mjs";

const out = process.argv[2] ?? ".";
mkdirSync(out, { recursive: true });
const { page, problems, stop } = await start({ file: "tasarim/PROJE1_SINCAN.dxf", port: 4185, viewport: { width: 1920, height: 1080 }, scale: 1 });
try {
  page.setDefaultTimeout(8000);
  await page.getByText("Açık çizim yok").waitFor();
  await page.evaluate(() => (window.sonraki = "C:\\Projeler\\PROJE1_SINCAN.dxf"));
  await page.keyboard.press("Control+o");
  // tasarımdaki ikinci sekme; taklit ortamda içeriği aynıdır, yalnız adı görünür
  await page.locator(".explorer").waitFor();
  await page.evaluate(() => (window.sonraki = "C:\\Projeler\\Kontrol_noktalari.ncz"));
  await page.keyboard.press("Control+o");
  await page.locator(".parked").waitFor();
  await page.keyboard.press("Control+Tab");
  await page.waitForFunction(() => /SINCAN/.test(document.querySelector(".files .file")?.innerText));
  await page.locator(".explorer").waitFor();
  const canvas = await page.locator(".canvas").boundingBox();
  await page.keyboard.press("Home");
  // parselin sınırına tıkla: E 421430, N 4182712 yakını imleçle bulunur
  const read = async () => (await page.locator("footer .coord output").allInnerTexts()).map((v) => Number(v.replace(/\s/g, "")));
  const at = async (e, n) => {
    const p = [canvas.x + canvas.width / 2, canvas.y + canvas.height / 2];
    for (let k = 0; k < 4; k++) {
      await page.mouse.move(p[0], p[1]);
      const a = await read();
      await page.mouse.move(p[0] + 100, p[1]);
      const m = (await read())[0] - a[0];
      p[0] += ((e - a[0]) / m) * 100;
      p[1] -= ((n - a[1]) / m) * 100;
    }
    await page.mouse.move(p[0], p[1]);
    return p;
  };
  // tasarımın görünümü: 820 m çizim alanına sığar, ortası E 421428.4, N 4182532.3
  const [cx, cy] = [canvas.x + canvas.width / 2, canvas.y + canvas.height / 2];
  await page.mouse.move(cx, cy);
  const a0 = await read();
  await page.mouse.move(cx + 100, cy);
  const m0 = ((await read())[0] - a0[0]) / 100;
  await page.mouse.move(cx, cy);
  await page.mouse.wheel(0, -Math.log((m0 * canvas.width) / 820) / 0.002);
  await at(421428.4, 4182532.3);
  await page.mouse.down({ button: "middle" });
  await page.mouse.move(cx, cy, { steps: 4 });
  await page.mouse.up({ button: "middle" });
  // 128/4'ün sınırı: nesne çizgidir, kenarına tıklanarak seçilir
  const id = await page.evaluate((q) => window.arazi(q), { cmd: "edit", request: { cmd: "around", x: 421408.7, y: 4182712.2 } });
  const [a, b] = (await page.evaluate((q) => window.arazi(q), { cmd: "edit", request: { cmd: "info", ids: [id] } })).single.vertices;
  const p = await at((a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
  await page.mouse.click(p[0], p[1]);
  await page.getByText("Kapalı polyline (1)").waitFor();
  await page.waitForTimeout(400);
  // zemin eşyükseltilerden, karşılaştırma +922.10 platformu; sınır seçili kapalı çizgi
  await page.getByRole("toolbar", { name: "Seçim" }).getByRole("button", { name: "Kübaj sınırı yap" }).click();
  // tasarımda şerit Giriş sekmesindedir
  await page.getByRole("tab", { name: "Giriş" }).click();
  const terrain = page.getByRole("complementary", { name: "Arazi" });
  const ground = terrain.getByLabel("Zemin");
  await ground.selectOption({ label: await ground.locator("option", { hasText: "ESYUKSELTI" }).first().textContent() });
  await terrain.getByLabel("Kazı/dolgu karşılaştırması").selectOption("Sabit kot");
  await terrain.getByLabel("Kot (m)", { exact: true }).fill("922.10");
  await page.locator(".explorer .accent").waitFor();
  await terrain.getByRole("button", { name: "Arazi panelini kapat" }).click();
  // kesit hattı parselin içinden geçer
  const cut = [await at(421345, 4182560), await at(421520, 4182680)];
  await page.getByLabel("Komut satırı", { exact: true }).fill("Kesit al");
  await page.getByLabel("Komut satırı", { exact: true }).press("Enter");
  await page.locator(".command .ask", { hasText: /ilk noktası/ }).waitFor();
  for (const q of cut) await page.mouse.click(...q);
  // kesitin yeri sorulur; Enter kendi penceresinde açar
  await page.locator(".command .ask", { hasText: /pencere/i }).waitFor();
  await page.keyboard.press("Enter");
  await page.locator(".bottom .section svg, .bottom .section canvas").first().waitFor();
  await terrain.getByRole("button", { name: "Arazi panelini kapat" }).click();
  await page.getByRole("tab", { name: "Giriş" }).click();
  await page.getByRole("button", { name: /^Geçerli katman/ }).click();
  await page.locator(".layerpicker").getByRole("option", { name: "PARSEL", exact: true }).click();
  await at(421352.184, 4182617.903);
  await page.waitForTimeout(400);
  await page.screenshot({ path: join(out, "ana.png") });
  assert.deepEqual(problems, []);

  const b64 = (f) => `data:image/png;base64,${readFileSync(f).toString("base64")}`;
  const design = join(import.meta.dirname, "../../tasarim/v2/ana-ekran.png");
  await page.setViewportSize({ width: 3864, height: 1130 });
  await page.setContent(`<body style="margin:0;background:#fff;font:600 20px sans-serif"><div style="display:grid;grid-template-columns:1920px 1920px;gap:4px 24px"><b style="padding:8px">Tasarım</b><b style="padding:8px">Uygulama</b><img width=1920 src="${b64(design)}"><img width=1920 src="${b64(join(out, "ana.png"))}"></div></body>`);
  await page.screenshot({ path: join(out, "karsilastirma.png"), fullPage: true });
} catch (e) {
  await page.screenshot({ path: join(out, "hata.png") });
  console.error(problems);
  throw e;
} finally {
  await stop();
}
