// Sekmeler: birden çok çizim, ayrı düzenleme ve geri alma, bakılan yer, kurtarma kopyaları, kapatma.
import assert from "node:assert/strict";
import { join } from "node:path";
import { menu, start } from "./ortam.mjs";

const env = await start({ file: "yol/baglanti.dxf", port: Number(process.env.PORT ?? 4335), viewport: { width: 1480, height: 900 }, scale: 2 });
const { page, ask, copies, until, problems } = env;
const shots = process.env.EKRAN;
const run = menu(page);
const active = async (name) => page.waitForFunction((n) => document.querySelector(".files .file")?.innerText.replace(/^•\s*/, "") === n, name);
const others = () => page.locator(".files .parked").allInnerTexts();
const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
const count = async () => (await ask({ cmd: "edit", request: { cmd: "state" } })).layers.reduce((n, l) => n + l.count, 0);
const settle = async (n) => {
  for (let k = 0; (await count()) !== n; k++) {
    assert.ok(k < 60, `${n} nesne bekleniyordu, ${await count()}`);
    await page.waitForTimeout(50);
  }
};
const type = async (...lines) => {
  for (const s of lines) {
    await page.getByLabel("Komut satırı", { exact: true }).fill(s);
    await page.keyboard.press("Enter");
  }
};
/** Tuvalin ortasındaki koordinat. */
const middle = async () => {
  const b = await page.locator(".stage").boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2 + 1);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  return page.locator("footer .coord").innerText();
};

try {
  await page.locator(".empty").waitFor();
  await page.keyboard.press("Control+o");
  await active("baglanti.dxf (içe aktarıldı)");
  const all = await count();
  // yakınlaştırılan yer sekmeyle kalır
  const b = await page.locator(".stage").boundingBox();
  await page.mouse.move(b.x + 200, b.y + 200);
  await page.mouse.wheel(0, -600);
  const place = await middle();

  await page.keyboard.press("Control+n");
  await active("adsız");
  assert.deepEqual(await others(), ["baglanti.dxf (içe aktarıldı)"]);
  assert.equal(await count(), 0);
  await type("çizgi", "0,0", "10,0", "10,10");
  await page.keyboard.press("Escape");
  const drawn = await (async () => {
    for (let k = 0; !(await count()); k++) assert.ok(k < 60), await page.waitForTimeout(50);
    await page.waitForTimeout(200);
    return count();
  })();

  // sekme değişince bekleyen kurtarma kopyası beklemeden yazılır
  await page.keyboard.press("Control+Tab");
  await active("baglanti.dxf (içe aktarıldı)");
  assert.equal(copies().length, 1);
  assert.equal(await count(), all);
  assert.equal(await middle(), place);
  assert.equal(await page.locator(".files .parked").getByRole("img", { name: "Kaydedilmemiş sekme" }).count(), 1);
  if (shots) await page.screenshot({ path: join(shots, "sekmeler.png") });

  // geri alma her sekmede kendi adımlarını alır
  await page.keyboard.press("Control+a");
  await page.waitForFunction(() => document.querySelector(".edit").dataset.count !== "0");
  await page.keyboard.press("Delete");
  await page.waitForTimeout(300);
  const less = await count();
  assert.ok(less < all);
  await run("Sonraki sekme");
  await active("adsız");
  assert.equal(await count(), drawn);
  await until((c) => c.length === 2, "iki sekmenin kopyası");
  await page.keyboard.press("Control+z");
  for (let k = 0; (await count()) >= drawn; k++) assert.ok(k < 60), await page.waitForTimeout(50);
  await page.keyboard.press("Control+y");
  await settle(drawn);
  await page.keyboard.press("Control+Tab");
  await active("baglanti.dxf (içe aktarıldı)");
  assert.equal(await count(), less);
  await page.keyboard.press("Control+z");
  await settle(all);

  // açılamayan dosya öndeki sekmeyi bozmaz; açık dosya yeniden okunmaz, sekmesine geçilir
  await answer({ sonraki: "bozuk.dxf" });
  await page.keyboard.press("Control+o");
  await page.getByRole("alert").getByText(/^DWG R11\/R12/).waitFor();
  assert.equal(await count(), all);
  assert.equal((await others()).length, 1);
  await page.keyboard.press("Control+Tab");
  await active("adsız");
  await answer({ sonraki: "C:\\Projeler\\yol/baglanti.dxf" });
  await page.keyboard.press("Control+o");
  await active("baglanti.dxf (içe aktarıldı)");
  assert.equal((await others()).length, 1);

  // tam ekran işteyken kısayol sekme değiştirmez
  await run("Kesit şablonu");
  await page.locator(".space.template").waitFor();
  await page.keyboard.press("Control+Tab");
  await page.waitForTimeout(200);
  assert.equal(await page.locator(".space.template").count(), 1);
  await page.getByRole("button", { name: "Çizime dön" }).click();

  // kapatma: kaydedilmemiş sekme öne gelir ve sorulur
  await answer({ cevap: "Vazgeç", soruldu: 0 });
  await page.locator(".parked").hover();
  await page.locator(".parked .shut").click();
  await page.waitForFunction(() => window.soruldu === 1);
  await active("adsız");
  assert.equal(await count(), drawn);
  await answer({ cevap: "Kaydetmeden devam et" });
  await page.keyboard.press("Control+w");
  await active("baglanti.dxf (içe aktarıldı)");
  assert.deepEqual(await others(), []);
  assert.equal(await count(), all);
  await until((c) => !c.length, "kapanan sekmenin kopyası");

  // sayfa çökünce iki sekmenin çalışması da kurtarılır
  await page.keyboard.press("Control+n");
  await active("adsız");
  await type("çizgi", "0,0", "5,5");
  await page.keyboard.press("Escape");
  await until((c) => c.length === 1, "çökmeden önce");
  await page.reload();
  const list = page.getByRole("region", { name: "Kurtarılabilir çalışma" });
  await list.getByRole("button", { name: "Kurtar" }).click();
  await active("adsız");
  await page.getByRole("status").getByText(/^Çalışma henüz projeye kaydedilmedi/).waitFor();
  await answer({ cevap: "Kaydetmeden devam et" });
  await page.keyboard.press("Control+w");
  await page.locator(".empty").waitFor();
  await until((c) => !c.length, "son sekme");
  assert.deepEqual(problems, []);
  console.log("✓ sekmeler: ayrı çizim, geri alma, görünüm ve kurtarma; açma, kapatma");
} catch (e) {
  if (shots) await page.screenshot({ path: join(shots, "sekme-hata.png") });
  console.error(problems, copies().length);
  throw e;
} finally {
  await env.stop();
}
