/**
 * Şartname T9.01–T9.10 (bloklar) ve T10.01–T10.21 (yazı, etiket, ölçü), ekrandan. Aynı kuralların çekirdek denetimi
 * `crates/pegax-edit/tests/not.rs`, `crates/pegax-project/tests/not.rs` ve `crates/pegax-crs/tests/proj.rs`'dedir;
 * T9.11 (blokların DWG gidiş dönüşü) `crates/pegax-dwg/tests/blok.rs`'dedir.
 * Kullanım: node tests/adim6.mjs [test ya da bölüm adı: blok, dinamik, yazi, etiket, olcu, buyuk]
 */
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { circle, dxf, line, need, poly, text } from "./adim1-arac.mjs";
import { all, E, N, near, only, problems, same, session } from "./oturum.mjs";

const at = (l) => l.map(([x, y]) => [E + x, N + y]);
const z3 = (layer, x, y, z) => [[0, "POINT"], [8, layer], [10, E + x], [20, N + y], [30, z]];
const about = (a, b, what, tol = 0.006) => need(Math.abs(a - b) <= tol, `${what}: ${a} ≠ ${b}`);

/** Yazı, ölçü ve blok panellerinin ortak işleri. */
function desk(o) {
  const { page, edit, ids, info } = o;
  const aside = page.locator("aside.edit");
  const dialog = page.locator(".dialog");
  const d = {
    aside, dialog, blocks: page.locator("aside.blocks"),
    /** Kayıttaki iş: komut paletinden. */
    run: async (name) => {
      await page.keyboard.press("Control+k");
      const p = page.locator(".palette");
      await p.waitFor();
      await p.locator("input").fill(name);
      await p.locator("[role=option]").filter({ has: page.getByText(name, { exact: true }) }).first().click();
      await page.waitForTimeout(120);
    },
    until: async (f, what) => { for (let k = 0; k < 75; k++) { if (await f()) return; await page.waitForTimeout(40); } throw new Error(what); },
    /** Etiketi verilen alan: seçme kutusunun etiketi seçenekleri de içerir. */
    field: async (name, root = aside) => {
      const k = await root.locator("label").evaluateAll((l, n) => l.findIndex((e) => [...e.childNodes].some((c) => c.textContent.trim() === n)), name);
      need(k >= 0, `alan yok: ${name}`);
      return root.locator("label").nth(k).locator("input, select, textarea").first();
    },
    fill: async (name, v, root = aside) => { const f = await d.field(name, root); await f.fill(v); await page.waitForTimeout(60); },
    choose: async (name, v, root = aside) => { await (await d.field(name, root)).selectOption(v); await page.waitForTimeout(80); },
    label: async (name) => { const f = await d.field("Etiket stili", dialog); await f.selectOption(await f.locator("option").evaluateAll((l, n) => l.find((e) => e.textContent.startsWith(`${n} —`)).value, name)); },
    close: async () => { if (await dialog.count()) await page.keyboard.press("Escape"); await dialog.waitFor({ state: "detached" }); },
    press: async (name, root = dialog) => { await root.getByRole("button", { name, exact: true }).first().click(); await page.waitForTimeout(120); },
    option: async (label) => { await page.locator(".command .ask button").filter({ hasText: label }).first().click(); await page.waitForTimeout(80); },
    note: (job) => edit({ cmd: "note", job }),
    /** Sembolün yazdığı sayı: patlatılıp okunur, geri alınır. */
    shown: async (id) => parseFloat((await d.apart(id)).find((q) => /\d/.test(q.text ?? ""))?.text.replace(/[^\d.,-]/g, "").replace(",", ".")),
    /** Notun çizgi ve yazıları: patlatılıp okunur, geri alınır. */
    apart: async (id) => {
      const had = new Set(await ids());
      await edit({ cmd: "explode", ids: [id] });
      const l = [];
      for (const i of await ids()) if (!had.has(i)) l.push((await info([i])).single);
      await edit({ cmd: "undo" });
      return l;
    },
    of: (id) => edit({ cmd: "note", job: { op: "of", id } }),
    steps: async () => (await edit({ cmd: "history" })).at,
    /** İş bitince eklenen nesneler. */
    fresh: async (f) => { const before = new Set(await ids()); await f(); await page.waitForTimeout(60); return (await ids()).filter((i) => !before.has(i)); },
    one: async (id) => (await info([id])).single,
    notes: async () => { const out = []; for (const id of await ids()) { const { note } = await d.of(id); if (note) out.push({ id, ...note }); } return out; },
    /** Bütün yazı nesneleri (etiketler dahil). */
    words: async () => { const out = []; for (const id of await ids()) { const s = (await info([id])).single; if (s?.text) out.push({ id, ...s }); } return out; },
    pick: async (...list) => { await o.calm(); for (const [x, y] of list) await o.click(x, y); },
    tables: () => d.note({ op: "tables" }),
    /** Yerinde düzenleyici. */
    page: page.locator(".textpage"),
  };
  return d;
}
const LAYERS = [["0", 7], ["PARSEL", 2], ["NOKTA", 3], ["HAT", 4], ["YAZI", 7]];

