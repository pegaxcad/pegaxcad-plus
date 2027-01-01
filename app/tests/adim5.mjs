/**
 * Şartname T8.01–T8.25 (katmanlar ve özellikler), ekrandan. Aynı kuralların çekirdek denetimi `crates/pegax-edit/tests/katman.rs`,
 * `crates/pegax-project/tests/standart.rs` ve `crates/pegax-dwg/tests/kayit.rs`'dedir.
 * Kullanım: node tests/adim5.mjs [test ya da bölüm adı: katman, standart, ozellik, hesap, buyuk]
 */
import { readFileSync, writeFileSync } from "node:fs";
import { circle, dxf, far, frames, high, line, median, need, pixels, poly, text } from "./adim1-arac.mjs";
import { layersOpen, menu } from "./ortam.mjs";
import { jobs } from "./kutu.mjs";
import { all, E, N, near, only, problems, same, session } from "./oturum.mjs";

const at = (l) => l.map(([x, y]) => [E + x, N + y]);
const z3 = (layer, x, y, z) => [[0, "POINT"], [8, layer], [10, E + x], [20, N + y], [30, z]];
const GROUND = [17, 19, 22]; // --canvas

/** Katman ekranının ve özellikler panelinin ortak işleri. */
function desk(o) {
  const { page, edit, env } = o;
  const space = page.locator(".layerspage");
  const aside = page.locator("aside.edit");
  const d = {
    space, aside,
    button: (name, root = space) => root.getByRole("button", { name, exact: true }),
    row: (name) => space.locator(".lt tbody tr").filter({ has: page.getByRole("button", { name, exact: true }) }),
    rows: async () => space.locator(".lt tbody:not([aria-hidden]) .pickname").allInnerTexts(),
    layer: async (name) => (await edit({ cmd: "state" })).layers.find((l) => l.name === name && !l.gone),
    open: async () => { if (!(await space.count())) await menu(page)("Katmanlar"); await space.waitFor(); await space.locator(".lt tbody tr").first().waitFor(); },
    shut: async () => { if (await space.count()) await d.button("Çizime dön").click(); await space.waitFor({ state: "detached" }); await page.waitForTimeout(60); },
    /** Adı verilen pencereyi doldurup kaydeder. */
    name: async (v) => { const w = page.locator(".dialog"); await w.locator("input").first().fill(v); await w.getByRole("button", { name: "Kaydet", exact: true }).click(); await w.waitFor({ state: "detached" }); },
    steps: async () => (await edit({ cmd: "history" })).steps?.length ?? 0,
    until: async (f, what) => { for (let k = 0; k < 60; k++) { if (await f()) return; await page.waitForTimeout(40); } throw new Error(what); },
    /** Yerin çevresinde çizim zemininden en uzak renk. */
    ink: async (x, y, r = 4) => {
      await page.mouse.move(700, 5);
      await frames(page, 3);
      const [px, py] = (await o.glance()).screen(E + x, N + y);
      const p = await pixels(page, { x: Math.round(px) - r, y: Math.round(py) - r, width: 2 * r + 1, height: 2 * r + 1 }, ".decor,.quickplace{visibility:hidden!important}");
      let best = [0, GROUND];
      for (let i = 0; i < p.w; i++) for (let j = 0; j < p.h; j++) { const c = p.get(i, j); if (far(c, GROUND) > best[0]) best = [far(c, GROUND), c]; }
      return best;
    },
    save: async (path) => {
      await page.evaluate((p) => (window.kayitYolu = p), path);
      await page.keyboard.press("Control+Alt+s");
      await page.getByText("kaydedildi").first().waitFor();
      return env.readProject(path);
    },
    pick: async (...list) => { await o.calm(); for (const [x, y] of list) await o.click(x, y); },
    prop: (name) => aside.getByLabel(name, { exact: true }).first(),
  };
  return d;
}
const LAYERS = [["0", 7], ["PARSEL", 2], ["YOL_EKSEN", 1], ["YOL_KENAR", 4], ["KILIT", 3, true], ["HAT", 3], ["BOS", 6], ["COK_UZUN_KATMAN_ADI_ORNEGI", 7]];
const SHEET = [
  poly("PARSEL", at([[0, 0], [30, 0], [34, 20], [2, 24]]), true),
  poly("PARSEL", at([[40, 0], [60, 0], [60, 20], [40, 20]]), true),
  line("YOL_EKSEN", E, N + 40, E + 60, N + 40), line("YOL_KENAR", E, N + 44, E + 60, N + 44),
  line("KILIT", E, N + 50, E + 60, N + 50), line("HAT", E, N + 56, E + 60, N + 56),
  circle("HAT", E + 80, N + 10, 5), text("PARSEL", E + 12, N + 10, 2, "101"),
  line("COK_UZUN_KATMAN_ADI_ORNEGI", E + 70, N + 40, E + 90, N + 40),
];

