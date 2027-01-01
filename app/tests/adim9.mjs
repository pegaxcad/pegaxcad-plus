/**
 * Şartname T12.01–T12.14 (şablon, özelleştirme, veri güvenliği, karşılaştırma), ekrandan. Süreç öldürme, bozuk dosya ve bilinen farklı çift
 * çekirdektedir: `crates/pegax-project/tests/{paket,guvenlik,karsilastir}.rs`, `crates/pegax-io/tests/denetim.rs`; performans `./basarim.sh`.
 * Kullanım: node tests/adim9.mjs [test ya da bölüm adı: sablon, arayuz, eklenti, guvenlik, fark]
 */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { circle, dxf, need, point, poly, text } from "./adim1-arac.mjs";
import { E, N, all, near, only, problems, same, session } from "./oturum.mjs";

const at = (l) => l.map(([x, y]) => [E + x, N + y]);
const path = (f) => `C:\\x\\${f}`;
const temp = mkdtempSync(join(tmpdir(), "adim9-"));
const LAYERS = [["0", 7], ["PARSEL", 1], ["YAZI", 7]];
const parcel = (x, y = 0) => poly("PARSEL", at([[x, y], [x + 40, y], [x + 40, y + 25], [x, y + 25]]), true);
const sheet = () => dxf("saha.dxf", LAYERS, [parcel(0), parcel(60), parcel(120), text("YAZI", E + 20, N + 12, 2, "101/1"), point("YAZI", E + 10, N + 40, 905), circle("0", E + 80, N + 50, 8)]);

function desk(o) {
  const { page, env } = o;
  const dialog = page.locator(".dialog");
  const d = {
    dialog,
    until: async (f, what, most = 200) => { for (let k = 0; k < most; k++) { if (await f()) return; await page.waitForTimeout(40); } throw new Error(what); },
    run: async (name) => {
      await page.keyboard.press("Control+k");
      const p = page.locator(".palette");
      await p.waitFor();
      await p.locator("input").fill(name);
      await p.locator("[role=option]").filter({ has: page.getByText(name, { exact: true }) }).first().click();
      await page.waitForTimeout(80);
    },
    file: (f) => env.projectFile(path(f)),
    press: async (name, root = dialog) => { await root.getByRole("button", { name, exact: true }).first().click(); await page.waitForTimeout(80); },
    close: async () => { await page.keyboard.press("Escape"); await dialog.waitFor({ state: "detached" }); },
    save: async (f) => {
      await page.evaluate((p) => (window.kayitYolu = p), path(f));
      const to = d.file(f);
      if (existsSync(to)) unlinkSync(to);
      await page.keyboard.press("Control+Alt+s");
      await d.until(() => existsSync(to), `${f} kaydedilmedi`);
      await page.waitForTimeout(120);
      return env.readProject(path(f));
    },
    open: async (f) => { await page.evaluate((p) => (window.sonraki = p), path(f)); await page.keyboard.press("Control+o"); await page.locator(".files .file .name").getByText(f).first().waitFor(); await page.waitForTimeout(150); },
    message: async (s) => { const m = page.locator(".message", { hasText: s }).first(); await m.waitFor(); return (await m.innerText()).replace(/\s+/g, " "); },
    answer: (s) => page.evaluate((s) => (window.cevap = s), s),
    asked: () => page.evaluate(() => window.soruldu ?? 0),
    fresh: async () => { await page.keyboard.press("Control+n"); await page.waitForTimeout(400); },
    setting: async (name) => page.locator(".settings .set").filter({ hasText: name }).first(),
    /** İndirilen dosyanın içeriği. */
    download: async (f) => { const [l] = await Promise.all([page.waitForEvent("download"), f()]); const to = join(temp, l.suggestedFilename()); await l.saveAs(to); return to; },
  };
  return d;
}
const lines = (page) => page.locator(".command .log > *").allInnerTexts();