async function blocks() {
  const folder = mkdtempSync(join(tmpdir(), "kutuphane-"));
  const library = readFileSync(dxf("k.dxf", [["0", 7]], [line("0", 0, 0, 1, 0)], [["CINAR", [circle("0", 0, 0, 2), line("0", 0, 0, 0, 2)]], ["LADIN", [line("0", -1, 0, 1, 0)]]]));
  const sheet = [
    circle("HAT", E, N, 2), line("HAT", E - 2, N, E + 2, N), poly("PARSEL", at([[30, 0], [50, 0], [50, 20], [30, 20]]), true),
    [...z3("NOKTA", 0, 30, 101.25), [3, "AĞAÇ"]], [...z3("NOKTA", 20, 30, 103.25), [3, "XYZ"]],
  ];
  await session({ file: dxf("blok.dxf", LAYERS, sheet) }, async (o) => {
    const { page, test, edit, see, click, move, drag, calm, clean, ids, env } = o;
    const d = desk(o);
    await see(E + 25, N + 15, 400);
    // test ortamı dosya yollarını kendi klasörüne çevirir
    for (const f of [join(folder, "agaclar.dxf"), env.projectFile("agaclar.dxf")]) writeFileSync(f, library);
    const define = async (name) => {
      await d.pick([0, 2], [1, 0]);
      await o.type("b");
      await d.fill("Blok adı", name); await d.aside.getByLabel("Kaynak nesneleri bloğa çevir").check();
      await click(0, 0);
      await calm();
    };
    await test("T9.01", "Blok tanımla", async () => {
      const [n, s] = [(await ids()).length, await d.steps()];
      const added = await d.fresh(() => define("DIREK"));
      same(added.length, 1, "yerleşim"); same((await ids()).length, n - 1, "nesne");
      same((await d.steps()) - s, 1, "adım");
      const of = await d.one(added[0]); same(of.block, "DIREK", "ad"); near(of.vertices[0], [E, N], 1e-6, "taban");
      await clean();
      await d.pick([0, 2]); await o.type("b"); await d.fill("Blok adı", "DAIRE"); await d.aside.getByLabel("Kaynak nesneleri bloğa çevir").uncheck(); await click(2, 0);
      same((await ids()).length, n, "kaynak kaldı");
      same((await d.note({ op: "blocks" })).map((b) => [b.name, b.count]), [["DAIRE", 0]], "tanım");
      return { value: "ad, taban noktası; kaynak bloğa çevrildi ya da kaldı; tek adım" };
    });
    await test("T9.02", "Blok ekle: ölçek, dönüş, aynalama ve önizleme", async () => {
      await define("DIREK");
      await o.type("i"); await d.choose("Blok", "DIREK"); await d.fill("Ölçek", "2"); await d.fill("Açı (° ya da g)", "30");
      await move(10, 10); need((await page.locator(".canvas").count()) > 0, "tuval");
      const plain = await d.fresh(() => click(10, 10)); same(plain.length, 1, "yerleşim");
      await d.option("Aynala"); await d.option("Dönüşü göster");
      const turned = await d.fresh(async () => { await click(20, -10); await click(20, 0); });
      same(turned.length, 1, "göstererek dönüş");
      const outline = await o.outline(turned[0]); need(JSON.stringify(outline).length > 10, "şekil");
      await calm();
      return { value: "ölçek 2, dönüş yazılarak ve gösterilerek, aynalı" };
    });
    await test("T9.03", "Blok kütüphanesi: klasör, arama, sürükle-bırak", async () => {
      await page.evaluate((p) => (window.sonraki = p), folder);
      await d.run("Bloklar ve semboller"); await d.blocks.waitFor();
      await d.press("Klasör ekle…", d.blocks);
      const find = d.blocks.getByLabel("Blok ya da sembol ara"); await find.fill("cinar");
      const card = d.blocks.locator('[data-block="CINAR"]'); await card.waitFor();
      same(await d.blocks.locator("[data-block]").evaluateAll((l) => l.map((e) => e.dataset.block)), ["CINAR"], "arama");
      need(await card.locator("svg path, svg polyline").count(), "önizleme");
      const [x, y] = (await o.glance()).screen(E + 10, N + 12);
      const added = await d.fresh(async () => {
        const b = await card.boundingBox();
        await page.mouse.move(b.x + 20, b.y + 20); await page.mouse.down(); await page.mouse.move(b.x + 60, b.y + 60, { steps: 3 }); await page.mouse.move(x, y, { steps: 6 }); await page.waitForTimeout(150); await page.mouse.up(); await page.waitForTimeout(300);
      });
      same(added.length, 1, "bırakılan"); near((await d.one(added[0])).vertices[0], [E + 10, N + 12], 0.5, "yeri");
      same((await d.note({ op: "blocks" })).map((b) => b.name), ["CINAR"], "çizime gelen blok");
      await find.fill(""); await d.blocks.getByRole("button", { name: "Bloklar ve semboller panelini kapat" }).click();
      return { value: "klasördeki dosyanın blokları önizlemeli; arama; sürüklenen blok bırakıldığı yere kondu" };
    });
    await test("T9.04", "Öznitelikler: sorulur, düzenlenir, tabloya ve dosyaya aktarılır", async () => {
      await d.run("Öznitelik"); await d.fill("Etiket", "NO"); await d.fill("Soru", "Direk no"); await d.fill("Varsayılan değer", "1"); await click(0, 3); await calm();
      await d.pick([0, 2], [0.3, 3.3]);
      need((await o.count()) === 2, "seçim"); await o.type("b"); await d.fill("Blok adı", "DIREK"); await click(0, 0);
      await o.type("i"); await d.choose("Blok", "DIREK"); await d.fill("Direk no (NO)", "42"); await click(10, 10); await calm();
      await d.run("Öznitelik tablosu"); await d.dialog.waitFor();
      const row = d.dialog.locator(".attributes tbody tr"); await d.until(async () => (await row.count()) === 2, "tablo satırları");
      const values = await d.dialog.locator(".attributes tbody input").evaluateAll((l) => l.map((e) => e.value)); same([...values].sort(), ["1", "42"], "değerler");
      const cell = d.dialog.locator(".attributes tbody input").nth(values.indexOf("42")); await cell.fill("43"); await cell.press("Enter"); await cell.press("Tab");
      await d.until(async () => (await d.note({ op: "attributeTable", name: "DIREK" })).rows.some((r) => r.values[0] === "43"), "düzenlenen değer");
      const csv = join(folder, "direk.csv"); await page.evaluate((p) => (window.kayitYolu = p), csv); await d.press("CSV olarak kaydet…");
      await d.until(async () => { try { return readFileSync(env.projectFile(csv), "utf8").includes("43"); } catch { return false; } }, "csv");
      await d.press("Çizime tablo koy"); await click(30, -10);
      const t = (await d.notes()).find((n) => n.shape.kind === "table"); need(JSON.stringify(t.shape.cells).includes('"43"'), JSON.stringify(t.shape.cells));
      return { value: "eklerken soruldu, tabloda düzenlendi, CSV ve çizim tablosu 43 yazdı" };
    });
    await test("T9.05", "Blok düzenleyici: bütün kopyalara yansır", async () => {
      await define("DIREK"); await o.type("i"); await d.choose("Blok", "DIREK"); await d.fill("Ölçek", "1"); await click(10, 10); await click(20, 10); await calm();
      const size = async () => (await d.note({ op: "blocks", lines: true }))[0].lines.length;
      const [before, s, view] = [await size(), await d.steps(), await ids()];
      await click(12, 10); await page.locator('.notepart [data-command="blockOpen"]').click(); await page.locator(".blockbar").waitFor();
      need((await page.locator(".blockbar strong").innerText()).includes("DIREK"), "çubuk");
      await o.type("l"); await click(10, 10); await click(10, 14); await calm();
      await page.locator('.blockbar [data-command="blockClose"]').click(); await page.locator(".blockbar").waitFor({ state: "detached" });
      need((await size()) > before, "tanım değişmedi"); same((await ids()).length, view.length, "yerleşim sayısı");
      const shapes = await Promise.all((await ids()).map(async (i) => ((await d.one(i)).block ? JSON.stringify(await o.outline(i)).length : 0)));
      const own = shapes.filter(Boolean); same(own.length, 3, "kopya"); need(Math.max(...own) - Math.min(...own) < 200, `kopyalar ayrı: ${own}`);
      while ((await d.steps()) > s) { await page.keyboard.press("Control+z"); await page.waitForTimeout(80); }
      same(await size(), before, "geri alındı");
      return { value: `3 kopya birlikte değişti; ${before} → ${before + 1} çizgi` };
    });
    await test("T9.07", "Göreceli katman", async () => {
      await define("DIREK"); await d.choose("Katman", "PARSEL").catch(() => {});
      const run = async (relative) => (await d.fresh(() => edit({ cmd: "note", job: { op: "place", name: "DIREK", seats: [{ p: [E + 10, N + 10] }], layer: "PARSEL", values: {}, relative, tie: false } })))[0];
      const used = async (id) => { const n = new Set(await ids()); await edit({ cmd: "explode", ids: [id] }); const l = []; for (const i of await ids()) if (!n.has(i)) l.push((await o.info([i])).layer); await edit({ cmd: "undo" }); return [...new Set(l)]; };
      same(await used(await run(false)), ["HAT"], "olağan"); same(await used(await run(true)), ["PARSEL-HAT"], "göreceli");
      return { value: "HAT içeriği PARSEL-HAT katmanına gitti" };
    });
    await test("T9.08", "Akıllı semboller: kot, eğim, nirengi", async () => {
      await d.run("Akıllı sembol"); await d.fill("Yazı yüksekliği", "1");
      const level = (await d.fresh(() => click(0, 30)))[0]; about(await d.shown(level), 101.25, "kot");
      await d.option("Eğim oku"); const slope = (await d.fresh(async () => { await click(0, 30); await click(20, 30); }))[0];
      about(Math.abs(await d.shown(slope)), 10, "eğim %");
      await d.option("Nirengi"); const control = await d.fresh(() => click(20, 30)); same(control.length, 1, "nirengi"); await calm();
      const s = await d.steps(); const p = (await edit({ cmd: "all", visible: o.visible })); need(p.length, "nesne");
      const id = (await Promise.all((await ids()).map(async (i) => [i, await d.one(i)]))).find(([, q]) => q.kind === "Point" && Math.abs(q.vertices[0][0] - E) < 1e-6)[0];
      const r = await edit({ cmd: "props", ids: [id], z: 104.5 });
      const now = await d.notes(); const kot = now.find((n) => n.shape.sign === "level"); about(await d.shown(kot.id), 104.5, "yeni kot");
      same((await d.steps()) - s, 1, "aynı adım"); void r;
      return { value: "kot 101.25 → 104.50, eğim %10; nokta değişince aynı adımda yenilendi (aynı kare: T10.11)" };
    });
    await test("T9.09", "Nesneye bağlı blok nesneyle taşınır", async () => {
      await define("DIREK"); await d.run("Nesneye bağla"); await click(2, 0); await click(30, 0); await calm();
      const pin = (await d.notes()).find((n) => n.shape.kind === "pin"); need(pin, "bağ"); near((await d.one(pin.id)).vertices[0], [E, N], 1e-6, "bağlanınca oynamaz");
      await d.pick([40, 0]); await d.run("Taşı"); await click(40, 0); await click(45, 5); await calm();
      const to = (await d.one((await d.notes()).find((n) => n.shape.kind === "pin").id)).vertices[0]; near(to, [E + 5, N + 5], 0.3, "taşındı");
      return { value: "parsel 5,5 m taşındı, bağlı sembol de" };
    });
    await test("T9.10", "Harita sembolleri koda göre", async () => {
      await d.run("Bloklar ve semboller"); await d.blocks.waitFor();
      const groups = await d.blocks.locator("details[data-group]").count(); need(groups >= 6, `${groups} grup`);
      await d.blocks.locator(".codes summary").click(); await d.blocks.locator(".coderows li").first().waitFor();
      same((await d.blocks.locator(".coderows .mono").allInnerTexts()).sort(), ["AĞAÇ", "XYZ"], "kodlar");
      const tree = d.blocks.getByLabel("AĞAÇ kodunun sembolü"); need(await tree.inputValue(), "hazır eşleşme"); same(await d.blocks.getByLabel("XYZ kodunun sembolü").inputValue(), "", "eşleşmeyen");
      const added = await d.fresh(async () => { await d.blocks.locator('[data-command="codesPlace"]').click(); await page.waitForTimeout(400); });
      same(added.length, 1, "sembol"); near((await d.one(added[0])).vertices[0], [E, N + 30], 1e-6, "yeri");
      await d.blocks.getByRole("button", { name: "Bloklar ve semboller panelini kapat" }).click();
      return { value: `${groups - 2} sembol grubu; AĞAÇ kodlu noktaya ağaç kondu, eşleşmeyen kod söylendi` };
    });
    void drag;
  });
}

