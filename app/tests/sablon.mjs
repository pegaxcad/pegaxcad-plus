// Kesit şablonu: önizleme, düzenleme, kitaplık, projede kullanma, DWG paftası ve ondan şablon çıkarma.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { menu, start } from "./ortam.mjs";

const env = await start({ file: "yol/baglanti.dxf", port: Number(process.env.PORT ?? 4334), viewport: { width: 1480, height: 900 }, scale: 2 });
const { page, projectFile, ask, problems } = env;
const shots = process.env.EKRAN;
const run = menu(page);
const space = page.getByRole("dialog", { name: "Şablon düzenleyici" });
const paper = space.locator("svg.paper");
const line = (layer) => paper.locator(`text[data-layer="${layer}"]`).allTextContents();
const until = async (read, ok, what) => {
  let v;
  for (let k = 0; k < 60; k++) {
    v = await read();
    if (ok(v)) return v;
    await page.waitForTimeout(100);
  }
  assert.fail(`${what}: ${JSON.stringify(v)}`);
};
const items = () => space.locator("nav .item").allTextContents();
const folder = () => join(dirname(projectFile("x")), "sablonlar");
const dismiss = () => page.getByRole("button", { name: "Kapat", exact: true }).click();

try {
  await page.locator(".empty").waitFor();
  await page.keyboard.press("Control+o");
  await page.locator(".empty").waitFor({ state: "detached" });
  // yol yokken örnek kesit: tasarımdaki sayılar
  await run("Kesit şablonu");
  await space.getByText("Çizimde hesaplanmış kesit yok").waitFor();
  const first = await until(() => line("KESIT_BANT"), (v) => v.length === 24, "örnek çizelge");
  assert.deepEqual(first.slice(0, 8), ["-6.04", "-4.50", "-3.50", "0.00", "3.50", "4.50", "5.30", "6.20"]);
  assert.deepEqual(first.slice(16), ["921.05", "922.07", "922.11", "922.20", "922.11", "922.07", "921.67", "922.57"]);
  const text = await line("KESIT_YAZI");
  for (const s of ["km 0+420.00", "Ölçek 1:100 (yatay = düşey)", "K.D. 920.00", "{PROJE_ADI}"]) assert.ok(text.includes(s), s);
  if (shots) await page.screenshot({ path: join(shots, "sablon.png") });

  // bant değişince kâğıt hemen değişir; hazır şablonun kopyası düzenlenir
  await space.getByLabel("Satır başlığı").fill("Siyah kot");
  await space.getByLabel("Biçim").fill("0.0");
  await until(() => line("KESIT_BANT"), (v) => v[8] === "921.1" || v[8] === "921.0", "biçim");
  assert.ok((await items()).includes("Siyah kot"));
  await space.locator(".crumbs").getByText("KGM tipi yol en kesiti (kopya)").waitFor();
  await space.getByRole("checkbox", { name: "Proje kırık noktaları" }).uncheck();
  await until(() => line("KESIT_BANT"), (v) => v.length === 8 + 3 + 8, "seçilen noktalar");
  await space.getByLabel("Ondalık ayracı").selectOption("Virgül");
  await until(() => line("KESIT_YAZI"), (v) => v.includes("km 0+420,00"), "ayraç");

  // satır yüksekliği kâğıtta tutamaçla: 1 mm, kâğıdın enine oranla
  const grip = space.locator(".grip.down").nth(1);
  const b = await grip.boundingBox();
  const wide = (await paper.boundingBox()).width / Number((await paper.getAttribute("viewBox")).split(" ")[2]);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2 + 4 * wide, { steps: 4 });
  await page.mouse.up();
  await until(() => space.getByLabel("Satır yüksekliği").inputValue(), (v) => v === "15 mm", "sürüklenen satır");

  // bant ekleme, değişken, sıralama
  await space.getByRole("button", { name: "+ Bant ekle" }).click();
  await space.getByRole("button", { name: "{KD}" }).click();
  assert.equal(await space.getByLabel("Veri").inputValue(), "{KOT_FARKI}{KD}");
  await space.getByLabel("Veri").fill("{KOT_FARKI}");
  await space.getByRole("button", { name: "Yukarı" }).click();
  await until(items, (v) => v.indexOf("Kot farkı") === v.indexOf("Proje kotu") - 1, "sıra");

  // kaydetme: dosyası, sürümü ve projedeki yeri
  await space.getByRole("button", { name: /^▾ Pafta/ }).click();
  await space.getByLabel("Şablonun adı").fill("Müşteri A — Yol en kesiti");
  assert.match(await space.locator(".tag").innerText(), /^v1 · taslak$/);
  await space.getByRole("button", { name: "Kaydet", exact: true }).click();
  await page.getByRole("status").getByText("Müşteri A — Yol en kesiti kaydedildi").waitFor();
  await dismiss();
  assert.equal(await space.locator(".tag").innerText(), "v1");
  assert.deepEqual(readdirSync(join(folder(), "musteri")), ["Müşteri A — Yol en kesiti.pegaxkesit"]);
  // kaydedilmemiş değişiklik sorulur
  await space.getByLabel("Şablonun adı").fill("Başka");
  await page.evaluate(() => (window.cevap = "Vazgeç"));
  await space.getByRole("button", { name: "İller Bankası tipi kanal kesiti" }).click();
  assert.equal(await space.getByLabel("Şablonun adı").inputValue(), "Başka");
  await space.getByLabel("Şablonun adı").fill("Müşteri A — Yol en kesiti");
  await space.getByRole("button", { name: "İller Bankası tipi kanal kesiti" }).click();
  await until(() => line("KESIT_YAZI"), (v) => v.includes("Ø300") && v.includes("Hendek tabanı"), "kanal örneği");
  if (shots) await page.screenshot({ path: join(shots, "kanal.png") });
  await space.getByRole("button", { name: "Müşteri A — Yol en kesiti" }).click();
  await space.getByRole("button", { name: "Çizime dön" }).click();

  // projede yol olunca gerçek kesitler; şablon projeyle gider
  const O = [465000, 4204000];
  const pi = (x, y) => ({ x: O[0] + x, y: O[1] + y, r: 350, ls: 90 });
  const road = { pis: [pi(0, 0), pi(620, 330), pi(1250, 60)], pvis: [{ s: 0, z: 943 }, { s: 1364, z: 955.9 }], speed: 80, emax: 8, lanes: 3.5, shoulder: 1, crossfall: 2.5, ditchDepth: 0, widening: false, interval: 20 };
  const template = JSON.parse(readFileSync(join(folder(), "musteri", "Müşteri A — Yol en kesiti.pegaxkesit"), "utf8")).template;
  template.paper = "A1";
  template.scale = 200;
  const path = "C:\\x\\Yol.pegax";
  const plot = { template, project: "Bağlantı yolu" };
  await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: true, terrain: { ground: (await ask({ cmd: "choices" }))[0].source, road }, modules: { plot } } });
  await page.evaluate((p) => ((window.sonraki = p), (window.cevap = "Kaydetmeden devam et")), path);
  await page.keyboard.press("Control+o");
  await page.getByText("Yol.pegax").first().waitFor();
  await run("Pafta");
  const panel = page.locator(".jobwin:visible");
  const cross = async () => {
    await panel.getByLabel("Paftanın türü").selectOption({ label: "En kesit" });
    await until(() => panel.locator("p[role=status]").allTextContents(), (v) => /^\d+ sayfa/.test(v[0] ?? ""), "sayfa sayısı");
  };
  const ok = () => panel.locator("[data-ok]").click();
  await cross();
  assert.equal(await panel.getByLabel("Şablon").locator("option:checked").innerText(), "Müşteri A — Yol en kesiti");
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\enkesit.dwg"));
  await panel.getByLabel("DWG olarak yaz").check();
  await ok();
  await page.getByRole("status").getByText("enkesit.dwg kaydedildi").waitFor();
  await dismiss();
  assert.ok(existsSync(projectFile("enkesit.dwg")));
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\enkesit.pdf"));
  await run("Pafta");
  await cross();
  if (await panel.getByLabel("DWG olarak yaz").isChecked()) await panel.getByLabel("DWG olarak yaz").uncheck();
  await ok();
  await page.getByRole("status").getByText("enkesit.pdf kaydedildi").waitFor();
  await dismiss();
  if (shots) (await import("node:fs")).copyFileSync(projectFile("enkesit.pdf"), join(shots, "enkesit.pdf"));

  await run("Pafta");
  await cross();
  await panel.getByRole("button", { name: "Şablon düzenleyici…" }).click();
  await until(() => space.locator(".strip output").innerText(), (v) => v === "Yol · km 0+000", "yolun kesiti");
  await space.getByRole("button", { name: "Sonraki kesit" }).click();
  await until(() => line("KESIT_YAZI"), (v) => v.includes("km 0+020,00") && v.includes("{PROJE_ADI}") === false && v.includes("Bağlantı yolu"), "ikinci kesit");
  if (shots) await page.screenshot({ path: join(shots, "yolkesit.png") });

  // yazılan paftadan şablon geri çıkar
  await page.evaluate(() => (window.cizimYeri = "C:\\x\\enkesit.dwg"));
  await space.getByRole("button", { name: "Örnek paftadan şablon çıkar (DWG)" }).click();
  await page.getByRole("status").getByText("4 satır bulundu").waitFor();
  await dismiss();
  await space.locator(".crumbs").getByText("enkesit").waitFor();
  const tree = await items();
  assert.deepEqual(tree.slice(-5), ["Eksen mesafesi", "Siyah kot", "Kot farkı", "Proje kotu", "+ Bant ekle"]);
  assert.deepEqual(problems, []);
  console.log("✓ kesit şablonu: önizleme, düzenleme, kitaplık, proje, DWG ve PDF paftası, örnekten şablon");
} catch (e) {
  if (shots) await page.screenshot({ path: join(shots, "sablon-hata.png") });
  console.error(problems);
  throw e;
} finally {
  await env.stop();
}
