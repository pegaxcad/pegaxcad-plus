/**
 * Yol ekranının testi: tasarımdaki örnek yol (`testdata/yol/baglanti.dxf`), beklenen değerler tasarımın kendi hesabı.
 * EKRAN=<klasör> verilirse görüntü tasarımla alt alta yazılır.
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { menu, start } from "./ortam.mjs";

const shots = process.env.EKRAN;
const env = await start({ file: "yol/baglanti.dxf", port: 4331, viewport: { width: 1480, height: 1000 }, scale: shots ? 2 : 1 });
const { page, ask, projectFile } = env;
page.setDefaultTimeout(8000);
const space = page.locator(".space.road");
const fact = (name, k = 0) => space.locator("dt", { hasText: name }).nth(k).locator("+ dd");
const number = (s) => Number(s.replace(/[^\d.,−+-]/g, "").replace("−", "-"));
/** Hesap arkada yenilenir: yazı beklenene uyana kadar beklenir. */
const until = async (read, ok, what) => {
  let v;
  for (let k = 0; k < 100; k++) {
    v = await read().catch(() => null);
    if (v !== null && ok(v)) return v;
    await page.waitForTimeout(50);
  }
  assert.fail(`${what}: ${v}`);
};
const cut = () => space.locator(".total.cut b").innerText().then(number);
const fill = () => space.locator(".total.fill b").innerText().then(number);
const text = (l) => () => l.innerText();
const type = async (name, value) => {
  const f = space.getByLabel(`${name}, değer`).first();
  await f.fill(value);
  await f.press("Enter");
};
const report = async (button, file) => {
  await page.evaluate((f) => (window.kayitYolu = `C:\\x\\${f}`), file);
  await space.getByRole("button", { name: button, exact: true }).click();
  await page.getByRole("status").getByText(`${file} kaydedildi`).waitFor();
  await page.getByRole("button", { name: "Kapat", exact: true }).click();
  return readFileSync(projectFile(file), "utf8");
};

