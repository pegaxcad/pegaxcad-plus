/**
 * Şartname T9.10–T9.16 (referanslar) ve T11 (pafta, çıktı), ekrandan. Ölçülerin kesin denetimi çekirdektedir:
 * `crates/pegax-project/tests/{referans,pafta}.rs` (PROJ ile dönüşüm, kâğıtta milimetre, GeoPDF, bölümleme).
 * Kullanım: node tests/adim8.mjs [test ya da bölüm adı: referans, pafta, cikti]
 */
import { copyFileSync, existsSync, readFileSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { dxf, far, high, line, need, pixels, poly, text } from "./adim1-arac.mjs";
import { all, near, only, problems, same, session } from "./oturum.mjs";

const root = join(import.meta.dirname, "../..");
const want = JSON.parse(readFileSync(join(root, "testdata/referans/beklenen.json"), "utf8"));
const O = [486000, 4205000];
const at = (l) => l.map(([x, y]) => [O[0] + x, O[1] + y]);
const path = (f) => `C:\\x\\${f}`;

function desk(o) {
  const { page, env } = o;
  const refs = page.locator(".jobwin .refs");
  const sheet = page.locator(".sheetpanel");
  const paper = page.locator(".paperview");
  const dialog = page.locator(".dialog");
  const d = {
    refs, sheet, paper, dialog,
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
    sample: (f, to = f) => copyFileSync(join(root, "testdata/referans", f), env.projectFile(path(to))),
    /** Referanslar kutusunda bir iş; Tamam ile biter. */
    list: async (f) => { if (!(await refs.isVisible())) await d.run("Referanslar"); await refs.waitFor(); const r = await f?.(); await d.ok(); return r; },
    ok: async () => { await page.locator(".jobwin [data-ok]").click(); await page.locator(".jobwin").waitFor({ state: "hidden" }); await page.waitForTimeout(80); },
    setup: page.locator('.jobwin[data-job="sheetSetup"]'),
    attach: async (f) => {
      await page.evaluate((p) => (window.cizimYeri = p), path(f));
      const n = await refs.locator(".reflist li").count();
      await d.run("Referans ekle…"); await refs.waitFor();
      await d.until(async () => (await refs.locator(".reflist li").count()) === n + 1, "referans eklenmedi");
      await d.state(f, "Yüklü");
    },
    row: (f) => refs.locator(".reflist li").filter({ hasText: f }),
    state: (f, s) => d.until(async () => (await d.row(f).locator("small").innerText()) === s, `${f}: ${s} olmadı`),
    pick: (f) => d.row(f).locator(".name").click(),
    press: async (name, root = refs) => { await root.getByRole("button", { name, exact: true }).first().click(); await page.waitForTimeout(80); },
    choose: async (label, v, root = refs) => { await root.locator("label.field", { hasText: label }).first().locator("select").selectOption(v); await page.waitForTimeout(80); },
    fill: async (label, v, root = sheet) => { const i = root.locator("label.field", { hasText: label }).first().locator("input, textarea").first(); await i.fill(v); await i.blur(); await page.waitForTimeout(60); },
    /** Dünyadaki yerin ekrandaki rengi. */
    color: async (x, y) => {
      await page.mouse.move(700, 5);
      const [px, py] = (await o.glance()).screen(x, y).map(Math.round);
      return (await pixels(page, { x: px - 1, y: py - 1, width: 3, height: 3 }, ".decor,.quickplace{visibility:hidden!important}")).get(1, 1);
    },
    ink: async (x, y, r = 4) => {
      await page.mouse.move(700, 5);
      const [px, py] = (await o.glance()).screen(x, y).map(Math.round);
      const p = await pixels(page, { x: px - r, y: py - r, width: 2 * r + 1, height: 2 * r + 1 }, ".decor,.quickplace{visibility:hidden!important}");
      let best = 0;
      for (let i = 0; i < p.w; i++) for (let j = 0; j < p.h; j++) best = Math.max(best, far(p.get(i, j), p.get(0, 0)));
      return best;
    },
    click: async (x, y) => { await page.mouse.click(...(await o.glance()).screen(x, y)); await page.waitForTimeout(150); },
    snaps: (x, y, max = 0.5) => o.edit({ cmd: "snaps", x, y, max, from: null, visible: o.visible, kinds: ["end"], order: ["end"], only: null, surface: false }),
    save: async (f) => {
      await page.evaluate((p) => (window.kayitYolu = p), path(f));
      const to = env.projectFile(path(f));
      if (existsSync(to)) unlinkSync(to);
      await page.keyboard.press("Control+Alt+s");
      await d.until(() => existsSync(to), `${f} kaydedilmedi`);
      await page.waitForTimeout(120);
      return env.readProject(path(f));
    },
    ready: async () => { await page.locator(".paperview[data-ready]").waitFor({ timeout: 15000 }); await page.waitForTimeout(60); },
    /** Kâğıttaki yer (mm, sol alttan) ekranda. */
    mm: async () => {
      const b = await page.locator(".paper").boundingBox();
      const [, , w, h] = (await page.locator(".paper svg").getAttribute("viewBox")).split(" ").map(Number);
      return { k: b.width / w, w, h, to: (x, y) => [b.x + (x * b.width) / w, b.y + ((h - y) * b.height) / h] };
    },
    drag: async (a, b, button = "left") => {
      const m = await d.mm();
      await page.mouse.move(...m.to(...a)); await page.mouse.down({ button });
      await page.mouse.move(...m.to(...b), { steps: 5 }); await page.mouse.up({ button });
      await page.waitForTimeout(80);
    },
    tabs: () => page.locator(".sheets button").allInnerTexts(),
    /** Sayfa resmindeki koyu piksellerin kâğıttaki kutusu, mm. */
    dark: async (box) => page.evaluate(async ([box]) => {
      const img = document.querySelector(".paper img");
      const [, , w, h] = document.querySelector(".paper svg").getAttribute("viewBox").split(" ").map(Number);
      const c = new OffscreenCanvas(img.naturalWidth, img.naturalHeight).getContext("2d");
      c.fillStyle = "#fff"; c.fillRect(0, 0, img.naturalWidth, img.naturalHeight); c.drawImage(img, 0, 0);
      const k = img.naturalWidth / w;
      const p = c.getImageData(0, 0, img.naturalWidth, img.naturalHeight);
      let r = null;
      for (let j = Math.ceil((h - box[3]) * k); j < (h - box[1]) * k; j++) for (let i = Math.ceil(box[0] * k); i < box[2] * k; i++) {
        const q = 4 * (j * p.width + i);
        if (p.data[q] + p.data[q + 1] + p.data[q + 2] < 540) r = r ? [Math.min(r[0], i), Math.min(r[1], j), Math.max(r[2], i), Math.max(r[3], j)] : [i, j, i, j];
      }
      return r && { x0: r[0] / k, x1: (r[2] + 1) / k, y0: h - (r[3] + 1) / k, y1: h - r[1] / k, k };
    }, [box]),
  };
  return d;
}
const LAYERS = [["0", 7], ["HAT", 7], ["YAZI", 7], ["GIZLI", 1]];

async function references() {
  const drawing = dxf("referans.dxf", LAYERS, [poly("HAT", at([[-60, -210], [260, -210], [260, 120], [-60, 120]]), true)]);
  await session({ file: drawing }, async (o) => {
    const { page, test } = o;
    const d = desk(o);
    await o.see(O[0] + 100, O[1] - 45, 2000);
    await test("T9.10", "ED50 referans TUREF projede", async () => {
      d.sample("komsu_ed50.dxf"); await d.attach("komsu_ed50.dxf");
      await d.refs.locator(".refsystem button").first().click();
      await d.refs.locator(".refsystem input").fill("ED50 / TM30"); await page.keyboard.press("Enter");
      await d.until(async () => (await d.refs.innerText()).includes("7 parametreli Helmert"), "yöntem yazmıyor");
      const accuracy = (await d.refs.locator("dl.kv").innerText()).match(/±[^\n]*/)?.[0];
      need(accuracy, "beklenen doğruluk yok"); await d.ok();
      const [w] = want.parsel;
      let off = 0;
      for (const p of want.parsel) {
        const s = await d.snaps(...p);
        need(s.length, "referansın köşesi yakalanmıyor");
        off = Math.max(off, Math.hypot(s[0].x - p[0], s[0].y - p[1]));
      }
      need(off < 1e-3, `fark ${off} m`);
      const mid = [(w[0] + want.parsel[1][0]) / 2, (w[1] + want.parsel[1][1]) / 2];
      need((await d.ink(...mid)) > 40, "parsel kenarı çizilmedi");
      return { value: `PROJ ile en büyük fark ${(off * 1000).toFixed(4)} mm; yöntem ve doğruluk (${accuracy}) yazılı` };
    });
    await test("T9.11", "Çizim ve görüntü; yüklü, bulunamadı, güncellenmiş", async () => {
      d.sample("orto.tif"); await d.attach("orto.tif"); await d.ok();
      await page.evaluate((p) => (window.cizimYeri = p), path("yok.dxf"));
      await d.run("Referans ekle…"); await d.state("yok.dxf", "Bulunamadı");
      need(await d.refs.getByText("Dosya yerinde değil").count(), "açıklama yok");
      await page.evaluate((p) => (window.cizimYeri = p), path("komsu_ed50.dxf"));
      await d.press("Yolu değiştir…"); await d.until(async () => (await d.refs.locator(".reflist small").allInnerTexts()).every((s) => s === "Yüklü"), "yeni yol yüklenmedi");
      const names = await d.refs.locator(".reflist .name").allInnerTexts(); await d.ok();
      return { value: `${names.join(", ")}; kayıp dosyanın yolu düzeltilince yüklendi` };
    });
  });
  await session({ file: drawing }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    await o.see(O[0] + 100, O[1] + 20, 2000);
    const old = dxf("ref_dolu.dxf", [["0", 7], ["BINA", 1], ["YOL", 5]], [poly("BINA", at([[20, 0], [60, 0], [60, 40], [20, 40]]), true), line("YOL", O[0] + 80, O[1], O[0] + 80, O[1] + 60)]);
    copyFileSync(old, d.file("proje_ref.dxf"));
    await test("T9.12", "Kırpma: dikdörtgen, çokgen, ters", async () => {
      await d.attach("proje_ref.dxf"); await d.ok();
      const edges = async () => [(await d.ink(O[0] + 20, O[1] + 20)) > 40, (await d.ink(O[0] + 60, O[1] + 20)) > 40, (await d.ink(O[0] + 80, O[1] + 30)) > 40];
      same(await edges(), [true, true, true], "kırpılmadan");
      // “Göster” yolu: kutu çekilir, çizimde tıklanır, kutu döner
      await d.list(async () => { await d.press("Dikdörtgen"); await d.refs.waitFor({ state: "hidden" }); await d.click(O[0] + 40, O[1] - 10); await d.click(O[0] + 100, O[1] + 70); await d.refs.waitFor(); });
      await d.until(async () => !(await edges())[0], "kırpılmadı"); same(await edges(), [false, true, true], "dikdörtgen");
      await d.list(() => d.refs.getByLabel("Ters: içini gizle").check()); await d.until(async () => (await edges())[0], "ters olmadı");
      same(await edges(), [true, false, false], "ters");
      await d.list(async () => { await d.press("Kırpmayı kaldır"); await d.press("Çokgen"); for (const p of [[10, -10], [70, -10], [70, 50]]) await d.click(O[0] + p[0], O[1] + p[1]); await page.keyboard.press("Enter"); await d.refs.waitFor(); });
      await d.until(async () => !(await edges())[2], "çokgen kırpmadı");
      same(await edges(), [false, true, false], "çokgen");
      await d.list(() => d.press("Kırpmayı kaldır")); await d.until(async () => (await edges()).every(Boolean), "kırpma kalkmadı");
      return { value: "üç kipte de görünen kenarlar doğru" };
    });
    await test("T9.13", "Referans katmanı projede saklanır", async () => {
      await d.list(() => d.refs.getByRole("group", { name: "Referansın açık katmanları" }).getByLabel("BINA").uncheck());
      await d.until(async () => (await d.ink(O[0] + 20, O[1] + 20)) < 20, "katman kapanmadı");
      const saved = await d.save("Referans.pegax");
      same(saved.references?.[0]?.hidden ?? saved.modules?.references?.[0]?.hidden, ["BINA"], "projedeki kapalı katman");
      return { value: "kapalı BINA katmanı projeye yazıldı" };
    });
    await test("T9.14", "Diskte değişince bildirim, tek tıkla yenileme", async () => {
      // YOL 10 m kayar; BINA kapalı kalmalıdır
      const fresh = readFileSync(old, "utf8").replaceAll(String(O[0] + 80), String(O[0] + 90));
      await page.waitForTimeout(20); writeFileSync(d.file("proje_ref.dxf"), fresh);
      const button = page.locator("footer .refschanged");
      const t0 = Date.now(); await button.waitFor(); const heard = Date.now() - t0;
      await d.list(() => d.state("proje_ref.dxf", "Güncellenmiş"));
      need((await d.ink(O[0] + 90, O[1] + 30)) < 20, "sormadan yüklendi");
      await button.click(); await d.until(async () => (await d.ink(O[0] + 90, O[1] + 30)) > 40, "yeni hali gelmedi");
      need((await d.ink(O[0] + 20, O[1] + 20)) < 20, "kapalı katman açıldı");
      await button.waitFor({ state: "detached" });
      return { value: `bildirim ${heard} ms'de; tıklayınca yenilendi, kapalı katman kapalı kaldı` };
    });
    await test("T9.15", "Bağlama tek adım, geri alınır", async () => {
      const before = await o.ids();
      await d.list(async () => {
        await d.pick("proje_ref.dxf"); await d.press("Çizime işle"); await d.until(async () => (await o.ids()).length > before.length, "işlenmedi");
        same(await d.refs.locator(".reflist li").count(), 0, "listede kalan");
      });
      const names = (await edit({ cmd: "state" })).layers.filter((l) => !l.gone).map((l) => l.name);
      need(names.includes("proje_ref$0$YOL"), `katmanlar: ${names}`);
      need((await d.ink(O[0] + 20, O[1] + 20)) < 20, "kapalı katman işlenince açıldı");
      await page.keyboard.press("Control+z"); await d.until(async () => (await o.ids()).length === before.length, "geri alınmadı");
      return { value: "nesneler proje_ref$0$KATMAN adıyla geldi; tek geri almayla gitti" };
    });
    await test("T9.16", "GeoTIFF yerinde; koordinatsız görüntü noktalarla", async () => {
      d.sample("orto.tif"); await d.attach("orto.tif"); await d.ok();
      const quarters = async () => { const l = []; for (const p of [[50, 75], [150, 75], [50, 25], [150, 25]]) l.push(await d.color(O[0] + p[0], O[1] + p[1])); return l; };
      const main = (c) => c.indexOf(Math.max(...c));
      await d.until(async () => (await quarters()).slice(0, 3).map(main).join() === "0,1,2", "GeoTIFF yerinde değil");
      await d.list(() => d.refs.getByRole("button", { name: "orto.tif görünsün" }).click());
      d.sample("kroki.png"); await d.attach("kroki.png");
      await d.until(async () => !(await d.refs.getByRole("button", { name: "Nokta çiftleri ver" }).isDisabled()), "görüntü yerleşmedi"); await d.ok();
      // görüntünün köşeleri şimdi görünümün ortasındadır; projedeki yerleri istenir
      const put = JSON.parse(JSON.stringify(((await d.save("Kroki.pegax")).modules?.references ?? []).at(-1).place));
      const spot = (i, j) => [put[0] * i + put[1] * j + put[2], put[3] * i + put[4] * j + put[5]];
      await d.run("Referanslar"); await d.pick("kroki.png"); await d.press("Nokta çiftleri ver"); await d.refs.waitFor({ state: "hidden" });
      const goal = [[0, 100], [200, 100], [200, 0], [0, 0]];
      const pix = [[2, 2], [398, 2], [398, 198], [2, 198]];
      for (const [k, q] of pix.entries()) {
        await d.click(...spot(...q)); await d.click(O[0] + 0.5 * q[0], O[1] + 100 - 0.5 * q[1]);
        await d.until(async () => (await d.refs.locator("table tbody tr").count()) === k + 1, `${k + 1}. çift alınmadı`);
      }
      await page.keyboard.press("Enter"); await d.refs.waitFor();
      for (const [k, q] of pix.entries()) {
        // tıklanan piksel yerine kesin değer yazılır
        for (const [n, v] of [["Y (sağa)", O[0] + 0.5 * q[0]], ["X (yukarı)", O[1] + 100 - 0.5 * q[1]]]) { const c = d.refs.getByLabel(`${n} ${k + 1}`); await c.fill(String(v)); await c.blur(); }
      }
      await page.waitForTimeout(150);
      const rest = await d.refs.locator("table tbody tr td:nth-child(4)").allInnerTexts();
      need(rest.length === goal.length && rest.every((r) => Number(r.replace(",", ".")) < 1), `artıklar: ${rest}`);
      await d.ok();
      await d.until(async () => (await quarters()).slice(0, 3).map(main).join() === "0,1,2", "görüntü oturmadı");
      return { value: `GeoTIFF'in dört parçası yerinde; kroki dört noktayla oturdu, artıklar ${rest.join(" / ")} m` };
    });
  });
}