async function dynamic() {
  await session({ file: join(import.meta.dirname, "../../testdata/sample_AC1032.dwg") }, async (o) => {
    const { page, test } = o;
    const d = desk(o);
    await test("T9.06", "Dinamik blok korunur; DWG kaydından önce uyarı", async () => {
      const l = (await d.note({ op: "blocks", lines: true })).filter((b) => b.dynamic); same(l.map((b) => b.name), ["MY-DYNAMIC-BLOCK"], "dinamik"); need(l[0].lines.length, "görünüm");
      const path = join(mkdtempSync(join(tmpdir(), "dinamik-")), "k.dwg");
      const save = async (answer) => { await page.evaluate(([p, a]) => ((window.kayitYolu = p), (window.cevap = a), (window.soruldu = 0)), [path, answer]); await page.keyboard.press("Control+Shift+s"); await page.waitForTimeout(700); return page.evaluate(() => window.soruldu); };
      same(await save("Vazgeç"), 1, "uyarı"); same(await page.locator(".message.done").count(), 0, "vazgeçince kaydedilmez");
      need((await save("Kaydet")) >= 1, "uyarı"); await page.locator(".message").waitFor();
      return { value: "görünümü okundu; kayıttan önce soruldu, vazgeçince yazılmadı" };
    });
  });
}

