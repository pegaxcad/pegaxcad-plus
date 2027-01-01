/**
 * Şartname T6.10–T6.17 (harita nesneleri), T13 (içe ve dışa aktarma), T14 (ölçme) ve T15 (koordinat), ekrandan. Aynı kuralların çekirdek denetimi
 * `crates/pegax-project/tests/{alisveris,olcme,kadastro}.rs`, `crates/pegax-survey/tests/donusum.rs` ve `crates/pegax-crs/tests/`'dedir.
 * Kullanım: node tests/adim7.mjs [test ya da bölüm adı: olcme, hesap, veri, koordinat, harita]
 */
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { dxf, line, need, poly, table, text, tools } from "./adim1-arac.mjs";
import { jobs, props } from "./kutu.mjs";
import { start } from "./ortam.mjs";
import { all, E, N, near, only, problems, same, session } from "./oturum.mjs";

const at = (l) => l.map(([x, y]) => [E + x, N + y]);
const about = (a, b, what, tol = 1e-6) => need(Math.abs(a - b) <= tol, `${what}: ${a} ≠ ${b}`);
const point = (x, y, z, name, code) => [[0, "POINT"], [8, "NOKTA"], [10, E + x], [20, N + y], [30, z], [1, name], [3, code]];
/** Ekrandaki sayı. */
const num = (s) => Number(s.replace(/[^\d.,−-]/g, "").replace("−", "-"));
const root = join(import.meta.dirname, "../..");
const POINTS = [["P12", 0, 30, 101.25, "AĞAÇ"], ["P47", 30, 70, 103.25, "ZEMİN"], ["P48", 60, 30, 110, "ZEMİN"], ["P90", 90, 50, 95, "DİREK"]];
const SHEET = [
  poly("PARSEL", at([[0, 0], [40, 0], [40, 20], [0, 20]]), true), poly("PARSEL", at([[40, 0], [80, 0], [80, 20], [40, 20]]), true),
  text("PARSEL", E + 20, N + 10, 2, "1/1"), text("PARSEL", E + 60, N + 10, 2, "1/2"),
  poly("DELIK", at([[10, 4], [16, 4], [16, 8], [10, 8]]), true), line("HAT", E, N + 80, E + 100, N + 80),
  ...POINTS.map(([n, x, y, z, c]) => point(x, y, z, n, c)),
];
const LAYERS = [["0", 7], ["PARSEL", 2], ["DELIK", 1], ["HAT", 4], ["NOKTA", 3]];

function desk(o) {
  const { page, edit, ids, info, env } = o;
  const aside = page.locator("aside.edit");
  const dialog = page.locator(".dialog");
  const box = page.locator(".measured");
  const d = {
    aside, dialog, box, calculator: page.locator(".calculator"), space: page.locator(".space"),
    run: async (name) => {
      await page.keyboard.press("Control+k");
      const p = page.locator(".palette");
      await p.waitFor();
      await p.locator("input").fill(name);
      await p.locator("[role=option]").filter({ has: page.getByText(name, { exact: true }) }).first().click();
      await page.waitForTimeout(120);
    },
    until: async (f, what) => { for (let k = 0; k < 100; k++) { if (await f()) return; await page.waitForTimeout(40); } throw new Error(what); },
    field: async (name, root = aside) => {
      const k = await root.locator("label").evaluateAll((l, n) => l.findIndex((e) => [...e.childNodes].some((c) => c.textContent.trim() === n)), name);
      need(k >= 0, `alan yok: ${name}`);
      return root.locator("label").nth(k).locator("input, select, textarea").first();
    },
    fill: async (name, v, root = dialog) => { await (await d.field(name, root)).fill(v); await page.waitForTimeout(60); },
    choose: async (name, v, root = dialog) => { await (await d.field(name, root)).selectOption(v); await page.waitForTimeout(80); },
    press: async (name, root = dialog) => { await root.getByRole("button", { name, exact: true }).first().click(); await page.waitForTimeout(120); },
    option: async (label) => { await page.locator(".command .ask button").filter({ hasText: label }).first().click(); await page.waitForTimeout(80); },
    /** Aracın kipi; önceki kullanımdan kalmış olabilir. */
    way: async (name) => { await aside.locator(".chips button").filter({ hasText: name }).click(); await page.waitForTimeout(80); },
    /** Sonuç penceresinin satırları. */
    facts: async (want) => {
      if (want) await box.getByRole("heading", { name: want, exact: true }).waitFor();
      return Object.fromEntries(await box.locator("dl").evaluate((l) => [...l.querySelectorAll("dt")].map((e) => [e.textContent, e.nextElementSibling.textContent])));
    },
    fresh: async (f) => { const before = new Set(await ids()); await f(); await page.waitForTimeout(150); return (await ids()).filter((i) => !before.has(i)); },
    one: async (id) => { const { single, layer, area, length } = await info([id]); return single && { ...single, layer, area, length }; },
    pick: async (...list) => { await o.calm(); for (const [x, y] of list) await o.click(x, y); },
    steps: async () => (await edit({ cmd: "history" })).at,
    points: async () => { const out = []; for (const id of await ids()) { const s = await d.one(id); if (/^point$/i.test(s?.kind ?? "")) out.push(s); } return out; },
    /** Kaydet penceresinin vereceği yer. */
    target: (name) => page.evaluate((n) => (window.kayitYolu = `C:\\x\\${n}`), name),
    read: (name) => readFileSync(env.projectFile(`C:\\x\\${name}`)),
    clear: async () => { await o.calm(); if (await box.count()) await box.getByRole("button", { name: /kapat/ }).click(); },
  };
  return d;
}

