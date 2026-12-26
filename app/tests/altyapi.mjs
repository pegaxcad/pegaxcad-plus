/**
 * Altyapı ekranının testi: tasarımdaki yedi bacalı atıksu hattı (`testdata/altyapi/atiksu.dxf`), beklenen değerler tasarımın kendi hesabı.
 * EKRAN=<klasör> verilirse görüntü tasarımla alt alta yazılır.
 */
import assert from "node:assert/strict";
import { copyFileSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { menu, start } from "./ortam.mjs";

const shots = process.env.EKRAN;
const env = await start({ file: "altyapi/atiksu.dxf", port: 4332, viewport: { width: 1480, height: 1080 }, scale: shots ? 2 : 1 });
const { page, ask, projectFile } = env;
page.setDefaultTimeout(8000);
const space = page.locator(".space.utility");
const clean = (s) => s.replace(/\s/g, " ");
const fact = (name) => space.locator("dt", { hasText: name }).first().locator("+ dd").innerText({ timeout: 400 }).then(clean);
const number = (s) => Number(s.replace(/[^\d.−-]/g, "").replace("−", "-"));
const until = async (read, ok, what) => {
  let v;
  for (let k = 0; k < 100; k++) {
    v = await read().catch(() => null);
    if (v !== null && ok(v)) return v;
    await page.waitForTimeout(50);
  }
  assert.fail(`${what}: ${v}`);
};
const close = (want, tol) => (v) => Math.abs(number(v) - want) <= tol;
const row = (k) => space.locator(".pipes tbody tr").nth(k).locator("td").allInnerTexts();
const type = async (name, value) => {
  const f = space.getByLabel(`${name}, değer`).first();
  await f.fill(value);
  await f.press("Enter");
};
const dismiss = () => page.getByRole("button", { name: "Kapat", exact: true }).click();
const write = async (button, file) => {
  await page.evaluate((f) => (window.kayitYolu = `C:\\x\\${f}`), file);
  await space.getByRole("button", { name: button }).click();
  await page.getByRole("status").getByText(`${file} kaydedildi`).waitFor();
  await dismiss();
  return readFileSync(projectFile(file));
};
const drag = async (locator, dy) => {
  const b = await locator.boundingBox();
  const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + dy / 2);
  await page.mouse.move(x, y + dy);
  await page.mouse.up();
};