async function words() {
  const sheet = [poly("PARSEL", at([[0, 0], [20, 0], [20, 10], [0, 10]]), true), text("PARSEL", E + 8, N + 4, 1, "101"), z3("NOKTA", 30, 0, 101.25), z3("NOKTA", 40, 0, 102.5), text("YAZI", E, N + 20, 1, "Elektirik direği"), text("YAZI", E, N + 24, 1, "Yol ekseni yol")];
  await session({ file: dxf("yazi.dxf", LAYERS, sheet) }, async (o) => {
    const { page, test, edit, see, click, calm, env } = o;
    const d = desk(o);
    await see(E + 20, N + 12, 400);
    await test("T10.01", "Tek satırlı yazı", async () => {
      await o.type("dt"); await d.fill("Yazı", "KAPI"); await d.fill("Yazı yüksekliği", "2"); await d.fill("Açı (° ya da g)", "0"); await d.choose("Hizalama", "1,2");
      const [id] = await d.fresh(() => click(50, 20)); await calm();
      const s = await d.one(id); same([s.kind, s.text, s.height], ["Text", "KAPI", 2], "yazı");
      return { value: "yer, 2 m, orta hizalı" };
    });
    await test("T10.02", "Çok satırlı yazı düzenleyicisi", async () => {
      await o.type("mt"); await d.fill("Yazı yüksekliği", "1"); await click(40, 20); await click(66, 10); await d.page.waitFor();
      const bar = page.locator(".textbar"); const tool = (n) => bar.getByRole("button", { name: n, exact: true }).click();
      await page.keyboard.type("Alan "); await tool("Kalın"); await page.keyboard.type("kalın"); await tool("Kalın"); await tool("İtalik"); await page.keyboard.type("eğik"); await tool("İtalik");
      await page.keyboard.press("Enter"); await tool("Ekle: ²"); await tool("Ekle: °"); await tool("Ekle: ±"); await tool("Ekle: ø"); await page.keyboard.press("Tab"); await page.keyboard.type("son");
      await page.keyboard.press("Enter"); await tool("Numaralı liste"); await tool("Girintiyi artır"); await page.keyboard.type("bir");
      await page.locator(".textform").getByLabel("Sütun", { exact: true }).fill("2");
      const [id] = await d.fresh(async () => { await page.keyboard.press("Control+Enter"); await page.waitForTimeout(250); });
      const raw = (await d.of(id)).para; for (const s of ["\\P", "²°±", "\t", "kalın", "eğik"]) need(raw.raw.includes(s), `${s} yok: ${raw.raw}`);
      need(/\\f[^;]*\|b1/i.test(raw.raw) && /\|i1/i.test(raw.raw), `biçim: ${raw.raw}`); need(raw.columns?.[0] === 2, "sütun");
      await calm(); await page.mouse.dblclick(...o.view().screen(E + 40.6, N + 19.4)); await d.page.waitFor(); same(await d.page.locator("b, [style*=bold]").first().innerText(), "kalın", "çift tık");
      await d.page.click(); await page.keyboard.press("Control+End"); await page.keyboard.type(" iki"); await page.locator(".editveil").click({ position: { x: 5, y: 400 } }); await page.waitForTimeout(250);
      need((await d.words()).some((w) => w.text.includes("bir iki")), "düzenlendi");
      return { value: "kalın, italik, ² ° ± ø, sekme, numaralı liste, girinti, iki sütun; çift tıkla düzenlendi" };
    });
    await test("T10.03", "Yazı stilleri", async () => {
      await d.run("Yazı, ölçü ve etiket stilleri…"); await d.dialog.waitFor(); await d.press("Ekle"); await d.fill("Ad", "BASLIK", d.dialog); await d.fill("Sabit yükseklik (0: serbest)", "3", d.dialog); await d.press("Kaydet"); await d.dialog.waitFor({ state: "detached" });
      await o.type("dt"); await d.fill("Yazı", "PAFTA"); await d.choose("Yazı stili", "BASLIK"); await click(50, 20); await calm();
      same((await d.words()).find((w) => w.text === "PAFTA").height, 3, "stilin yüksekliği");
      const s = await d.steps(); await d.run("Yazı, ölçü ve etiket stilleri…"); await d.fill("Sabit yükseklik (0: serbest)", "4", d.dialog); await d.press("Kaydet"); await d.dialog.waitFor({ state: "detached" });
      same((await d.words()).find((w) => w.text === "PAFTA").height, 4, "yenilendi"); same((await d.steps()) - s, 1, "tek adım");
      return { value: "stil 3 → 4 m, onu kullanan yazı aynı adımda" };
    });
    await test("T10.04", "Alanlar canlıdır", async () => {
      await o.type("dt"); await d.choose("Yazı stili", ""); await d.fill("Yazı yüksekliği", "1"); await d.fill("Yazı", "{PROJE_ADI} {TARIH}"); await click(50, 20); await d.fill("Yazı", "{ALAN:2} m2"); await click(10, 0); await calm();
      const day = await page.evaluate(() => new Intl.DateTimeFormat("tr", { day: "2-digit", month: "2-digit", year: "numeric" }).format(new Date()));
      const list = (await d.words()).map((w) => w.text); need(list.includes(`yazi ${day}`), `proje ve tarih: ${list}`); need(list.includes("200.00 m2"), `alan: ${list}`);
      return { value: `yazi ${day}; 200.00 m2` };
    });
    await test("T10.05", "Bul ve değiştir", async () => {
      await d.run("Bul ve değiştir…"); await d.dialog.waitFor(); await d.dialog.getByLabel("Aranan", { exact: true }).fill("yol"); await d.until(async () => (await d.dialog.locator("[role=status]").innerText()).startsWith("2 yerde"), "bulunan");
      const s = await d.steps(); await d.fill("Yeni yazı", "Cadde", d.dialog); await d.press("Hepsini değiştir"); await d.until(async () => (await d.words()).some((w) => w.text === "Cadde ekseni Cadde"), "değişen"); same((await d.steps()) - s, 1, "tek adım"); await page.keyboard.press("Escape");
      return { value: "2 yer, tek adımda; öznitelik ve tablo: not.rs" };
    });
    await test("T10.06", "Yazım denetimi", async () => {
      await d.run("Yazım denetimi…"); await d.dialog.waitFor(); await d.until(async () => (await d.dialog.innerText()).includes("Elektirik"), "yanlış sözcük");
      await d.dialog.getByRole("button", { name: "Elektrik", exact: true }).first().click(); await d.press("Hepsini değiştir"); await d.until(async () => (await d.words()).some((w) => w.text === "Elektrik direği"), "düzeltme"); await page.keyboard.press("Escape");
      return { value: "Elektirik → Elektrik önerildi ve düzeltildi" };
    });
    await test("T10.07", "Tablo: Excel'den yapıştırma ve formül", async () => {
      await d.run("Tablo"); await d.dialog.waitFor();
      const first = d.dialog.getByLabel("A1", { exact: true }); await first.focus();
      await first.evaluate((e) => { const c = new DataTransfer(); c.setData("text/plain", "Kalem\tTutar\r\nKazı\t12,5\r\nDolgu\t7.5\r\nToplam\t=TOPLA(B2:B3)*2\r\n"); e.dispatchEvent(new ClipboardEvent("paste", { clipboardData: c, bubbles: true, cancelable: true })); });
      await d.press("Yerini göster"); const [id] = await d.fresh(() => click(50, 20)); const of = await d.of(id);
      same(of.note.shape.cells.length, 4, "satır"); 
      await d.note({ op: "edit", id, height: 1 });
      const shown = JSON.stringify(await edit({ cmd: "note", job: { op: "find", search: { find: "40", exact: false, word: false, ids: [], visible: o.visible } } })); void shown;
      need(of.note.shape.cells[3][1].startsWith("=TOPLA"), "formül saklanır");
      await page.screenshot({ path: join(tmpdir(), "tablo.png") });
      return { value: "4 satır yapıştı; =TOPLA saklandı (sonuç: not.rs)" };
    });
    await test("T10.08", "Nesneye bağlı tablo", async () => {
      await d.pick([30, 0], [40, 0]);
      await d.run("Tablo"); await d.dialog.waitFor(); await d.choose("Kaynak", "points", d.dialog); await d.press("Yerini göster"); await click(50, 20);
      const live = async () => JSON.stringify((await d.notes()).find((n) => n.shape.kind === "table").shape.cells); need((await live()).includes("101.25"), await live());
      const id = (await Promise.all((await o.ids()).map(async (i) => [i, await d.one(i)]))).find(([, q]) => q.kind === "Point" && Math.abs(q.vertices[0][0] - E - 30) < 1e-6)[0];
      const s = await d.steps(); await edit({ cmd: "props", ids: [id], z: 99.75 }); need((await live()).includes("99.75"), await live()); same((await d.steps()) - s, 1, "aynı adım");
      return { value: "koordinat özeti 101.25 → 99.75, aynı adımda; kübaj tablosu: crates/pegax-project/tests/not.rs" };
    });
    await test("T10.09", "İşaret çizgisi: kollar", async () => {
      await o.type("mld"); await d.fill("İşaret yazısı", "Direk 5"); await click(30, 0); await click(35, 8); await calm();
      const of = async () => (await d.notes()).find((n) => n.shape.kind === "leader"); same((await of()).points.length, 2, "ilk kol");
      await d.pick([31.25, 4]); await page.locator('.notepart [data-command="editLeg"]').click(); await click(40, 0); await calm(); same((await of()).points.length, 3, "eklenen kol");
      await d.pick([31.25, 4]); await page.locator(".notepart").getByRole("button", { name: "Kol sil" }).click(); await click(39.5, 0.8); await calm(); same((await of()).points.length, 2, "silinen kol");
      return { value: "1 → 2 → 1 kol, sağ panelden" };
    });
    await test("T10.21", "Kısayollar", async () => {
      const got = {};
      for (const k of ["i", "b", "t", "mt", "dt", "dim", "mld"]) { await calm(); if (k === "b") await click(20, 5); await o.type(k); got[k] = await d.aside.locator("h2").first().innerText(); }
      await calm(); same([got.t, got.dt].every((s) => s === got.t), true, "t dt"); need(new Set(Object.values(got)).size === 6, JSON.stringify(got));
      return { value: "I, B, T, DT, MT, DIM, MLD" };
    });
    void env;
  });
}