async function layers() {
  await session({ file: dxf("katman.dxf", LAYERS, SHEET) }, async (o) => {
    const { page, test, edit, ids, see, click, chosen, calm, env } = o;
    const { space, button, row, rows, layer, open, shut, name, until, ink, save, pick } = desk(o);
    await see(E + 45, N + 28, 400);
    await test("T8.01", "Katman yöneticisinin sütunları", async () => {
      await open();
      same(await space.locator(".lt th").allInnerTexts().then((l) => l.map((s) => s.toLocaleLowerCase("tr"))), ["göster", "dondur", "kilit", "yazdır", "renk", "katman", "nesne", "çizgi tipi", "kalınlık", "saydamlık", "açıklama"], "başlıklar");
      need(await space.locator(".lt th").evaluateAll((l) => l.every((e) => e.scrollWidth <= e.clientWidth)), "başlık kesik");
      await button("Yazdırma: HAT").click(); await button("Yazdır: HAT").waitFor();
      const clear = space.getByLabel("Saydamlık: HAT"); await clear.fill("40"); await clear.press("Enter");
      await until(async () => (await layer("HAT")).transparency === 40, "saydamlık");
      const note = space.getByLabel("Açıklama: HAT"); await note.fill("Mevcut içme suyu"); await note.press("Enter");
      await until(async () => (await layer("HAT")).description === "Mevcut içme suyu", "açıklama");
      await space.getByLabel("Çizgi tipi: HAT").selectOption("CIT"); await space.getByLabel("Kalınlık: HAT").selectOption("35");
      await space.getByLabel("HAT katmanının rengi").fill("#ff8800");
      await until(async () => ((await layer("HAT")).color & 0xffffff) === 0xff8800, "renk");
      const l = await layer("HAT"); same([l.plot, l.transparency, l.linetype, l.lineweight, l.count], [false, 40, "CIT", 35, 2], "özellikler");
      // birden çok satır: tek değişiklik hepsine, tek adım
      await row("YOL_EKSEN").click(); await row("YOL_KENAR").click({ modifiers: ["Control"] });
      const was = (await edit({ cmd: "state" })).revision;
      await space.getByLabel("Kalınlık: YOL_KENAR").selectOption("70");
      await until(async () => (await layer("YOL_EKSEN")).lineweight === 70 && (await layer("YOL_KENAR")).lineweight === 70, "çoklu");
      await edit({ cmd: "undo" }); same((await edit({ cmd: "state" })).revision, was, "tek adım");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/T8.01.png` });
      await shut();
      return { value: "11 sütun; 6 özellik değişti; iki satır tek adım" };
    });
    await test("T8.03", "Kilitli katman", async () => {
      const [dim, full] = [await ink(30, 50), await ink(30, 56)];
      // soluklaştırma %40: kalan tam 0,6 kattır, 8 bitlik renk bir basamak yuvarlanır
      need(dim[0] > 10 && dim[0] < 0.6 * full[0] + 1, `soluk ${dim} / ${full}`);
      await pick([30, 50]); same(await chosen(), [], "seçildi");
      await o.type("L"); await o.move(60, 50.05);
      need(/uç/i.test(await o.badge()), `yakalanmadı: ${await o.badge()}`);
      await click(60, 50.05); await o.type(`${E + 70},${N + 60}`); await calm();
      const end = (await o.outline((await ids()).at(-1)))[0]; near(end, [E + 60, N + 50], 1e-9, "uç");
      const locked = (await ids()).length;
      need((await page.evaluate((q) => window.arazi(q), { cmd: "edit", request: { cmd: "delete", ids: [4] } })).detail === "locked", "kilitli silindi");
      return { value: `parlaklık ${dim[0]} / açık katman ${full[0]}; uç yakalandı, silme reddedildi (${locked} nesne)` };
    });
    await test("T8.04", "Geçerli katman", async () => {
      const picker = page.locator(".layerpicker > button").first();
      await picker.click(); await page.locator(".layerpicker").getByRole("option", { name: "HAT" }).first().click();
      await page.getByRole("button", { name: "Geçerli katman: HAT", exact: true }).waitFor();
      await pick([30, 40]); await page.locator('.ribbon .items [data-command="layerOfSelection"]').click();
      await page.getByRole("button", { name: "Geçerli katman: YOL_EKSEN", exact: true }).waitFor();
      return { value: "şeritten; seçilenin katmanı tek tıkla" };
    });
    await test("T8.05", "Pencereye ve paftaya özel görünürlük", async () => {
      await o.run("İki pencere"); await page.waitForTimeout(150);
      const box = page.locator('.layers [aria-label="HAT katmanını aç/kapat"]');
      if (!(await box.isVisible())) await layersOpen(page);
      const states = async () => JSON.parse(await page.locator(".decor").getAttribute("data-marks")).length;
      same(await states(), 2, "pencere");
      const paneInk = async (k, x, y) => { await page.mouse.move(700, 5); await frames(page, 3); const [px, py] = (await o.glance(k)).screen(E + x, N + y); const p = await pixels(page, { x: Math.round(px) - 4, y: Math.round(py) - 4, width: 9, height: 9 }, ".decor,.quickplace{visibility:hidden!important}"); let m = 0; for (let i = 0; i < p.w; i++) for (let j = 0; j < p.h; j++) m = Math.max(m, far(p.get(i, j), GROUND)); return m; };
      await box.uncheck(); await page.waitForTimeout(120);
      const ink2 = [await paneInk(0, 30, 56), await paneInk(1, 30, 56)];
      need(Math.min(...ink2) < 60 && Math.max(...ink2) > 100, `yalnız biri kapanmalı: ${ink2}`);
      await box.check(); await o.run("Tek pencere"); await page.waitForTimeout(100);
      // pafta
      await o.run("Pafta");
      const { box: plot, ok } = jobs(page); await plot.waitFor();
      await plot.getByLabel("Paftanın kendi katmanları").first().check();
      await plot.getByRole("group", { name: "Paftanın kendi katmanları" }).getByLabel("HAT", { exact: true }).uncheck();
      // kutunun Tamam'ı paftayı dosyaya da yazar
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\Pafta.pdf")); await ok();
      await page.waitForTimeout(150);
      const saved = await save("C:\\x\\Pafta.pegax");
      same(JSON.stringify(saved).match(/"hidden":(\[[^\]]*\])/)?.[1], '["HAT"]', "pafta katmanı");
      need(await box.isChecked(), "çizimde kapandı");
      await page.keyboard.press("Escape"); await page.locator(".sheets button").first().click();
      return { value: `pencere: ${ink2.join(" / ")}; paftada kapalı HAT çizimde açık` };
    });
    await test("T8.06", "Katman durumları", async () => {
      await open(); await button("Katman durumunu kaydet…").click(); await name("Açık");
      await button("Gizle: HAT").click(); await button("Dondur: PARSEL").click(); await button("Çöz: PARSEL").waitFor(); await space.getByLabel("Kalınlık: BOS").selectOption("100");
      await until(async () => (await layer("BOS")).lineweight === 100, "kalınlık");
      await button("Katman durumunu kaydet…").click(); await name("Kapalı");
      const was = (await edit({ cmd: "state" })).revision;
      await button("Açık").click(); await button("Gizle: HAT").waitFor(); await button("Dondur: PARSEL").waitFor();
      same((await layer("BOS")).lineweight, -3, "kalınlık dönmedi");
      await shut(); await page.keyboard.press("Control+z"); await until(async () => (await edit({ cmd: "state" })).revision === was, "tek adım değil"); await page.keyboard.press("Control+y");
      const saved = await save("C:\\x\\Durum.pegax");
      same(saved.modules.layerStates.map((s) => s.name), ["Açık", "Kapalı"], "projede");
      return { value: "iki durum; görünürlük, donukluk, kalınlık tek tıkla ve tek adımda; projede" };
    });
    await test("T8.07", "Filtreler ve gruplar", async () => {
      await open(); const find = space.getByLabel("Katman ara", { exact: true });
      await find.fill("YOL_*"); await until(async () => (await rows()).length === 2, "kalıp"); same((await rows()).sort(), ["YOL_EKSEN", "YOL_KENAR"], "YOL_*"); await find.fill("");
      const view = space.getByLabel("Süzgeç"); await view.selectOption("s:locked"); await until(async () => (await rows()).length === 1, "kilitli"); same(await rows(), ["KILIT"], "kilitli");
      await view.selectOption("+"); const w = page.locator(".dialog"); await w.getByLabel("Ad", { exact: true }).fill("Boş uzun"); await w.getByLabel("Ad kalıpları").fill("COK_*, B*"); await w.getByLabel("Boş", { exact: true }).check(); await w.getByRole("button", { name: "Kaydet", exact: true }).click();
      await until(async () => (await rows()).length === 1, "süzgeç"); same(await rows(), ["BOS"], "ad ve kullanım");
      await view.selectOption(""); await row("HAT").click(); await row("PARSEL").click({ modifiers: ["Control"] }); await button("Gruba ekle…").click(); await name("Altlık");
      await until(async () => (await rows()).length === 2, "grup"); same((await rows()).sort(), ["HAT", "PARSEL"], "grup");
      const saved = await save("C:\\x\\Grup.pegax"); same([saved.modules.layerFilters.length, saved.modules.layerGroups[0].layers.length], [1, 2], "projede");
      await view.selectOption(""); await shut();
      return { value: "YOL_* → 2; kilitli → 1; ad + boş → 1; grup → 2" };
    });
    await test("T8.08", "Yalıtma", async () => {
      await pick([30, 40]); await page.keyboard.press("Shift+F4"); await calm(); await page.waitForTimeout(80);
      const hidden = [await ink(30, 40), await ink(30, 56)].map((v) => v[0]); need(hidden[0] > 100 && hidden[1] < 60, `gizle: ${hidden}`);
      await page.keyboard.press("F4"); await page.waitForTimeout(80); const back = await ink(30, 56); need(back[0] > 100, "geri gelmedi");
      await pick([30, 40]); await o.run("Katmanı yalıt, ötekileri soldur"); await calm(); await page.waitForTimeout(80);
      const faded = [await ink(30, 40), await ink(30, 56)].map((v) => v[0]); need(faded[0] > 100 && faded[1] > 10 && faded[1] < 0.5 * faded[0], `soldur: ${faded}`);
      await page.keyboard.press("F4"); await page.waitForTimeout(80); need((await ink(30, 56))[0] > 100, "soluk kaldı");
      return { value: `gizle ${hidden.join("/")}; soldur ${faded.join("/")}; F4 geri` };
    });
    await test("T8.09", "Birleştirme ve toplu ad", async () => {
      await open(); await row("YOL_KENAR").click(); await row("HAT").click({ modifiers: ["Control"] });
      await button("Birleştir…").click(); const w = page.locator(".dialog"); await w.getByLabel("Hedef katman").selectOption("YOL_EKSEN"); await w.getByRole("button", { name: "Birleştir", exact: true }).click();
      await until(async () => !(await layer("HAT")) && !(await layer("YOL_KENAR")), "boş katman kaldı"); same((await layer("YOL_EKSEN")).count, 4, "nesneler");
      await edit({ cmd: "undo" }); await shut(); await page.keyboard.press("Control+y"); await page.keyboard.press("Control+z"); await open();
      await until(async () => (await layer("HAT"))?.count === 2, "geri alınmadı");
      await button("Toplu yeniden adlandır…").click(); await w.getByLabel("Bulunacak").fill("YOL_*"); await w.getByLabel("Yerine").fill("KGM_*_1"); need(/2 katman/.test(await w.innerText()), "önizleme"); await w.getByRole("button", { name: "Uygula", exact: true }).click();
      await until(async () => !!(await layer("KGM_EKSEN_1")) && !!(await layer("KGM_KENAR_1")), "adlar"); await shut();
      return { value: "3 katman → 1, 4 nesne; YOL_* → KGM_*_1" };
    });
    await test("T8.12", "Ad sınırı kayıttan önce", async () => {
      const asked = () => page.evaluate(() => window.soruldu ?? 0);
      const before = await asked();
      await page.evaluate(() => { window.cevap = "Cancel"; window.kayitYolu = "C:\\x\\cikti.ncz"; });
      await page.keyboard.press("Control+Shift+s"); await until(async () => (await asked()) > before, "sorulmadı"); await page.waitForTimeout(100);
      same(await page.getByText("cikti.ncz").count(), 0, "vazgeçilince kaydedildi");
      await open(); need(/COK_UZUN_KATMAN_ADI_ORNEGI → COK_UZUN_KATMAN_ADI_\s*$/m.test(await space.locator(".notes.care").first().innerText()), "liste"); await shut();
      return { value: "NCZ'de kısalacak ad listelendi; vazgeçince dosya yazılmadı" };
    });
  });
}

async function standard() {
  await session({ file: dxf("standart.dxf", LAYERS, SHEET) }, async (o) => {
    const { page, test, edit, ids, see, count, calm, env } = o;
    const { space, button, layer, open, shut, until, save } = desk(o);
    const box = page.locator(".layerspage .standard");
    await see(E + 45, N + 28, 400);
    await test("T8.10", "Standart paketleri", async () => {
      await open(); const pack = box.getByLabel("Standart paketi"); await until(async () => (await pack.locator("option").count()) > 3, "hazır paket yok");
      const ready = await pack.locator('optgroup[label="Hazır"] option').allInnerTexts(); for (const n of ["KGM", "TKGM", "İller Bankası"]) need(ready.some((r) => r.includes(n)), `${n} yok: ${ready}`);
      // çizimden firma paketi
      await box.getByRole("button", { name: "Çizimden paket yap…" }).click(); const w = page.locator(".dialog"); await w.getByLabel("Ad", { exact: true }).fill(`Firma ${Date.now()}`); need((await w.locator("tbody tr").count()) >= 7, "katmanlar");
      const filled = await w.getByLabel("Ad", { exact: true }).inputValue(); await w.getByRole("button", { name: "Kaydet", exact: true }).click(); await w.waitFor({ state: "detached" });
      await until(async () => (await pack.locator('optgroup[label="Firma"] option').allInnerTexts()).includes(filled), "firma rafı");
      await until(async () => (await box.locator("[data-odd]").getAttribute("data-odd").catch(() => "")) === "0", "kendi çizimi uymuyor");
      const saved = await save("C:\\x\\Standart.pegax"); same(saved.modules.standard.name, filled, "projede");
      await page.evaluate(() => (window.cevap = "Sil")); await shut();
      return { value: `hazır: ${ready.join(", ")}; çizimden firma paketi` };
    });
    await test("T8.11", "Standart denetimi", async () => {
      const rule = { name: "Deneme", description: "", byLayer: true, layers: [{ name: "PARSEL", color: 0xff00ff, lineweight: 50 }, { name: "YOL_EKSEN_YENI", aliases: ["YOL_EKSEN"], linetype: "CENTER" }, { name: "YOL_KENAR" }, { name: "KILIT" }, { name: "HAT" }, { name: "BOS" }, { name: "COK_*" }] };
      const path = "C:\\x\\Uyum.pegax"; const p = await env.readProject("C:\\x\\Standart.pegax"); p.modules.standard = rule; env.writeProject(path, p);
      await page.evaluate((x) => (window.sonraki = x), path); await page.keyboard.press("Control+o");
      const badge = page.locator("footer .oddcount"); await badge.waitFor(); same(await badge.innerText(), "Standart: 2", "sayı");
      // nesneye özel renk anında işaretlenir
      const t0 = Date.now(); await page.evaluate((q) => window.arazi(q), { cmd: "edit", request: { cmd: "state" } }); await o.click(30, 44); await o.page.locator("aside.edit").getByLabel("Renk", { exact: true }).selectOption("Sarı");
      await badge.getByText("Standart: 3").waitFor(); const took = Date.now() - t0;
      await calm(); await badge.click(); await space.waitFor(); await until(async () => (await space.locator(".lt tbody .odd").count()) === 2, "satırlar");
      need(/YOL_EKSEN_YENI/.test(await box.innerText()), "önerilen ad");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/T8.11.png` });
      await box.getByRole("button", { name: "Nesneleri seç" }).click(); same(await count(), 1, "uymayan nesne"); await calm();
      const was = (await edit({ cmd: "state" })).revision;
      await page.locator("footer .oddcount").click(); await box.getByRole("button", { name: "Tümünü düzelt" }).click(); await badge.waitFor({ state: "detached" });
      const parcel = await layer("PARSEL"); same([parcel.color & 0xffffff, parcel.lineweight, !!(await layer("YOL_EKSEN")), (await layer("YOL_EKSEN_YENI")).linetype], [0xff00ff, 50, false, "CENTER"], "düzeltme");
      await shut(); await page.keyboard.press("Control+z"); await until(async () => (await edit({ cmd: "state" })).revision === was, "tek adım değil"); await badge.getByText("Standart: 3").waitFor();
      return { value: `2 katman + 1 nesne; nesne değişince ${took} ms içinde işaret; tek tıkla düzeldi, tek adımda geri` };
    });
    void ids; void button;
  });
}

