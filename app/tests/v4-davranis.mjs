/**
 * 0.4'ün davranış testi: alışılmış CAD akışı gerçek fare ve klavye olaylarıyla; sonuç nesnelerin koordinatı ve sayısıyla denetlenir.
 * `node tests/v4-davranis.mjs [T1.02,…]`; `BOLUM=cizim|yuzey|modul`.
 */
import { dxf, line, need, poly } from "./adim1-arac.mjs";
import { start } from "./ortam.mjs";
import { all, E, N, near, only, problems, same, session, sorted } from "./oturum.mjs";

const VALLEY = [421000, 4182000];
/** 34 ve 63 noktayı içine alan pencereler */
const [A, B] = [[[236, 96], [284, 166]], [[288, 62], [378, 166]]];
/** en doğudaki üç nokta */
const OUT = [[371.35, 108.83], [373.35, 129.41], [374.15, 146.58]];
const last = async (o) => (await o.log()).at(-1);
const window2 = async (o, [a, b]) => { await o.click(...a); await o.click(...b); };

async function surface() {
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, test, type, prompt, log, click, count, edit, ids } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    const settings = () => page.evaluate(() => window.ayarlar?.at(-1));
    const report = async () => page.evaluate((settings) => window.arazi({ cmd: "update", settings }), await settings());
    const info = async () => (await report()).surfaces.at(-1).info;

    await test("T3.01", "UCGEN: iki pencere, üç çıkarma, Enter", async () => {
      await type("UCGEN");
      need((await prompt()).includes("Nesneleri seç"), `istem: ${await prompt()}`);
      await window2(o, A);
      same(await count(), 34, "ilk pencere");
      need((await log()).some((l) => l.includes("34 nokta bulundu, toplam 34")), (await log()).slice(-3).join(" | "));
      await window2(o, B);
      same(await count(), 97, "ikinci pencere");
      need((await log()).some((l) => l.includes("63 nokta bulundu, toplam 97")), (await log()).slice(-3).join(" | "));
      for (const p of OUT) await click(...p, ["Shift"]);
      same(await count(), 94, "çıkarma");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/ucgen1.png` });
      await type("");
      await page.waitForTimeout(900);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/ucgen2.png` });
      same((await info()).vertices, 94, "yüzeyin noktası");
      return { value: (await log()).slice(-5).join(" | ") };
    });
    // sonraki testler bu yüzeyin üstünde sürer
    o.clean = o.calm;
    await test("T3.02", "Aynı katmana yeni nokta eklenince 94 kalır; seçilen nokta silinince 93", async () => {
      const before = (await ids()).length;
      await click(371.35, 108.83); await type("laymcur");
      await type("PO"); await type(`${VALLEY[0] + 300},${VALLEY[1] + 100},105`); await type(""); await page.waitForTimeout(500);
      const made = (await ids()).slice(-1);
      same((await ids()).length, before + 1, "yeni nokta"); same((await edit({ cmd: "info", ids: made })).layer, "ALIM", "katmanı");
      same((await info()).vertices, 94, "yeni noktadan sonra");
      // yüzey planda üçgen kenarından seçilir
      await o.calm(); await click(...OUT[0]); await click(300, 100);
      // seçili nokta silinince yüzey yenilenir, geri alınca eskisine döner
      const p = await edit({ cmd: "window", a: [VALLEY[0] + 290, VALLEY[1] + 60], b: [VALLEY[0] + 330, VALLEY[1] + 95], crossing: false, turn: 0, visible: o.visible });
      const at = (await edit({ cmd: "info", ids: p.slice(0, 1) })).single.vertices[0];
      await o.calm(); await click(at[0] - VALLEY[0], at[1] - VALLEY[1]); await page.keyboard.press("Delete"); await page.waitForTimeout(300); await type(""); await page.waitForTimeout(700);
      same((await info()).vertices, 93, "silinince");
      await page.keyboard.press("Control+z"); await page.waitForTimeout(700);
      same((await info()).vertices, 94, "geri alınca");
      return {};
    });
    await test("T3.07", "Hesap sürerken basılan Ctrl+Z yitmez: biten komutu geri alır", async () => {
      const steps = () => page.locator("[data-steps]").getAttribute("data-steps");
      const now = async () => [await steps(), JSON.stringify((await settings()).surfaces)];
      const before = await now();
      for (const ms of [0, 60]) {
        await type("aranokta"); await page.waitForTimeout(ms); await page.keyboard.press("Control+z"); await page.waitForTimeout(1500);
        same(await now(), before, `${ms} ms sonra`);
      }
      return {};
    });
    await test("T3.03", "Yalnız o 94 noktayı içeren dosyadan aynı üçgenler ve hacim", async () => {
      const s = await settings();
      const level = { ...s, reference: { kind: "level", z: 100 } };
      const one = await page.evaluate((settings) => window.arazi({ cmd: "update", settings }), level);
      const mesh = await page.evaluate(() => window.araziTampon("overlay"));
      const other = await start({ port: Number(process.env.PORT ?? 4391) + 50, file: "yuzey/vadi_94.dxf" });
      try {
        const ground = { ...s, surfaces: [], edits: [], road: null, ground: (await other.ask({ cmd: "choices" }))[0].source, reference: { kind: "level", z: 100 }, maxEdge: s.surfaces.at(-1).maxEdge ?? s.maxEdge };
        const two = await other.ask({ cmd: "update", settings: ground });
        same([two.surface.vertices, two.surface.triangles], [94, one.surface.triangles], "nokta, üçgen");
        near([two.volume.cut, two.volume.fill, two.volume.area], [one.volume.cut, one.volume.fill, one.volume.area], 1e-9 * one.volume.cut, "hacim");
        return { value: `${two.surface.triangles} üçgen; kazı ${two.volume.cut.toFixed(3)} m³ = ${one.volume.cut.toFixed(3)} m³; ${typeof mesh}` };
      } finally {
        await other.stop();
      }
    });
    await test("T3.04", "UCGEN › Katman: öteki katman seçilemez, kendiliğinden seçim olmaz", async () => {
      await type("UCGEN"); await type("K"); await click(371.35, 108.83);
      same(await count(), 0, "hiçbir nesne seçilmedi");
      need((await log()).some((l) => l.includes("ALIM")), (await log()).slice(-2).join(" | "));
      // YOL çizgilerini de içine alan pencere
      await click(-5, 30); await click(120, 70);
      const list = await o.chosen();
      need(list.length > 5, `${list.length} nesne`);
      same(Object.keys((await edit({ cmd: "info", ids: list })).kinds), ["Point"], "tür");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/katman.png` });
      await o.calm();
      return { value: `${list.length} nokta` };
    });
    await test("T3.05", "Seçilmeyen çizelge noktaları yüzeye girmez", async () => {
      // çizelgenin noktaları aynı katmanda, kotları 948–980.6
      const z = (await report()).surface;
      need(z.zMax < 120, `en yüksek kot ${z.zMax}`);
      return { value: `en yüksek kot ${z.zMax}` };
    });
  });
}
/** 2. bölümün kuralları temel çizim komutlarında. */
async function drawing() {
  const file = dxf("davranis.dxf", [["0", 7], ["A", 3]], [
    line("A", E + 10, N + 10, E + 20, N + 10), line("A", E + 10, N + 14, E + 20, N + 14), line("A", E + 10, N + 18, E + 40, N + 18),
    poly("A", [[E + 60, N + 10], [E + 70, N + 10], [E + 70, N + 20], [E + 60, N + 20]], true),
    line("A", E + 60, N + 40, E + 90, N + 40), line("A", E + 80, N + 30, E + 80, N + 50), line("A", E + 95, N + 30, E + 95, N + 50),
  ]);
  await session({ file, plain: true }, async (o) => {
    const { page, type, prompt, log, click, drag, ids, count, chosen, info } = o;
    const test = (id, title, f) => o.test(id, title, async () => (await f()) ?? {});
    await o.see(E + 50, N + 30, 450);
    const start = await ids();
    const added = async () => (await ids()).filter((i) => !start.includes(i));
    const local = async (id) => (await o.outline(id)).map(([x, y]) => [Math.round((x - E) * 1e6) / 1e6, Math.round((y - N) * 1e6) / 1e6]);
    const typed = (x, y) => `${E + x},${N + y}`;
    const undo = async () => { await page.keyboard.press("Control+z"); await page.waitForTimeout(150); };

    await test("T2.01", "L, üç nokta, U, nokta, Enter: iki parça; tek Ctrl+Z", async () => {
      await type("L");
      for (const p of [[5, 40], [15, 40], [15, 50]]) await type(typed(...p));
      await type("U"); await type(typed(25, 45)); await type("");
      const own = await added();
      same(await Promise.all(own.map(local)), [[[5, 40], [15, 40]], [[15, 40], [25, 45]]], "parçalar");
      same(await prompt(), "", "komut bitti");
      await undo();
      same(await ids(), start, "tek Ctrl+Z");
    });
    await test("T2.02", "C, merkez, 5, Enter; Enter yeniden başlatır", async () => {
      await type("C"); const first = await prompt(); await type(typed(30, 45)); await type("5");
      const own = await added();
      same(own.length, 1, "daire"); near([(await info(own)).single.radius], [5], 1e-9, "yarıçap");
      same(await prompt(), "", "komut bitti");
      await type("");
      same(await prompt(), first, "Daire yeniden");
      return { value: first };
    });
    await test("T2.03", "Önce seç sonra M ile önce M sonra seç aynı", async () => {
      await click(15, 10); await type("M");
      need(!(await prompt()).includes("Nesneleri seç"), `seçim yeniden soruldu: ${await prompt()}`);
      await type(typed(0, 0)); await type(typed(3, 4));
      const one = await Promise.all((await ids()).slice(-1).map(local));
      await undo();
      await type("M"); need((await prompt()).includes("seç"), await prompt());
      await click(15, 10); await type(""); await type(typed(0, 0)); await type(typed(3, 4));
      same(await Promise.all((await ids()).slice(-1).map(local)), one, "iki sıra");
      same(one[0], [[13, 14], [23, 14]], "yeri");
      await undo();
      same(sorted(await ids()), sorted(start), "geri");
    });
    await test("T2.04", "Soldan sağa içindekiler, sağdan sola değenler", async () => {
      await click(5, 6); await click(30, 24); await page.waitForTimeout(100);
      const left = await chosen();
      if (process.env.EKRAN) { await o.calm(); await click(5, 6); await o.move(30, 24); await page.screenshot({ path: `${process.env.EKRAN}/pencere.png` }); }
      await o.calm(); await click(30, 24); await click(5, 6); await page.waitForTimeout(100);
      const right = await chosen();
      same([left.length, right.length], [2, 3], "pencere, değen");
      same(right.filter((i) => !left.includes(i)), [start[2]], "kesilen çizgi");
    });
    await test("T2.05", "Shift + tık ve Shift + pencere çıkarır; tıklamalar birikir", async () => {
      await click(15, 10); await click(15, 14); await click(30, 18);
      same(await count(), 3, "biriken");
      await click(15, 14, ["Shift"]);
      same(await count(), 2, "Shift + tık");
      await click(30, 24, ["Shift"]); await click(5, 16, ["Shift"]);
      same(await chosen(), [start[0]], "Shift + pencere");
    });
    await test("T2.06", "CO ile üç kopya, Enter; tek Ctrl+Z", async () => {
      await click(15, 10); await type("CO"); await type(typed(10, 10));
      for (const y of [30, 34, 38]) await type(typed(10, y));
      await type("");
      same((await Promise.all((await added()).map(local))).map((l) => l[0][1]), [30, 34, 38], "kopyalar");
      await undo();
      same(await ids(), start, "tek Ctrl+Z");
    });
    await test("T2.07", "O ile aynı mesafede iki nesne", async () => {
      await type("O"); await type("2");
      await click(15, 10); await click(15, 5); await click(65, 10); await click(65, 5); await type("");
      const own = await Promise.all((await added()).map(local));
      same(own.length, 2, "ötelenen"); same(own[0].map((p) => p[1]), [8, 8], "çizgi");
      near([Math.min(...own[1].map((p) => p[1]))], [8], 1e-9, "polyline");
    });
    await test("T2.08", "TR, Shift ile uzatma", async () => {
      await type("TR"); if ((await prompt()).includes("sınır")) await type("");
      await click(85, 40); await page.waitForTimeout(150);
      const flat = async () => (await Promise.all((await ids()).map(local))).filter((l) => l.length === 2 && l.every((p) => p[1] === 40)).map((l) => sorted(l.map((p) => p[0])));
      same(await flat(), [[60, 80]], "kırpılan");
      await click(78, 40, ["Shift"]); await page.waitForTimeout(150);
      same(await flat(), [[60, 95]], "Shift ile uzayan");
      await type("");
      await undo();
      same(sorted(await ids()), sorted(start), "tek Ctrl+Z");
    });
    await test("T2.09", "Kısa sağ tık Enter, basılı tutunca menü", async () => {
      await type("L"); await type(typed(5, 40)); await type(typed(15, 40));
      await o.move(50, 5); await page.mouse.click(...(await o.glance()).screen(E + 50, N + 5), { button: "right" }); await page.waitForTimeout(150);
      same([await prompt(), (await added()).length], ["", 1], "kısa sağ tık bitirdi");
      same(await page.locator(".menu.context").count(), 0, "menü açılmadı");
      await page.mouse.click(...(await o.glance()).screen(E + 50, N + 5), { button: "right" }); await page.waitForTimeout(150);
      need((await prompt()) !== "", "boşta kısa sağ tık son komutu yineler");
      await o.calm();
      const m = await o.right(50, 5);
      need(await m.isVisible(), "uzun basışta menü");
      await page.keyboard.press("Escape");
    });
    await test("T2.10", "Shift + sağ tık tek seferlik yakalama menüsüdür", async () => {
      await type("L"); await o.move(50, 5);
      await page.keyboard.down("Shift"); const m = await o.menu(50, 5); await page.keyboard.up("Shift");
      const text = await m.innerText();
      need(text.includes("Uç") && text.includes("Orta"), text.replaceAll("\n", " "));
      await page.keyboard.press("Escape");
      return { value: text.replaceAll("\n", " ").slice(0, 120) };
    });
    await test("T2.11", "Yakınlaştırma ve kaydırma komutu bozmaz", async () => {
      await type("L"); await type(typed(5, 40)); const a = await prompt();
      await type("Z"); await page.waitForTimeout(100);
      if ((await prompt()) !== a) { await click(0, 0); await click(100, 60); }
      await page.waitForTimeout(400);
      same(await prompt(), a, "Çizgi sürüyor");
      await type(typed(9, 40)); await type("");
      same((await Promise.all((await added()).map(local)))[0], [[5, 40], [9, 40]], "çizgi");
    });
    await test("T2.12", "Uymayan tür atılır ve sayısı yazılır", async () => {
      await click(15, 10); await click(60, 15); await type("NOKTAKAYDIR"); await type("YUVARLA");
      const l = (await log()).slice(-6).join(" | ");
      need(l.includes("uymuyor"), l);
      return { value: l };
    });
    await test("T2.13", "Basılı çekince serbest seçim", async () => {
      await drag([[5, 7], [25, 7], [25, 16], [5, 16], [5, 7]]); await page.waitForTimeout(150);
      same(await chosen(), start.slice(0, 2), "kement");
    });
    await test("T2.14", "Çift tık: çizgide Özellikler, seçim korunur", async () => {
      await page.mouse.dblclick(...(await o.glance()).screen(E + 15, N + 10)); await page.waitForTimeout(300);
      same(await chosen(), [start[0]], "seçili");
      need(await page.locator(".properties").isVisible(), "Özellikler");
      same(await page.locator("dialog[open], .dialog:visible").count(), 0, "ayrı pencere açılmadı");
    });
    await test("T2.15", "Seçim önekleri: Çit, Çizgi, Çıkar, Önceki, Son, Tümü", async () => {
      await type("M"); const p = await prompt();
      for (const w of ["Çit", "Çizgi", "Çıkar", "Önceki", "Son", "Tümü", "Katman"]) need(p.includes(w), `${w} yok: ${p}`);
      await type("T"); same(await count(), start.length, "Tümü");
      await type("R"); 
      return { value: p };
    });
    await test("T2.16", "Şerit düğmesi: gövde başlatır, ok öteki yolu açar, son yol hatırlanır", async () => {
      const face = page.locator('.ribbon .items .b1', { has: page.locator('[data-command="editArc"], [data-command="editSpline"]') });
      await page.locator('.ribbontabs [data-tab="home"]').click();
      await face.locator(".act button").click(); const one = await prompt(); await page.keyboard.press("Escape");
      await face.locator(".arrow").first().click();
      await page.locator('.menu.fixed [data-command="editSpline"]').click(); const two = await prompt(); await page.keyboard.press("Escape");
      need(one && two && one !== two, `istemler ${one} / ${two}`);
      same(await face.locator(".act button").getAttribute("data-command"), "editSpline", "yüzdeki yol");
      await face.locator(".act button").click(); same(await prompt(), two, "gövde son yolu başlatır");
      await page.keyboard.press("Escape");
      return { value: `${one} → ${two}` };
    });
    await test("T2.17", "Yazılan değer: bağıl, kutupsal, boş Enter son değer", async () => {
      await type("L"); await type(`${E + 300},${N + 300}`); await type("@40,0"); await type("@30<90"); await type("");
      const made = (await ids()).filter((i) => !start.includes(i));
      const p = []; for (const i of made) p.push(...(await o.edit({ cmd: "info", ids: [i] })).single.vertices);
      near([Math.max(...p.map((v) => v[0])) - E, Math.max(...p.map((v) => v[1])) - N], [340, 330], 1e-9, "uç");
      return { value: p.map((v) => `${v[0] - E},${v[1] - N}`).join(" ") };
    });
  });
}
/** Özellikler paletindeki satırlar: ad → değer. */
const facts = (o) => o.page.evaluate(() => Object.fromEntries([...document.querySelectorAll(".properties dl.kv dt")].map((r) => [r.textContent.trim(), r.nextElementSibling.querySelector("input:not([type=checkbox]),select")?.value ?? r.nextElementSibling.textContent.trim()])));
const noPanel = async (o, what) => need(!(await o.page.locator("aside.terrain:visible, aside.dig:visible, aside.points:visible, aside.utility:visible").count()), `${what}: sağda panel açıldı`);

/** Bütün modül akışları arka arkaya: 401 noktalı çizimde yüzey, yol, kazı, boru, kesit, kübaj, kavşak. */
async function modules() {
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, test, type, prompt, log, click, edit } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    const said = async () => (await log()).slice(-4).join(" | ");
    const wait = (ms = 700) => page.waitForTimeout(ms);
    page.on("pageerror", (e) => console.log("!!", e.stack?.slice(0, 600)));
    const settings = () => page.evaluate(() => window.ayarlar?.at(-1));
    const utilityNow = async () => {
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\boru.pegax"));
      await page.keyboard.press("Control+s"); await wait(900);
      const p = (await o.env.readProject("C:\\x\\boru.pegax")).modules.utility;
      return page.evaluate((settings) => window.gorev({ module: "utility", job: { do: "solve", net: "sewer", settings, draw: null } }), p);
    };
    // sonraki sınama öncekinin üstüne kurulur
    o.clean = o.calm;
    await test("T4.01", "UCGEN › Katman, Tümü: katman kuralı", async () => {
      await type("UCGEN"); await type("K"); await click(371.35, 108.83); await type("T"); await type("");
      await wait(1500);
      need((await said()).includes("401"), await said());
      return { value: await said() };
    });
    await test("T4.02", "Yol çiz: üç some, Enter", async () => {
      await type("YOLCIZ");
      const first = await prompt();
      for (const p of [[40, 60], [200, 40], [350, 100]]) await click(...p);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol1.png` });
      await type(""); await wait(1500);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol2.png` });
      const r = (await settings()).road;
      same(r.pis.length, 3, "some"); await noPanel(o, "YOLCIZ");
      return { value: first + " > " + await said() + JSON.stringify(await facts(o)) };
    });
    await test("T4.03", "Some: yarıçap ve klotoid yazılır", async () => {
      await type("KURP"); await click(200, 40); 
      const a = await prompt();
      await type("150"); const b = await prompt(); await type("20"); await type(""); await wait(1200);
      const p = (await settings()).road.pis[1];
      same([p.r, p.ls], [150, 20], "yarıçap, klotoid");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol3.png` });
      return { value: [a, b, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("T4.04", "Some tutamaktan taşınır", async () => {
      await click(80, 54.9); await wait(300); await click(199, 36.6); await wait(300); await click(199, 36.6);
      const a = await prompt();
      await click(200, 30, []); await type(""); await wait(1200);
      const p = (await settings()).road.pis[1];
      need(Math.abs(p.y - VALLEY[1] - 30) < 3, JSON.stringify([a, p, await said()]));
      same([p.r, p.ls], [150, 20], "yarıçap ve klotoid kalır");
      return { value: a + JSON.stringify(p) };
    });
    await test("T4.04b", "Kurbun ortası çekilince yarıçap değişir", async () => {
      const curve = async () => (await page.evaluate((settings) => window.arazi({ cmd: "update", settings }), await settings())).road.curves[0];
      const [c, p] = [await curve(), (await settings()).road.pis];
      const at = (q) => [q.x - VALLEY[0], q.y - VALLEY[1]];
      const [a, m, b] = p.map(at);
      const to = (q) => { const d = Math.hypot(q[0] - m[0], q[1] - m[1]); return [(q[0] - m[0]) / d, (q[1] - m[1]) / d]; };
      const [u, v] = [to(a), to(b)];
      const w = Math.hypot(u[0] + v[0], u[1] + v[1]);
      const mid = (e) => [m[0] + ((u[0] + v[0]) / w) * e, m[1] + ((u[1] + v[1]) / w) * e];
      await o.calm(); await click(...a.map((x, k) => x + u[k] * -55)); await wait(400);
      await click(...mid(c.external)); await wait(200); const ask = await prompt();
      await type(mid(c.external + 3).map((v, k) => v + VALLEY[k]).join(",")); await type(""); await wait(1200);
      const now = await curve();
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/tutamak.png` });
      need(Math.abs(now.external - c.external - 3) < 0.6, `bisektris ${c.external} → ${now.external}; ${ask}; ${await said()}`);
      return { value: `R ${c.r} → ${now.r}` };
    });
    await test("T4.04c", "Boy kesit penceresi: some ve düşey kurp boyu tutamaktan", async () => {
      await type("DUSEYKURP"); await click(275, 64.8); await wait(300);
      const asked = [await prompt()];
      await type("106"); asked.push(await prompt()); await type("40"); asked.push(await prompt()); await type(""); await wait(900);
      await type("KIRMIZI"); await wait(900);
      const svg = page.locator(".roadmain .section svg").first();
      const text = [`${await svg.locator("circle.point").count()} some, ${await svg.locator("rect.end").count()} kurp ucu`];
      const pull = async (sel, dx, dy) => {
        const b = await svg.locator(sel).boundingBox();
        await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2); await page.mouse.down();
        await page.mouse.move(b.x + b.width / 2 + dx, b.y + b.height / 2 + dy, { steps: 5 }); await wait(300);
        const told = await svg.locator(".told").textContent().catch(() => "yok");
        if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/boykesit.png` });
        await page.mouse.up(); await wait(900);
        return told;
      };
      const one = async () => (await settings()).road.pvis[1];
      const a = await one();
      text.push(await pull("rect.end >> nth=1", 40, 0));
      const b = await one();
      need(b.l > a.l + 5 && b.s === a.s, `kurp boyu ${JSON.stringify([asked, a, b, text])}`);
      text.push(await pull("circle.point >> nth=1", 0, -30));
      const c = await one();
      need(c.z > b.z && c.l === b.l, `kot ${JSON.stringify([b, c, text])}`);
      need(text[2].includes("K ") && text[2].includes("%") && text[2].includes("Kot"), text[2]);
      await page.locator('.floatwin:visible .panelhead button').first().click(); await wait(300);
      return { value: text.join(" | ") };
    });
    await test("T4.05", "Boy kesit çizimde yerine konur", async () => {
      await type("BOYKESIT"); const a = await prompt(); const n = (await o.ids()).length;
      await click(60, 160); await wait(900);
      const m = (await o.ids()).length;
      need(m > n, `${a} ${n} ${m} ${await said()}`);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kesit.png` });
      return { value: `${a} ${m - n} nesne; ${await said()}` };
    });
    await test("T4.06", "KAZI: kapalı çizgi, taban kotu, şev", async () => {
      await type("REC"); const q = await prompt(); await click(250, 100); await click(280, 120); await wait(300);
      await type("KAZI"); const a = await prompt(); await click(250, 110); await type(""); await wait(300); const b = await prompt(); await type("100"); await wait(300); const c = await prompt(); await type("1,5"); await wait(1500);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kazi.png` });
      await noPanel(o, "KAZI");
      const f = await facts(o);
      same([f["Taban alanı"], f["Şev oranı (yatay : 1)"], f["Taban kotu"]], ["600.00 m²", "1.5", "100"], "kazı alanı");
      return { value: [q, a, b, c, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("T4.07", "BORU: tür, üç baca, Enter", async () => {
      await type("BORU"); const a = await prompt(); await type(""); const b = await prompt();
      for (const p of [[60, 140], [100, 130], [150, 125]]) await click(...p);
      await type(""); await wait(1500);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/boru.png` });
      await noPanel(o, "BORU");
      const u = await utilityNow();
      same([u.pipes.length, u.nodes.length], [2, 3], "boru, baca");
      return { value: [a, b, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("T4.08", "Baca taşı", async () => {
      await type("BACATASI"); const a = await prompt(); await click(100, 130); await click(100, 145); await type(""); await wait(1200);
      const u = await utilityNow();
      near(sorted(u.pipes.map((p) => p.length)), sorted([0, 2].map((k) => Math.hypot(...[0, 1].map((j) => u.nodes[k].at[j] - u.nodes[1].at[j])))), 0.01, "bağlı borular");
      need(Math.hypot(u.nodes[1].at[0] - VALLEY[0] - 100, u.nodes[1].at[1] - VALLEY[1] - 145) < 3, JSON.stringify(u.nodes[1].at));
      return { value: [a, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("T4.09", "Kesit al", async () => {
      await type("KESITAL"); const a = await prompt(); await click(20, 20); await click(120, 20); const b = await prompt(); const n = (await o.ids()).length; await click(20, -30); await wait(900);
      need((await o.ids()).length > n, "kesit çizime konmadı");
      return { value: [a, b, await said()].join(" > ") };
    });
    await test("T4.10", "Kübaj: yüzey, kot, ortak alan", async () => {
      await type("KUBAJ"); const a = await prompt(); await type("100"); const b = await prompt(); await type(""); await wait(1800);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kubaj.png` });
      need(await page.locator("aside.result").isVisible(), "sonuç penceresi"); await page.locator("aside.result .panelhead button").click();
      return { value: [a, b, await said()].join(" > ") };
    });
    await test("T4.11", "Kavşak: iki yol, yarıçap", async () => {
      await type("L"); await click(20, 150); await click(20, 90); await type("");
      await type("L"); await click(0, 120); await click(45, 120); await type("");
      await type("KAVSAK"); const a = await prompt(); await click(20, 140); const b = await prompt(); await click(35, 120); const c = await prompt(); await type("6"); await wait(1200);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kavsak.png` });
      return { value: [a, b, c, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
  });
}
/** Modül komutlarının kaydı: kaynaktan, Vite ile yüklenir. */
async function registry() {
  const { createServer } = await import("vite");
  const any = new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => "" : any), apply: () => any, construct: () => any, set: () => true });
  Object.assign(globalThis, { document: any, window: globalThis, localStorage: { getItem: () => null, setItem() {} }, addEventListener() {}, matchMedia: () => any });
  const s = await createServer({ root: new URL("..", import.meta.url).pathname, server: { middlewareMode: true, hmr: false }, logLevel: "silent", appType: "custom", optimizeDeps: { noDiscovery: true } });
  try {
    const load = (p) => s.ssrLoadModule(`/src/${p}`);
    const [{ FLOWS }, { TABS, MODULE_TABS, tabCommands }, { bindings }, i18n] = await Promise.all([load("ui/flows/index.ts"), load("ui/ribbonTabs.ts"), load("ui/keymap.ts"), load("i18n.ts")]);
    const flows = Object.keys(FLOWS);
    const tab = Object.fromEntries(TABS.flatMap((k) => tabCommands(k).map((id) => [id, k.id])).reverse());
    const module = Object.fromEntries(TABS.filter((k) => MODULE_TABS.has(k.id)).flatMap((k) => tabCommands(k).map((id) => [id, k.id])));
    return { flows, tab, module, title: Object.fromEntries(TABS.map((k) => [k.id, i18n.t(k.title)])), short: Object.fromEntries(Object.keys(tab).map((id) => [id, bindings(id).short])) };
  } finally {
    await s.close();
  }
}
/** Yazılınca çakışma: aynı kısa ad iki komutta olamaz; her modül komutunun kısa adı ve şeritte yeri vardır. */
async function names() {
  const r = await registry();
  const seen = new Map();
  const twice = Object.entries(r.short).flatMap(([id, s]) => (s && seen.has(s) ? [`${s}: ${seen.get(s)}, ${id}`] : (seen.set(s, id), [])));
  const bad = [...twice, ...r.flows.filter((id) => !r.short[id]).map((id) => `kısa adı yok: ${id}`), ...r.flows.filter((id) => !r.tab[id]).map((id) => `şeritte yeri yok: ${id}`)];
  console.log(bad.length ? `✗ T3.20 kısa adlar\n${bad.join("\n")}` : `✓ T3.20 kısa adlar: ${r.flows.length} modül komutu, ${seen.size} ad`);
  all.push({ id: "T3.20", title: "Kısa adlar çakışmaz, her komutun yeri var", ok: !bad.length, value: `${r.flows.length} komut`, note: "" });
}

/** Her modül komutu `way` yolundan başlar; sağda panel açılmaz; Esc çizimi ve projeyi eski haline döndürür. */
const everyCommand = (way) => async () => {
  const r = await registry();
  const [part, of] = (process.env.PARCA ?? "0/1").split("/").map(Number);
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, type, prompt, log, click, edit, right } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    page.on("pageerror", (e) => console.log("!!", e.stack?.slice(0, 400)));
    await built(o);
    const save = async () => {
      const path = "C:\\x\\komut.pegax";
      await page.evaluate((p) => (window.kayitYolu = p), path);
      await page.keyboard.press("Control+s");
      await page.waitForTimeout(900);
      const p = await o.env.readProject(path);
      return { terrain: p.terrain, dig: p.modules.dig, utility: p.modules.utility, junction: p.modules.junction };
    };
    const before = await save();
    const start = (await edit({ cmd: "state" })).revision;
    const steps = () => page.locator("[data-steps]").getAttribute("data-steps");
    const at = await steps();
    const drops = {};
    const list = (process.env.KOMUT?.split(",") ?? r.flows).filter((id) => way !== "sag" || r.module[id]).filter((_, i) => i % of === part);
    const wrong = [];
    const seen = [];
    for (const id of list) {
      await o.calm();
      const lines = (await log()).length;
      if (way === "yazi") await type(r.short[id]);
      else if (way === "serit") {
        await page.locator(`.ribbon [data-tab="${r.tab[id]}"]`).click();
        const own = page.locator(`.ribbon .items [data-command="${id}"], .ribbon button.rest[data-command="${id}"]`).first();
        if (await own.count()) await own.click();
        else {
          const doors = page.locator(".ribbon .groups [aria-haspopup=menu]");
          if (!drops[r.tab[id]]) {
            drops[r.tab[id]] = {};
            for (let k = 0; k < (await doors.count()); k++) {
              await doors.nth(k).click();
              for (const x of await page.locator(".menu [data-command]").evaluateAll((l) => l.map((e) => e.dataset.command))) drops[r.tab[id]][x] ??= k;
              await page.keyboard.press("Escape");
            }
          }
          const k = drops[r.tab[id]][id];
          if (k === undefined) { wrong.push(`${id}: şeritte yok`); continue; }
          await doors.nth(k).click();
          await page.locator(`.menu [data-command="${id}"]`).first().click();
        }
      } else {
        const m = await right(200, -48);
        await m.getByRole("menuitem", { name: r.title[r.module[id]], exact: true }).click();
        await m.locator(`[data-command="${id}"]`).first().click();
      }
      await page.waitForTimeout(120);
      for (let k = 0; k < 20 && !(await prompt()) && (await log()).length === lines; k++) await page.waitForTimeout(50);
      const asked = await prompt();
      const tail = (await log()).slice(-2).join(" | ");
      if (await page.locator("aside.terrain:visible, .floatwin:visible").count()) wrong.push(`${id}: pencere açıldı (${tail})`);
      if (!asked && tail.includes("Anlaşılmadı")) wrong.push(`${id}: tanınmadı`);
      if (!asked && tail.includes("Beklenmeyen")) wrong.push(`${id}: ${tail}`);
      seen.push([id, asked || tail]);
      // ilk tıklamadan sonra da bırakılabilir
      if (asked) await click(265, 100);
      const still = await prompt();
      await o.calm();
      await page.waitForTimeout(80);
      const now = (await edit({ cmd: "state" })).revision;
      const mark = await steps();
      // bir değer ya da bir tıkla biten komut (`asked` kalmadı) ve hemen biten komut tek adımdır: Ctrl+Z geri alır
      if (still && (now !== start || mark !== at)) wrong.push(`${id}: Esc çizimi döndürmedi`);
      // yavaş makinede hesap, dolayısıyla adım geç gelir: durum oturana dek beklenir, Ctrl+Z yalnız bir kez basılır
      const home = async () => (await steps()) === at && (await edit({ cmd: "state" })).revision === start;
      if (!still) await page.waitForTimeout(300);
      let [undone, calmFor] = [false, 0];
      for (let k = 0; k < 100 && calmFor < 3; k++) {
        if (await home()) calmFor++;
        else if (((calmFor = 0), !undone)) (undone = true), await page.keyboard.press("Control+z");
        await page.waitForTimeout(100);
      }
      if (calmFor < 3) { wrong.push(`${id}: Ctrl+Z eski haline döndürmedi`); break; }
    }
    await o.calm();
    const after = await save();
    for (const k of Object.keys(before)) if (JSON.stringify(before[k]) !== JSON.stringify(after[k])) wrong.push(`${k} değişti: ${difference(before[k], after[k])}`);
    if (process.env.DOKUM) for (const [id, s] of seen) console.log("  ", id, "›", s);
    console.log(wrong.length ? `✗ ${way}: ${list.length} komut\n   ${wrong.join("\n   ")}` : `✓ ${way}: ${list.length} komut başladı, Esc eski hale döndürdü`);
    all.push({ id: `T3.2 ${way}`, title: `Modül komutları: ${way}`, ok: !wrong.length, value: `${list.length} komut`, note: wrong.join("; ") });
  });
};
const difference = (a, b, at = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return "";
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return `${at}: ${JSON.stringify(a)?.slice(0, 80)} → ${JSON.stringify(b)?.slice(0, 80)}`;
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].map((k) => difference(a[k], b[k], `${at}.${k}`)).filter(Boolean).slice(0, 4).join(", ");
};
/** Üzerinde komutların deneneceği proje: yüzey, yol, kazı, şebeke, kavşak. */
async function built(o) {
  const { type, click, page } = o;
  const wait = (ms = 500) => page.waitForTimeout(ms);
  await type("UCGEN"); await type("K"); await click(371.35, 108.83); await type("T"); await type(""); await wait(1000);
  await type("YOLCIZ"); for (const p of [[40, 60], [200, 40], [350, 100]]) await click(...p); await type(""); await wait(900);
  await type("REC"); await click(250, 100); await click(280, 120); await wait(200);
  await type("KAZI"); await click(250, 110); await type(""); await type("100"); await type("1"); await wait(900);
  await type("BORU"); await type(""); for (const p of [[60, 140], [100, 130], [150, 125]]) await click(...p); await type(""); await wait(900);
  await o.calm();
}
const PARTS = { cizim: drawing, yuzey: surface, modul: modules, adlar: names, yazi: everyCommand("yazi"), serit: everyCommand("serit"), sag: everyCommand("sag") };
for (const [k, f] of Object.entries(PARTS)) if (!process.env.BOLUM || process.env.BOLUM.split(",").includes(k)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