async function templates() {
  await session({ file: sheet() }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    await test("T12.01", "Şablon kaydedilir, yeni proje onunla açılır", async () => {
      await edit({ cmd: "layer", name: "YOL_EKSEN", color: 0xff0000 });
      await edit({ cmd: "layers", list: [["YOL_EKSEN", { color: 0xff0000, lineweight: 50, description: "eksen" }]] });
      await d.run("Ayarlar…");
      await (await d.setting("Alan birimi")).locator("select").selectOption("ha");
      await (await d.setting("Ondalık basamak")).locator("input").nth(1).fill("4");
      await d.close();
      await d.run("Sorguyla seç…"); await d.close();
      await d.run("Pafta ekle"); await page.waitForTimeout(300);
      await d.run("Proje şablonu ve paketler…");
      await d.dialog.getByLabel("Paketin adı").fill("Belediye");
      await d.press("Bu projeden paket yap");
      await d.dialog.getByText("Belediye kaydedildi, sürüm 1.").waitFor();
      await d.close();
      const first = await d.save("ilk.pegax");
      // başlangıç ekranı: bütün çizimler kapanınca
      await d.answer("Evet");
      await page.keyboard.press("Control+w");
      await page.locator(".empty.start").waitFor();
      await page.getByLabel("Şablondan yeni").getByRole("button", { name: /Belediye/ }).click();
      await d.until(async () => (await page.locator(".empty").count()) === 0, "şablondan açılmadı");
      await page.waitForTimeout(500);
      const next = await d.save("yeni.pegax");
      const [a, b] = [first.modules, next.modules];
      same(b.units, a.units, "birim"); same(b.units.area, "ha", "alan birimi"); same(next.crs, first.crs, "sistem"); same(b.sheets.length, a.sheets.length, "pafta");
      same(b.package, { name: "Belediye", version: 1 }, "paketin adı");
      const l = (await edit({ cmd: "state" })).layers.find((l) => l.name === "YOL_EKSEN");
      need((l?.color & 0xffffff) === 0xff0000 && l.lineweight === 50 && l.description === "eksen", `katman ${JSON.stringify(l)}`);
      need((await o.ids()).length === 0, "çizimin nesneleri şablona girdi");
      return { value: `birim, sistem, ${b.sheets.length} pafta, katman özellikleri aynı; çizim boş` };
    });
    await test("T12.02", "Yeni sürüm sorulur, tek adımda uygulanır", async () => {
      // kitaplığa ikinci sürüm, başka bir projeden
      await d.open("ilk.pegax");
      await edit({ cmd: "layer", name: "SONRADAN", color: 0x00ff00 });
      await d.run("Proje şablonu ve paketler…");
      await d.dialog.getByLabel("Paketin adı").fill("Belediye"); await d.press("Bu projeden paket yap");
      await d.dialog.getByText("Belediye kaydedildi, sürüm 2.").waitFor(); await d.close();
      // istenmezse değişmez; açık sekmesi kapanır, dosyadan okunur
      await d.answer("Kaydetmeden devam et");
      await d.open("yeni.pegax"); await page.keyboard.press("Control+w"); await page.locator(".files .file .name").getByText("ilk.pegax").first().waitFor();
      await d.answer("Vazgeç");
      const before = await d.asked();
      await d.open("yeni.pegax");
      await d.until(async () => (await d.asked()) > before, "yeni sürüm sorulmadı");
      const has = async () => (await edit({ cmd: "state" })).layers.some((l) => l.name === "SONRADAN" && !l.gone);
      need(!(await has()), "sorulmadan uygulandı");
      const kept = await d.save("yeni.pegax"); same(kept.modules.package.version, 1, "istenmeyen sürüm");
      await d.answer("Evet");
      await d.open("yeni.pegax");
      await d.until(has, "güncelleme uygulanmadı");
      const h = await edit({ cmd: "history" });
      same(h.steps.at(-1).cmd, "package", "son adım");
      const now = await d.save("yeni.pegax"); same(now.modules.package.version, 2, "sürüm");
      return { value: `istenmeyince sürüm 1 kaldı; onaylanınca tek adım, projede sürüm 2` };
    });
    await test("T12.03", "Birim yalnız gösterimi değiştirir", async () => {
      await d.open("ilk.pegax");
      await d.run("Ayarlar…");
      const unit = (await d.setting("Alan birimi")).locator("select");
      await unit.selectOption("m2"); await (await d.setting("Ondalık basamak")).locator("input").nth(1).fill("2"); await d.close();
      await d.open("ilk.pegax");
      const ids = await o.ids();
      const parcels = []; for (const id of ids) { const i = await o.info([id]); if (i.area && Math.abs(i.area - 1000) < 1e-6) parcels.push(id); }
      need(parcels.length === 3, `parsel ${parcels.length}`);
      await o.see(E + 60, N + 15, 1000);
      await o.click(20, 0);
      const side = page.locator("aside.edit");
      await d.until(async () => /1[\s ]000\.00 m²/.test(await side.innerText()), `m² yok: ${(await side.innerText()).slice(0, 300)}`);
      await d.run("Ayarlar…"); await unit.selectOption("da"); await (await d.setting("Ondalık basamak")).locator("input").nth(1).fill("3"); await d.close();
      await d.until(async () => /1\.000 da/.test(await side.innerText()), "dekar yok");
      same((await o.info([parcels[0]])).area, 1000, "çekirdekteki alan");
      return { value: "1 000.00 m² = 1.000 da; çekirdekteki değer 1000" };
    });
    await test("T12.04", "Başlangıç ekranı", async () => {
      await d.open("ilk.pegax");
      await d.answer("Kaydetmeden devam et");
      for (let k = 0; k < 6 && !(await page.locator(".empty.start").count()); k++) { await page.keyboard.press("Control+w"); await page.waitForTimeout(400); }
      const recent = page.getByLabel("Son dosyalar", { exact: true });
      const names = await recent.locator("strong").allInnerTexts();
      need(names.includes("ilk.pegax") && names.includes("yeni.pegax"), `son dosyalar ${names}`);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/baslangic.png` });
      const samples = await page.getByLabel("Örnek projeler").locator("strong").allInnerTexts();
      same(samples.length, 4, "örnek sayısı");
      await recent.locator(".item", { hasText: "yeni.pegax" }).click();
      // “yeni.pegax okunuyor…” iletisi değil, açılmış dosyanın adı
      await page.locator(".files .file .name").getByText("yeni.pegax", { exact: true }).first().waitFor();
      await page.keyboard.press("Control+w"); await page.locator(".empty.start").waitFor();
      await page.getByLabel("Örnek projeler").getByRole("button", { name: /Halihazır harita/ }).click();
      await page.locator(".files .file .name").getByText("harita.dxf").first().waitFor();
      same(await page.evaluate(() => window.ornek), "harita", "örnek");
      return { value: `son dosyalar ${names.length}, örnek ${samples.length}, şablondan yeni T12.01'de` };
    });
  });
}