async function measuring() {
  await session({ file: dxf("olcme.dxf", LAYERS, SHEET) }, async (o) => {
    const { page, test, edit, see, click, move, type, log, calm } = o;
    const d = desk(o);
    await see(E + 45, N + 40, 600);
    await test("T14.01", "Mesafe: yatay, eğik, ΔE ΔN ΔZ, semt, eğim; çok noktalı toplam", async () => {
      await type("di"); await click(0, 30); await click(30, 70);
      await page.keyboard.press("Enter");
      const f = await d.facts("Mesafe");
      about(num(f["Yatay"]), 50, "yatay"); about(num(f["ΔE"]), 30, "ΔE"); about(num(f["ΔN"]), 40, "ΔN"); about(num(f["ΔZ"]), 2, "ΔZ");
      about(num(f["Eğik"]), Math.round(Math.hypot(50, 2) * 1000) / 1000, "eğik"); about(num(f["Eğim"].replace("%", "")), 4, "eğim");
      const grad = (Math.atan2(30, 40) * 200) / Math.PI;
      about(num(f["Semt"].split("·")[0]), grad, "semt", 5e-5); about(num(f["Semt"].split("·")[1]), grad * 0.9, "derece", 5e-5);
      await calm();
      await type("di"); await click(0, 30); await click(30, 70); await click(60, 30); await page.keyboard.press("Enter");
      await d.until(async () => num((await d.facts())["Yatay"]) === 100, "toplam");
      same(await d.box.locator("tbody tr").count(), 2, "kenar");
      return { value: `50.000 m, ${grad.toFixed(4)} g, %4; iki kenar 100.000 m` };
    });
    await test("T14.02", "Alan: nokta nokta ve nesneden, ekle ve çıkar; elipsoit alanı (T6.17)", async () => {
      await type("aa"); await click(0, 0); await click(40, 0); await click(40, 20); await click(0, 20);
      await d.option("Çıkar");
      await click(10, 4); await click(16, 4); await click(16, 8); await click(10, 8);
      await page.keyboard.press("Enter");
      let f = await d.facts("Alan");
      about(num(f["Düzlemde alan"]), 776, "delikli alan"); /* orta meridyende ölçek 1'dir: iki alan bu boyda aynı görünür; 1 km² denetimi Rust'tadır */ about(num(f["Elipsoitte alan"]), 776, "elipsoitte", 0.01);
      await calm();
      await type("aa"); await d.way("Nesneden"); await click(20, 0); await click(60, 0); await d.option("Çıkar"); await click(13, 4); await page.keyboard.press("Enter");
      await d.until(async () => num((await d.facts())["Düzlemde alan"]) === 1576, "nesneden alan");
      f = await d.facts(); same(num(f["Parça"]), 3, "parça");
      return { value: `800 − 24 = 776 m²; iki parsel − delik = 1576 m²; elipsoitte ${f["Elipsoitte alan"]}` };
    });
    await test("T14.04", "Semt dört bölgede doğru", async () => {
      const want = [[30, 40], [30, -40], [-30, -40], [-30, 40]].map(([x, y]) => (((Math.atan2(x, y) * 200) / Math.PI + 400) % 400).toFixed(4));
      for (const [k, [x, y]] of [[30, 40], [30, -40], [-30, -40], [-30, 40]].entries()) {
        await type("di"); await type(`${E + 45},${N + 45}`); await type(`@${x},${y}`); await page.keyboard.press("Enter");
        await d.until(async () => num((await d.facts())["Semt"]?.split("·")[0] ?? "").toFixed(4) === want[k], `semt ${want[k]}: ${(await d.facts())["Semt"]}`);
        await calm();
      }
      return { value: want.join(", ") };
    });
    await test("T14.05", "Semt–mesafe ters hesabı: P12 P47", async () => {
      await type("P12 P47");
      const f = await d.facts("P12 → P47"); about(num(f["Yatay"]), 50, "mesafe"); about(num(f["ΔZ"]), 2, "ΔZ");
      need((await log()).some((l) => l.includes("P12 → P47") && l.includes("50.000")), "günlük");
      return { value: `${f["Yatay"]}, ${f["Semt"]}` };
    });
    await test("T14.06", "Çizime yaz: bağlı etiket kaynak taşınınca güncellenir", async () => {
      await type("aa"); await d.way("Nesneden"); await click(60, 0); await page.keyboard.press("Enter"); await d.facts("Alan");
      const added = await d.fresh(() => d.press("Çizime yaz", d.box));
      same(added.length, 1, "etiket"); need((await d.one(added[0])).text.includes("800"), (await d.one(added[0])).text);
      await calm();
      const parcel = (await o.ids())[1];
      await o.edit({ cmd: "vertex", id: parcel, index: 1, to: [E + 90, N, 0], shared: false });
      const words = []; for (const i of await o.ids()) { const s = await d.one(i); if (s?.text) words.push(s.text); }
      need(words.some((w) => w.includes("900")), `güncel etiket: ${words}`);
      return { value: "800 → 900 m²" };
    });
    await test("T14.07", "Açı, hızlı ölç, nokta bilgisi, liste", async () => {
      await d.run("Açı ölç"); await click(0, 0); await click(0, 20); await click(40, 0);
      let f = await d.facts("Açı ölç"); about(num(f["Açı"]), 100, "dik açı"); about(num(f["Derece"]), 90, "derece"); about(num(f["Öteki yöndeki açı"]), 300, "öteki");
      const dims = await d.fresh(() => d.press("Çizime yaz", d.box)); same(dims.length, 1, "açı ölçüsü"); await edit({ cmd: "undo" });
      await calm();
      await d.run("Hızlı ölç"); await move(30, 13); await page.waitForTimeout(250); await click(30, 13);
      f = await d.facts("Hızlı ölç"); if (process.env.BAK) for (const i of await o.ids()) console.log(JSON.stringify(await d.one(i)).slice(0, 300)); about(num(f["→"]), 10, "doğu", 0.5); about(num(f["↑"]), 7, "kuzey", 0.5); about(num(f["↓"]), 13, "güney", 0.5); same(num(f["Alan"]), 800, "alan");
      await calm();
      await type("id"); await click(60, 30);
      f = await d.facts("Koordinat oku"); about(num(f["E"]), E + 60, "doğu"); need(f["En yakın nokta"].startsWith("P48"), f["En yakın nokta"]); about(num(f["Enlem"]), 39.73431976, "enlem", 1e-8);
      await calm();
      await d.pick([20, 0]); await type("li");
      f = await d.facts("Listele"); same(await d.box.locator("tbody tr").count(), 4, "köşe"); same(f["Katman"], "PARSEL", "katman"); about(num(f["Alan"]), 800, "alan");
      await d.press("Kopyala", d.box); need(/kopyalandı|açılamadı/.test(await d.box.getByRole("status").innerText()), "pano");
      return { value: "100 g; dört yan; P48; 4 köşe" };
    });
    await test("T14.08", "Hesap makinesi: işlem, birim, çizimden değer, komuta aktarma", async () => {
      await page.waitForTimeout(100); await d.run("Hesap makinesi"); const c = d.calculator; await c.waitFor();
      const input = c.getByLabel("İşlem"); await input.fill("(125.5 + 24.5) * 2"); await input.press("Enter"); same(await input.inputValue(), "300", "işlem");
      await d.press("Çevir", c); same(await input.inputValue(), "30000", "m → cm");
      await input.fill(""); await d.press("Mesafe al", c); await click(0, 0); await click(40, 0);
      await d.until(async () => (await input.inputValue()) === "40", `mesafe: ${await input.inputValue()}`);
      await input.fill(""); await d.press("Y al", c); await click(80, 0);
      await d.until(async () => (await input.inputValue()) === String(E + 80), `Y: ${await input.inputValue()}`);
      await type("c"); await click(20, 55); await input.fill("2.5*2");
      const added = await d.fresh(() => d.press("Komuta aktar", c)); same(added.length, 1, "daire"); about((await d.one(added[0])).radius, 5, "yarıçap");
      await c.getByRole("button", { name: /kapat/ }).click();
      return { value: "300; 30000 cm; 40 m; yarıçap 5 m komuta gitti" };
    });
  });
}

