/** Görünüm yenilemesinin denetimi: eski sürümün her komutu kayıtta ve yeni şeritte, her simge yerinde, düğmenin altı durumu, dar pencerede kaybolan ya da çakışan düğme yok. */
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { spaceOf, start } from "./ortam.mjs";
import { CONTEXT } from "../src/ui/ribbonTabs.ts";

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
  // kazı ve nokta sekmeleri kendi panelleriyle açılır
  for (const [kind, title] of [["dig", "Kazı"], ["point", "Toplu nokta işlemi"]]) {
    await box.fill(title); await box.press("Enter");
    await bar.locator(`[data-tab="${kind}"]`).click();
    const name = `Harita › ${await bar.locator(`[data-tab="${kind}"]`).innerText()}`;
    await put(page.locator(".groups"), name); await menus(page.locator(".groups"), name);
    await page.keyboard.press("Escape");
  }
  await box.fill("Seç"); await box.press("Enter");
  // parsel sekmesi seçimle açılır: içeriği aynı düzen dosyasından
  const flat = (l) => l.flatMap((e) => (!e ? [] : typeof e === "string" ? [e] : [...(e.id ? [e.id] : []), ...flat(e.sub ?? []), ...flat(e.more ?? []), ...flat(e.items ?? []), ...flat(e.rest ?? [])]));
  for (const id of flat(CONTEXT.find((q) => q.id === "parcel").groups)) places.set(id, (places.get(id) ?? new Set()).add("Harita › Parsel (alan seçilince)"));
  /** Düğmesi olmayanların çalıştığı yer; hepsi ayrıca Ctrl+K'dadır. */
  const ELSEWHERE = [[/^option:/, "Süren komutun seçeneği: komut satırı, sağ tık"], [/^pick:/, "Seçim çubuğu"], [/^snap:/, "Durum çubuğu; Shift + sağ tık"], [/^grip_/, "Tutamağa sağ tık"], [/^narrow:/, "Seçime sağ tık › Seçimi daralt"], [/^setting:/, "Yönet › Ayarlar"], [/^command(Finish|Back|Cancel)$/, "Süren komuta sağ tık"]];
  const place = (id) => (places.has(id) ? [...places.get(id)].map((p) => p.replace(/^header$/, "Başlık").replace(/^footer$/, "Durum çubuğu").replace(/^\.files$/, "Dosya sekmeleri")).join(" · ") : ELSEWHERE.find(([p]) => p.test(id))?.[1]);
  assert.deepEqual([...now.keys()].filter((id) => !place(id)), [], "yeri olmayan komut");
  const old = new Set(before.map(([id]) => id));
  // çizime göre çoğalanlar (görünüm, katman durumu…) tabloya girmez
  const table = (list) => ["| Komut | Kimlik | Yeri |", "|---|---|---|", ...list.map((id) => `| ${now.get(id)} | \`${id}\` | ${place(id)} |`)].join("\n");
  const added = [...now.keys()].filter((id) => !old.has(id));
  const text = `# Komutların yeri, sürüm 0.3\n\nTablo programdan üretilir: \`YAZ=1 npm run test:gorunum\`. Aynı test, yeri olmayan komut bulursa ya da tablo eskimişse kalır. Bütün komutlar ayrıca Ctrl+K ve komut satırından çalışır. “(açılan menü)” düğmenin ya da grup adının okudur.\n\n## 0.1 sürümünden gelenler (${before.length})\n\n${table(before.map(([id]) => id))}\n\n## 0.2 ve 0.3 sürümünde eklenenler (${added.length})\n\n${table(added)}\n`;
  const doc = join(import.meta.dirname, "../../docs/v3-komutlar.md");
  if (process.env.YAZ) writeFileSync(doc, text);
  assert.ok(readFileSync(doc, "utf8") === text, "docs/v3-komutlar.md eski: YAZ=1 npm run test:gorunum");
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