async function properties() {
  await session({ file: dxf("ozellik.dxf", LAYERS, SHEET), viewport: { width: 1480, height: 980 } }, async (o) => {
    const { page, test, edit, info, see, type, click, move, calm, chosen } = o;
    const { aside, prop, pick, until, save, ink } = desk(o);
    const TOL = 1e-6;
    const gauss = (p) => Math.abs(p.reduce((s, a, i) => { const b = p[(i + 1) % p.length]; return s + (a[0] - p[0][0]) * (b[1] - p[0][1]) - (b[0] - p[0][0]) * (a[1] - p[0][1]); }, 0)) / 2;
    const value = async (n) => aside.locator("dt", { hasText: n }).first().locator("+ dd").innerText();
    const rev = async () => (await edit({ cmd: "state" })).revision;
    await see(E + 45, N + 28, 400);
    await test("T8.13", "Özellikler paneli", async () => {
      await pick([1, 12]); const heads = (await aside.locator("h2").allInnerTexts()).map((s) => s.toLocaleLowerCase("tr"));
      for (const h of ["mühendislik", "köşe noktaları", "ek veri"]) need(heads.some((x) => x.startsWith(h)), `${h}: ${heads}`);
      await page.keyboard.press("Control+1"); await aside.waitFor({ state: "hidden" }); await page.keyboard.press("Control+1"); await aside.waitFor();
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/T8.13.png` });
      return { value: heads.join(" · ") };
    });
    await test("T8.14", "Çoklu seçim", async () => {
      await pick([30, 40], [30, 56]);
      same([await prop("Katman").locator("option:checked").innerText(), await prop("Çizgi tipi").locator("option:checked").innerText()], ["Çeşitli", "Katmandan"], "ortak ve farklı");
      await prop("Renk").selectOption("Kırmızı"); await prop("Katman").selectOption("BOS"); await until(async () => (await info(await chosen())).layer === "BOS", "hepsine"); same((await info(await chosen())).color, 1, "renk");
      return { value: "katman Çeşitli, çizgi tipi ortak; iki nesneye birden" };
    });
    await test("T8.25", "Tek geri alma adımı", async () => {
      await pick([30, 40], [30, 56], [30, 44]); const was = await rev(); await prop("Çizgi tipi").selectOption("DASHED"); await until(async () => (await rev()) !== was, "değişmedi");
      await until(async () => (await info(await chosen())).linetype === "DASHED", "hepsi"); await calm(); await page.keyboard.press("Control+z"); await until(async () => (await rev()) === was, "tek adımda dönmedi");
      return { value: "3 nesne, 1 adım" };
    });
    await test("T8.15", "Katmandan, bloktan, özel", async () => {
      await pick([30, 40]); same(await aside.locator("dt.own").count(), 0, "baştan işaretli");
      await prop("Kalınlık").selectOption("100"); await prop("Saydamlık").selectOption("70"); await prop("Renk").selectOption("Yeşil"); await until(async () => (await aside.locator("dt.own").count()) === 3, "işaret");
      const i = await info(await chosen()); same([i.lineweight, i.transparency, i.color], [100, 70, 3], "değer");
      await calm(); const faint = (await ink(30, 40))[0]; need(faint > 30 && faint < 130, `saydamlık çizilmedi: ${faint}`);
      await pick([30, 40]); await prop("Saydamlık").selectOption({ label: "Bloktan" }); await until(async () => (await info(await chosen())).transparency === -2, "bloktan");
      await aside.getByRole("button", { name: "Hepsini katmandan al" }).click(); await until(async () => (await aside.locator("dt.own").count()) === 0, "katmandan");
      return { value: `3 özel değer işaretli; %70 saydam çizgi parlaklığı ${faint} / 255` };
    });
    await test("T8.16", "Çizgi tipleri", async () => {
      await pick([30, 56]); const list = await prop("Çizgi tipi").locator("option").allInnerTexts();
      for (const n of ["Sınır", "Çit", "İstinat duvarı", "Yol ayırıcı"]) need(list.includes(n), `${n} yok`);
      /** Çizgi boyunca boyalı piksel payı ve parça sayısı. */
      const runs = async () => { await calm(); await page.mouse.move(700, 5); const l = await o.glance(); const [a, b] = [l.screen(E + 1, N + 56), l.screen(E + 59, N + 56)]; const p = await pixels(page, { x: Math.round(a[0]), y: Math.round(a[1]) - 3, width: Math.round(b[0] - a[0]), height: 7 }, ".decor,.quickplace{visibility:hidden!important}"); let [n, was] = [0, false]; for (let i = 0; i < p.w; i++) { let on = false; for (let j = 0; j < p.h; j++) on ||= far(p.get(i, j), GROUND) > 90; if (on && !was) n++; was = on; } return n; };
      const solid = await runs(); await pick([30, 56]); await prop("Çizgi tipi").selectOption("DASHED"); await page.waitForTimeout(100); const dashed = await runs();
      await pick([30, 56]).then(() => 0); if (!(await chosen()).length) await click(2, 56);
      const scale = prop("Tip ölçeği"); await scale.fill("0.5"); await scale.press("Enter"); await until(async () => (await info(await chosen())).linetypeScale === 0.5, "nesne ölçeği"); const half = await runs();
      await click(2, 56); await aside.locator("summary", { hasText: "Çizimin çizgi tipi ölçeği" }).click(); const whole = prop("Çizimin çizgi tipi ölçeği"); await whole.fill("2"); await whole.press("Enter"); await until(async () => (await edit({ cmd: "state" })).linetypeScale === 2, "genel ölçek"); const doubled = await runs();
      need(solid === 1 && dashed > 2 && half > 1.6 * dashed && Math.abs(doubled - dashed) <= 1, `parça: ${[solid, dashed, half, doubled]}`);
      return { value: `parça sayısı: sürekli ${solid}, kesikli ${dashed}, nesne ½ ${half}, genel ×2 ${doubled}` };
    });
    await test("T8.17", "Çizgi kalınlığı", async () => {
      await pick([30, 56]); await prop("Kalınlık").selectOption("200"); await calm();
      const thick = async () => { await page.mouse.move(700, 5); const [px, py] = (await o.glance()).screen(E + 30, N + 56); const p = await pixels(page, { x: Math.round(px), y: Math.round(py) - 10, width: 1, height: 21 }, ".decor,.quickplace{visibility:hidden!important}"); let n = 0; for (let j = 0; j < p.h; j++) n += far(p.get(0, j), GROUND) > 90; return n / p.k; };
      // yavaş makinede kare geç gelir: beklenen kalınlık ekranda görünene kadar, en çok 5 sn; gelmezse son okunan değerle düşer
      const seen = async (ok) => { let v; for (const end = Date.now() + 5000; !ok((v = await thick())) && Date.now() < end;) await page.waitForTimeout(100); return v; };
      const on = await seen((v) => v >= 6); await o.run("Çizgi kalınlığı"); const off = await seen((v) => v <= 2); await o.run("Çizgi kalınlığı"); const again = await seen((v) => v === on);
      need(on !== off && Math.max(on, off) >= 6 && Math.min(on, off) <= 2 && again === on, `${on} / ${off} / ${again}`);
      return { value: `${Math.max(on, off)} px ↔ ${Math.min(on, off)} px (2 mm); çıktıda gerçek kalınlık: crates/pegax-plot/tests/pafta.rs` };
    });
    await test("T8.18", "Mühendislik özellikleri", async () => {
      await pick([1, 12]); const v = (await info(await chosen())).single.vertices; const a = gauss(v);
      need((await value("Alan")).replace(/\s/g, "") === `${a.toFixed(2)}m²`, `${await value("Alan")} / ${a}`); same(await value("Köşe sayısı"), "4", "köşe");
      // köşe eklenince canlı
      await o.run("Köşe ekle"); await click(15, 0.02); await calm(); await click(1, 12); same(await value("Köşe sayısı"), "5", "canlı köşe sayısı");
      const cell = async (r, c, s) => { await aside.locator(".vertices tbody tr").nth(r).locator("td").nth(c).locator("button").click(); const i = aside.locator(".vertices input"); await i.fill(s); await i.press("Enter"); await page.waitForTimeout(100); };
      await pick([30, 40]); await cell(0, 3, "100"); await cell(1, 3, "103"); same([await value("Kot aralığı"), await value("Eğim")], ["100.00 – 103.00 m", "%5.00"], "kot ve eğim");
      return { value: `alan ${a.toFixed(2)} m², köşe 4 → 5; kot 100–103 m, eğim %5` };
    });
    const goals = {};
    await test("T8.19", "Alan hedefi", async () => {
      await pick([1, 12]); await aside.getByRole("button", { name: "Alanı değiştir…" }).click(); const f = aside.locator("form.goal");
      const before = (await info(await chosen())).single.vertices; await f.getByLabel("İstenen alan (m²)").fill("750");
      await click(32, 10); same(await f.locator("select").inputValue(), "1", "kenar çizimden"); await aside.locator(".effects").waitFor();
      same((await info(await chosen())).single.vertices, before, "önizleme çizimi değiştirdi"); if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/T8.19.png` });
      const request = { cmd: "edgeArea", id: (await chosen())[0], index: 1, area: 750 }; const shown = (await edit({ cmd: "preview", request })).lines;
      await f.getByRole("button", { name: "Uygula", exact: true }).click(); await until(async () => Math.abs((await info(await chosen())).area - 750) < 1e-3, "alan"); const after = (await info(await chosen())).single.vertices;
      const flat = (l) => l.map((p) => p.slice(0, 2)); need(shown.some((l) => flat(after).every((p) => l.some((q) => q[0] === p[0] && q[1] === p[1]))), "önizleme farklı");
      goals.after = after; goals.before = before;
      return { value: `750 m²; kenar 2–3 önizlemeli taşındı` };
    });
    await test("T8.24", "Ters alanın doğruluğu", async () => {
      await pick([1, 12]); const id = (await chosen())[0]; const start = (await info([id])).single.vertices; let worst = 0; let n = 0;
      for (const index of [0, 1, 2, 3]) for (const area of [500, 640.123456, 725.5, 900]) {
        const s = (await edit({ cmd: "preview", request: { cmd: "edgeArea", id, index, area } })).lines[0]; const p = s.slice(0, 4); worst = Math.max(worst, Math.abs(gauss(p) - area)); n++;
        // kenar paralel kalmalı
        const [a, b, c, d] = [start[index], start[(index + 1) % 4], p[index], p[(index + 1) % 4]]; const cross = ((b[0] - a[0]) * (d[1] - c[1]) - (b[1] - a[1]) * (d[0] - c[0])) / (Math.hypot(b[0] - a[0], b[1] - a[1]) * Math.hypot(d[0] - c[0], d[1] - c[1])); need(Math.abs(cross) < 1e-9, `paralel değil: ${cross}`);
      }
      const applied = goals.after ? Math.abs(gauss(goals.after) - 750) : 0; worst = Math.max(worst, applied); need(worst < TOL, `sapma ${worst}`);
      return { value: `${n} hedefte en büyük sapma ${worst.toExponential(1)} m² (Gauss alanı, ayrı hesap)` };
    });
    await test("T8.20", "Köşe tablosu", async () => {
      await pick([1, 12]); const row = aside.locator(".vertices tbody tr"); await row.nth(1).locator("td").nth(1).locator("button").click(); const cell = aside.locator(".vertices input"); await cell.fill(String(E + 31.125)); await cell.press("Enter"); await page.waitForTimeout(120);
      near((await info(await chosen())).single.vertices[1], [E + 31.125, N], 1e-9, "Doğu");
      // imleç köşede: satırı seçili; satırın üstünde: köşe işaretli
      await move(34, 20); await until(async () => (await row.nth(2).getAttribute("aria-selected")) === "true", "çizimden tabloya");
      await row.nth(3).hover(); await page.waitForTimeout(80); const [px, py] = (await o.glance()).screen(E + 2, N + 24); const p = await pixels(page, { x: Math.round(px) - 6, y: Math.round(py) - 6, width: 13, height: 13 }); let yellow = 0; for (let i = 0; i < p.w; i++) for (let j = 0; j < p.h; j++) yellow += far(p.get(i, j), [245, 166, 35]) < 40; need(yellow > 5, "tablodan çizime");
      return { value: "Doğu düzenlendi; satır ↔ köşe iki yönde" };
    });
    await test("T8.21", "Ek veri", async () => {
      await pick([1, 12]); const add = async (n, v) => { await prop("Yeni alan").fill(n); await prop("Yeni alan").press("Enter"); await prop(n).fill(v); await prop(n).press("Enter"); await until(async () => (await info(await chosen())).data.some((d) => d[0] === n && d[1] === v), n); };
      await add("malik", "A. Yılmaz"); await add("pafta no", "12");
      await calm(); await o.run("Sorguyla seç…"); const q = page.locator(".dialog"); await q.locator('input[name="query"]').fill('veri.malik = "A. Yılmaz" ve [pafta no] = 12'); await q.getByText("1 nesne").waitFor(); await q.getByRole("button", { name: "Seç", exact: true }).click(); await until(async () => (await chosen()).length === 1, "sorgu");
      const id = (await chosen())[0]; await aside.locator("summary", { hasText: /^Değiştir$/ }).click(); await prop("Etiket kalıbı").fill("{malik} · {alan} m²"); const had = await o.ids(); await aside.getByRole("button", { name: "Alan yaz" }).click(); await page.waitForTimeout(150);
      const label = (await o.ids()).find((i) => !had.includes(i)); const textOf = async (i) => (await info([i])).single?.text; need(/^A\. Yılmaz · \d+[.,]\d\d m²$/.test(await textOf(label)), `etiket: ${await textOf(label)}`);
      await prop("malik").fill("B. Kaya"); await prop("malik").press("Enter"); await until(async () => (await info(await o.ids())).count && (await Promise.all((await o.ids()).slice(-3).map(textOf))).some((s) => s?.startsWith("B. Kaya")), "etiket yenilenmedi");
      const saved = await save("C:\\x\\Veri.pegax"); same(saved.modules.dataFields, ["malik", "pafta no"], "alanlar projede"); need(JSON.stringify(saved).includes("B. Kaya"), "değer projede"); void id;
      return { value: "sorgu 1 nesne; etiket malik değişince yenilendi; alanlar ve değer projede (DWG: crates/pegax-dwg/tests/kayit.rs)" };
    });
  });
}