async function exchanging() {
  await session({ file: dxf("veri.dxf", LAYERS, SHEET) }, async (o) => {
    const { page, test, edit, ids, env, see } = o;
    const d = desk(o);
    const sample = (f) => copyFileSync(join(root, "testdata/alisveris", f), env.projectFile(`C:\\x\\${f}`));
    const s = d.space;
    const open = async (f) => {
      await page.evaluate((n) => (window.sonraki = window.cizimYeri = `C:\\x\\${n}`), f);
      await d.run("Nokta / GNSS içe aktar"); await s.waitFor();
      await s.getByRole("button", { name: /Dosya seç|Başka dosya/ }).first().click();
      await s.getByText(f).first().waitFor();
    };
    await see(E + 45, N + 40, 600);
    await test("T13.02", "Y–X takası uyarılır ve düzeltilir", async () => {
      sample("takas.csv"); await open("takas.csv");
      await s.getByRole("button", { name: /Sütunlar/ }).first().click();
      await s.getByText("Doğu ile kuzey yer değiştirmiş olabilir").first().waitFor();
      await s.getByRole("button", { name: "Takas et" }).first().click();
      await d.until(async () => !(await s.getByText("Doğu ile kuzey yer değiştirmiş olabilir").count()), "uyarı kalkmadı");
      await s.getByRole("button", { name: /Vazgeç|Çizime dön/ }).first().click();
      return { value: "uyarı ve tek tıkla takas" };
    });
    await test("T13.07", "Windows-1254, virgüllü sayı, açıklama; adla saklanan düzen (T13.08)", async () => {
      sample("turkce1254.csv"); await open("turkce1254.csv");
      await s.getByRole("button", { name: /Sütunlar/ }).first().click();
      same(await (await d.field("Karakter kodlaması", s)).inputValue(), "windows1254", "kodlama");
      same(await (await d.field("Ondalık ayracı", s)).inputValue(), "comma", "ondalık");
      await s.getByText("ĞÜŞİÖÇ ğüşıöç").first().waitFor();
      await d.fill("Ad", "Arazi", s); await d.press("Ayarı kaydet", s);
      need((await page.evaluate(() => localStorage.getItem("nokta-duzenleri"))).includes("Arazi"), "düzen saklanmadı");
      await s.getByRole("navigation").getByRole("button", { name: /Kontrol/ }).click();
      await d.fill("Nokta grubu", "Yeni", s);
      const n = await d.steps();
      const add = s.getByRole("button", { name: /noktayı içe aktar/ }).last();
      const added = await d.fresh(async () => { await add.click(); await s.getByRole("status").first().waitFor({ timeout: 8000 }).catch(() => {}); await page.waitForTimeout(300); });
      same(added.length >= 3, true, `eklenen ${added.length}`); same((await d.steps()) - n, 1, "tek adım");
      const p = (await d.points()).filter((q) => q.code === "AĞAÇ" && q.name === "P1"); same(p.length, 1, "Türkçe kod");
      near(p[0].vertices[0], [482310.125, 4421820.25], 1e-6, "yer");
      need((await edit({ cmd: "groups" })).some((g) => g.name === "Yeni" && g.ids.length === 3), "grup");
      await s.getByRole("button", { name: /Vazgeç|Çizime dön/ }).first().click();
      return { value: "ĞÜŞİÖÇ okundu; 3 nokta tek adımda, grupta" };
    });
    await test("T13.01", "KML ve GeoJSON sihirbazdan çizime gelir", async () => {
      for (const f of ["ornek.kml", "ornek_tm30.geojson"]) {
        sample(f); await open(f);
        const added = await d.fresh(async () => { await s.getByRole("button", { name: "Çizime ekle", exact: true }).click(); await page.waitForTimeout(500); });
        need(added.length >= 5, `${f}: ${added.length} nesne`);
        const areas = []; for (const i of added) { const q = await d.one(i); if (q?.closed) areas.push(q.area); }
        need(areas.some((a) => Math.abs(a - 3825) < 0.5 || Math.abs(a - 3525) < 0.5), `alan ${areas}`);
        await s.getByRole("button", { name: /Vazgeç|Çizime dön/ }).first().click(); await o.clean();
      }
      return { value: "nokta, çizgi ve delikli alan" };
    });
    await test("T13.09", "Dışa aktarma: seçili, sütunlar, ondalık, adla saklanan ayar, KML", async () => {
      await o.clean(); await see(E + 45, N + 40, 600);
      await d.pick([0, 30], [30, 70]); await d.run("Dışa aktar"); await d.dialog.waitFor();
      same(await (await d.field("Kapsam", d.dialog)).inputValue(), "ids", "seçim kapsamı");
      await d.dialog.getByLabel("Kod", { exact: true }).uncheck(); await d.dialog.getByLabel("Ondalık ayracı virgül").check();
      await d.fill("Ad", "Büro"); await d.press("Ayarı kaydet"); await d.target("liste.csv"); await d.press("Dışa aktar"); await d.dialog.waitFor({ state: "detached" });
      const l = d.read("liste.csv").toString("utf8").replace(/^\uFEFF/, "").trim().split(/\r?\n/);
      same(l, ["Nokta no;Doğu, sağa (Y);Kuzey, yukarı (X);Kot", "P12;500000,000;4400030,000;101,250", "P47;500030,000;4400070,000;103,250"], "liste");
      await d.run("Dışa aktar"); await d.dialog.getByLabel("Kayıtlı ayarlar…").selectOption("Büro"); same(await d.dialog.getByLabel("Kod", { exact: true }).isChecked(), false, "ayar");
      await d.choose("Biçim", "kml"); await d.choose("Kapsam", "all"); await d.target("hepsi.kml"); await d.press("Dışa aktar"); await d.dialog.waitFor({ state: "detached" });
      const kml = d.read("hepsi.kml").toString(); need((kml.match(/<Placemark/g) ?? []).length >= 8 && kml.includes("AĞAÇ"), "kml");
      return { value: "2 satır CSV, ayar geri geldi, KML 8+ nesne" };
    });
    await test("T13.10", "Aplikasyon listesi: PDF ve XLSX", async () => {
      await d.pick([30, 70], [60, 30]); await d.run("Aplikasyon listesi"); await d.fill("Durulan nokta", "P12"); await d.fill("Bakılan nokta", "P90");
      await d.dialog.locator("tbody tr").first().waitFor(); same(await d.dialog.locator("tbody tr").count(), 2, "satır");
      const cells = await d.dialog.locator("tbody tr").first().locator("td").allInnerTexts(); about(num(cells.at(-1)), 50, "mesafe"); about(num(cells[4]), (Math.atan2(30, 40) * 200) / Math.PI, "semt", 5e-5);
      for (const f of ["apl.xlsx", "apl.pdf"]) {
        if (f === "apl.pdf") { await d.pick([30, 70], [60, 30]); await d.run("Aplikasyon listesi"); await d.fill("Durulan nokta", "P12"); }
        await d.target(f); await d.press("Kaydet (PDF, XLSX, CSV)"); await d.dialog.waitFor({ state: "detached" });
        same(d.read(f).subarray(0, 2).toString(), f === "apl.pdf" ? "%P" : "PK", f);
      }
      return { value: "50.000 m, 40.9666 g; iki dosya" };
    });
  });
}