async function interfaces() {
  await session({ file: sheet(), settings: { quickRight: false } }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    const add = async (label, name, root = d.dialog) => { const i = root.getByRole("textbox", { name: `${label}: komut ekle` }); await i.fill(name); await root.getByRole("option", { name, exact: true }).first().click(); };
    await o.see(E + 60, N + 15, 1000);
    await test("T12.05", "Şerit, hızlı erişim, sağ tık, çift tık, kısayol", async () => {
      await d.run("Arayüzü düzenle…");
      await d.dialog.getByLabel("Yeni sekmenin adı").fill("Benim"); await d.press("Sekme ekle");
      await add("Benim", "Daire"); await add("Benim", "Kübaj hesapla");
      await d.dialog.getByLabel("Çıktı görünsün").uncheck();
      await d.dialog.getByRole("tab", { name: "Hızlı erişim" }).click(); await add("Hızlı erişim", "Tümünü göster");
      await d.dialog.getByRole("tab", { name: "Sağ tık" }).click(); await add("Eklenenler", "Daire"); await add("Gizlenenler", "Ayarlar…");
      await d.dialog.getByRole("tab", { name: "Çift tık" }).click(); await add("Daire", "Katmanlar");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/duzenle.png` });
      await d.close();
      const tabs = page.locator(".ribbontabs button");
      const check = async () => {
        const l = await tabs.allInnerTexts();
        need(l.includes("Benim") && !l.includes("Çıktı"), `sekmeler ${l}`);
        await tabs.filter({ hasText: "Benim" }).click();
        same(await page.locator(".ribbon .group button").allInnerTexts().then((l) => l.map((s) => s.trim())), ["Daire", "Kübaj hesapla"], "sekmenin komutları");
        need(await page.locator(".quickbar [data-command=zoomAll]").count(), "hızlı erişim yok");
      };
      await check();
      const m = await o.menu(100, 60);
      const items = await m.locator("[data-command]").evaluateAll((l) => l.map((e) => e.dataset.command));
      need(items.includes("editCircle") && !items.includes("settings"), `sağ tık ${items}`);
      await page.keyboard.press("Escape");
      // çift tık: dairede Katmanlar, yazıda kendi düzenleyicisi
      const g = await o.glance();
      await page.mouse.dblclick(...g.screen(E + 88, N + 50));
      await page.locator(".layersview, [aria-label=Katmanlar].page, .page").first().waitFor();
      await page.keyboard.press("Escape"); await page.locator(".page").first().waitFor({ state: "detached" }).catch(() => d.run("Katmanlar"));
      await page.reload(); await o.open(); await check();
      await d.run("Arayüzü düzenle…"); await d.press("Varsayılana döndür"); await d.close();
      const l = await tabs.allInnerTexts();
      need(!l.includes("Benim") && l.includes("Çıktı") && !(await page.locator(".quickbar").count()), `sıfırlanmadı ${l}`);
      return { value: "beşi de düzenlendi, yeniden açılınca kaldı, sıfırlandı (kısayol: T8.05)" };
    });
    await test("T12.06", "Ayarlar dosyaya, dosyadan temiz kuruluma", async () => {
      await d.run("Ayarlar…"); await (await d.setting("Tema")).locator("select").selectOption("light"); await d.close();
      await d.run("Arayüzü düzenle…"); await d.dialog.getByRole("tab", { name: "Hızlı erişim" }).click(); await add("Hızlı erişim", "Daire"); await d.close();
      const f = await d.download(() => d.run("Ayarları dosyaya kaydet…"));
      const saved = JSON.parse(readFileSync(f, "utf8"));
      need(saved.settings.ayarlar && saved.settings.ozellestirme && !("sonDosyalar" in saved.settings) && !JSON.parse(saved.settings.ayarlar).pxmm, "dosyanın içeriği");
      await page.evaluate(() => { const c = localStorage.cizici; localStorage.clear(); localStorage.cizici = c; localStorage.ayarlar = JSON.stringify({ pxmm: 4, animate: false }); });
      await page.reload(); await o.open();
      need(!(await page.locator(".quickbar").count()), "temiz kurulum değil");
      const input = page.locator("input[type=file][accept='.json']").last();
      const bad = join(temp, "bozuk.json"); writeFileSync(bad, '{"format":"başka"}');
      await input.setInputFiles(bad); await d.message("ayar dosyası değil");
      await input.setInputFiles(f); await d.message("Ayarlar alındı");
      need(await page.locator(".quickbar [data-command=editCircle]").count(), "hızlı erişim gelmedi");
      same(await page.evaluate(() => document.documentElement.dataset.theme), "light", "tema");
      same(await page.evaluate(() => JSON.parse(localStorage.ayarlar).pxmm), 4, "ekran ölçüsü bu bilgisayarın");
      await d.run("Ayarlar…"); await (await d.setting("Tema")).locator("select").selectOption("dark"); await d.close();
      return { value: `${Object.keys(saved.settings).length} kayıt; bozuk dosya reddedildi, ekran ölçüsü taşınmadı` };
    });
    await test("T12.08", "Kritik ayar izleyici", async () => {
      await d.run("Ayarlar…"); await (await d.setting("Kritik ayar bildirimi")).locator("input").check(); await d.close();
      const w = page.locator(".watch");
      need(!(await w.count()), "değişmeden bildirdi");
      await d.run("Ayarlar…"); await (await d.setting("Alan birimi")).locator("select").selectOption("ha"); await d.close();
      await w.locator("[data-key=units]").waitFor();
      const said = (await w.innerText()).replace(/\s+/g, " ");
      await w.getByRole("button", { name: "Birimler: eski değere dön" }).click();
      await w.waitFor({ state: "detached" });
      await d.run("Ayarlar…"); same(await (await d.setting("Alan birimi")).locator("select").inputValue(), "m2", "birim dönmedi"); await d.close();
      // çizgi tipi ölçeği çizimdedir: dışarıdan değişince de görülür, geri dönünce çizim de döner
      await d.run("Ayarlar…"); await (await d.setting("Kritik ayar bildirimi")).locator("input").uncheck(); await d.close();
      need((await edit({ cmd: "state" })).linetypeScale === 1, "ölçek");
      return { value: said };
    });
  });
}

const GOOD = `${readFileSync(join(import.meta.dirname, "../../testdata/eklenti/ornek.js"), "utf8")}
pegax.command({ id: "dis", title: "Dışarı bak", run() {
  const seen = ["fetch", "XMLHttpRequest", "WebSocket", "importScripts", "indexedDB", "caches", "document", "localStorage", "Worker", "BroadcastChannel"].filter((k) => { try { return typeof self[k] !== "undefined" && self[k] !== undefined; } catch { return false; } });
  pegax.log("erişilen: " + (seen.join(",") || "yok"));
} });
pegax.command({ id: "dolan", title: "Sonsuz döngü", run() { for (;;); } });
`;
async function extensions() {
  await session({ file: sheet() }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    const install = async (code) => { const f = join(temp, "eklenti.js"); writeFileSync(f, code); await d.run("Eklentiler…"); await d.answer("Evet"); await d.dialog.locator("input[type=file]").setInputFiles(f); };
    const logged = (s) => d.until(async () => (await lines(page)).some((l) => l.includes(s)), `günlükte yok: ${s}`, 400);
    await o.see(E + 60, N + 40, 1000);
    await test("T12.07", "Eklenti: komut, panel, nesne türü", async () => {
      await install("// adı yok\nalert(1)"); await d.dialog.getByText("Bu dosya eklenti değil").waitFor(); await d.close();
      await install(GOOD); await d.dialog.getByText("Deneme kuruldu.").waitFor(); await d.close();
      const before = (await edit({ cmd: "history" })).at;
      await d.run("Üç kare çiz"); await d.until(async () => (await o.count()) === 3, "kareler seçilmedi");
      await d.until(async () => (await edit({ cmd: "history" })).at === before + 1, "üç ekleme tek adım olmadı");
      const h = await edit({ cmd: "history" });
      need(h.at === before + 1 && h.steps.at(-1).cmd === "extension", `adım ${h.at - before}`);
      await d.run("Alan toplamı");
      const panel = page.locator('.jobwin[data-job="ext"]');
      await panel.getByLabel("Katsayı").fill("3"); await d.press("Topla", panel);
      await panel.locator("dl").waitFor();
      const got = await panel.locator("dd").allInnerTexts();
      
      same(got, ["6", (3 * (3 * 1000 + 3 * 25)).toFixed(1)], "panelin sonucu"); await page.keyboard.press("Escape"); await panel.waitFor({ state: "hidden" });
      // nesne türü: yerleştir, değerini değiştir
      const ok = () => page.locator(".jobwin [data-ok]").click();
      await d.run("Ağaç"); await panel.getByLabel("Yarıçap").fill("4"); await ok(); await panel.waitFor({ state: "hidden" });
      await o.click(30, 60); await page.keyboard.press("Enter"); await d.until(async () => (await o.count()) === 2, "ağaç yerleşmedi");
      const size = async () => { const b = await edit({ cmd: "extent", ids: await o.chosen() }); return b ? [b[2] - b[0], (b[0] + b[2]) / 2 - E] : [NaN, NaN]; };
      near(await size(), [8, 30], 0.5, "ağacın boyu ve yeri");
      await d.run("Ağaç"); await panel.waitFor();
      same(await panel.getByLabel("Yarıçap").inputValue(), "4", "değer panele gelmedi");
      const [, x0] = await size();
      await panel.getByLabel("Yarıçap").fill("6"); await ok(); await panel.waitFor({ state: "hidden" });
      await d.until(async () => Math.abs((await size())[0] - 12) < 1e-6, "ağaç güncellenmedi");
      near([(await size())[1]], [x0], 1e-3, "ağacın yeri oynadı");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/eklenti.png` });
      return { value: `komut tek adım; panel ${got[0]} alan, toplam ${got[1]}; ağaç r=4 → 6, yeri aynı` };
    });
    await test("T12.07b", "Eklenti dışarı çıkamaz, takılınca durdurulur", async () => {
      await d.run("Dışarı bak"); await logged("erişilen:");
      const l = (await lines(page)).find((s) => s.includes("erişilen:"));
      need(l.includes("yok"), l);
      const t = Date.now(); await d.run("Sonsuz döngü");
      // takılmışken program çalışır
      await o.type("ze"); const free = Date.now() - t; need(free < 4000, `program durdu: ${free} ms`);
      await logged("yanıt vermedi");
      await page.keyboard.press("Control+k"); await page.locator(".palette input").fill("Sonsuz döngü"); await page.waitForTimeout(150);
      need(!(await page.locator(".palette [role=option]", { hasText: "Sonsuz döngü" }).count()), "komutu duruyor"); await page.keyboard.press("Escape");
      await d.run("Eklentiler…"); need(!(await d.dialog.getByLabel("Deneme açık").isChecked()), "açık kaldı"); await d.close();
      return { value: `ağ, depolama ve sayfa kapalı; sonsuz döngü ${((Date.now() - t) / 1000).toFixed(0)} s'de durduruldu, program beklemedi` };
    });
  });
}