async function calculation() {
  const grid = [];
  for (let i = 0; i <= 10; i++) for (let j = 0; j <= 6; j++) grid.push(z3("ZEMIN", 20 * i, 20 * j, 100 + 0.03 * 20 * i));
  await session({ file: dxf("hesap.dxf", [["0", 7], ["ZEMIN", 8], ["HAT", 3]], [...grid, line("HAT", E + 30, N + 30, E + 50, N + 30)]), settings: { hiddenLayer: "ask" } }, async (o) => {
    const { page, env, test, edit, calm } = o;
    const { layer, until } = desk(o);
    const path = "C:\\x\\Hesap.pegax";
    const terrain = { ground: (await env.ask({ cmd: "choices" }))[0].source, reference: { kind: "level", z: 102 } };
    await env.ask({ cmd: "projectSave", path: env.projectFile(path), work: { crs: 5254, visible: [], terrainOpen: false, terrain, modules: {} } });
    await page.evaluate((p) => (window.sonraki = p), path);
    await page.keyboard.press("Control+o");
    const net = page.locator(".explorer button", { hasText: /m³/ }).first();
    // Katmanlar sekmesi öndeyken gezgin gizlidir: satır sonu yazılmaz
    const amount = async () => (await net.innerText()).replace(/\s+/g, "").replace("+", " +");
    await net.waitFor({ timeout: 15000 }); await calm();
    await test("T8.02", "Kapalı ve donuk katman", async () => {
      const [was, box, w] = [await amount(), (n) => page.locator(`.layers [aria-label="${n} katmanını aç/kapat"]`), page.locator(".dialog")];
      if (!(await box("HAT").isVisible())) await layersOpen(page);
      // hesapta olmayan katman sorulmaz
      await box("HAT").uncheck(); await page.waitForTimeout(250); same(await w.count(), 0, "gereksiz soru"); await box("HAT").check();
      await box("ZEMIN").uncheck(); await w.getByText("ZEMIN").first().waitFor(); await w.getByRole("button", { name: "Hesapta kalsın" }).click(); await w.waitFor({ state: "detached" }); await page.waitForTimeout(300);
      same([await amount(), (await layer("ZEMIN")).frozen], [was, false], "hesapta kalmadı");
      await box("ZEMIN").check(); await page.waitForTimeout(100); await box("ZEMIN").uncheck(); await w.getByRole("button", { name: "Hesaptan da çıkar" }).click(); await until(async () => (await layer("ZEMIN")).frozen, "donmadı");
      await net.waitFor({ state: "detached" }); same((await edit({ cmd: "all", visible: [true, true, true] })).length, 1, "donuk seçilir");
      await box("ZEMIN").click(); await until(async () => !(await layer("ZEMIN")).frozen, "çözülmedi"); await net.waitFor({ state: "attached" }); await until(async () => (await amount()) === was, "aynen dönmedi"); need(await box("ZEMIN").isChecked(), "görünmüyor");
      return { value: `kübaj ${was.replace(/\s+/g, " ").trim()}: kapalıyken aynı, donukken yok, çözülünce aynı` };
    });
  });
}

