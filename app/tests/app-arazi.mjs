/** `app.test.mjs`'in arazi ve yol bölümü: zemin kutusu, yüzey düzeltme, kesit, yolun bütün işleri, proje dosyası, LandXML güzergâhı. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { jobs, props } from "./kutu.mjs";
import { shown } from "./ortam.mjs";

export async function terrain({ env, file, root, choose, ink, cursor, shot }) {
  const { page, ask, bin, copies, until, projectFile, readProject } = env;
  const changes = { overlayChanged: 0, sectionsChanged: 0, roadChanged: 0 };
  const choices = await ask({ cmd: "choices" });
  const { box, open, ok, cancel, close, fill } = jobs(page);
  const { side, field, set, row } = props(page);
  const line = page.getByLabel("Komut satırı", { exact: true });
  const rowIn = (name) => box.locator(`dt:text-is("${name}") + dd`).first().innerText();
  /** Gönderilmiş son hesap bitti ve ardından yenisi gelmedi. */
  const ready = async () => {
    for (let calm = 0, last = -1; calm < 4; ) {
      const [busy, n] = await page.evaluate(() => [window.hesapta ?? 0, window.ayarlar?.length ?? 0]);
      calm = !busy && n === last ? calm + 1 : 0;
      last = n;
      await page.waitForTimeout(80);
    }
  };
  const prompt = () => page.evaluate(() => document.querySelector(".command .ask")?.innerText ?? "");
  const type = async (s) => { if (s) await line.fill(s); else await line.focus(); await line.press("Enter"); await page.waitForTimeout(60); };
  const log = () => page.locator(".command .log > *").allInnerTexts();
  const until2 = async (f, what) => { for (let k = 0; k < 150; k++) { const v = await f(); if (v) return v; await page.waitForTimeout(60); } throw new Error(`${what}; istem “${await prompt()}”; son: ${(await log()).slice(-3).join(" | ")}`); };
  const asked = (t) => until2(async () => (await prompt()).includes(t), `“${t}” sorulmadı`);
  const say = async (t, v) => (await asked(t), type(v));
  const said = (re) => until2(async () => (await log()).some((l) => re.test(l)), `yazılmadı: ${re}`);
  const calm = async () => { await line.evaluate((e) => e.blur()); for (let k = 0; k < 3; k++) await page.keyboard.press("Escape"); await page.waitForTimeout(60); };
  const settings = () => page.evaluate(() => window.ayarlar.at(-1));
  const layers = (on) => page.getByRole("button", { name: on ? "Tümünü aç" : "Tümünü kapat" }).click();
  const quiet = () => page.getByRole("button", { name: "Kapat", exact: true }).click();

  if (!choices.length) {
    await open("Arazi");
    await box.getByText(/^Bu çizimde yüzey kaynağı yok/).waitFor();
    await cancel();
    return 0;
  }
  await layers(false);
  await open("Arazi");
  const ground = box.getByLabel(/^Zemin/).first();
  if (!(await ground.inputValue())) await ground.selectOption({ index: 1 });
  await ready();
  const report = await ask({ cmd: "update", settings: { ground: choices[0].source, breaklines: true } });
  const inside = async (f) => { await open("Arazi"); await f(); await ready(); await ok(); await calm(); };
  await ok();
  await type("İstatistik");
  await box.locator(".result").waitFor();
  assert.equal(await rowIn("Plan alanı"), `${shown(report.surface.area, 2)} m²`);
  assert.ok(Number(await rowIn("İnce üçgen").then((v) => v.replace(/\s/g, ""))) >= 0);
  await close();
  await calm();
  await page.keyboard.press("Home");
  const contours = await ink();
  assert.ok(contours > 500, `eşyükselti görünmüyor: ${contours}`);
  // üçgenler görünümü oynatmadan eklenir; sorunlu yerler üstlerine işaretlenir
  const view = await cursor();
  await type("Yüzey görünümü");
  await set("Üçgenler", { label: "Açık" });
  await ready();
  const edges = await ink();
  assert.ok(edges > contours, `üçgenler görünmüyor: ${edges} ≤ ${contours}`);
  await inside(() => box.getByLabel("Sorunlu yerleri göster").check());
  assert.deepEqual(await cursor(), view);
  // hızlı yazınca ara değerler atlanır, son değer hesaplanır
  const level = box.getByLabel("Kot (m)", { exact: true });
  await open("Arazi");
  await box.locator("label", { hasText: /^Kazı.dolgu karşılaştırması/ }).locator("select").selectOption("level");
  await page.evaluate(() => ((window.gecikme = 150), (window.ayarlar = [])));
  const low = String(Math.floor(report.surface.zMin));
  await level.pressSequentially(low, { delay: 20 });
  await ready();
  const sent0 = (await page.evaluate(() => window.ayarlar)).map((s) => s.reference.z);
  assert.ok(sent0.at(-1) === Number(low) && sent0.length < 4, `kot istekleri: ${sent0}`);
  await level.fill("1a");
  assert.equal(await level.getAttribute("aria-invalid"), "true");
  await level.fill(low);
  await ready();
  // sabit kota göre hacim: bütün yüzey en düşük kotun üstünde → dolgu yok
  assert.equal(await rowIn("Dolgu"), "0.0 m³");
  const cut = await rowIn("Kazı");
  assert.notEqual(cut, "0.0 m³");
  await shot("arazi");
  await ok();
  await calm();
  const volume = async () => { await open("Arazi"); await ready(); const v = await rowIn("Kazı"); await cancel(); await calm(); return v; };

  // imleçte kot: yüzeyin üstünde bir yer aranır
  const stage = await page.locator(".stage").boundingBox();
  const heights = [];
  const spot = (i) => [stage.x + (stage.width * (i % 10)) / 10, stage.y + (stage.height * i) / 60];
  for (let i = 1; i < 60; i++) {
    await page.mouse.move(...spot(i));
    await page.waitForTimeout(25);
    heights.push((await page.locator("footer output").allInnerTexts())[2]);
  }
  const seen = heights.filter((h) => /\d/.test(h)).map((h) => Number(h.replace(/[^\d.-]/g, "")));
  assert.ok(seen.length && seen.every((z) => z >= report.surface.zMin - 0.01 && z <= report.surface.zMax + 0.01), `imleç kotu: ${heights}`);
  // düzeltme: imlecin altındaki köşenin kotu; hacim yenilenir, Ctrl+Z geri alır
  await page.evaluate(() => (window.gecikme = 0));
  const [m0, m1] = [[stage.x + 100, stage.y + 100], [stage.x + stage.width - 40, stage.y + 400]];
  const world = [];
  for (const m of [m0, m1]) {
    await page.mouse.move(...m);
    await page.waitForTimeout(40);
    world.push(await cursor());
  }
  const k = (m1[0] - m0[0]) / (world[1][0] - world[0][0]);
  const screen = (x, y) => [m0[0] + (x - world[0][0]) * k, m0[1] - (y - world[0][1]) * k];
  const hits = heights.flatMap((h, i) => (/\d/.test(h) ? [i + 1] : []));
  const near = spot(hits[hits.length >> 1]);
  const place = [world[0][0] + (near[0] - m0[0]) / k, world[0][1] - (near[1] - m0[1]) / k];
  const v = await ask({ cmd: "pick", tool: "setZ", x: place[0], y: place[1], max: 1e6 });
  const edited = await settings();
  await type("Kot düzelt");
  await asked("Kotu değişecek noktayı göster");
  await page.mouse.move(...screen(v.x, v.y));
  await page.mouse.click(...screen(v.x, v.y));
  await asked(`<${v.z.toFixed(3)}>`);
  await type((v.z + 10).toFixed(3));
  await ready();
  await say("Kotu değişecek noktayı göster", "");
  await calm();
  assert.equal((await settings()).edits.length, 1);
  assert.notEqual(await volume(), cut);
  // yazılan kot mm'ye yuvarlıdır
  const moved = (await ask({ cmd: "at", x: v.x, y: v.y })).z - v.z;
  assert.ok(Math.abs(moved - 10) < 6e-4, `kot farkı ${moved}`);
  await page.keyboard.press("Control+z");
  await ready();
  assert.equal(await volume(), cut);
  // boşluğa tıklanınca uyarı; dış kenar çevrilemez, listede kalmaz
  await type("Üçgen sil");
  await asked("göster");
  await page.mouse.click(stage.x + 5, stage.y + 5);
  await said(/Burada seçilecek köşe, kenar ya da üçgen yok\./);
  await calm();
  const outside = [];
  for (let i = 0; i < 36; i++) outside.push(await ask({ cmd: "pick", tool: "flip", x: v.x + 1e4 * Math.cos(i / 5.73), y: v.y + 1e4 * Math.sin(i / 5.73), max: 1e6 }));
  // bu yakınlıkta imlecin yalnız ona düşeceği, çevrilemeyen uzun kenar; sonra çekirdek arayüzün ayarlarına döner
  const long = ({ shape: [a, b] }) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  const base = await settings();
  let outer;
  for (const o of outside.sort((a, b) => long(b) - long(a))) {
    if ((await ask({ cmd: "update", settings: { ...base, edits: [{ source: base.ground, tool: "flip", x: o.x, y: o.y, z: null }] } })).skippedEdits.length) {
      outer = o;
      break;
    }
  }
  assert.ok(outer, "çevrilemeyen kenar yok");
  await ask({ cmd: "update", settings: base });
  await type("Kenar çevir");
  await asked("Çevrilecek kenarı göster");
  await page.mouse.click(...screen(outer.x, outer.y));
  await said(/^Bu düzeltme yapılamıyor/);
  await ready();
  assert.equal((await settings()).edits.length, edited.edits.length);
  await calm();

  // kesit: iki nokta; boy ve en kesit pencerede, boy kesite tıklanınca en kesit yeri değişir
  const length = Math.hypot(60, 10) / k;
  const profile = box.getByRole("region", { name: "Boy kesit" });
  await type("Kesit al");
  await asked("Kesitin ilk");
  await page.mouse.click(near[0] - 30, near[1] - 5);
  await asked("Sonraki nokta");
  await page.mouse.click(near[0] + 30, near[1] + 5);
  await asked("Kesitin yerini");
  await type("");
  await profile.locator("path").first().waitFor({ state: "attached" });
  await box.getByRole("region", { name: /^En kesit, / }).waitFor();
  const across = async () => (await settings()).section.station;
  assert.ok(Math.abs((await across()) - length / 2) < 0.02 * length, `en kesit ortada değil: ${await across()} / ${length}`);
  const chart = await profile.locator("svg").boundingBox();
  // hattın ucu dar arazinin dışına taşabilir: zeminin olduğu yere
  await page.mouse.click(chart.x + chart.width * 0.65, chart.y + 60);
  await ready();
  assert.ok((await across()) > length * 0.55 && (await across()) < length * 0.8, `grafikten yer: ${await across()} / ${length}`);
  await profile.getByText(/^Zemin \d/).waitFor();
  assert.ok((await profile.locator("path").nth(1).getAttribute("d")).length > 50, "zemin çizgisi boş");
  await shot("kesit");
  await close();
  await page.mouse.move(...m0);
  await page.waitForTimeout(40);
  const still = await cursor();
  assert.ok(Math.hypot(still[0] - world[0][0], still[1] - world[0][1]) < 0.002, `kesit çizimi kaydırdı: ${world[0]} → ${still}`);
  await type("Kesit al");
  await say("Kesitin ilk", "Sil");
  await ready();
  assert.equal((await settings()).section.path.length, 0);
  // yüzeyi kaydet
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\zemin.dwg"));
  await type("Yüzeyi kaydet");
  await page.getByRole("status").getByText("3 000 nesne yazıldı.").waitFor();
  assert.match(await page.evaluate(() => window.onerilen), /\.pegaxyuzey$/);
  assert.equal(await page.evaluate(() => window.kaydedilen), "C:\\x\\zemin.dwg");
  await quiet();
  assert.equal(await page.evaluate(() => window.yolKaydi), false);

  // ---- yol
  await type("Yol çiz");
  for (const [x, y] of [[-40, -8], [0, 8], [40, -4]]) (await page.waitForTimeout(60), await page.mouse.click(near[0] + x, near[1] + y));
  await type("");
  await ready();
  const sent = async () => (await settings()).road;
  const roadOf = async () => (await ask({ cmd: "update", settings: await settings() })).road;
  assert.equal((await sent()).pis.length, 3);
  /** Somenin ekrandaki yeri; yol seçiliyken tıklanınca değerleri gelir. */
  const pip = async (i) => { const p = (await sent()).pis[i]; return screen(p.x, p.y); };
  const pi = async (i) => {
    if (await side.getByText(/^Some/).first().isVisible()) return;
    await page.mouse.click(...(await pip(i)));
    await side.locator("strong", { hasText: `Some (${i})` }).or(side.getByText(`(${i})`)).first().waitFor();
  };
  // sığan bir yarıçap
  await pi(1);
  await set("Yarıçap", String(Math.max(1, Math.round(20 / k))));
  await set("Klotoid boyu", "0");
  await ready();
  let road = await roadOf();
  assert.deepEqual(road.problems, []);
  /** Kübaj tablosu yolu seçili bırakır. */
  const again = async () => { await calm(); await type("Yol kübajı"); await box.locator(".result").waitFor(); await close(); await row("Uzunluk").waitFor(); await line.evaluate((e) => e.blur()); };
  /** Yolun özeti Özellikler'dedir. */
  const back = () => side.locator("button.link").first().click();
  await back();
  const measured = (v, digits, unit) => `${shown(v, digits)} ${unit}`;
  const summary = async (r) => {
    assert.equal(await row("Uzunluk").innerText(), measured(r.length, 2, "m"));
    assert.equal(await row("Kazı").innerText(), measured(r.cut, 1, "m³"));
    assert.equal(await row("Dolgu").innerText(), measured(r.fill, 1, "m³"));
  };
  await summary(road);
  // denetim: bulgular gezilir, tablosu bütün satırları verir
  await type("KGM denetimi");
  await say("Tablo", "Tablo");
  await box.locator(".result").waitFor();
  assert.equal(await box.locator("tbody tr").count(), road.issues.length);
  assert.ok(road.issues.some((q) => q.rule === "radiusSmall"), "küçük yarıçap bulunmadı");
  const last = box.locator("tbody tr").last();
  await last.scrollIntoViewIfNeeded();
  assert.ok((await last.boundingBox()).height > 20, "bulgular görünmüyor");
  await shot("denetim");
  assert.equal(await page.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
  await close();
  await calm();

  // kırmızı çizgi: nokta ekleme, ortadakini yukarı sürükleme → dolgu artar
  await page.setViewportSize({ width: 1800, height: 800 });
  await open("Kırmızı çizgi");
  await ready();
  const roadLine = box.getByRole("region", { name: "Boy kesit" });
  const roadCross = page.getByRole("region", { name: /^En kesit, 0\+/ });
  await box.getByRole("button", { name: "Nokta ekle" }).click();
  await ready();
  assert.equal((await sent()).pvis.length, 3);
  const dot = await roadLine.locator("circle").nth(1).boundingBox();
  const [dx, dy] = [dot.x + dot.width / 2, dot.y + dot.height / 2];
  const before = (await sent()).pvis[1];
  await page.mouse.move(dx, dy);
  await page.mouse.down();
  await page.mouse.move(dx + 20, dy - 30, { steps: 4 });
  await page.mouse.up();
  await ready();
  const after = (await sent()).pvis[1];
  assert.ok(after.z > before.z && after.s > before.s, `sürükleme: ${JSON.stringify([before, after])}`);
  const raised = await roadOf();
  assert.ok(raised.fill > road.fill, `dolgu artmadı: ${road.fill} → ${raised.fill}`);
  // sürüklemenin bırakılışı en kesit yerini değiştirmez; tıklama değiştirir
  const where = async () => (await sent()).station;
  const graph = await roadLine.locator("svg").boundingBox();
  await page.mouse.click(graph.x + graph.width * 0.25, graph.y + graph.height - 30);
  await ready();
  const picked = await where();
  assert.ok(picked > road.length * 0.1 && picked < road.length * 0.35, `kesit yeri ${picked} / ${road.length}`);
  await ok();
  road = raised;
  await again();
  await summary(road);
  await shot("yol");

  // bitkisel toprak sıyırma ve palye
  {
    const old = await roadOf();
    assert.equal(old.strip, 0);
    await open("Tip kesit");
    await roadCross.locator("path").nth(1).waitFor({ state: "attached" });
    assert.ok((await roadCross.locator("path").nth(1).getAttribute("d")).length > 20, "en kesit zemini boş");
    await box.getByLabel("Bitkisel toprak (m)").fill("0,3");
    await ready();
    await roadCross.getByText("Sıyrılmış", { exact: true }).waitFor();
    await ok();
    const stripped = await roadOf();
    assert.ok(stripped.strip > 0 && Math.abs(stripped.fill - stripped.cut - stripped.strip - (old.fill - old.cut)) < 1e-6 * (1 + old.fill), "sıyırma dengesi");
    await type("Yol kübajı");
    await box.locator(".result").waitFor();
    assert.equal(await rowIn("Sıyırma"), measured(stripped.strip, 1, "m³"));
    await close();
    const sentBefore = await sent();
    await open("Hendek ve palye");
    await page.waitForTimeout(300);
    const corners = () => roadCross.locator("path").evaluateAll((l) => l.reduce((n, e) => n + (e.getAttribute("d").match(/[ML]/g)?.length ?? 0), 0));
    const plain = await corners();
    await box.getByLabel("Dolguda her … m").fill("0,2");
    assert.equal(await box.getByLabel("Dolguda her … m").getAttribute("aria-invalid"), "true");
    await box.getByLabel("Palye eğimi (%)").fill("-4");
    for (const n of ["Dolguda her … m", "Kazıda her … m"]) await box.getByLabel(n).fill("0,5");
    for (const n of ["Dolgu palyesi (m)", "Kazı palyesi (m)"]) await box.getByLabel(n).fill("1");
    await ready();
    const now = await sent();
    assert.deepEqual([now.topsoil, now.fillBenchHeight, now.cutBenchHeight, now.fillBenchWidth, now.cutBenchWidth, now.benchSlope], [0.3, 0.5, 0.5, 1, 1, -4]);
    assert.ok(sentBefore.fillBenchHeight === null);
    const benched = await roadOf();
    assert.ok(benched.fill + benched.cut > stripped.fill + stripped.cut, "palye hacmi değiştirmedi");
    // kesit, hesaptan sonra ayrı istenir
    for (let i = 0; i < 100 && (await corners()) <= plain; i++) await page.waitForTimeout(50);
    assert.ok((await corners()) > plain, "palye kesitte yok");
    // palye kenarları planda: gelen her çizgi bir kez çizilir
    const bench = () =>
      page.evaluate(async () => {
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const v = new Float64Array(Uint8Array.from(atob(await window.araziTampon("road")), (c) => c.charCodeAt(0)).buffer);
        let at = 0;
        for (let k = 0; k < 11; k++) at += 1 + v[at];
        const xy = v.subarray(at + 1, at + 1 + v[at]);
        const c = [...document.querySelectorAll(".canvas canvas.texts")].at(-1).getContext("2d");
        return { sent: xy.filter((x) => Number.isNaN(x)).length / 2, drawn: c.cizilen.filter((s) => s === "#4fb8c9").length };
      });
    const lines = await bench();
    assert.ok(lines.sent > 0 && lines.drawn === lines.sent, `palye çizgisi ${JSON.stringify(lines)}`);
    await shot("palye");
    // Vazgeç bütün kutuyu geri alır
    await cancel();
    await ready();
    assert.deepEqual(await sent(), sentBefore);
    assert.deepEqual(await bench(), { sent: 0, drawn: 0 });
    await page.keyboard.press("Control+z");
    await ready();
    assert.deepEqual(await roadOf(), old);
  }
  // üstyapı tabakaları ve cep: metraj, tabakaların toplam kalınlığı, kama boyu
  {
    const [old, was] = [await roadOf(), await sent()];
    await open("Tip kesit");
    for (let i = 0; i < 2; i++) await box.getByRole("button", { name: "Tabaka ekle" }).click();
    await box.getByLabel("2. Bankete de serilir").check();
    await box.getByLabel("2. Yanlarda taşma (m)").fill("0,1");
    await ready();
    await shot("ustyapi");
    await ok();
    const layered = await roadOf();
    const [top, below] = layered.pavement.layers;
    const width = 2 * (old.used.lanes + old.used.shoulder);
    assert.ok(Math.abs(layered.used.pavement - (was.pavement ?? 0.11)) < 1e-9);
    assert.ok(below.area > top.area && below.area >= road.length * width * 0.99, "tabaka alanı");
    assert.ok(Math.abs(top.volume - top.area * 0.05) < 1e-6 && Math.abs(top.mass - top.volume * 2.4) < 1e-6);
    await type("Üstyapı metrajı");
    await box.locator(".result").waitFor();
    assert.equal(await box.locator("tbody tr").count(), 2);
    await close();
    await type("Ek şerit ve cep");
    for (const [ref, q] of [["Başlangıcını", 0.3], ["Bitişini", 0.6]]) (await say(ref, "Km"), await say("0+420", (road.length * q).toFixed(2)));
    await say("Sola", "0");
    await say("Sağa", "3");
    await say("Geçiş kamaları", "Yaz");
    await say("Giriş", "2");
    await say("Çıkış", "2");
    await ready();
    const wide = await roadOf();
    assert.deepEqual([(await sent()).laneChanges[0].width, (await sent()).laneChanges[0].taper], [[0, 3], [2, 2]]);
    assert.ok(wide.pavement.layers[0].area > top.area + 3 * 0.25 * road.length, "cep alanı");
    const v = old.used.speed;
    assert.ok(Math.abs(wide.tapers[0] - (v >= 70 ? (v * 3) / 1.6 : (v * v * 3) / 155)) < 1e-9);
    await calm();
    for (let k = 0; k < 2; k++) (await page.keyboard.press("Control+z"), await ready());
    assert.deepEqual(await sent(), was);
    assert.deepEqual(await roadOf(), old);
  }
  // başlangıç km'si: yol yerinde kalır, istasyonlar kayar
  {
    const [old, at, was] = [await roadOf(), await where(), (await sent()).pvis];
    const start = async (v) => { await set("Başlangıç km'si", v); await ready(); };
    await again();
    await start("12345,5");
    assert.equal((await sent()).start, 12345.5);
    (await sent()).pvis.forEach((p, i) => assert.ok(Math.abs(p.s - was[i].s - 12345.5) < 1e-6));
    assert.ok(Math.abs((await where()) - at - 12345.5) < 1e-6);
    const now = await roadOf();
    assert.ok(Math.abs(now.length - old.length) < 1e-9 && now.pvis[0].s === 12345.5, "yol değişti");
    // kesitler yuvarlak km'lere düşer: başlangıç aralığın katıysa kesitler ve kübaj aynıdır
    await start("12000");
    const round = await roadOf();
    assert.ok(12000 % round.used.interval === 0 && round.sections === old.sections);
    assert.ok(Math.abs(round.cut - old.cut) < 1e-6 && Math.abs(round.fill - old.fill) < 1e-6, `kazı ${old.cut} → ${round.cut}`);
    // istasyon eşitliği: önce ileri, sonra geri atlar; yol ve kırmızı çizgi yerinde kalır, yazılan istasyonlar değişir
    const L = round.length;
    const [p, q] = [0.3, 0.6].map((k) => Math.round((12000 + L * k) * 10) / 10);
    const less = Math.round(L * 2) / 10;
    const text = (v) => String(Math.round(v * 1e6) / 1e6);
    const lineStart = (await sent()).pvis;
    const ref = "Km'si verilecek yeri";
    await type("Km ayarla");
    await say(ref, "Km"); await say("0+420", text(p)); await say("yerinin km'si", text(p + 5000)); await ready();
    await say(ref, "Km"); await say("0+420", text(q + 5000)); await say("yerinin km'si", text(q + 5000 - less)); await ready();
    await asked(ref);
    assert.deepEqual((await sent()).equations.map((e) => [text(e.at), text(e.ahead), e.decreasing]), [[text(p), text(p + 5000), false], [text(q), text(q + 5000 - less), false]]);
    assert.deepEqual((await sent()).pvis, lineStart, "kırmızı çizgi kaydı");
    const jumped = await roadOf();
    assert.ok(jumped.length === L && jumped.sections >= round.sections);
    await type("");
    await calm();
    /** Yazılan istasyonlar: kırmızı çizgi kutusunun ilk sütunu. */
    const pvi = async () => { await open("Kırmızı çizgi"); await ready(); const v = await Promise.all([1, 2, 3].map((i) => box.getByLabel(`${i}. İstasyon`).inputValue())); await cancel(); return v; };
    const pvis = await pvi();
    assert.equal(pvis[0], "12000");
    assert.equal(pvis[2], text(lineStart[2].s + 5000 - less));
    await type("Yol kübajı");
    await box.locator(".result").waitFor();
    await box.getByRole("button", { name: "Kopyala", exact: true }).click();
    assert.equal((await page.evaluate(() => window.pano)).split("\n").filter((l) => l.split("\t")[0].includes(" = ")).length, 2);
    await shot("esitlik");
    await close();
    // ikinci eşitlikten sonra istasyonlar azalır: son nokta geri istasyondan küçüktür, yeri değişmez
    await type("Km ayarla");
    await say(ref, "Km"); await say("0+420", text(q + 5000)); await asked("yerinin km'si");
    await type("Bundan sonra azalır");
    await asked("azalır: Açık"); await type(text(q + 5000 - less)); await ready();
    await asked(ref); await type(""); await calm();
    assert.deepEqual((await sent()).equations.map((e) => e.decreasing), [false, true]);
    assert.deepEqual((await sent()).pvis, lineStart);
    assert.equal((await pvi())[2].split("/")[0], text(2 * q + 5000 - less - lineStart[2].s));
    // başlangıç kayınca eşitlik yerinde kalır, ileri istasyonu değişmez
    await again();
    await start("11000");
    assert.deepEqual((await sent()).equations.map((e) => [text(e.at), text(e.ahead)]), [[text(p - 1000), text(p + 5000)], [text(q - 1000), text(q + 5000 - less)]]);
    await type("Km ayarla");
    for (let k = 0; k < 2; k++) {
      await say(ref, "Sil");
      if (!k) await say("Hangisi", "");
      await ready();
    }
    await asked(ref); await type(""); await calm();
    assert.equal((await sent()).equations.length, 0);
    await again();
    await start("0");
    assert.ok((await sent()).pvis.every((v, i) => Math.abs(v.s - was[i].s) < 1e-6 && v.z === was[i].z));
    assert.ok(Math.abs((await where()) - at) < 1e-6);
  }
  await type("Yol kübajı");
  await box.locator(".result").waitFor();
  await box.getByRole("button", { name: "Kopyala", exact: true }).click();
  const all = (await page.evaluate(() => window.pano)).split("\n").map((l) => l.split("\t"));
  const table = all.slice(all.findIndex((l) => l[0] === "İstasyon"));
  assert.equal(table.length, road.sections + 1);
  assert.ok(table.every((l) => l.length === 12));
  const total = Number(table.at(-1)[7].replace(",", "."));
  assert.ok(Math.abs(total - road.cut) < 0.006, `birikimli kazı ${total} / ${road.cut}`);
  await close();
  await open("Kütle eğrisi");
  await box.getByRole("region", { name: "Kütle eğrisi" }).locator("path").first().waitFor({ state: "attached" });
  await shot("kutle");
  await close();
  await type("Görüş mesafesi");
  await say("Tablo", "Tablo");
  const sight = box.getByRole("region", { name: "Duruş görüş mesafesi" });
  await sight.getByText("Gereken").waitFor();
  assert.equal(await sight.locator("svg path").count(), 3);
  await shot("gorus");
  await close();
  await calm();

  // some noktası taşıma
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.waitForTimeout(300);
  await page.mouse.move(...m0);
  await page.waitForTimeout(40);
  const c0 = await cursor();
  const now = (x, y) => [m0[0] + (x - c0[0]) * k, m0[1] - (y - c0[1]) * k];
  const p0 = (await sent()).pis[1];
  const from = now(p0.x, p0.y);
  await type("Some taşı");
  await asked("Some");
  await page.mouse.click(...from);
  await asked("Yeni yeri");
  await page.mouse.click(from[0] + 4, from[1] + 6);
  await ready();
  await type("");
  await calm();
  const p1 = (await sent()).pis[1];
  assert.ok(Math.abs(p1.x - p0.x - 4 / k) < 1.5 / k && Math.abs(p1.y - p0.y + 6 / k) < 1.5 / k, `some taşınmadı: ${JSON.stringify([p0, p1])}`);
  // geçersiz sayı geri döner ve gönderilmez; sığmayan kurp açıklanır
  const open1 = async () => { await calm(); const p = (await sent()).pis[1]; await again(); await page.mouse.click(...now(p.x, p.y)); await field("Yarıçap").waitFor(); };
  await open1();
  const count = await page.evaluate(() => window.ayarlar.length);
  await set("Yarıçap", "abc");
  assert.equal(await page.evaluate(() => window.ayarlar.length), count);
  await page.keyboard.press("Escape");
  await open1();
  await set("Yarıçap", "100000");
  await ready();
  assert.ok((await roadOf()).problems.length, "sığmayan kurp bulunmadı");
  await type("KGM denetimi");
  await said(/S1 ile S2 arasına kurplar sığmıyor/);
  await calm();
  await page.keyboard.press("Control+z");
  await ready();
  assert.deepEqual((await roadOf()).problems, [], "geri alınan kurp");
  await open1();
  await set("Yarıçap", "1");
  await ready();
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\yol.dwg"));
  await type("Yolu kaydet");
  await page.getByRole("status").getByText("3 000 nesne yazıldı.").waitFor();
  assert.match(await page.evaluate(() => window.onerilen), /\.pegaxyol$/);
  assert.equal(await page.evaluate(() => window.yolKaydi), true);
  await quiet();

  // proje: kayıt, kaydedilmemiş değişiklik uyarısı, geri açılınca aynı ayarlar ve aynı sonuç
  const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
  await mark.waitFor();
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş.pegax"));
  await calm();
  await page.keyboard.press("Control+s");
  await page.getByRole("status").getByText(/^Çizim artık proje dosyasının içindedir/).waitFor();
  await quiet();
  assert.equal(await page.evaluate(() => window.onerilen), `C:\\Projeler\\${file.replace(/\.[^.]*$/, "")}.pegax`);
  assert.equal(await page.locator(".files .file").innerText(), "iş.pegax");
  assert.equal(await mark.count(), 0);
  await shot("proje");
  // farklı adla: eski dosya kalır, sonraki kayıt yenisine gider
  const first = readFileSync(projectFile("iş.pegax"), "utf8");
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş 2.pegax"));
  await choose("Projeyi farklı adla kaydet…");
  await page.getByRole("status").getByText(/^Çizim artık proje dosyasının içindedir/).waitFor();
  await quiet();
  assert.equal(await page.evaluate(() => window.onerilen), "C:\\x\\iş.pegax");
  assert.equal(await page.locator(".files .file").innerText(), "iş 2.pegax");
  assert.equal(readFileSync(projectFile("iş.pegax"), "utf8"), first);
  // yalnız işlem günlüğüne bu kayıt eklenir
  const [older, newer] = [await readProject("iş.pegax"), await readProject("iş 2.pegax")];
  older.drawing.path = newer.drawing.path; // çizim her dosyanın kendi içindedir
  const acts = [older, newer].map((v) => v.modules.journal.length);
  assert.equal(acts[1], acts[0] + 1);
  newer.modules.journal.pop();
  assert.deepEqual(newer, older);
  await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş.pegax"));
  await page.keyboard.press("Control+Alt+s");
  await page.getByRole("status").getByText(/^Çizim artık proje dosyasının içindedir/).waitFor();
  await quiet();
  const kept = await settings();
  const result = await ask({ cmd: "update", settings: kept });
  const layersOn = () => page.locator("aside li input:checked").count();
  const on = await layersOn();
  // otomatik kayıt: kopyada son çalışma var, proje dosyası olduğu gibi
  await open1();
  await set("Yarıçap", "2");
  await mark.waitFor();
  await ready();
  const project = readFileSync(projectFile("iş.pegax"), "utf8");
  await until((c) => c[0]?.terrain.settings.road.pis[1].r === 2, "kurtarma kopyası");
  // dosyaya yolun boş listeleri yazılmaz, tek yolun sırası (0) yazılır
  const LISTS = ["depots", "fixed", "limits", "links", "slopeRules", "strata", "types"];
  const lean = (road) => Object.fromEntries(Object.entries(road).filter(([k, v]) => !(LISTS.includes(k) && !v.length)));
  const bare = ({ roadId, road, roads, ...rest }) => ({ ...rest, roadId: roadId ?? 0, road: lean(road), roads: (roads ?? []).map((r) => ({ ...r, road: lean(r.road) })) });
  assert.deepEqual(bare(copies()[0].terrain.settings), bare(await settings()));
  assert.equal(copies()[0].recovery.file, "C:\\x\\iş.pegax");
  assert.equal(readFileSync(projectFile("iş.pegax"), "utf8"), project);
  await page.evaluate(() => ((window.cevap = "Vazgeç"), (window.sonraki = "C:\\x\\iş.pegax")));
  const opens = await page.evaluate(() => window.ayarlar.length);
  await choose("Aç…");
  await page.waitForFunction(() => window.soruldu === 1);
  await page.evaluate(() => window.dinleyen({ event: "tauri://close-requested", id: 1 }));
  assert.deepEqual(await page.evaluate(() => [window.soruldu, !!window.kapandi, window.ayarlar.length]), [2, false, opens]);
  await page.evaluate(() => (window.cevap = "Kaydetmeden devam et"));
  await layers(true);
  await choose("Aç…");
  await page.waitForFunction((n) => window.ayarlar.length > n, opens);
  await ready();
  assert.deepEqual(await settings(), kept);
  assert.deepEqual({ ...(await ask({ cmd: "update", settings: kept })), ...changes }, { ...result, ...changes });
  assert.equal(await layersOn(), on);
  assert.equal(await mark.count(), 0);
  await until((c) => !c.length, "bırakılan çalışmanın kopyası");
  // kaydedilmiş proje sormadan kapanır
  await page.evaluate(() => window.dinleyen({ event: "tauri://close-requested", id: 1 }));
  assert.deepEqual(await page.evaluate(() => [window.soruldu, window.kapandi]), [3, true]);

  // LandXML: güzergâh listesi, alınamayanın nedeni, alma, kaydedip geri alma
  const list = async (path) => {
    await page.evaluate((p) => (window.cizimYeri = p), path);
    await type("LandXML’den al");
  };
  const take = async (path, name) => {
    await list(path);
    await box.getByRole("button", { name }).click();
    await ready();
    await ok();
    await ready();
  };
  const sample = join(root, "testdata/sentetik.xml");
  await list(sample);
  const routes = box.getByRole("region", { name: "Dosyadaki güzergâhlar" });
  await routes.waitFor();
  assert.equal(await routes.getByRole("listitem").count(), 10);
  assert.ok(await routes.getByRole("button", { name: /Yarım klotoid.*0\+090\.00 yerindeki klotoid/ }).isDisabled());
  assert.ok(await routes.getByRole("button", { name: /Yumurta/ }).isEnabled());
  assert.ok(await routes.getByRole("button", { name: /Bloss.*klotoid değil \(bloss\)/ }).isDisabled());
  assert.equal(await box.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
  await shot("guzergahlar");
  // Vazgeç, seçilmiş güzergâhı da bırakır
  await routes.getByRole("button", { name: /Yumurta/ }).click();
  await ready();
  await cancel();
  await ready();
  assert.deepEqual((await sent()).pis, kept.road.pis);
  await take(sample, /Ana yol · Kırmızı çizgi/);
  const main = (await sent()).pis;
  assert.deepEqual([main.length, main[1].ls, main[1].ls2, ...[1, 2, 3, 5].map((i) => main[i].e)], [7, 40, 25, 5.5, 4.25, null, 7]);
  assert.equal((await sent()).class, kept.road.class, "yolun öbür ayarları değişti");
  if (file === "sentetik.xml") {
    const got = await roadOf();
    assert.deepEqual(got.problems, []);
    await choose("Tümünü göster");
    await shot("landxml-yol");
    // yumurta eğrileri ve başlangıç km'siyle alma
    await take(sample, /Kavşak kolu/);
    const loop = await roadOf();
    assert.deepEqual([loop.problems, loop.curves.map((c) => [c.r, c.r2].map(Math.round))], [[], [[70, 70], [70, 40], [40, 90]]]);
    const egg = await sent();
    assert.deepEqual([egg.start, egg.pis[2].r2, egg.pis[2].lm, egg.pis[1].r2], [12345.678, 40, 25, null]);
    // istasyon eşitlikleriyle alma
    await take(sample, /Km atlamalı/);
    const eq = await sent();
    assert.deepEqual([eq.equations.length, eq.equations[0].ahead], [2, 5150]);
    await open("Kırmızı çizgi");
    await ready();
    assert.equal(await box.getByLabel("2. İstasyon").inputValue(), "5198");
    await shot("esitlik-xml");
    await cancel();
    await take(sample, /Ana yol · Kırmızı çizgi/);
    await page.evaluate(() => (window.kayitYolu = "C:\\x\\geri.xml"));
    await type("Yolu kaydet");
    await page.getByRole("status").getByText("14 nesne yazıldı.").waitFor();
    await quiet();
    const before = await sent();
    await type("Yolu sil");
    await say("silinsin mi", "Evet");
    await ready();
    assert.equal(await sent(), null);
    // deveri dosyadan gelen tek güzergâh, notuyla birlikte sorulur
    const copy = join(dirname(bin), "geri.xml");
    await list(copy);
    await routes.getByText(/^Kurpların deveri dosyadan alınır/).waitFor();
    await cancel();
    await take(copy, /geri/);
    const after = await sent();
    before.pis.forEach((p, i) => assert.ok(Math.hypot(p.x - after.pis[i].x, p.y - after.pis[i].y) < 1e-6));
    assert.deepEqual([1, 2, 5].map((i) => after.pis[i].e), [5.5, 4.25, 7]);
    // elle dever: denetime ve en kesite yansır, geçersizi alınmaz
    await choose("Tümünü göster");
    await again();
    const c = [];
    const ends = [[stage.x + 150, stage.y + 150], [stage.x + 400, stage.y + 300]];
    for (const m of ends) (await page.mouse.move(...m), await page.waitForTimeout(40), c.push(await cursor()));
    const z = (ends[1][0] - ends[0][0]) / (c[1][0] - c[0][0]);
    await page.mouse.click(ends[0][0] + (after.pis[1].x - c[0][0]) * z, ends[0][1] - (after.pis[1].y - c[0][1]) * z);
    await set("Dever (%)", "14");
    await ready();
    assert.equal((await sent()).pis[1].e, 14);
    await shot("dever");
    const n = await page.evaluate(() => window.ayarlar.length);
    await set("Dever (%)", "16");
    assert.equal(await page.evaluate(() => window.ayarlar.length), n);
    await calm();
    await type("KGM denetimi");
    await say("Tablo", "Tablo");
    await box.getByText(/^Dever azamiden çok: %14\.0, en çok %8\.0/).first().waitFor();
    await close();
    await calm();
  }
  // güzergâhı olmayan ve LandXML olmayan dosya
  await list(join(root, "README.md"));
  await page.getByRole("alert").getByText("Bu dosya bir LandXML dosyası değil.").waitFor();
  await quiet();
  await calm();
  await type("Yolu sil");
  await say("silinsin mi", "Evet");
  await ready();
  assert.equal(await sent(), null);

  // “Yüzeyi göster” planda kaldırır, yeniden ayarlarıyla getirir
  await layers(false);
  await choose("Tümünü göster");
  assert.ok((await ink()) > 500, "yüzey planda yok");
  const toggle = async () => { await type("Yüzeyi göster"); await line.blur(); };
  await toggle();
  assert.equal(await ink(), 0, "bindirme kapanmadı");
  await toggle();
  assert.ok((await ink()) > 500);
  await layers(true);
  void fill;
  return choices.length;
}
