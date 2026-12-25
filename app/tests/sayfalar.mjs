/**
 * Katmanlar ekranının ve içe aktarma sihirbazının testi (`testdata/katman/katmanlar.dxf`, `testdata/olcu/saha.csv`).
 * EKRAN=<klasör> verilirse görüntüler tasarımla alt alta yazılır.
 */
import assert from "node:assert/strict";
import { copyFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { menu, start } from "./ortam.mjs";

const shots = process.env.EKRAN;
const root = join(import.meta.dirname, "../..");

async function open(file, port, viewport, f) {
  const env = await start({ file, port, viewport });
  const { page } = env;
  page.setDefaultTimeout(8000);
  const space = page.locator(".space");
  const shot = async (name, design) => {
    if (!shots) return;
    const b64 = (f) => `data:image/png;base64,${readFileSync(f).toString("base64")}`;
    const png = join(shots, `sayfa-${name}.png`);
    await page.screenshot({ path: png });
    if (!design) return;
    const both = await page.context().browser().newPage({ viewport: { width: viewport.width, height: 600 } });
    await both.setContent(`<body style="margin:0;background:#fff;font:600 20px sans-serif"><p style="margin:8px">Tasarım</p><img width=${viewport.width} src="${b64(join(root, "tasarim/tasarim/ekranlar", design))}"><p style="margin:8px">Uygulama</p><img width=${viewport.width} src="${b64(png)}"></body>`);
    await both.screenshot({ path: join(shots, `sayfa-${name}-karsilastirma.png`), fullPage: true });
    await both.close();
  };
  const clean = async () => assert.equal(await space.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
  try {
    await page.locator(".empty").waitFor();
    await page.keyboard.press("Control+o");
    await page.locator(".explorer").waitFor();
    await f({ ...env, space, shot, clean, pick: menu(page) });
    assert.deepEqual(env.problems, []);
  } catch (e) {
    if (shots) await page.screenshot({ path: join(shots, `sayfa-hata-${port}.png`) });
    throw e;
  } finally {
    await env.stop();
  }
}

const layers = () => open("katman/katmanlar.dxf", 4331, { width: 1440, height: 660 }, async ({ page, space, shot, clean, pick, ask }) => {
  await pick("Katmanlar");
  const row = (name) => space.locator("tbody tr").filter({ has: page.getByRole("button", { name, exact: true }) });
  const button = (name) => space.getByRole("button", { name, exact: true });
  const fact = (name) => space.locator("dt", { hasText: name }).first().locator("+ dd");
  assert.equal(await space.locator("tbody tr").count(), 8);
  assert.equal(await row("ESYUKSELTI").getAttribute("class"), "off");
  assert.equal(await space.getByLabel("Çizgi tipi: YOL_EKSEN").inputValue(), "CENTER");
  assert.equal(await space.getByLabel("Kalınlık: TEMEL_ALAN").locator("option:checked").innerText(), "0.50 mm");
  // arama ve süzme
  await space.getByLabel("Katman ara").fill("yol");
  await page.waitForFunction(() => document.querySelectorAll(".lt tbody tr").length === 1);
  await space.getByLabel("Katman ara").fill("");
  await button("Boş katmanları gizle").click();
  await page.waitForFunction(() => document.querySelectorAll(".lt tbody tr").length === 6);
  await button("Boş katmanları gizle").click();
  // seçili katmanın özeti ve önerilen iş
  await button("TEMEL_ALAN").click();
  await fact("Nesne").getByText("49 kapalı poligon").waitFor();
  assert.match(await fact("Toplam alan").innerText(), /^5\s880\.00 m²$/);
  assert.equal(await fact("Kot durumu").innerText(), "Köşe kotları 0");
  assert.equal(await fact("Renk").innerText(), "Camgöbeği");
  const offer = space.locator(".offer");
  await offer.getByText("49 / 49 poligon").waitFor();
  assert.match(await offer.innerText(), /YAZI katmanında 76 KK yazısı/);
  assert.match(await space.locator(".notes.care").innerText(), /COK_UZUN_KATMAN_ADI_ORNEGI → COK_UZUN_KATMAN_ADI_$/m);
  await clean();
  await shot("katmanlar", "3-Layers.png");
  await button("Eşleşmeleri göster").click();
  await space.locator(".plan canvas").waitFor();
  await page.waitForTimeout(150);
  await shot("eslesme");
  await space.locator(".main").getByRole("button", { name: "Tabloya dön" }).click();
  await button("Kotları ata").click();
  await page.getByRole("status").getByText("49 poligonun köşe kotları").waitFor();
  await fact("Kot durumu").getByText("Hepsi kotlu").waitFor();
  // özellikler: her biri geri alınabilir adım
  await space.getByLabel("Kalınlık: PARSEL").selectOption("70");
  await space.getByLabel("Çizgi tipi: PARSEL").selectOption("DASHED");
  await button("Kilitle: PARSEL").click();
  await button("Kilidi aç: PARSEL").waitFor();
  const parcel = async () => (await ask({ cmd: "edit", request: { cmd: "state" } })).layers.find((l) => l.name === "PARSEL");
  assert.deepEqual(await parcel().then((l) => [l.lineweight, l.linetype, l.locked]), [70, "DASHED", true]);
  // gizleme çizimin katman listesine de geçer
  await button("Gizle: PARSEL").click();
  await button("Göster: PARSEL").waitFor();
  // yeni katman, çizim katmanı olur
  await button("+ Yeni katman").click();
  await space.getByLabel("Katmanın adı").fill("KAZI_ALANI");
  await page.keyboard.press("Enter");
  await button("KAZI_ALANI").waitFor();
  await button("Çizim katmanı yap").click();
  await button("Çizime dön").click();
  assert.equal(await space.count(), 0);
  await page.getByRole("button", { name: "Katman: KAZI_ALANI" }).waitFor();
  // kilitli katmandaki nesne silinemez, nedeni yazılır; seçim Katmanlar ekranında süzgeçtir
  await page.keyboard.press("Control+a");
  await pick("Katmanlar");
  await button("Seçili nesnelerin katmanları").click();
  // gizli (PARSEL, ESYUKSELTI) ve kilitli (YOL_EKSEN) katmanın nesnesi seçime girmez
  await page.waitForFunction(() => document.querySelectorAll(".lt tbody tr").length === 3);
  for (const name of ["YAZI", "TEMEL_ALAN", "COK_UZUN_KATMAN_ADI_ORNEGI"]) await page.locator(".lt tbody tr", { hasText: name }).waitFor();
  await page.keyboard.press("Escape");
  const only = [];
  for (let id = 0; id < 134; id++) if ((await ask({ cmd: "edit", request: { cmd: "info", ids: [id] } })).layer === "PARSEL") only.push(id);
  assert.equal(only.length, 4);
  assert.deepEqual(await ask({ cmd: "edit", request: { cmd: "delete", ids: only } }), { code: "edit", detail: "locked" });
});

const points = () => open("katman/katmanlar.dxf", 4332, { width: 1440, height: 900 }, async ({ page, space, shot, clean, pick, projectFile, ask }) => {
  copyFileSync(join(root, "testdata/olcu/saha.csv"), projectFile("saha.csv"));
  copyFileSync(join(root, "testdata/olcu/poligon.gsi"), projectFile("poligon.gsi"));
  const answer = (path) => page.evaluate((p) => (window.cizimYeri = p), path);
  const button = (name) => space.getByRole("button", { name, exact: true });
  await pick("Nokta / GNSS içe aktar");
  // alet dosyası ölçü paneline yönlendirilir
  await answer("C:\\x\\poligon.gsi");
  await button("Dosya seç…").click();
  await space.getByText("alet dosyası").waitFor();
  await answer("C:\\x\\saha.csv");
  await button("Dosya seç…").click();
  await space.getByRole("heading", { name: "Kontrol", exact: true }).waitFor();
  await space.getByText("saha.csv · virgül ayraçlı · UTF-8").waitFor();
  await space.getByText("0 hata").waitFor();
  assert.match(await space.locator(".verdict").innerText(), /1\s284 nokta okundu/);
  await space.getByText("Geoit modeliyle", { exact: false }).or(space.locator(".geoid.on")).first().waitFor();
  await button("Elipsoit yüksekliğini koru").click();
  await space.getByText("3 uyarı").waitFor();
  assert.match(await space.locator(".warning").allInnerTexts().then((v) => v.join("\n")), /P0457 2 kez geçiyor, aralarındaki yatay mesafe 0\.014 m[^]*P1102 komşularından yaklaşık 14 m düşük[^]*Geoit modeli seçilmedi/);
  assert.equal(await space.locator(".pt tr.care").count(), 3);
  await clean();
  await shot("aktar", "2-Import.png");
  await space.locator(".warning").getByRole("button", { name: "Geoit modeli seç" }).click();
  await space.getByText("2 uyarı").waitFor();
  await button("Haritada göster").click();
  await space.locator(".where canvas").waitFor();
  await page.waitForTimeout(150);
  await shot("aktar-harita");
  await button("Ortalamasını al").click();
  await button("Dışarıda bırak").click();
  // sütun değişince denetim yenilenir
  await button("✓Sütunlar").or(space.getByRole("button", { name: "Sütunlar" })).first().click();
  await space.getByLabel("Sütun 5").selectOption("skip");
  await space.getByLabel("Sütun 5").selectOption("code");
  await button("İleri").click();
  await space.getByRole("heading", { name: "Koordinat sistemi" }).first().waitFor();
  await shot("aktar-sistem");
  await button("İleri").click();
  // kararlar yeniden sorulur: düzen değişti
  await button("Ortalamasını al").click();
  await button("Dışarıda bırak").click();
  await space.getByLabel("Katman", { exact: true }).fill("GNSS");
  await space.getByRole("button", { name: /^1\s282 noktayı içe aktar$/ }).click();
  await space.getByText("nokta GNSS katmanına eklendi").waitFor();
  await clean();
  const state = await ask({ cmd: "edit", request: { cmd: "state" } });
  assert.equal(state.layers.find((l) => l.name === "GNSS").count, 1282);
  await space.locator(".card").getByRole("button", { name: "Çizime dön" }).click();
  await page.waitForTimeout(200);
  await shot("aktar-cizim");
});

const results = await Promise.allSettled([layers(), points()]);
const failed = results.filter((r) => r.status === "rejected");
failed.forEach((r) => console.error(r.reason));
if (failed.length) process.exit(1);
console.log("✓ katmanlar ekranı, içe aktarma sihirbazı");