async function coordinates() {
  await session({ file: dxf("koordinat.dxf", LAYERS, SHEET) }, async (o) => {
    const { page, test, edit, see } = o;
    const d = desk(o);
    const s = d.space;
    await see(E + 45, N + 40, 600);
    await test("T15.07", "Tek nokta ve liste dönüşümü, parametre seti ve doğruluğu, dosyaya yazma", async () => {
      await d.run("Koordinat dönüşümü"); await s.waitFor();
      await s.getByLabel("Noktalar").fill("P1 482310.125 4421820.250 1012.345\nP2 482355.5 4421871.75\nbozuk satır yok");
      await s.locator("tbody tr").first().waitFor(); need(await s.getByText(/Okunamayan|3/).count(), "bozuk satır söylenir");
      const cells = await s.locator("tbody tr").first().locator("td").allInnerTexts();
      about(num(cells[1]), 39.93038809579217, "enlem", 1e-8); about(num(cells[2]), 29.793053776509993, "boylam", 1e-8);
      need(await s.getByText("datum değişmiyor").count(), "doğruluk");
      await d.target("donusum.csv"); await d.press("Kaydet…", s);
      await d.until(async () => { try { return d.read("donusum.csv").length > 50; } catch { return false; } }, "dosya");
      // ED50: seçilen parametre seti sonucu ve doğruluğu değiştirir
      await s.getByLabel(/coğrafi/).last().uncheck();
      await s.locator(".systempick").nth(1).getByRole("button", { name: /^Koordinat sistemi/ }).click();
      await page.getByLabel("Ad, EPSG kodu ya da ülke ara").fill("2320"); await page.getByRole("option", { name: /2320/ }).click();
      const sets = s.locator(".shiftset").filter({ hasText: "ED50" }).locator("select"); await sets.waitFor();
      const accuracy = () => s.locator(".verdict b").first().innerText();
      await d.until(async () => (await accuracy()).startsWith("±"), "doğruluk yok");
      const options = await sets.locator("option").evaluateAll((l) => l.map((e) => e.value));
      need(options.length > 1, `parametre seti: ${options}`);
      const first = async () => (await s.locator("tbody tr").first().locator("td").allInnerTexts())[1];
      const [was, now] = [await first(), await sets.inputValue()];
      await sets.selectOption(options.find((v) => v && v !== now));
      await d.until(async () => (await first()) !== was, "set değişince sonuç değişmedi");
      const saved = await accuracy();
      await sets.selectOption(now); await d.until(async () => (await first()) === was, "eski set");
      return { value: `φ ${cells[1]}, λ ${cells[2]}; ED50 için ${options.length} set, ${saved}` };
    });
    await test("T15.08", "Çizimin sistemi değişir, tek adımda geri alınır", async () => {
      const [n, before] = [await d.steps(), await d.points()];
      await d.run("Koordinat dönüşümü"); await s.waitFor().catch(() => {});
      await s.locator(".systempick").last().getByRole("button", { name: /^Koordinat sistemi/ }).click();
      await page.getByLabel("Ad, EPSG kodu ya da ülke ara").fill("32635"); await page.getByRole("option", { name: /32635/ }).click();
      await d.press("Çizimi dönüştür", s); await page.locator(".message").getByText(/EPSG:32635 sistemine çevrildi/).waitFor();
      same((await d.steps()) - n, 1, "tek adım"); const after = await d.points(); same(after.length, 4, "nokta");
      // 30° boylamından 27°'ye: aynı yer 500 km değil, yaklaşık 757 km doğudadır
      about(after[0].vertices[0][0], 757_000, "yeni doğu", 1000);
      await edit({ cmd: "undo" }); near((await d.points())[0].vertices[0], before[0].vertices[0], 1e-9, "geri alınan");
      return { value: `E ${before[0].vertices[0][0]} → ${after[0].vertices[0][0].toFixed(3)}` };
    });
  });
}