async function safety() {
  await session({ file: sheet(), settings: { who: "Ayşe Yılmaz" } }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    await o.see(E + 60, N + 30, 1000);
    const segment = async (k) => { await o.type("l"); await o.type(`${E + k * 5},${N + 70}`); await o.type(`${E + k * 5 + 4},${N + 74}`); await o.calm(); };
    await test("T12.09", "Geri alma kayıttan sonra da sürer, listeden dönülür", async () => {
      for (let k = 0; k < 6; k++) await segment(k);
      const n = (await o.ids()).length;
      await d.save("gecmis.pegax");
      for (let k = 0; k < 3; k++) { await page.keyboard.press("Control+z"); await page.waitForTimeout(80); }
      same((await o.ids()).length, n - 3, "kayıttan sonra geri alma");
      await d.run("İşlem geçmişi…");
      const l = d.dialog.locator("[role=option]"); const c = await l.count(); await l.nth(1).click(); await page.waitForTimeout(150);
      same((await o.ids()).length, n - 5, "listeden dönüş"); await l.nth(c - 1).click(); await page.waitForTimeout(150); same((await o.ids()).length, n, "ileri"); await d.close();
      return { value: `kayıttan sonra 3 adım geri; listeden 1. ve ${c - 1}. adıma (5000 adım: guvenlik.rs)` };
    });
    await test("T12.13", "İşlem günlüğü projede", async () => {
      const p = await d.save("gunluk.pegax");
      const j = p.modules.journal;
      need(j.length > 6 && j.every((a) => a.who === "Ayşe Yılmaz" && Math.abs(Date.now() - a.at) < 600_000), JSON.stringify(j.slice(0, 2)));
      const kinds = [...new Set(j.map((a) => a.cmd))]; for (const k of ["add", "undo", "save"]) need(kinds.includes(k), `${k} yok: ${kinds}`);
      const n = j.length; await d.open("gunluk.pegax"); await segment(9);
      await d.run("İşlem günlüğü…"); await d.dialog.locator(".journal tbody tr").first().waitFor();
      const rows = await d.dialog.locator(".journal tbody tr").allInnerTexts();
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/gunluk.png` });
      need(rows.length > n && rows[0].includes("Çiz"), `satır ${rows.length}/${n}: ${rows[0]}`); await d.close();
      need((await page.locator(".files .dirty").count()) === 1, "değişiklik görülmedi");
      return { value: `${n} satır; ${kinds.join(", ")}; yeniden açılınca sürüyor` };
    });
    await test("T12.10", "Yedek alınır, yedekten dönülür", async () => {
      await page.evaluate(() => { localStorage.ayarlar = JSON.stringify({ ...JSON.parse(localStorage.ayarlar), backup: 0.02, backupKeep: 3 }); });
      await d.save("yedekli.pegax"); await page.reload(); await o.open(); await d.answer("Evet");
      await d.open("yedekli.pegax");
      const disk = readFileSync(d.file("yedekli.pegax"), "utf8");
      const n = (await o.ids()).length;
      for (let k = 10; k < 15; k++) { await segment(k); await page.waitForTimeout(900); }
      // son değişikliğin yedeği de alınsın: sonradan alınan yedek, listedeki en eskisini siler
      await page.waitForTimeout(1800);
      const list = await page.evaluate(() => window.proje("backupList", {}));
      need(list.length === 3, `yedek ${list.length}`);
      same(readFileSync(d.file("yedekli.pegax"), "utf8"), disk, "projenin dosyasına yazıldı");
      await page.evaluate(() => { localStorage.ayarlar = JSON.stringify({ ...JSON.parse(localStorage.ayarlar), backup: 0 }); });
      await d.run("Yedekler…"); await d.dialog.locator(".backups li").first().waitFor(); await d.dialog.locator(".backups li button").last().click();
      await d.message("tarihli yedektir"); await page.waitForTimeout(300);
      const m = (await o.ids()).length; need(m > n && m < n + 5, `yedekteki nesne ${m - n}`);
      need(await page.locator(".files .dirty").count(), "yedek kaydedilmiş görünüyor");
      return { value: `son 3 yedek tutuldu, proje dosyasına yazılmadı; en eskisinden ${m - n}/5 çizgi döndü (SIGKILL: guvenlik.rs)` };
    });
    await test("T12.12", "Bozuk DWG denetlenir", async () => {
      const root = join(import.meta.dirname, "../../testdata");
      const dwg = "sample_AC1015.dwg";
      const b = readFileSync(join(root, dwg)); copyFileSync(join(root, dwg), d.file("saglam.dwg")); writeFileSync(d.file("kesik.dwg"), b.subarray(0, Math.floor(b.length * 0.7)));
      const ask = async (f) => { await page.evaluate((p) => (window.cizimYeri = p), path(f)); await d.run("Dosyayı denetle…"); return d.message(f); };
      const good = await ask("saglam.dwg"); need(good.includes("sağlam"), good);
      const bad = await ask("kesik.dwg"); need(bad.includes("hasarlı"), bad);
      return { value: `${dwg}: ${bad.slice(0, 220)}` };
    });
  });
}

async function first() {
  const big = join(temp, "buyuk.dwg");
  execFileSync(join(import.meta.dirname, "../../target/release/examples/basarim"), ["cizim", big, "1000000"]);
  await session({ file: sheet() }, async (o) => {
    const { page, test } = o;
    const d = desk(o);
    await test("T12.15", "Büyük DWG'nin ilk görüntüsü", async () => {
      await page.evaluate((p) => { window.seyrek = p; window.acmaGecikme = 4000; window.sonraki = "C:\\x\\buyuk.dwg"; }, big);
      const t = Date.now(); await page.keyboard.press("Control+o");
      const g = page.locator(".glimpse"); await g.waitFor(); const took = Date.now() - t;
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/ilk.png` });
      const ink = await g.locator("canvas").evaluate((e) => { const p = e.getContext("2d").getImageData(0, 0, e.width, e.height).data; let n = 0; for (let i = 3; i < p.length; i += 4) n += p[i] > 0; return n / (e.width * e.height); });
      need(ink > 0.05, `boş: ${ink}`); need(took < 1000 * (process.env.CI ? 2 : 1), `${took} ms`);
      await g.waitFor({ state: "detached", timeout: 15000 }); await page.locator(".files .file .name").getByText("buyuk.dwg").first().waitFor();
      return { value: `1 000 000 nesnede ${took} ms (test kanalıyla); açılınca kalktı` };
    });
  });
}