try {
  const O = [465000, 4204000];
  const end = 1364.2452;
  const pi = (x, y) => ({ x: O[0] + x, y: O[1] + y, r: 350, ls: 90 });
  const road = {
    pis: [pi(0, 0), pi(620, 330), pi(1250, 60)], pvis: [{ s: 0, z: 943 }, { s: end / 2, z: 942, l: 200 }, { s: end, z: 955.9 }],
    speed: 80, emax: 8, lanes: 3.5, shoulder: 1, crossfall: 2.5, ditchDepth: 0, widening: false, interval: 20,
  };
  const path = "C:\\x\\Yol.pegax";
  await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: false, terrain: { ground: (await ask({ cmd: "choices" }))[0].source, road }, modules: {} } });
  await page.evaluate((p) => (window.sonraki = p), path);
  await page.locator(".empty").waitFor();
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").waitFor();
  const pick = menu(page);
  await pick("Yol"); // yol seçilir, ekranı Özellikler'dedir
  await page.getByRole("button", { name: "Yol ekranı", exact: true }).first().click();
  await space.waitFor();

  // tasarımın sayıları: geometri aynı, hacimler onun formülle tanımlı arazisinden %1 içinde
  await until(cut, (v) => Math.abs(v - 22669) < 230, "kazı");
  await until(fill, (v) => Math.abs(v - 40010) < 400, "dolgu");
  const want = {
    "Sapma açısı": "51.2231° · 56.9145g", "Teğet boyu": "213.22 m", "Daire yayı": "222.90 m", "Klotoid parametresi": "177.5", "Toplam|Yol boyu": "1 364.25 m",
    "TS · SC": "0+489.14 · 0+579.14", "CS · ST": "0+802.04 · 0+892.04", Eğimler: "−%0.15 → +%2.04", PVI: "0+682.12 · 942.00 m", "Çukur kurbu": "L 200 m · K 91.6",
  };
  for (const [name, value] of Object.entries(want)) assert.equal((await fact(new RegExp(`^(${name})`)).innerText()).replace(/\s/g, " "), value, name);
  // sınırlar KGM 2022'nindir; tasarım AASHTO'nun %6 ve 30'unu yazar
  const good = await space.locator(".notes:not(.care, .alert, .note)").allInnerTexts();
  assert.deepEqual(good.map((s) => s.replace(/\s/g, " ")), ["Yarıçap ≥ 230 m (V = 80)", "A = 177 (R/3 ≤ A ≤ R)", "Boyuna eğim %2.0 ≤ %7", "Çukur kurbu K = 91.6 ≥ 27"]);
  assert.equal(await space.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
  assert.equal(await space.locator(".diagram").count(), 3);
  await until(() => space.locator(".plan canvas").evaluate((c) => c.getContext("2d").cizilen?.length ?? 0), (n) => n > 40, "plan çizimi");
  if (shots) {
    await page.waitForTimeout(300);
    const png = join(shots, "yol.png");
    await page.screenshot({ path: png });
    const b64 = (f) => `data:image/png;base64,${readFileSync(f).toString("base64")}`;
    const both = await page.context().browser().newPage();
    await both.setViewportSize({ width: 1480, height: 600 });
    await both.setContent(`<body style="margin:0;background:#fff;font:600 20px sans-serif"><p style="margin:8px">Tasarım</p><img width=1480 src="${b64(join(import.meta.dirname, "../../tasarim/tasarim/ekranlar/7-Yol.png"))}"><p style="margin:8px">Uygulama</p><img width=1480 src="${b64(png)}"></body>`);
    await both.screenshot({ path: join(shots, "yol-karsilastirma.png"), fullPage: true });
    await both.close();
  }

  // kazı ve dolgu PVI'nın kotuyla eşitlenir
  await space.getByRole("button", { name: "Kazı ve dolguyu dengele" }).click();
  await until(text(fact(/^PVI/)), (v) => Math.abs(number(v.split("·")[1]) - 940.6) < 0.1, "denge kotu");
  await until(async () => Math.abs((await cut()) - (await fill())), (d) => d < 60, "denge");

  // düşey some yukarı sürüklenir: dolgu artar
  const knob = space.locator(".pvi:not(.end)");
  const b = await knob.boundingBox();
  const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
  const before = await fill();
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - 10);
  await page.mouse.move(x, y - 20);
  await page.mouse.up();
  await until(fill, (v) => v > before + 5000, "sürüklenen PVI");

  // yarıçap: T, kapalı formüldeki gibi değişir; 230 m altı 80 km/sa için hatadır
  await type("Kurb yarıçapı R", "500");
  await until(text(fact("Teğet boyu")), (v) => Math.abs(number(v) - 284.9) < 0.2, "teğet");
  await type("Kurb yarıçapı R", "200");
  await space.locator(".notes.alert", { hasText: "R = 200 m, en az 230 m" }).waitFor();
  await type("Kurb yarıçapı R", "350");
  await until(text(fact("Teğet boyu")), (v) => Math.abs(number(v) - 213.22) < 0.01, "teğet");

  // some planda sürüklenir: sapma küçülür
  const plan = await space.locator(".plan canvas").boundingBox();
  // plan görünümü: eşyükselti alanı tuvale sığar; some, planın üst ortasındadır — imlecin biçiminden bulunur
  let spot = null;
  for (let py = 20; py < plan.height - 20 && !spot; py += 8)
    for (let px = plan.width * 0.4; px < plan.width * 0.6 && !spot; px += 8) {
      await page.mouse.move(plan.x + px, plan.y + py);
      if ((await space.locator(".plan canvas").evaluate((c) => c.style.cursor)) === "move") spot = [plan.x + px, plan.y + py];
    }
  assert.ok(spot, "some noktası bulunamadı");
  await page.mouse.down();
  await page.mouse.move(spot[0], spot[1] + 20);
  await page.mouse.move(spot[0], spot[1] + 40);
  await page.mouse.up();
  await until(text(fact("Sapma açısı")), (v) => parseFloat(v) < 45, "sürüklenen some");

  // aplikasyon tablosu: ilk satır yolun başı, ana noktalar adıyla
  const table = (await report("Aplikasyon tablosu", "aplikasyon.csv")).trim().split(/\r?\n/).map((r) => r.split(";"));
  assert.equal(table[1][0], "0+000.00");
  assert.equal(table[1][2], "465000,000");
  assert.deepEqual(["TS", "SC", "CS", "ST"].filter((n) => !table.some((r) => r[1].includes(n))), []);

  // çizime işlenir ve geri alınabilir
  await space.getByRole("button", { name: "Çizime işle" }).click();
  await page.getByText("Çizime işlendi").waitFor();
  await page.getByRole("button", { name: "Kapat", exact: true }).click();
  // paftalar en kesitle açılır
  await space.getByRole("button", { name: "En kesit paftaları" }).click();
  await space.waitFor({ state: "detached" });
  await until(() => page.getByRole("complementary", { name: "Pafta" }).innerText(), (v) => /en kesit/i.test(v), "pafta");
  const state = await ask({ cmd: "edit", request: { cmd: "state" } });
  assert.ok(state.layers.some((l) => l.name === "YOL_EKSEN" && l.count > 0) && state.canUndo, "çizime işlenen yol");
  assert.deepEqual(env.problems, []);
  console.log("yol ekranı: tamam");
} catch (e) {
  if (shots) await page.screenshot({ path: join(shots, "yol-hata.png") });
  console.error(env.problems);
  throw e;
} finally {
  await env.stop();
}