const PLAN = [
  line("HAT", O[0], O[1], O[0] + 100, O[1]), line("GIZLI", O[0], O[1] + 30, O[0] + 100, O[1] + 30),
  poly("HAT", at([[-150, -80], [250, -80], [250, 120], [-150, 120]]), true), text("YAZI", O[0] + 10, O[1] + 50, 2.5, "PARSEL 12"),
];
async function layouts() {
  await session({ file: dxf("pafta.dxf", LAYERS, PLAN) }, async (o) => {
    const { page, test, edit } = o;
    const d = desk(o);
    await o.center(O[0] + 50, O[1] + 20, 2000);
    const tab = (k) => page.locator(".sheets button").nth(k);
    await test("T11.05", "Pafta sekmesi: ekle, adlandır, kopyala, sırala", async () => {
      await page.getByRole("button", { name: "Pafta ekle", exact: true }).last().click(); await d.ready();
      await d.run("Paftayı yeniden adlandır…"); await d.dialog.locator("input").fill("Vaziyet"); await d.dialog.getByRole("button", { name: "Kaydet" }).click();
      await tab(1).click({ button: "right" }); await page.locator(".menu.context").getByRole("menuitem", { name: "Paftayı kopyala" }).click(); await d.ready();
      const two = await d.tabs();
      need(two[1].startsWith("Vaziyet · 1:") && two[2].startsWith("Vaziyet (kopya)"), `sekmeler: ${two}`);
      await d.run("Paftayı sola al");
      need((await d.tabs())[1].startsWith("Vaziyet (kopya)"), "sıra değişmedi");
      await page.evaluate(() => (window.cevap = "Evet")); await d.run("Paftayı sil…");
      await d.until(async () => (await d.tabs()).length === 4, "silinmedi");
      await tab(0).click(); await d.paper.waitFor({ state: "detached" });
      return { value: (await d.tabs()).join(" | ") };
    });
    await test("T11.02", "1/1000'de 100 m, kâğıtta 100 mm", async () => {
      await tab(1).click(); await d.ready();
      const m = await d.mm(); await page.mouse.click(...m.to(200, 150)); await page.waitForTimeout(80);
      for (const [k, v] of [["Ölçek, 1:", "1000"], ["Dönüklük, grad", "0"], ["Ortası, Y (sağa)", String(O[0] + 50)], ["Ortası, X (yukarı)", String(O[1])]]) await d.fill(k, v);
      await d.sheet.getByLabel("Koordinat kareleri").uncheck();
      await d.ready();
      const f = [20, 32, 412, 289];
      const c = [(f[0] + f[2]) / 2, (f[1] + f[3]) / 2];
      const r = await d.dark([c[0] - 60, c[1] - 3, c[0] + 60, c[1] + 3]);
      need(r && Math.abs(r.x1 - r.x0 - 100) < 1.5 / r.k + 0.35, `çizgi ${r && r.x1 - r.x0} mm`);
      return { value: `ekrandaki sayfada ${(r.x1 - r.x0).toFixed(2)} mm (piksel ${(1 / r.k).toFixed(2)} mm); ±0,1 mm denetimi pafta.rs'de` };
    });
    await test("T11.01", "Kâğıt boylu yazı iki ölçekte aynı", async () => {
      await tab(0).click(); await d.paper.waitFor({ state: "detached" });
      const id = (await o.ids()).at(-1);
      await edit({ cmd: "note", job: { op: "paper", ids: [id], mm: 2.5, on: true } });
      await tab(1).click(); await d.ready();
      const heights = [];
      for (const scale of ["1000", "500"]) {
        await page.mouse.click(...(await d.mm()).to(216, 200)); await d.fill("Ölçek, 1:", scale); await d.fill("Ortası, X (yukarı)", String(O[1] + 50)); await d.fill("Ortası, Y (sağa)", String(O[0] + 10)); await d.ready();
        // en yakın sıklıkta ölçülür
        const m = await d.mm(); await page.mouse.move(...m.to(222, 161));
        for (let k = 0; k < 14; k++) { await page.mouse.wheel(0, -100); await page.waitForTimeout(20); }
        await d.ready();
        const r = await d.dark([216.2, 156, 245, 166]);
        heights.push(r.y1 - r.y0); await d.paper.press("Home"); await d.ready();
      }
      need(Math.abs(heights[0] - heights[1]) < 0.15 && heights[0] > 1.7 && heights[0] < 3, `boylar ${heights}`);
      await tab(0).click(); await o.clean(); await tab(1).click(); await d.ready();
      return { value: `büyük harf 1/1000'de ${heights[0].toFixed(2)}, 1/500'de ${heights[1].toFixed(2)} mm; 2,5 ± 0,05 denetimi pafta.rs'de` };
    });
    await test("T11.06", "Çokgen, dönük ve kilitli pencere", async () => {
      await page.mouse.click(...(await d.mm()).to(200, 150)); await d.press("Pencereyi sil", d.sheet);
      await d.press("Pencere", d.sheet); await d.drag([30, 40], [180, 200]);
      await d.fill("Dönüklük, grad", "50"); await d.sheet.getByLabel("Görünümü kilitle").check(); await d.ready();
      const read = async () => (await d.save("Pafta.pegax")).modules.sheets[0].ports;
      let [p] = await read();
      need(p.locked && Math.abs(p.rot - 45) < 1e-9 && Math.abs(p.frame[0][0] - 30) < 0.6 && Math.abs(p.frame[2][1] - 200) < 0.6, JSON.stringify(p));
      // kilitliyken içine girip sürüklemek görünümü değiştirmez
      const m = await d.mm(); await page.mouse.dblclick(...m.to(100, 120)); await d.drag([100, 120], [140, 150]);
      same((await read())[0].center, p.center, "kilitli görünüm kaydı");
      await d.sheet.getByLabel("Görünümü kilitle").uncheck();
      await d.drag([100, 120], [110, 120]);
      const q = (await read())[0];
      const k = (p.scale / 1000) * 10;
      near(q.center, [p.center[0] - k * Math.SQRT1_2, p.center[1] - k * Math.SQRT1_2], 0.12 * k, "50 grad dönük görünümde kayma");
      await page.keyboard.press("Escape");
      await d.press("Çokgen pencere", d.sheet);
      for (const c of [[200, 40], [380, 40], [290, 200]]) await page.mouse.click(...(await d.mm()).to(...c));
      await page.keyboard.press("Enter"); await d.ready();
      const ports = await read();
      same([ports.length, ports[1].frame.length], [2, 3], "çokgen pencere");
      await page.keyboard.press("Control+z"); same((await read()).length, 1, "geri alma");
      await page.keyboard.press("Control+y"); same((await read()).length, 2, "yineleme");
      return { value: "50 grad dönük pencere kilitliyken durdu, açılınca kendi eksenlerinde kaydı; üçgen pencere kuruldu" };
    });
    await test("T11.07", "Antet alanları ve içindekiler", async () => {
      await d.press("Kâğıt yazısı", d.sheet); await page.mouse.click(...(await d.mm()).to(40, 260)); await page.waitForTimeout(80);
      await d.sheet.locator("textarea").fill("{PAFTA_NO}/{PAFTA_SAYISI} {PAFTA_ADI} {OLCEK}"); await d.ready();
      need(await d.dark([38, 255, 200, 270]), "yazı basılmadı");
      await d.run("İçindekiler"); await d.ready();
      need((await d.tabs())[1] === "İçindekiler", `sekmeler: ${await d.tabs()}`);
      need(await d.dark([22, 250, 400, 288]), "liste boş");
      return { value: "alanlar ve kendiliğinden liste sayfada; metinleri pafta.rs denetler" };
    });
    await test("T11.10", "Sayfa ayarı adla saklanır, başka projeden alınır", async () => {
      await d.press("Sayfa ayarı", d.sheet); await d.press("Adla kaydet…", d.setup); await d.setup.getByLabel("Ayarın adı").fill("Belediye"); await d.press("Kaydet", d.setup); await d.ok();
      await tab(2).click(); await d.ready(); await d.press("Sayfa ayarı", d.sheet); await d.choose("Kayıtlı ayar", "Belediye", d.setup);
      await d.setup.getByText("Bu ayarı 2 pafta kullanıyor").waitFor();
      await d.choose("Renk", "gray", d.setup); await d.ok();
      const saved = await d.save("Ayar.pegax");
      same([saved.modules.sheets.slice(0, 2).map((s) => s.setup.tone), saved.modules.setups.map((s) => [s.name, s.tone])], [["gray", "gray"], [["Belediye", "gray"]]], "ortak ayar");
      // başka proje: adı değiştirilmiş kopya
      o.env.writeProject(path("Oteki.pegax"), JSON.parse(JSON.stringify(saved).replaceAll('"Belediye"', '"Büyükşehir"')));
      await page.evaluate((p) => (window.cizimYeri = p), path("Oteki.pegax"));
      await d.press("Sayfa ayarı", d.sheet); await d.press("Başka projeden al…", d.setup); await page.getByText("1 ayar geldi").waitFor();
      await d.until(async () => (await d.setup.getByLabel("Kayıtlı ayar").locator("option").allInnerTexts()).includes("Büyükşehir"), "gelen ayar listede yok"); await d.ok();
      return { value: "iki pafta aynı ayarı paylaşır, değişiklik ikisine gider; başka projeden ayar geldi" };
    });
    await test("T11.11", "Çizgi tablosu, siyah-beyaz ve gri", async () => {
      await d.press("Sayfa ayarı", d.sheet); await d.choose("Renk", "color", d.setup);
      const read = async () => { await d.ready(); return page.evaluate(() => {
        const img = document.querySelector(".paper img"); const c = new OffscreenCanvas(img.naturalWidth, img.naturalHeight).getContext("2d");
        c.drawImage(img, 0, 0); const p = c.getImageData(0, 0, img.naturalWidth, img.naturalHeight).data;
        let n = 0; for (let i = 0; i < p.length; i += 4) if (Math.max(p[i], p[i + 1], p[i + 2]) - Math.min(p[i], p[i + 1], p[i + 2]) > 60) n++; return n; }); };
      const color = await read();
      await d.choose("Renk", "gray", d.setup); const gray = await read();
      await d.choose("Renk", "black", d.setup); const black = await read();
      need(color > 30 && gray === 0 && black === 0, `renkli piksel: ${color}/${gray}/${black}`);
      await d.choose("Renk", "color", d.setup);
      await d.setup.locator(".pens summary").click(); await d.press("Satır ekle", d.setup);
      const cells = d.setup.locator(".pens tbody tr").first().locator("input, select");
      need((await cells.count()) >= 3, "satırın alanları yok");
      await d.setup.locator(".pens tbody tr").first().getByLabel(/Katman/).fill("GIZLI"); await d.setup.locator(".pens tbody tr").first().getByLabel(/^mm/).fill("2"); await page.keyboard.press("Tab");
      const thick = await read();
      await d.ok();
      need(thick > 2 * color, `kalın çizgi: ${color} → ${thick}`);
      return { value: `renkli piksel ${color}; gri ve siyahta 0; GIZLI 2 mm olunca ${thick}` };
    });
    await test("T11.08", "Ulusal bölümleme", async () => {
      await d.run("Bölümleme paftaları…"); await d.choose("Ölçek", "1000", d.dialog); await d.choose("Kâğıt", "A1", d.dialog);
      const n = (await d.tabs()).length; await d.press("Paftaları kur", d.dialog);
      await d.dialog.waitFor({ state: "detached" }); await d.ready();
      const names = (await d.tabs()).slice(n - 2, -2);
      need(names.length && names.every((s) => /^[A-Z]\d+-[a-d]-\d+-[a-d]-\d-[a-d]/i.test(s.trim())), `adlar: ${names}`);
      return { value: `${names.length} pafta: ${names.slice(0, 3).join(", ")}` };
    });
    if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/pafta.png` });
  });
}

async function outputs() {
  await session({ file: dxf("cikti.dxf", LAYERS, [poly("HAT", at([[-1400, -1100], [1700, -1100], [1700, 1300], [-1400, 1300]]), true), ...PLAN, ...Array.from({ length: 60 }, (_, i) => line("HAT", O[0] - 1400, O[1] - 1100 + 40 * i, O[0] + 1500, O[1] + 1300 - 40 * i))]) }, async (o) => {
    const { page, test } = o;
    const d = desk(o);
    await o.center(O[0] + 50, O[1] + 20, 2000);
    const go = async (target) => { await d.choose("Çıktı", target, d.dialog); };
    const write = async (f) => {
      await page.evaluate((p) => (window.kayitYolu = p), path(f));
      await page.locator(".printdialog .preview[data-ready]").waitFor();
      await d.press("Kaydet", d.dialog); await d.dialog.waitFor({ state: "detached" });
      await d.until(() => existsSync(d.file(f)) && statSync(d.file(f)).size > 100, `${f} yazılmadı`);
      return readFileSync(d.file(f));
    };
    await test("T11.14", "Yazdır penceresi: önizleme aynı pencerede", async () => {
      await page.keyboard.press("Control+p"); await d.dialog.waitFor();
      const img = d.dialog.locator(".preview img"); await img.waitFor();
      const before = await img.getAttribute("src");
      await d.fill("Ölçek, 1:", "500", d.dialog); await d.until(async () => (await img.getAttribute("src")) !== before, "ölçek önizlemeyi değiştirmedi");
      const second = await img.getAttribute("src");
      await d.fill("Sağa kaydır, mm", "40", d.dialog); await d.until(async () => (await img.getAttribute("src")) !== second, "konum önizlemeyi değiştirmedi");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yazdir.png` });
      // yazıcı: sistemin penceresine giden sayfa kâğıdın kendisidir
      await page.evaluate(() => { window.print = () => (window.sayfalar = document.querySelector(".printpages").innerHTML, window.basilan = [...document.querySelectorAll(".printpages img")].map((i) => [i.style.width, i.style.height, i.naturalWidth])); });
      await go("printer"); await d.choose("Kâğıt", "A4", d.dialog); await page.locator(".printdialog .preview[data-ready]").waitFor(); await page.waitForTimeout(400);
      await d.press("Yazdır", d.dialog); await d.dialog.waitFor({ state: "detached" });
      const [[w, h, px]] = await page.evaluate(() => window.basilan);
      need(new Set([w, h]).has("297mm") && new Set([w, h]).has("210mm") && px > 3000, `basılan ${w} × ${h}, ${px} piksel`);
      // aynı sayfa tarayıcının yazıcısından geçer: kâğıt boyu bozulmaz, fazladan sayfa çıkmaz
      await page.evaluate(() => {
        const e = document.createElement("div"); e.className = "printpages";
        e.innerHTML = window.sayfalar + window.sayfalar.replace("@page ", "@page p1").replace('style="', 'style="page: p1; ').replaceAll(/297mm|210mm/g, (s) => (s === "297mm" ? "420mm" : "297mm"));
        document.body.append(e);
      });
      const pdf = (await page.pdf({ preferCSSPageSize: true, printBackground: true })).toString("latin1");
      await page.evaluate(() => document.querySelector(".printpages").remove());
      const boxes = [...pdf.matchAll(/\/MediaBox\s*\[([^\]]+)\]/g)].map((m) => m[1].trim().split(/\s+/).slice(2).map((v) => Math.round((v * 25.4) / 72)));
      same(boxes, [[297, 210], [420, 297]], "basılan sayfaların boyu");
      return { value: `ölçek ve konum önizlemeyi yeniler; yazıcıya ${w} × ${h}, ${px} piksel gitti; A4 ve A3 aynı işte kendi boyunda basıldı` };
    });
    await test("T11.13", "PNG, TIFF, SVG; çözünürlük", async () => {
      const out = [];
      for (const dpi of ["100", "200"]) {
        await d.run("Yazdır…"); await go("png"); await d.fill("Çözünürlük", dpi, d.dialog);
        const b = await write(`cikti${dpi}.png`); out.push(b.readUInt32BE(16));
      }
      need(Math.abs(out[1] / out[0] - 2) < 0.01 && Math.abs(out[0] - (297 / 25.4) * 100) < 2, `genişlik ${out}`);
      await d.run("Yazdır…"); await go("tiff"); const tif = await write("cikti.tif");
      need(["II", "MM"].includes(tif.toString("latin1", 0, 2)), "TIFF değil");
      await d.run("Yazdır…"); await go("svg"); const svg = await write("cikti.svg");
      need(svg.toString("utf8", 0, 300).includes("<svg"), "SVG değil");
      return { value: `PNG 100 ve 200 nokta/inçte ${out.join(" ve ")} piksel; TIFF ${(tif.length / 1e6).toFixed(1)} MB, SVG ${Math.round(svg.length / 1000)} kB` };
    });
    await test("T11.12", "PDF: yazı, yer imi, katman, GeoPDF", async () => {
      await d.run("Yazdır…"); await go("pdf"); const pdf = (await write("tek.pdf")).toString("latin1");
      const has = ["/OCProperties", "/VP", "/GPTS", "/ToUnicode"].filter((k) => !pdf.includes(k));
      need(!has.length, `eksik: ${has}`);
      return { value: "katman (OCG), coğrafi ölçü ve metin eşlemesi dosyada; içerik pafta.rs'de okunur" };
    });
    await test("T11.03", "100 paftalık toplu PDF arka planda", async () => {
      await d.run("Bölümleme paftaları…"); await d.choose("Ölçek", "500", d.dialog); await d.choose("Kâğıt", "A1", d.dialog); await d.press("Paftaları kur", d.dialog);
      await d.dialog.waitFor({ state: "detached", timeout: 15000 });
      const count = (await d.tabs()).length - 3;
      need(count >= 100, `${count} pafta`);
      await page.locator(".sheets button").first().click();
      await d.run("Toplu çıktı…"); await go("pdf"); await d.fill("Paftalar (1–", "1-100", d.dialog);
      await page.evaluate((p) => (window.kayitYolu = p), path("set.pdf"));
      await page.locator(".printdialog .preview[data-ready]").waitFor();
      await page.evaluate(() => { window.aralik = []; let last = performance.now(); const step = () => { const t = performance.now(); window.aralik.push(t - last); last = t; if (window.aralik) window.kare = requestAnimationFrame(step); }; requestAnimationFrame(step); });
      const t0 = Date.now(); await d.press("Kaydet", d.dialog); await d.dialog.waitFor({ state: "detached" });
      const bar = page.locator("footer .batch"); await bar.waitFor();
      // çıktı sürerken çizilir
      const g = await o.glance(); const waits = []; let moved = 0;
      while (await bar.count()) {
        const t = Date.now(); await o.edit({ cmd: "state" }); waits.push(Date.now() - t);
        await page.mouse.move(...g.screen(O[0] + 20 + (moved++ % 30), O[1] + 20)); await page.waitForTimeout(25);
        need(Date.now() - t0 < 110000, "bitmedi");
      }
      const took = (Date.now() - t0) / 1000;
      const gaps = await page.evaluate(() => { cancelAnimationFrame(window.kare); return window.aralik; });
      await page.getByText("100/100 pafta").first().waitFor();
      const pdf = readFileSync(d.file("set.pdf")).toString("latin1");
      const pages = pdf.match(/\/Type\s*\/Page\b/g)?.length;
      same(pages, 100, "sayfa sayısı"); need(pdf.includes("/Outlines"), "yer imi yok");
      need(high(waits) < 200 && high(gaps) < 200, `istek ${high(waits)} ms, kare ${high(gaps)} ms`);
      return { value: `${took.toFixed(1)} s; sürerken istek en çok (%95) ${high(waits)} ms, kare aralığı ${Math.round(high(gaps))} ms (${moved} istek)` };
    });
    await test("T11.03b", "Toplu çıktı durdurulur", async () => {
      await d.run("Toplu çıktı…"); await go("png"); await d.fill("Çözünürlük", "200", d.dialog); await page.evaluate((p) => (window.kayitYolu = p), path("dur.png"));
      await page.locator(".printdialog .preview[data-ready]").waitFor(); await d.press("Kaydet", d.dialog);
      await page.locator("footer .batch button").click(); await page.getByText("Toplu çıktı durduruldu").first().waitFor();
      return { value: await page.locator(".message, [role=status]").allInnerTexts().then((l) => l.find((s) => s.includes("durduruldu"))?.replace(/\s+/g, " ")) };
    });
  });
}

const PARTS = { referans: references, pafta: layouts, cikti: outputs };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