async function mapping() {
  await session({ file: dxf("harita.dxf", LAYERS, SHEET) }, async (o) => {
    const { page, test, edit, see, click, type, calm } = o;
    const d = desk(o);
    await see(E + 45, N + 40, 600);
    await test("T6.10", "Nokta numarası projede tekildir", async () => {
      await type("po"); await d.fill("Ad", "P47", d.aside); await click(20, 50);
      await d.until(async () => (await (await d.field("Ad")).inputValue()) === "P49", `ad ${await (await d.field("Ad")).inputValue()}`);
      same((await d.points()).length, 4, "eklenmedi"); await click(20, 50); same((await d.points()).some((p) => p.name === "P49"), true, "yeni nokta");
      return { value: "P47 dolu → P49 önerildi" };
    });
    await test("T6.11", "Nokta grubu: kod, kot ve numara kuralı; rengi; canlı", async () => {
      await calm(); await d.run("Nokta grubu"); await d.fill("Ad", "Zeminler"); await d.fill("Kod", "ZEMİN"); await d.fill("En küçük kot", "100"); await d.fill("Son numara", "60");
      await d.until(async () => (await d.dialog.getByRole("status").innerText()).includes("2"), await d.dialog.getByRole("status").innerText());
      await d.press("Kaydet"); const set = page.locator(".explorer").getByText("Zeminler"); await set.waitFor();
      const count = async () => (await edit({ cmd: "members", name: "Zeminler" })).length;
      await d.until(async () => (await count()) === 2, "üye");
      await edit({ cmd: "add", layer: "NOKTA", shapes: [{ kind: "point", p: [E + 20, N + 60, 105], name: "P50", code: "ZEMİN" }] });
      same(await count(), 3, "canlı üye");
      return { value: "2 → 3 üye" };
    });
    await test("T6.12", "Parsel listesi ve boşluk, bindirme işareti; ortak köşe (T6.13)", async () => {
      await calm(); const panel = page.locator(".resultwin");
      // parsel katmanı bir kez, çizgisine tıklanarak verilir
      await d.run("Parsel listesi"); await o.click(20, 0); await panel.getByText("2 parsel, toplam 1 600.00 m²").waitFor();
      same(await panel.getByText(/boşluk ya da bindirme/).count(), 0, "yanlış alarm");
      const parcels = []; for (const id of await o.ids()) { const q = await d.one(id); if (q?.closed && q.layer === "PARSEL") parcels.push([id, q]); }
      same(parcels.map((q) => [q[1].area, q[1].length]), [[800, 120], [800, 120]], "alan ve çevre");
      // ortak köşe birlikte taşınır: toplam değişmez, boşluk oluşmaz
      const k = parcels[0][1].vertices.findIndex(([x, y]) => x === E + 40 && y === N + 20);
      await edit({ cmd: "vertex", id: parcels[0][0], index: k, to: [E + 47, N + 20, 0], shared: true });
      await d.run("Parsel listesi"); await panel.getByText("2 parsel, toplam 1 600.00 m²").waitFor();
      await edit({ cmd: "undo" });
      // tek parselin köşesi taşınırsa bindirme işaretlenir
      await edit({ cmd: "vertex", id: parcels[0][0], index: k, to: [E + 47, N + 20, 0], shared: false });
      await d.run("Parsel listesi"); await panel.getByText(/1 yerde parseller arasında boşluk ya da bindirme var/).waitFor();
      const row = await panel.getByRole("row", { name: /Bindirme/ }).innerText(); need(row.includes("70.00") && row.includes("1/1") && row.includes("1/2"), row);
      return { value: "ortak köşe: 1 600 m² kaldı; tek köşe: 70 m² bindirme" };
    });
  });
  await axis();
}