try {
  const at = (x, y) => [465000 + x, 4204000 + y];
  const path = "C:\\x\\Hat.pegax";
  const ground = (await ask({ cmd: "choices" })).find((c) => /ZEMIN/.test(c.name ?? c.label ?? JSON.stringify(c)));
  const sewer = {
    layer: "ATIKSU", names: "BACA_NO", sizes: "300", cover: 1.5, speed: [0.5, 3], depth: 5, slopes: [5, 200], along: 4, outer: 1.13, drop: 0.02,
    crossings: [{ layer: "ICMESUYU", d: 150, cover: 1.2 }], nodes: [{ at: at(20, 40), load: 5 }],
  };
  await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: false, terrain: { ground: ground.source }, modules: { utility: { sewer } } } });
  await page.evaluate((p) => (window.sonraki = p), path);
  await page.locator(".empty").waitFor();
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").waitFor();
  await page.waitForTimeout(300);
  await menu(page)("Altyapı ekranı");
  await space.waitFor();

  // tasarımın sayıları
  await until(() => fact(/^Hendek kazısı/), close(928.7, 2), "kazı");
  await space.getByText("Bütün hatlar kriterlere uygun.").waitFor();
  assert.equal(await fact(/^Boru$/), "447.25 m");
  assert.match(await fact(/^Baca/), /^7 adet · Σ 14\.(2[0-3]|19) m$/);
  for (const [name, want, tol] of [["Kum yatak", 270, 0.1], ["Geri dolgu", 618.3, 2], ["İksa", 1978, 4], ["Asfalt", 643.6, 0.1]]) assert.ok(close(want, tol)((await fact(new RegExp(`^${name}`))).replace(/m[²³]/, "")), name);
  const want = [["B1–B2", 76.5, 11.22, 8.1, 0.86, 0.19, 1.5], ["B2–B3", 75.1, 33.62, 11.1, 1.4, 0.17, 1.5], ["B3–B4", 73.4, 30.57, 14, 1.45, 0.19, 1.5], ["B4–B5", 75.7, 5, 17, 0.8, 0.34, 2.1], ["B5–B6", 76.5, 5.51, 20.1, 0.87, 0.36, 1.5], ["B6–B7", 70.2, 34.78, 22.9, 1.75, 0.24, 1.5]];
  for (const [k, w] of want.entries()) {
    const v = await row(k);
    assert.equal(v[0], w[0]);
    [0.001, 0.09, 0.001, 0.0101, 0.0101, 0.0101].forEach((tol, i) => assert.ok(Math.abs(number(v[i + 1]) - w[i + 1]) <= tol, `${w[0]}: ${v}`));
    assert.equal(v[7], "Uygun");
  }
  await space.getByText("ICMESUYU · açıklık 0.60 m").waitFor();
  // hiçbir değer panelden taşmaz
  assert.deepEqual(await space.locator(".right .kv dd").evaluateAll((l) => l.filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent)), []);
  if (shots) {
    await page.mouse.move(5, 5);
    await page.waitForTimeout(400);
    await page.screenshot({ path: join(shots, "altyapi.png") });
  }

  // keşif saklanır; artan ve azalan ona göredir
  await space.getByRole("button", { name: "Mukayese (artan/azalan)" }).click();
  await page.getByText(/Bugünkü metraj keşif olarak saklandı/).waitFor();
  await dismiss();
  await space.getByText("Keşiften bu yana metraj değişmedi.").waitFor();
  await space.getByLabel("Çap (iç)").selectOption("400");
  await until(() => fact(/^Boru Ø300/), (v) => v === "−447.25 m", "azalan boru");
  const csv = (await write("Mukayese (artan/azalan)", "mukayese.csv")).toString("utf8");
  assert.match(csv, /Boru Ø400;m;0,00;447,25;447,25;0,00/);
  assert.equal((await write("Mukayese (artan/azalan)", "mukayese.pdf")).subarray(0, 5).toString(), "%PDF-");
  await space.getByLabel("Çap (iç)").selectOption("300");
  await space.getByText("Keşiften bu yana metraj değişmedi.").waitFor();

  // B3'ün akar kotu yukarı çekilir: örtü azalır, çıkış girişin üstünde kalır
  const knob = space.getByRole("slider", { name: "B3: Akar kotu" });
  await drag(knob, -14);
  await space.locator(".notes.alert", { hasText: "B3: çıkış akar kotu girişten yüksek" }).waitFor();
  await space.locator(".notes.alert", { hasText: /^B3–B4: örtü 0\.\d\d m < 1\.50/ }).waitFor();
  await space.getByText(/^Elle değiştirilmiş baca kotları var/).waitFor();
  await space.getByRole("button", { name: "Otomatik kotla (elle kotları sıfırla)" }).click();
  await space.getByText("Bütün hatlar kriterlere uygun.").waitFor();
  // derine çekilir: eğim yatar, içme suyuyla açıklık en azına iner ama bozulmaz
  await drag(knob, 10);
  await until(() => space.locator(".existingname").textContent(), (v) => v.endsWith("açıklık 0.30 m"), "açıklık");
  await space.getByText("Bütün hatlar kriterlere uygun.").waitFor();
  await space.getByRole("button", { name: "Otomatik kotla (elle kotları sıfırla)" }).click();
  await space.getByText("ICMESUYU · açıklık 0.60 m").waitFor();

  // ölçüt değişince denetim anında yenilenir
  await type("En küçük hız", "0.9");
  await space.locator(".notes.care", { hasText: "B4–B5: hız 0.80 m/s < 0.90 (çökelme riski)" }).waitFor();
  await type("En küçük hız", "0.5");
  await type("Memba girişi", "10");
  await until(async () => (await row(0))[3], (v) => number(v) === 13.1, "memba debisi");
  await type("Memba girişi", "5");
  await until(async () => (await row(0))[3], (v) => number(v) === 8.1, "memba debisi");

  // baca planda sürüklenir: imlecin biçimi bacayı gösterir, en soldaki B1'dir
  const canvas = space.locator(".plan canvas");
  const plan = await canvas.boundingBox();
  let spot = null;
  for (let px = 30; px < plan.width * 0.3 && !spot; px += 8)
    for (let py = 40; py < plan.height - 20 && !spot; py += 8) {
      await page.mouse.move(plan.x + px, plan.y + py);
      if ((await canvas.evaluate((c) => c.style.cursor)) === "move") spot = [plan.x + px, plan.y + py];
    }
  assert.ok(spot, "baca bulunamadı");
  await page.mouse.down();
  await page.mouse.move(spot[0], spot[1] + 30);
  await page.mouse.move(spot[0], spot[1] + 60);
  await page.mouse.up();
  // debi, uzayan boruyla artar (memba 5 l/s, 4 l/s · 100 m)
  await until(() => row(0), (v) => number(v[1]) > 85 && Math.abs(number(v[3]) - 5 - 0.04 * number(v[1])) < 0.06, "sürüklenen baca");
  await until(async () => (await ask({ cmd: "edit", request: { cmd: "state" } })).canUndo, (v) => v, "geri alınabilir");
  assert.equal((await row(0))[0], "B1–B2");

  const pdf = await write("Boy kesit paftası", "kesit.pdf");
  assert.equal(pdf.subarray(0, 5).toString(), "%PDF-");
  if (shots) copyFileSync(projectFile("kesit.pdf"), join(shots, "kesit.pdf")), copyFileSync(projectFile("mukayese.pdf"), join(shots, "mukayese.pdf"));
  await space.getByRole("button", { name: "Çizime işle" }).click();
  await page.getByText("Çizime işlendi").waitFor();
  await dismiss();
  const state = await ask({ cmd: "edit", request: { cmd: "state" } });
  assert.ok(state.layers.some((l) => l.name === "ATIKSU_BACA" && l.count > 0), "çizime işlenen şebeke");
  // panel aynı ayarları gösterir
  await space.getByRole("button", { name: "Ayrıntılı ayarlar" }).click();
  await page.getByRole("complementary", { name: "Altyapı" }).getByText(/^6 boru/).waitFor();
  assert.deepEqual(env.problems, []);
  console.log("altyapı ekranı: tamam");
} catch (e) {
  if (shots) await page.screenshot({ path: join(shots, "altyapi-hata.png") });
  console.error(env.problems);
  throw e;
} finally {
  await env.stop();
}