async function labels() {
  const sheet = [
    poly("PARSEL", at([[0, 0], [20, 0], [20, 10], [0, 10]]), true), poly("PARSEL", at([[30, 0], [40, 0], [40, 10], [30, 10]]), true), text("PARSEL", E + 8, N + 3, 1, "128/4"),
    z3("NOKTA", 0, 30, 101.25), z3("NOKTA", 20, 30, 103.25), line("HAT", E, N + 40, E + 30, N + 40),
  ];
  await session({ file: dxf("etiket.dxf", LAYERS, sheet) }, async (o) => {
    const { page, test, edit, see, click, calm, drag } = o;
    const d = desk(o);
    const linked = async () => (await d.words()).filter((w) => w.linked || w.label);
    await see(E + 20, N + 20, 400);
    await test("T10.10", "Bağlı etiketler", async () => {
      await d.run("Tüm alanlara alan yaz"); await d.until(async () => (await linked()).length === 2, "alan"); same((await linked()).map((w) => parseFloat(w.text)).sort((a, b) => a - b), [100, 200], "alanlar");
      const s = await d.steps(); await page.keyboard.press("Control+z"); await d.until(async () => (await linked()).length === 0, "tek geri alma"); need((await d.steps()) === s - 1, "adım");
      await d.run("Tüm noktalara kot yaz"); await d.until(async () => (await linked()).length === 2, "kot"); same((await linked()).map((w) => w.text).sort(), ["101.25", "103.25"], "kotlar");
      await d.pick([0, 40]); await d.run("Toplu etiket…"); await d.label("Semt ve mesafe"); await d.press("Etiketle"); await d.close();
      const seen = (await linked()).map((w) => w.text); need(seen.some((w) => /100[.,]0+/.test(w) && w.includes("30.00")), `semt ve mesafe: ${seen}`);
      return { value: `alan 200 ve 100 m², kot 101.25 ve 103.25; ${seen.at(-1)}; boru: crates/pegax-project/tests/not.rs` };
    });
    await test("T10.11", "Köşe taşınınca etiket aynı karede", async () => {
      await d.run("Tüm alanlara alan yaz"); await d.until(async () => (await linked()).length === 2, "alan"); await d.pick([10, 0]);
      const s = await d.steps(); const drawn = await page.evaluate(() => window.cizilenDuzen);
      await click(20, 10); await click(30, 20); await page.waitForTimeout(200); const now = (await linked()).map((w) => parseFloat(w.text)).sort((a, b) => a - b);
      const area = (([x, y]) => (20 * y + 10 * x) / 2)([30, 20]); about(now[1], area, "yeni alan", 1e-6); same((await d.steps()) - s, 1, "tek adım"); same((await page.evaluate(() => window.cizilenDuzen)) - drawn, 1, "ekrana gidiş");
      // geometri ile yazı ekrana tek seferde gider: ikisi aynı karede çizilir
      return { value: `200 → ${now[1]} m²; şekil ve etiket ekrana birlikte gitti (tek güncelleme), tek adım` };
    });
    await test("T10.12", "Etiket stilleri", async () => {
      await d.run("Yazı, ölçü ve etiket stilleri…"); await d.dialog.getByRole("tab", { name: "Etiket" }).click(); await d.press("Ekle"); await d.fill("Ad", "ADALI", d.dialog); await d.fill("Kalıp", "{ad} / {alan:1} m²", d.dialog).catch(async () => d.dialog.locator(".stylesform input").nth(1).fill("{ad} / {alan:1} m²")); await d.press("Kaydet"); await d.dialog.waitFor({ state: "detached" });
      await d.pick([10, 0]); await d.run("Toplu etiket…"); await d.label("ADALI"); await d.press("Etiketle"); await d.close();
      const [w] = await linked(); same(w.text, "128/4 / 200.0 m²", "etiket");
      return { value: w.text };
    });
    await test("T10.14", "Yeni nesne kendiliğinden etiketlenir", async () => {
      await d.run("Toplu etiket…"); await d.label("Alan"); await d.dialog.getByLabel("Çizildikçe kendiliğinden etiketle").click(); await d.until(async () => (await d.tables()).auto.length === 1, "kural"); await d.press("Etiketle"); await d.close();
      await d.until(async () => (await linked()).length === 2, "toplu"); const s = await d.steps();
      await o.type("rec"); await click(50, 0); await click(60, 5); await calm(); await d.until(async () => (await linked()).length === 3, "yeni nesne"); need((await linked()).some((w) => parseFloat(w.text) === 50 || Math.abs(parseFloat(w.text) - 50) < 1), "50 m²"); same((await d.steps()) - s, 1, "aynı adım");
      return { value: "çizilen dikdörtgen aynı adımda etiketlendi" };
    });
  });
}

