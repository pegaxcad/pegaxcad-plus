/** Görünüm yenilemesinin denetimi: eski sürümün her komutu kayıtta ve yeni şeritte, her simge yerinde, düğmenin altı durumu, dar pencerede kaybolan ya da çakışan düğme yok. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { spaceOf, start } from "./ortam.mjs";

/** 0.1 sürümünün komutları: kimliği, adı, menüdeki yeri (menüde durmayanlarda boş). */
const before = JSON.parse(readFileSync(join(import.meta.dirname, "komutlar.json"), "utf8"));
const { page, problems, stop } = await start({ file: "tasarim/PROJE1_SINCAN.dxf", port: 4365, viewport: { width: 1920, height: 1080 } });
page.setDefaultTimeout(8000);
const hex = (s) => `#${s.match(/[\d.]+/g).slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
try {
  await page.getByText("Açık çizim yok").waitFor();
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").waitFor();

  // 1. kayıt: kısayol ekranı bütün komutları listeler
  const box = page.getByLabel("Komut satırı", { exact: true });
  await box.fill("Kısayollar…"); await box.press("Enter");
  await page.locator(".keys tbody tr").first().waitFor();
  const now = new Map(await page.locator(".keys tbody tr").evaluateAll((l) => l.map((r) => [r.dataset.command, r.cells[0].innerText])));
  await page.keyboard.press("Escape"); await page.keyboard.press("Escape");
  assert.deepEqual(before.filter(([id, title]) => now.get(id) !== title), [], "kayıtta yok ya da adı değişmiş");

  // 2. yer: şerit, menüler, başlık, görünüm başlığı, durum çubuğu
  const places = new Map();
  const missing = new Set();
  const put = async (root, where) => {
    for (const [id, bad, group] of await root.locator("[data-command]").evaluateAll((l) => l.map((e) => [e.dataset.command, !!e.querySelector("[data-missing]"), e.closest(".group")?.getAttribute("aria-label") ?? ""]))) {
      if (!places.has(id)) places.set(id, new Set());
      places.get(id).add(group && !where.includes("(") ? `${where} › ${group}` : where);
      if (bad) missing.add(id);
    }
  };
  const menus = async (root, where) => {
    for (const b of await root.locator("[aria-haspopup=menu]:enabled").all()) {
      const group = await b.evaluate((e) => e.closest(".group")?.getAttribute("aria-label") ?? "");
      const at = `${group ? `${where} › ${group}` : where} (açılan menü)`;
      await b.click();
      const m = page.locator(".menu.fixed");
      await put(m, at);
      for (const s of await m.locator(".into").all()) { await s.click(); await put(m, at); }
      await page.keyboard.press("Escape");
    }
  };
  const bar = page.locator(".ribbontabs");
  for (const part of ["header", ".files", "footer"]) await put(page.locator(part), part);
  await menus(bar, "Dosya");
  const tabs = async (space) => {
    for (const tab of await bar.getByRole("tab").all()) {
      const name = `${space} › ${await tab.innerText()}`;
      await tab.click();
      await put(page.locator(".groups"), name);
      await menus(page.locator(".groups"), name);
    }
  };
  await spaceOf(page, "Çizim"); await tabs("Çizim");
  await spaceOf(page, "Harita ve inşaat"); await tabs("Harita");
  // bağlam sekmeleri: yüzey ve yol
  await bar.locator('[data-tab="home"]').click();
  await page.locator('.ribbon .items [data-command="terrain"]').click();
  for (const kind of ["surface", "road"]) {
    if (kind === "road") await page.getByRole("complementary", { name: "Arazi" }).getByRole("tab", { name: "Yol", exact: true }).click();
    await bar.locator(`[data-tab="${kind}"]`).click();
    const name = `Harita › ${await bar.locator(`[data-tab="${kind}"]`).innerText()}`;
    await put(page.locator(".groups"), name); await menus(page.locator(".groups"), name);
  }
  await page.getByRole("button", { name: "Arazi panelini kapat" }).click();
  if (process.env.YERLER) for (const [id, title] of before) console.log(`${id}\t${title}\t${[...(places.get(id) ?? [])].join(" · ")}`);
  assert.deepEqual(before.filter(([id, , menu]) => menu && !places.has(id)).map(([id]) => id), [], "eskiden menüde duran, şimdi yeri olmayan komut");
  assert.deepEqual([...missing], [], "simgesiz komut");
  assert.equal(await page.locator(".ico[data-missing]").count(), 0);

  // 3. düğmenin altı durumu (tasarim/v2/README.md)
  await bar.locator('[data-tab="home"]').click();
  const look = (id) => page.locator(`.ribbon .items [data-command="${id}"]`).first().evaluate((e) => { const s = getComputedStyle(e.closest(".b1, .b2")); return [s.backgroundColor, s.borderTopColor]; });
  const spot = async (id) => { const b = await page.locator(`.ribbon .items [data-command="${id}"]`).first().boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
  await page.mouse.move(960, 600);
  assert.match((await look("editMove"))[0], /, 0\)$/, "normal düğmenin zemini yok");
  await page.mouse.move(...(await spot("editMove")));
  assert.deepEqual((await look("editMove")).map(hex), ["#2c3037", "#3d424b"], "üstünde");
  await page.mouse.down();
  assert.equal(hex((await look("editMove"))[0]), "#15171a", "basılı");
  await page.mouse.move(960, 600); await page.mouse.up();
  assert.deepEqual((await look("editSelect")).map(hex), ["#1d3641", "#2f6377"], "seçili");
  const wall = page.locator(".ribbon [data-later]").first();
  assert.equal(await wall.evaluate((e) => getComputedStyle(e).opacity), "0.45");
  await wall.locator("..").hover();
  await page.locator(".tip", { hasText: "Hazırlanıyor" }).waitFor();
  await wall.click({ force: true });
  assert.equal(await page.locator(".dialog, .space").count(), 0, "hazır olmayan düğme iş yaptı");
  await bar.getByRole("button", { name: "Dosya" }).focus(); await page.keyboard.press("Tab");
  assert.match(await page.evaluate(() => { const s = getComputedStyle(document.activeElement); return `${s.outlineStyle} ${s.outlineWidth} ${s.outlineColor}`; }), /^solid 2px rgb\(76, 201, 240\)/, "odak");

  // 4. dar pencerede sağdan küçülür: hiçbir düğme kaybolmaz, komşusunun üstüne binmez
  const wide = await page.locator(".ribbon .items [data-command]").count();
  for (const width of [1920, 1600, 1440, 1280, 1100, 900]) {
    await page.setViewportSize({ width, height: 900 });
    await page.waitForTimeout(150);
    const r = await page.evaluate(() => {
      const list = [...document.querySelectorAll(".ribbon :is(.b1, .b2), .ribbon .boxes")].map((e) => [e, e.getBoundingClientRect()]);
      const over = [];
      for (let i = 0; i < list.length; i++) for (let j = i + 1; j < list.length; j++) {
        const [a, b] = [list[i][1], list[j][1]];
        if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) over.push(`${list[i][0].innerText} / ${list[j][0].innerText}`);
      }
      return { over, count: document.querySelectorAll(".ribbon .items [data-command]").length, right: Math.round(Math.max(...list.map(([, q]) => q.right))) };
    });
    assert.deepEqual(r.over, [], `${width}: çakışan düğmeler`);
    assert.equal(r.count, wide, `${width}: kaybolan düğme`);
    if (width >= 1280) assert.ok(r.right <= width, `${width}: şerit taşıyor (${r.right})`);
  }
  assert.deepEqual(problems, []);
  console.log(`✓ görünüm: ${before.length} komut kayıtta, ${before.filter((c) => c[2]).length} menü komutunun yeri var, simgeler tam, altı düğme durumu, dar pencerede şerit`);
} finally {
  await stop();
}