async function difference() {
  await session({ file: sheet() }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    await o.see(E + 60, N + 30, 1000);
    await test("T12.14", "Revizyon karşılaştırma ekranı", async () => {
      await d.save("eski.pegax");
      const by = []; for (const id of await o.ids()) by.push([id, await o.info([id])]);
      const parcels = by.filter(([, i]) => Math.abs((i.area ?? 0) - 1000) < 1e-6).map(([id]) => id);
      // ekrandan: birini sil, birini taşı, bir çizgi ekle
      await o.click(20, 0); await page.keyboard.press("Delete"); await page.waitForTimeout(150);
      await o.click(80, 0); await o.type("m"); await o.type(`${E},${N}`); await o.type(`${E + 3},${N - 4}`); await o.calm();
      await o.type("l"); await o.type(`${E},${N + 60}`); await o.type(`${E + 30},${N + 60}`); await o.calm();
      need(parcels.length === 3, "parsel");
      await page.evaluate((p) => (window.cizimYeri = p), path("eski.pegax"));
      await d.run("Revizyon karşılaştırma"); await page.keyboard.press("Enter"); // tolerans önerilen değerde kalır
      const panel = page.locator('.jobwin[data-job="compareTable"]');
      await panel.locator(".diffrows li").first().waitFor({ timeout: 15000 });
      const counts = await panel.locator(".diffcounts").innerText();
      same([...counts.matchAll(/\d+/g)].map((m) => Number(m[0])), [1, 1, 1], "sayılar");
      const rows = await panel.locator(".diffrows button").evaluateAll((l) => l.map((e) => [e.dataset.what, e.innerText.replace(/\s+/g, " ")]));
      need(rows.some(([w, s]) => w === "changed" && s.includes("taşınmış") && s.includes("5.000 m")), JSON.stringify(rows));
      // üç renk ekranda; ortada açılan pencere başlığından sola çekilir
      const head = await panel.locator("header").boundingBox();
      await page.mouse.move(head.x + 200, head.y + 15); await page.mouse.down(); await page.mouse.move(210, head.y + 15, { steps: 5 }); await page.mouse.up();
      const seen = async (x, y) => { const g = await o.glance(); const [px, py] = g.screen(E + x, N + y).map(Math.round); await page.mouse.move(700, 5); const { pixels } = await import("./adim1-arac.mjs"); const p = await pixels(page, { x: px - 4, y: py - 4, width: 9, height: 9 }, ".decor,.quickplace{visibility:hidden!important}"); let best = [0, 0, 0]; for (let i = 0; i < 9; i++) for (let j = 0; j < 9; j++) { const c = p.get(i, j); if (c[0] + c[1] + c[2] > best[0] + best[1] + best[2]) best = c; } return best; };
      const [green, red, yellow] = [await seen(15, 60), await seen(10, 0), await seen(83, -4)];
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/fark.png` });
      need(green[1] > green[0] + 40 && red[0] > red[1] + 60 && yellow[0] > yellow[2] + 60 && yellow[1] > yellow[2] + 60, `renk ${green} / ${red} / ${yellow}`);
      const sums = (await panel.locator(".diffsums").innerText()).replace(/\s+/g, " ");
      need(/−1[\s ]?000\.00 m²/.test(sums), sums);
      await panel.getByLabel(/^Silinen/).uncheck(); await page.waitForTimeout(150);
      const gone = await seen(10, 0); need(gone[0] < red[0] - 60, `silinen gizlenmedi ${gone}`);
      return { value: `1 eklenen (yeşil), 1 silinen (kırmızı), 1 değişen (sarı); alan farkı −1 000.00 m² (hacim: karsilastir.rs)` };
    });
  });
}

const PARTS = { sablon: templates, arayuz: interfaces, eklenti: extensions, guvenlik: safety, fark: difference, ilk: first };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