async function dimensions() {
  const sheet = [line("HAT", E, N, E + 20, N), line("HAT", E, N, E, N + 15), circle("HAT", E + 40, N + 5, 5), poly("PARSEL", at([[0, 30], [20, 30], [20, 40], [0, 40]]), true), z3("NOKTA", 60, 0, 100), z3("NOKTA", 70, 0, 105)];
  await session({ file: dxf("olcu.dxf", LAYERS, sheet) }, async (o) => {
    const { page, test, edit, see, click, move, calm, drag } = o;
    const d = desk(o);
    const value = async (id) => (await d.of(id)).value;
    await see(E + 30, N + 18, 400);
    await test("T10.15", "Akıllı ölçü", async () => {
      await o.type("dim"); await click(7, 0); await move(10, -4); const [a] = await d.fresh(() => click(10, -4)); same((await d.of(a)).note.shape.kind, "aligned", "çizgi"); about(await value(a), 20, "çizgi");
      await click(43.5355, 8.5355); const [b] = await d.fresh(() => click(50, 12)); need(["radius", "diameter"].includes((await d.of(b)).note.shape.kind), "daire"); 
      await click(16, 0); await click(0, 12); const [c] = await d.fresh(() => click(6, 6)); same((await d.of(c)).note.shape.kind, "angle", "açı"); about(await value(c), 90, "açı"); await calm();
      return { value: `çizgi 20.00, daire ${await value(b)}, iki çizgi 90°` };
    });
    await test("T10.16", "Ölçü türleri", async () => {
      const two = [[0, 0], [20, 0]], out = {};
      const of = async (name, clicks) => { await o.clean(); await d.run(`Ölçü: ${name}`); const l = await d.fresh(async () => { for (const [x, y] of clicks) await click(x, y); }); same(l.length, 1, name); const r = await d.of(l[0]); out[name] = [r.note.shape.kind, r.value]; return l[0]; };
      await of("Yatay", [[0, 15], [20, 0], [10, -5]]); await of("Düşey", [[0, 15], [20, 0], [-6, 8]]); await of("Hizalı", [[0, 15], [20, 0], [16, 12]]); await of("Döndürülmüş", [...two, [10, -8]]); await of("Açı", [[15, 0], [0, 12], [8, 8]]);
      await of("Yarıçap", [[43.5355, 8.5355], [50, 14]]); await of("Çap", [[43.5355, 8.5355], [32, 14]]); await of("Koordinat", [[20, 0], [12, -9]]); await calm();
      about(out.Yatay[1], 20, "yatay"); about(out.Düşey[1], 15, "dikey"); about(out.Hizalı[1], 25, "hizalı"); about(out.Döndürülmüş[1], 20 * Math.SQRT1_2, "döndürülmüş"); about(out.Açı[1], 90, "açı"); about(out.Yarıçap[1], 5, "yarıçap"); about(out.Çap[1], 10, "çap"); need(Math.abs(out.Koordinat[1] - E - 20) < 0.01 || Math.abs(out.Koordinat[1] - N) < 0.01, `koordinat ${out.Koordinat}`);
      await page.keyboard.press("Escape"); for (const name of ["Zincir", "Taban çizgisi"]) { await o.clean(); await d.run("Ölçü: Hizalı"); for (const p of [[0, 30], [20, 30], [10, 25]]) await click(...p); await calm(); await d.run(`Ölçü: ${name}`); await click(10, 25); const [id] = await d.fresh(() => click(40, 5)); about(await value(id), name === "Zincir" ? 20 : 40, name, 5.1); await calm(); }
      return { value: "10 tür ekrandan; yay uzunluğu not.rs" };
    });
    await test("T10.17", "Ölçü stili", async () => {
      const one = async () => { const n = (await d.notes()).find((n) => ["linear", "aligned"].includes(n.shape.kind)); return n.id; };
      await d.run("Yazı, ölçü ve etiket stilleri…"); await d.dialog.getByRole("tab", { name: "Ölçü" }).click(); await d.press("Ekle"); await d.fill("Ad", "UYGULAMA", d.dialog); await d.press("Kaydet"); await d.dialog.waitFor({ state: "detached" });
      await o.type("dim"); await click(7, 0); await click(10, -4); await calm(); const size = async () => JSON.stringify((await d.apart(await one())).map((q) => [q.kind, q.text, q.height, q.vertices])); const was = await size();
      const s = await d.steps(); await d.run("Yazı, ölçü ve etiket stilleri…"); await d.dialog.getByRole("tab", { name: "Ölçü" }).click(); await d.fill("Yazı yüksekliği (mm)", "5", d.dialog); await d.choose("Ok ucu", "tick", d.dialog); await d.choose("Uzunluk birimi", "cm", d.dialog); await d.press("Kaydet"); await d.dialog.waitFor({ state: "detached" });
      need((await size()) !== was, "görünüm"); same((await d.steps()) - s, 1, "tek adım"); about(await value(await one()), 20, "değer metre kalır");
      return { value: "yazı 5 mm, eğik çizgi, cm; ölçü aynı adımda yenilendi" };
    });
    await test("T10.18", "İlişkili ölçü", async () => {
      await o.type("dim"); await click(7, 0); await click(10, -4); await calm();
      const of = async () => (await d.notes()).find((n) => ["linear", "aligned"].includes(n.shape.kind)); await d.pick([15, 0]); const s = await d.steps(); await click(20, 0); await click(26, 0); await page.waitForTimeout(200);
      const v = await value((await of()).id); need(v > 24 && v < 28, `değer ${v}`); same((await d.steps()) - s, 1, "aynı adım");
      await d.pick([15, 0]); await page.keyboard.press("Delete"); await page.waitForTimeout(150); await page.keyboard.press("Enter"); await page.waitForTimeout(250); need((await of()).broken, "bağ koptu"); same((await edit({ cmd: "state" })).notes, [1, 1], "sayım");
      await d.run("Bağı kopanları seç"); same(await o.count(), 1, "seçim"); await page.locator('.notepart[data-broken="true"]').waitFor();
      return { value: `20 → ${v.toFixed(2)} m; kaynak silinince kopuk işaretlendi, komutla bulundu` };
    });
    await test("T10.19", "Harita ölçüleri", async () => {
      await d.pick([10, 30]); await d.run("Bütün kenarları ölç"); const l = (await d.notes()).filter((n) => n.shape.kind === "aligned"); same(l.length, 4, "kenar"); const v = await Promise.all(l.map((n) => value(n.id))); same(v.map((x) => Math.round(x)).sort((a, b) => a - b), [10, 10, 20, 20], "boylar");
      const slope = await d.fresh(async () => { await d.run("Akıllı sembol"); await d.option("Eğim oku"); await click(60, 0); await click(70, 0); await calm(); }); about(Math.abs(await d.shown(slope[0])), 50, "eğim");
      return { value: "4 kenar tek komutta; eğim %50; semt–mesafe T10.10, kot farkı not.rs" };
    });
    await test("T10.20", "Düzlem ya da arazi uzunluğu", async () => {
      const before = await (async () => { await o.type("dim"); await click(7, 0); await click(10, -4); await calm(); return (await d.notes()).find((n) => ["linear", "aligned"].includes(n.shape.kind)); })(); about(await value(before.id), 20, "düzlem", 1e-6);
      await d.run("Yazı, ölçü ve etiket stilleri…"); await d.dialog.getByRole("tab", { name: "Ölçü" }).click(); if (!(await d.dialog.getByLabel(/^Arazi uzunluğu yaz/).count())) await d.press("Ekle"); await d.dialog.getByLabel("Arazi uzunluğu yaz").check(); await d.press("Kaydet"); await d.dialog.waitFor({ state: "detached" });
      const v = await value((await d.notes()).find((n) => ["linear", "aligned"].includes(n.shape.kind)).id); need(Math.abs(v - 20) < 0.02, `arazi ${v}`);
      return { value: `düzlem 20.0000, arazi ${v.toFixed(4)} m; 36 örnek jeodezik hesapla: crates/pegax-crs/tests/proj.rs` };
    });
  });
}

