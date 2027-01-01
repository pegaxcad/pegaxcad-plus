/**
 * 0.4'ün üç hedef görüntüsünü programın aynı ekranıyla alt alta koyar:
 *   node tests/v4-goruntu.mjs <hedeflerin klasörü> [çıktı klasörü]
 * Hedefler ana.png, secim.png ve yuzey.png adıyla aranır; çıktı docs/v4/*.jpg'dir.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { session } from "./oturum.mjs";

const [from, to = join(import.meta.dirname, "../../docs/v4")] = process.argv.slice(2);
const VALLEY = [421000, 4182000];
mkdirSync(to, { recursive: true });
/** ucgen testinin iki penceresi; EDGE yüzeyin bir üçgen kenarı */
const FIRST = [[236, 96], [284, 166]];
const SECOND = [[288, 62], [378, 166]];
const EDGE = [371.35, 108.83];
const shots = {};
await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true, viewport: { width: 1920, height: 1080 } }, async (o) => {
  const { page, type, click } = o;
  const shot = async (name) => { await page.waitForTimeout(500); shots[name] = await page.screenshot(); };
  await o.see(VALLEY[0] + 200, VALLEY[1] + 88, 1130);
  await o.calm();
  await shot("ana");
  await page.locator('.ribbontabs [data-tab="surface"]').click();
  await type("UCGEN");
  const [a, b] = FIRST;
  await click(...a);
  await click(...b);
  // ikinci pencere açıkken: ilk seçilenler camgöbeği
  await click(...SECOND[0]);
  await o.move(...SECOND[1]);
  await shot("secim");
  await click(...SECOND[1]);
  await type("");
  await page.waitForTimeout(1200);
  await o.menu(...EDGE);
  await shot("yuzey");
  await o.calm();
  // alt alta
  const png = (b) => `data:image/png;base64,${b.toString("base64")}`;
  const view = await page.context().browser().newPage();
  await view.setViewportSize({ width: 1920, height: 600 });
  for (const [name, image] of Object.entries(shots)) {
    const target = from && join(from, `${name}.png`);
    if (!target || !existsSync(target)) { writeFileSync(join(to, `${name}-program.png`), image); continue; }
    await view.setContent(`<body style="margin:0;background:#fff;font:600 16px sans-serif"><div style="display:grid;grid-template-columns:1fr;gap:4px"><b>Hedef</b><img style="width:100%" src="${png(readFileSync(target))}"><b>Program 0.4</b><img style="width:100%" src="${png(image)}"></div></body>`);
    await view.waitForTimeout(300);
    await view.screenshot({ path: join(to, `${name}.jpg`), type: "jpeg", quality: 70, fullPage: true });
  }
});