/** T6.14–T6.16: yüzey stili, eksen etiketleri, taşınan kesit hattı (`testdata/yol/baglanti.dxf`). */
async function axis() {
  const env = await start({ file: "yol/baglanti.dxf", port: Number(process.env.PORT ?? 4391) + 3, viewport: { width: 1480, height: 900 } });
  const { page, ask, projectFile } = env;
  page.setDefaultTimeout(8000);
  const until = async (f, what) => { for (let k = 0; k < 200; k++) { if (await f()) return; await page.waitForTimeout(50); } throw new Error(what); };
  const { test, rows } = table(async (id) => { if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/${id}.png` }); });
  try {
    // tuvale yazılan yazılar
    await page.evaluate(() => { window.yazilar = []; const f = CanvasRenderingContext2D.prototype.fillText; CanvasRenderingContext2D.prototype.fillText = function (s, ...r) { window.yazilar.push(s); if (window.yazilar.length > 5000) window.yazilar.splice(0, 2500); return f.call(this, s, ...r); }; });
    const O = [465000, 4204000];
    const pi = (x, y) => ({ x: O[0] + x, y: O[1] + y, r: 350, ls: 90 });
    const road = { pis: [pi(0, 0), pi(620, 330), pi(1250, 60)], pvis: [{ s: 0, z: 943 }, { s: 1364.2452, z: 955.9 }], speed: 80, emax: 8, lanes: 3.5, shoulder: 1, crossfall: 2.5, ditchDepth: 0, widening: false, interval: 20 };
    const section = { path: [[O[0] + 100, O[1] + 100], [O[0] + 500, O[1] + 100]], station: 200, half: 20 };
    const path = "C:\\x\\Kesit.pegax";
    await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: true, terrain: { ground: (await ask({ cmd: "choices" }))[0].source, road, section }, modules: {} } });
    await page.evaluate((p) => (window.sonraki = p), path);
    await page.keyboard.press("Control+o");
    await page.locator(".explorer").waitFor();
    const { box: win, close } = jobs(page), { side, set } = props(page);
    const words = async () => { await page.evaluate(() => (window.yazilar = [])); const b = await page.locator(".canvas").boundingBox(); await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2 + Math.random() * 9); await page.waitForTimeout(120); return page.evaluate(() => window.yazilar); };
    await test("T6.15", "Eksende km ve TS, SC, CS, ST etiketleri; güzergâhla birlikte değişir", async () => {
      await until(async () => (await words()).some((w) => w.startsWith("TS ")), "ana nokta yazılmadı"); await page.waitForTimeout(300);
      await page.evaluate(() => (window.yazilar = [])); await page.keyboard.press("Home"); await page.waitForTimeout(600);
      const w = [...new Set(await page.evaluate(() => window.yazilar))]; need(["TS ", "SC ", "CS ", "ST "].every((k) => w.some((x) => x.startsWith(k))), `ana noktalar: ${w}`);
      need(w.some((x) => /^0\+[1-4][05]0/.test(x)), `km: ${w}`);
      return { value: w.filter((x) => /^(TS|SC|CS|ST) /.test(x)).join(", ") };
    });
    await test("T6.16", "Kesit hattı planda taşınır, bağlı kesit yenilenir", async () => {
      const line = page.getByLabel("Komut satırı", { exact: true });
      const type = async (v) => { if (v) await line.fill(v); await line.press("Enter"); await page.waitForTimeout(150); };
      const chart = () => win.locator(".dock:not([hidden]) svg path, .dock:not([hidden]) svg polyline").evaluateAll((l) => l.map((e) => e.getAttribute("d") ?? e.getAttribute("points")).join("|"));
      await type("Kesit al"); await type("Göster"); await win.waitFor();
      await until(async () => (await chart()).length > 50, "kesit çizilmedi");
      const was = await chart(); await close();
      await type("Kesit al"); await type("Taşı");
      const v = await tools(page).glance();
      await page.mouse.click(...v.screen(O[0] + 300, O[1] + 100)); await page.waitForTimeout(80);
      await page.evaluate(() => (window.ayarlar = []));
      await page.mouse.move(...v.screen(O[0] + 300, O[1] + 200), { steps: 5 });
      await until(() => page.evaluate((y) => window.ayarlar.some((a) => Math.abs(a.section.path[0][1] - y) < 2), O[1] + 200), "sürerken kesit yenilenmedi");
      await page.mouse.click(...v.screen(O[0] + 300, O[1] + 200)); await page.waitForTimeout(400);
      await type(""); await win.waitFor();
      await until(async () => { const c = await chart(); return c.length > 50 && c !== was; }, "taşınan hattın kesiti");
      await close();
      return { value: "hat 100 m kuzeye sürüklendi, kesit sürerken yenilendi" };
    });
    await test("T6.14", "Yüzey stilleri: eşyükselti, eğim, yön", async () => {
      const box = page.locator(".canvas"), legend = side.locator(".legend");
      const line = page.getByLabel("Komut satırı", { exact: true }); await line.fill("Yüzey görünümü"); await line.press("Enter"); // yüzey seçilir, görünümü Özellikler'dedir
      const seen = [(await box.screenshot()).toString("base64")], sums = [];
      for (const [name, rows] of [["Eğim", 4], ["Bakı", 9]]) {
        await set("Boyama", { label: name });
        await until(async () => (await legend.locator("li").count()) === rows, `${name}: gösterge`);
        await page.waitForTimeout(500); seen.push((await box.screenshot()).toString("base64"));
        sums.push((await legend.locator(".end").allTextContents()).reduce((a, x) => a + num(x), 0));
      }
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/boyama.png` });
      need(new Set(seen).size === 3, "görünüm değişmedi"); about(sums[0], sums[1], "sınıf alanlarının toplamı", 1);
      return { value: `eğim ve yön ayrı renklenir; iki göstergenin toplamı ${sums[0]} m²` };
    });
  } finally {
    problems.push(...env.problems); all.push(...rows); await env.stop();
  }
}

const PARTS = { olcme: measuring, veri: exchanging, koordinat: coordinates, harita: mapping };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