/** 10 000 katman; ardından 200 000 nesneli katmanın dondurulması. */
async function big() {
  const names = Array.from({ length: 10_000 }, (_, i) => `${["YOL", "KESIT", "PARSEL", "ALTYAPI"][i % 4]}_${String(i).padStart(5, "0")}`);
  await session({ file: dxf("cok.dxf", [["0", 7], ...names.map((n, i) => [n, 1 + (i % 7)])], names.map((n, i) => line(n, E + (i % 100), N + Math.floor(i / 100), E + (i % 100) + 0.8, N + Math.floor(i / 100)))) }, async (o) => {
    const { page, test } = o;
    const { space, open, shut } = desk(o);
    await test("T8.22", "10 000 katman", async () => {
      const opening = [];
      const searching = [];
      for (let k = 0; k < 6; k++) {
        await page.keyboard.press("Escape");
        await page.locator('.ribbontabs [data-tab="home"]').click();
        opening.push(await page.evaluate(() => new Promise((done) => {
          const item = document.querySelector('.ribbon .items [data-command="layers"]'); const t = performance.now();
          const look = () => (document.querySelectorAll(".lt tbody:not([aria-hidden]) tr").length > 5 ? requestAnimationFrame(() => done(performance.now() - t)) : requestAnimationFrame(look));
          item.click(); look();
        })));
        for (const q of ["YOL_*", "0042", "YOL_*, KESIT_*", "yok", "parsel_0", ""]) searching.push(await page.evaluate((q) => new Promise((done) => {
          const input = document.querySelector(".lt").closest(".layerspage").querySelector(".find input"); const want = q === "" ? 10001 : q === "yok" ? 0 : -1; const table = document.querySelector(".lt"); const was = table.dataset.count; const t = performance.now();
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, q); input.dispatchEvent(new Event("input", { bubbles: true }));
          const look = () => ((want < 0 ? table.dataset.count !== was : Number(table.dataset.count) === want) ? requestAnimationFrame(() => done(performance.now() - t)) : requestAnimationFrame(look)); look();
        }), q));
        if (k === 5 && process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/T8.22.png` });
        await shut();
      }
      need((await page.locator(".layers li").count()) < 200, "gezgin bütün satırları çiziyor");
      void open; void space;
      // tek ölçüm makinenin duraksamasına rastlayabilir: aramada %95, en uzunu da yazılır
      const [a, b] = [Math.max(...opening), high(searching)];
      need(a <= 300 && b <= 50, `açılış ${opening.map(Math.round)} ms, arama ${searching.map(Math.round)} ms`);
      return { value: `açılış en çok ${a.toFixed(0)} ms (ortanca ${median(opening).toFixed(0)}), ${searching.length} aramanın %95'i ${b.toFixed(0)} ms içinde (ortanca ${median(searching).toFixed(0)}, en uzun ${Math.max(...searching).toFixed(0)})` };
    });
  });
  const many = [line("HAT", E, N - 5, E + 400, N - 5)];
  for (let i = 0; i < 200_000; i++) many.push(line("DOLU", E + (i % 500), N + Math.floor(i / 500), E + (i % 500) + 0.7, N + Math.floor(i / 500) + 0.5));
  await session({ file: dxf("donuk.dxf", [["0", 7], ["HAT", 3], ["DOLU", 2]], many) }, async (o) => {
    const { page, test, edit } = o;
    await test("T8.23", "Donuk katmanın maliyeti", async () => {
      const visible = [true, true, true];
      const mid = async (f) => { const t = []; for (let k = 0; k < 15; k++) { const a = performance.now(); await f(k); t.push(performance.now() - a); } return median(t); };
      const cost = async () => {
        const all = await mid(() => edit({ cmd: "all", visible }));
        // yakalama: yoğun yerde 40 m yarıçap, ağ gidiş gelişi dahil
        const snap = await mid((k) => edit({ cmd: "snap", x: E + 200 + k, y: N + 200, max: 40, from: null, visible }));
        const empty = await mid((k) => edit({ cmd: "snap", x: E - 3000 + k, y: N, max: 40, from: null, visible }));
        return { all, snap, empty, bytes: (await edit({ cmd: "all", visible })).length };
      };
      const full = await cost(); await edit({ cmd: "layers", list: [["DOLU", { frozen: true }]] }); const frozen = await cost();
      need(frozen.bytes === 1 && frozen.all < full.all / 5 && frozen.snap < frozen.empty + 1 && frozen.snap < full.snap, JSON.stringify({ full, frozen }));
      void page;
      return { value: `200 000 nesne: seçim ${full.all.toFixed(1)} → ${frozen.all.toFixed(1)} ms, yakalama ${full.snap.toFixed(1)} → ${frozen.snap.toFixed(1)} ms (boş yerde ${frozen.empty.toFixed(1)}); çizim süresi: crates/pegax-edit/tests/katman.rs` };
    });
  });
}

const PARTS = { katman: layers, standart: standard, ozellik: properties, hesap: calculation, buyuk: big };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