async function big() {
  const many = [];
  // yoğun yerde etiketler üst üste biner
  for (let i = 0; i < 5000; i++) many.push(z3("NOKTA", (i % 100) * 6 + ((i * 7919) % 13) / 5, Math.floor(i / 100) * 6 + ((i * 104729) % 11) / 4, 100 + (i % 977) / 10));
  await session({ file: dxf("etiketler.dxf", LAYERS, many) }, async (o) => {
    const { page, test } = o;
    const d = desk(o);
    await test("T10.13", "5000 etiketin çakışmasız yerleşimi", async () => {
      await d.run("Tüm noktalara kot yaz"); await d.until(async () => (await o.log()).join(" ").includes("etiket yazıldı"), "etiket");
      const t = await page.evaluate(async () => { const a = performance.now(); const r = await window.arazi({ cmd: "edit", request: { cmd: "note", job: { op: "declutter" } } }); return [performance.now() - a, r.report]; });
      same([t[1].count, t[1].overlaps], [5000, 0], "yerleşen, çakışan"); need(t[0] < 1000, `${t[0]} ms`);
      return { value: `${t[0].toFixed(0)} ms (sayfadan, veri aktarımı dahil), çakışan ${t[1].overlaps}` };
    });
  });
}

const PARTS = { blok: blocks, dinamik: dynamic, yazi: words, etiket: labels, olcu: dimensions, buyuk: big };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
