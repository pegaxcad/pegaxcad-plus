/**
 * Arayüz uçtan uca testi: gerçek çizim → Rust çekirdeği → ikili tampon → derlenmiş arayüz (Chromium).
 * Yalnız Tauri IPC'si taklit edilir. Önce: npm run build ve cargo build --release -p pegax-io -p pegax-terrain --example ekran --example arazi
 * CIZICI=webgpu: WebGPU ile çizilmeli. CIZICI=otomatik: WebGPU denenir, koparsa uygulama WebGL2 ile sürdürmeli
 * (CI makinesinin yazılım ekran kartında WebGPU çöküyor). EKRAN=<klasör> verilirse ekran görüntüleri yazılır.
 */
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { modules } from "./moduller.mjs";
import { layersOpen, menu, shown, start } from "./ortam.mjs";

const root = join(import.meta.dirname, "../..");
const file = process.env.DOSYA ?? "RÖLEVE VE ÖLÇÜ KROKİSİ.dxf";
const engine = process.env.CIZICI ?? "webgl2";
const port = Number(process.env.PORT) || (engine !== "webgl2" ? 4178 : 4179);
const shots = process.env.EKRAN;

const { page, problems, ask, bin, copies, until, projectFile, readProject, writeProject, stop } = await start({ file, engine, port, viewport: { width: 1280, height: 800 }, scale: shots ? 2 : 1 });
try {
  const changes = { overlayChanged: 0, sectionsChanged: 0, roadChanged: 0 };
  const footer = page.locator("footer");
  const choose = menu(page);
  /** Çizici kuruldu; adını verir. */
  const drawn = async (kind, more) => (await page.locator(kind ? `footer[data-renderer="${kind}"]` : "footer[data-renderer^=Web]").waitFor(more), footer.getAttribute("data-renderer"));
  const shot = (n) => shots && page.screenshot({ path: join(shots, `${engine}-${n}.png`) });
  /** Tuvalin (yazısız) zeminden farklı piksel sayısı. */
  /** Beklenen görüntü gelene kadar (en çok ~3 sn) boyalı nokta sayısı: yavaş makinede ekran, düzenlemenin yanıtından geç gelir. */
  const inkOf = async (good) => {
    let n = await ink();
    for (let k = 0; k < 30 && !good(n); k++) {
      await page.waitForTimeout(100);
      n = await ink();
    }
    return n;
  };
  const ink = async () => {
    // koordinat kareleri, kuzey oku ve ölçek çizimin parçası değildir
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    const png = (await page.locator(".canvas").screenshot({ style: ".decor, .cursor, .canvas .badge { visibility: hidden !important }" })).toString("base64");
    return page.evaluate(async (b64) => {
      const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
      const c = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
      c.drawImage(bmp, 0, 0);
      const p = c.getImageData(0, 0, bmp.width, bmp.height).data;
      let n = 0;
      for (let i = 0; i < p.length; i += 4) if (Math.abs(p[i] - 0x11) + Math.abs(p[i + 1] - 0x13) + Math.abs(p[i + 2] - 0x16) > 30) n++;
      return n;
    }, png);
  };
  const cursor = async () => (await page.locator("footer output").allInnerTexts()).slice(0, 2).map((v) => Number(v.replace(/\s/g, "")));

  await page.getByRole("heading", { name: "Açık çizim yok" }).waitFor();
  await shot("bos");
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").getByText("Koordinat sistemi", { exact: true }).click();
  await layersOpen(page);
  await page.locator("aside li").first().waitFor();
  await drawn({ webgpu: "WebGPU", webgl2: "WebGL2" }[engine]);
  // WebGPU ilk karelerden sonra kopabilir: geçiş olacaksa bitmesi beklenir (olmazsa WebGPU ile sürer)
  if (engine === "otomatik") await drawn("WebGL2", { timeout: 5000 }).catch(() => {});
  assert.equal(await page.locator(".files .file").innerText(), `${basename(file)} (içe aktarıldı)`);
  // okurken çıkan notlar
  if (file === "sentetik.xml") {
    const text = await page.getByRole("status").getByText(/Okunmayan bölümler/).innerText();
    assert.match(text, /1 üçgenin noktası.*2 nesnenin yeri bulunamadı.*CrossSect angleSkew, CrossSectPnt Slope Distance, Survey/);
    await page.getByRole("button", { name: "Kapat", exact: true }).click();
  }
  const full = await ink();
  assert.ok(full > 500, `çizim görünmüyor: ${full}`);
  await shot("tumu");

  // imleç koordinatı; yakınlaştırınca imlecin altındaki nokta yerinde kalır
  await page.mouse.move(800, 400);
  const a = await cursor();
  assert.ok(a.every(Number.isFinite), `koordinat yok: ${a}`);
  for (let i = 0; i < 4; i++) await page.mouse.wheel(0, -240);
  await page.mouse.move(801, 400);
  await page.mouse.move(800, 400);
  const b = await cursor();
  assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) < 0.002, `yakınlaştırma kaydırdı: ${a} → ${b}`);
  await shot("yakin");

  // kaydırma: tutulan nokta imleçle gider
  await page.mouse.down({ button: "middle" });
  await page.mouse.move(700, 450, { steps: 5 });
  await page.mouse.up({ button: "middle" });
  const c = await cursor();
  assert.ok(Math.hypot(a[0] - c[0], a[1] - c[1]) < 0.002, `kaydırma tutmadı: ${a} → ${c}`);

  // koordinat sistemi: imlecin enlemi, boylamı, geoidi; aynı anda tek istek, sonuç imlecin son yerine ait
  const place = async (want) => {
    await page.waitForFunction((w) => [...document.querySelectorAll(".place output")].map((o) => o.value).join(" ") === w, want);
  };
  await page.mouse.move(500, 300, { steps: 20 });
  await page.mouse.move(700, 450, { steps: 20 });
  await place("39.50000000° 30.25000000° 37.46 m (TG-20)");
  await page.waitForFunction(() => window.suren === 0);
  const [e, n] = await cursor();
  const last = await page.evaluate(() => ({ ...window.son, enCok: window.enCok, istek: window.istek }));
  assert.ok(Math.abs(last.east - e) < 0.001 && Math.abs(last.north - n) < 0.001, `bayat konum: ${JSON.stringify(last)} ≠ ${e} ${n}`);
  assert.deepEqual([last.epsg, last.enCok], [5254, 1]);
  assert.ok(await footer.getByText("alan dışı").isHidden());
  const pick = footer.getByRole("button", { name: /Koordinat sistemi/ });
  await pick.click();
  await footer.getByText("53 sistem daha var").waitFor();
  await page.keyboard.type("TURKIYE ed50");
  assert.equal(await footer.getByRole("option").count(), 1);
  await shot("sistem");
  await page.keyboard.press("Enter");
  assert.equal(await pick.innerText(), "EPSG:2320 ED50 / TM30");
  await page.mouse.move(701, 450);
  await place("– – –"); // dünya dışına düşen konum
  await footer.getByText("alan dışı").waitFor();
  await pick.click();
  await page.keyboard.type("yok böyle");
  await footer.getByText("Eşleşen sistem yok.").waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await footer.getByRole("option").count(), 0);
  await pick.click();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  assert.equal(await pick.innerText(), "EPSG:32635 WGS84 UTM 35N");
  await page.mouse.move(700, 450);
  await place("39.50000000° 30.25000000° 37.46 m (TG-20)");
  assert.ok(await footer.getByText("alan dışı").isVisible());
  assert.equal(await page.evaluate(() => localStorage.getItem("koordinatSistemi")), "32635");
  await pick.blur();
  // dar pencerede uzun durum çubuğu çizim alanını taşırmaz
  await page.setViewportSize({ width: 800, height: 800 });
  const edges = await page.evaluate(() => [".stage", ".dockgroup.left:not([hidden])"].map((q) => (({ left, right }) => ({ left, right }))([...document.querySelectorAll(q)].at(-1).getBoundingClientRect())));
  // çizim sağ kenara kadar uzanır; aradaki çizgi 2 pikseldir
  assert.ok(edges[0].right === 800 && edges[1].right <= edges[0].left && edges[0].left - edges[1].right <= 2 && edges[0].left < edges[0].right, JSON.stringify(edges));
  await page.setViewportSize({ width: 1280, height: 800 });

  // tümünü göster: başlangıç görünümüne döner
  await page.keyboard.press("Home");
  await page.mouse.move(801, 400);
  await page.mouse.move(800, 400);
  const d = await cursor();
  assert.ok(Math.hypot(a[0] - d[0], a[1] - d[1]) < 0.002, `tümünü göster: ${a} → ${d}`);

  // katmanlar
  await page.getByRole("button", { name: "Tümünü kapat" }).click();
  assert.equal(await ink(), 0, "kapalı katmanlar çiziliyor");
  await page.getByRole("button", { name: "Tümünü aç" }).click();
  const all = await ink();
  assert.ok(all >= full, `katmanlar geri gelmedi: ${all} < ${full}`);
  // tek katman kapatılınca görüntü değişir
  const box = page.getByLabel(`${process.env.KATMAN ?? "IMAR_PARSEL"} katmanını aç/kapat`, { exact: true });
  const before = await page.locator(".canvas").screenshot();
  await box.uncheck();
  await ink(); // kare tamamlansın
  assert.ok(!before.equals(await page.locator(".canvas").screenshot()), "tek katman kapatma etkisiz");
  await box.check();

  // arazi: kaynak, eşyükselti, imleç, hacim
  const choices = await ask({ cmd: "choices" });
  const panel = page.getByRole("complementary", { name: "Arazi" });
  const ready = () => panel.getByText("Hesaplanıyor…").waitFor({ state: "detached" });
  const row = (name) => panel.locator("dt", { hasText: name }).first().locator("+ dd").innerText();
  await choose("Arazi");
  if (!choices.length) await panel.getByText(/^Bu çizimde yüzey kaynağı yok/).waitFor();
  else {
    await page.getByRole("button", { name: "Tümünü kapat" }).click();
    await panel.getByText("Plan alanı").waitFor();
    await ready();
    const area = await row("Plan alanı");
    const report = await ask({ cmd: "update", settings: { ground: choices[0].source, breaklines: true } });
    assert.equal(area, `${shown(report.surface.area, 1)} m²`);
    await page.keyboard.press("Home");
    const contours = await ink();
    assert.ok(contours > 500, `eşyükselti görünmüyor: ${contours}`);
    // üçgenler ve sorunlu yerler görünümü oynatmadan eklenir
    const view = await cursor();
    await panel.getByLabel("Üçgenleri göster").check();
    await ready();
    const edges = await ink();
    assert.ok(edges > contours, `üçgenler görünmüyor: ${edges} ≤ ${contours}`);
    await panel.getByLabel("Sorunlu yerleri göster").check();
    await panel.getByText("İnce üçgen").waitFor();
    await ready();
    assert.deepEqual(await cursor(), view);
    // hızlı yazınca ara değerler atlanır, son değer hesaplanır
    await page.evaluate(() => ((window.gecikme = 150), (window.ayarlar = [])));
    await panel.getByLabel("Eşyükselti aralığı (m)").pressSequentially("0,25", { delay: 20 });
    await ready();
    const sent = (await page.evaluate(() => window.ayarlar)).map((s) => s.interval);
    assert.ok(sent.at(-1) === 0.25 && sent.length < 4, `aralık istekleri: ${sent}`);
    assert.equal((await panel.getByLabel("Eşyükselti aralığı (m)").getAttribute("aria-invalid")), "false");
    await panel.getByLabel("Eşyükselti aralığı (m)").fill("-1");
    assert.equal((await panel.getByLabel("Eşyükselti aralığı (m)").getAttribute("aria-invalid")), "true");
    await panel.getByLabel("Eşyükselti aralığı (m)").fill("");
    // sabit kota göre hacim: bütün yüzey en düşük kotun üstünde → dolgu yok
    await panel.getByLabel("Kazı/dolgu karşılaştırması").selectOption("Sabit kot");
    await panel.getByLabel("Kot (m)", { exact: true }).fill(String(Math.floor(report.surface.zMin)));
    await panel.getByText("Ortak alan").waitFor();
    await ready();
    assert.equal(await row("Dolgu"), "0.0 m³");
    assert.notEqual(await row("Kazı"), "0.0 m³");
    await shot("arazi");
    // imleçte kot: yüzeyin üstünde bir yer aranır
    const stage = await page.locator(".stage").boundingBox();
    const heights = [];
    for (let i = 1; i < 60; i++) {
      await page.mouse.move(stage.x + (stage.width * (i % 10)) / 10, stage.y + (stage.height * i) / 60);
      await page.waitForTimeout(15);
      heights.push(await panel.locator("output").first().innerText());
    }
    const seen = heights.filter((h) => h !== "–").map((h) => Number(h.replace(/[^\d.-]/g, "")));
    assert.ok(seen.length && seen.every((z) => z >= report.surface.zMin - 0.001 && z <= report.surface.zMax + 0.001), `imleç kotu: ${heights}`);
    // düzeltme: imlecin altındaki köşenin kotu; hacim yenilenir, Ctrl+Z geri alır
    await page.evaluate(() => (window.gecikme = 0));
    const [m0, m1] = [[stage.x + 100, stage.y + 100], [stage.x + stage.width - 40, stage.y + 400]];
    const world = [];
    for (const m of [m0, m1]) {
      await page.mouse.move(...m);
      world.push(await cursor());
    }
    const k = (m1[0] - m0[0]) / (world[1][0] - world[0][0]);
    const screen = (x, y) => [m0[0] + (x - world[0][0]) * k, m0[1] - (y - world[0][1]) * k];
    const hits = heights.flatMap((h, i) => (h !== "–" ? [i + 1] : []));
    const on = hits[hits.length >> 1];
    const near = [stage.x + (stage.width * (on % 10)) / 10, stage.y + (stage.height * on) / 60];
    const place = [world[0][0] + (near[0] - m0[0]) / k, world[0][1] - (near[1] - m0[1]) / k];
    const v = await ask({ cmd: "pick", tool: "setZ", x: place[0], y: place[1], max: 1e6 });
    const tr = (n, d) => n.toFixed(d);
    const cut = await row("Kazı");
    await panel.getByRole("button", { name: "Kot değiştir" }).click();
    await page.mouse.move(...screen(v.x, v.y));
    await page.mouse.click(...screen(v.x, v.y));
    const newZ = panel.getByLabel("Yeni kot (m)");
    await newZ.waitFor();
    assert.equal(await newZ.inputValue(), tr(v.z, 3));
    await newZ.fill(tr(v.z + 10, 3));
    await page.keyboard.press("Enter");
    await panel.getByText("1 düzeltme", { exact: true }).waitFor();
    await page.waitForFunction((old) => ![...document.querySelectorAll(".terrain dd")].some((d) => d.textContent === old), cut);
    await ready();
    // yazılan kot mm'ye yuvarlıdır
    const moved = (await ask({ cmd: "at", x: v.x, y: v.y })).z - v.z;
    assert.ok(Math.abs(moved - 10) < 6e-4, `kot farkı ${moved}`);
    await page.keyboard.press("Control+z");
    await page.waitForFunction((old) => [...document.querySelectorAll(".terrain dd")].some((d) => d.textContent === old), cut);
    // boşluğa tıklanınca uyarı; dış kenar çevrilemez, listede kalmaz
    await panel.getByRole("button", { name: "Üçgen sil" }).click();
    await page.mouse.click(stage.x + 5, stage.y + 5);
    await panel.getByText("Burada seçilecek köşe, kenar ya da üçgen yok.").waitFor();
    const outside = [];
    for (let i = 0; i < 36; i++) {
      const [x, y] = [v.x + 1e4 * Math.cos(i / 5.73), v.y + 1e4 * Math.sin(i / 5.73)];
      outside.push(await ask({ cmd: "pick", tool: "flip", x, y, max: 1e6 }));
    }
    // bu yakınlıkta imlecin yalnız ona düşeceği, çevrilemeyen uzun kenar; sonra çekirdek arayüzün ayarlarına döner
    const long = ({ shape: [a, b] }) => Math.hypot(a[0] - b[0], a[1] - b[1]);
    const settings = await page.evaluate(() => window.ayarlar.at(-1));
    let outer;
    for (const o of outside.sort((a, b) => long(b) - long(a))) {
      const edits = [{ source: settings.ground, tool: "flip", x: o.x, y: o.y, z: null }];
      if ((await ask({ cmd: "update", settings: { ...settings, edits } })).skippedEdits.length) {
        outer = o;
        break;
      }
    }
    assert.ok(outer, "çevrilemeyen kenar yok");
    await ask({ cmd: "update", settings });
    await panel.getByRole("button", { name: "Kenar çevir" }).click();
    await page.mouse.click(...screen(outer.x, outer.y));
    await panel.getByText(/^Bu düzeltme yapılamıyor/).waitFor();
    await ready();
    assert.equal(await panel.getByText("1 düzeltme", { exact: true }).count(), 0);
    await page.keyboard.press("Escape");
    // kesit: iki tık + Enter; boy ve en kesit gelir, boy kesite tıklanınca en kesit yeri değişir
    await panel.getByRole("button", { name: "Kesit hattı çiz" }).click();
    await page.mouse.click(near[0] - 30, near[1] - 5);
    await page.mouse.click(near[0] + 30, near[1] + 5);
    await page.keyboard.press("Enter");
    const profile = page.getByRole("region", { name: "Boy kesit" });
    const crossing = page.getByRole("region", { name: /^En kesit, / });
    await profile.locator("path").first().waitFor({ state: "attached" });
    await crossing.waitFor();
    // kesit açılınca çizim yerinde kalır
    await page.mouse.move(...m0);
    const still = await cursor();
    assert.ok(Math.hypot(still[0] - world[0][0], still[1] - world[0][1]) < 0.002, `kesit çizimi kaydırdı: ${world[0]} → ${still}`);
    const length = Math.hypot(60, 10) / k;
    const station = panel.getByLabel("En kesit yeri (m)");
    const value = async () => Number((await station.inputValue()).replace(",", "."));
    assert.ok(Math.abs((await value()) - length / 2) < 0.02 * length, `en kesit ortada değil: ${await value()} / ${length}`);
    const chart = await profile.locator("svg").boundingBox();
    // hattın ucu dar arazinin dışına taşabilir: zeminin olduğu yere
    await page.mouse.click(chart.x + chart.width * 0.65, chart.y + 60);
    assert.ok((await value()) > length * 0.55 && (await value()) < length * 0.8, `grafikten yer: ${await value()} / ${length}`);
    await profile.getByText(/^Zemin \d/).waitFor();
    assert.ok((await profile.locator("path").nth(1).getAttribute("d")).length > 50, "zemin çizgisi boş");
    await ready();
    await shot("kesit");
    await panel.getByRole("button", { name: "Hattı sil" }).click();
    await profile.waitFor({ state: "detached" });
    // yüzeyi kaydet
    await page.evaluate(() => (window.kayitYolu = "C:\\x\\zemin.dwg"));
    await panel.getByRole("button", { name: "Yüzeyi kaydet…" }).click();
    await page.getByRole("status").getByText("3 000 nesne yazıldı.").waitFor();
    assert.match(await page.evaluate(() => window.onerilen), /-yuzey\.(dwg|ncz)$/);
    assert.equal(await page.evaluate(() => window.kaydedilen), "C:\\x\\zemin.dwg");
    await page.getByRole("button", { name: "Kapat", exact: true }).click();
    assert.equal(await page.evaluate(() => window.yolKaydi), false);
    // yol: some noktaları, tablo, boy kesitte sürükleme, en kesit, kütle, denetim, kopyalama, kayıt
    {
      await panel.getByRole("tab", { name: "Yol" }).click();
      await panel.getByRole("button", { name: "Güzergâh çiz" }).click();
      for (const [x, y] of [[-40, -8], [0, 8], [40, -4]]) await page.mouse.click(near[0] + x, near[1] + y);
      await page.keyboard.press("Enter");
      const roadLine = page.getByRole("region", { name: "Boy kesit" });
      const roadCross = page.getByRole("region", { name: /^En kesit, 0\+/ });
      const sent = () => page.evaluate(() => window.ayarlar.at(-1).road);
      await panel.getByText("Yol boyu").or(panel.getByText(/^S\d.*(sığmıyor|aynı yerde)/)).first().waitFor();
      await ready();
      assert.equal((await sent()).pis.length, 3);
      // sığan bir yarıçap; sınır rapordan
      const roadOf = async () => (await ask({ cmd: "update", settings: await page.evaluate(() => window.ayarlar.at(-1)) })).road;
      await panel.getByLabel("S2 R (m)").fill(String(Math.max(1, Math.round(20 / k))));
      await panel.getByLabel("S2 Klotoid (m)").fill("0");
      await ready();
      await roadLine.waitFor();
      await roadCross.waitFor();
      let road = await roadOf();
      assert.deepEqual(road.problems, []);
      const row = (name) => panel.locator(`dt:text-is("${name}") + dd`).first().innerText();
      const measured = (v, digits, unit) => `${shown(v, digits)} ${unit}`;
      assert.equal(await row("Yol boyu"), measured(road.length, 2, "m"));
      assert.equal(await row("Kazı"), measured(road.cut, 1, "m³"));
      assert.equal(await row("Dolgu"), measured(road.fill, 1, "m³"));
      assert.equal(await panel.locator(".issues li").count(), road.issues.length);
      const last = panel.locator(".issues li button").last();
      await last.scrollIntoViewIfNeeded();
      const seen = await last.boundingBox();
      const holder = await panel.boundingBox();
      assert.ok(seen.height > 20 && seen.y >= holder.y && seen.y + seen.height <= holder.y + holder.height + 1, "bulgular görünmüyor");
      assert.ok(await panel.locator(".issues").evaluate((e) => e.clientHeight >= e.scrollHeight), "bulgular kırpılmış");
      await shot("denetim");
      assert.ok(road.issues.some((q) => q.rule === "radiusSmall"), "küçük yarıçap bulunmadı");
      assert.equal(await panel.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
      await panel.getByRole("button", { name: "Nokta ekle" }).click();
      await ready();
      assert.equal((await sent()).pvis.length, 3);
      // ortadaki kırmızı çizgi noktası yukarı sürüklenince dolgu artar
      // solda üç sütun açıkken boy kesit de geniş olsun
      await page.setViewportSize({ width: 1800, height: 800 });
      await page.waitForTimeout(300);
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
      road = raised;
      // sürüklemenin bırakılışı en kesit yerini değiştirmez; tıklama değiştirir
      const place = panel.getByLabel("Gösterilen kesitin istasyonu (m)");
      const where = async () => Number((await place.inputValue()).replace(",", "."));
      const line = await roadLine.locator("svg").boundingBox();
      await page.mouse.click(line.x + line.width * 0.25, line.y + line.height - 30);
      await ready();
      const picked = await where();
      assert.ok(picked > road.length * 0.1 && picked < road.length * 0.35, `kesit yeri ${picked} / ${road.length}`);
      await panel.getByRole("button", { name: "Sonraki kesit" }).click();
      await ready();
      assert.ok((await where()) > picked);
      assert.ok((await roadCross.locator("path").nth(1).getAttribute("d")).length > 20, "en kesit zemini boş");
      await shot("yol");
      // bitkisel toprak sıyırma ve palye
      {
        const old = await roadOf();
        assert.equal(old.strip, 0);
        await panel.getByText("Tip kesit", { exact: true }).click();
        await panel.getByLabel("Bitkisel toprak (m)").fill("0,3");
        await ready();
        const stripped = await roadOf();
        assert.ok(stripped.strip > 0 && Math.abs(stripped.fill - stripped.cut - stripped.strip - (old.fill - old.cut)) < 1e-6 * (1 + old.fill), "sıyırma dengesi");
        assert.equal(await row("Sıyırma"), measured(stripped.strip, 1, "m³"));
        assert.equal(await row("Sıyırma alanı"), measured(stripped.cross.strip, 2, "m²"));
        await page.getByRole("region", { name: /^En kesit/ }).getByText("Sıyrılmış", { exact: true }).waitFor();
        await page.waitForTimeout(300);
        const corners = () => roadCross.locator("path").evaluateAll((l) => l.reduce((n, e) => n + (e.getAttribute("d").match(/[ML]/g)?.length ?? 0), 0));
        const plain = await corners();
        const sent0 = await sent();
        await panel.getByLabel("Dolguda her … m").fill("0,2");
        assert.equal(await panel.getByLabel("Dolguda her … m").getAttribute("aria-invalid"), "true");
        await panel.getByLabel("Palye eğimi (%)").fill("-4");
        for (const n of ["Dolguda her … m", "Kazıda her … m"]) await panel.getByLabel(n).fill("0,5");
        for (const n of ["Dolgu palyesi (m)", "Kazı palyesi (m)"]) await panel.getByLabel(n).fill("1");
        await ready();
        const now = await sent();
        assert.deepEqual([now.topsoil, now.fillBenchHeight, now.cutBenchHeight, now.fillBenchWidth, now.cutBenchWidth, now.benchSlope], [0.3, 0.5, 0.5, 1, 1, -4]);
        assert.ok(sent0.fillBenchHeight === null);
        const benched = await roadOf();
        assert.ok(benched.fill + benched.cut > stripped.fill + stripped.cut, "palye hacmi değiştirmedi");
        // kesit, hesaptan sonra ayrı istenir
        for (let i = 0; i < 100 && (await corners()) <= plain; i++) await page.waitForTimeout(50);
        assert.ok((await corners()) > plain, "palye kesitte yok");
        await panel.getByLabel("Bitkisel toprak (m)").scrollIntoViewIfNeeded();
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
        for (const n of ["Bitkisel toprak (m)", "Dolguda her … m", "Kazıda her … m", "Dolgu palyesi (m)", "Kazı palyesi (m)", "Palye eğimi (%)"]) await panel.getByLabel(n).fill("");
        await ready();
        assert.deepEqual(await roadOf(), old);
        assert.deepEqual(await bench(), { sent: 0, drawn: 0 });
        await panel.getByText("Tip kesit", { exact: true }).click();
      }
      // üstyapı tabakaları ve cep: metraj, tabakaların toplam kalınlığı, kama boyu
      {
        const [old, was] = [await roadOf(), await sent()];
        await panel.getByText("Üstyapı tabakaları", { exact: true }).click();
        for (let i = 0; i < 2; i++) await panel.getByRole("button", { name: "Tabaka ekle" }).click();
        await panel.getByLabel("2. Bankete de serilir").check();
        await panel.getByLabel("2. Yanlarda taşma (m)").fill("0,1");
        await ready();
        const [top, below] = (await roadOf()).pavement.layers;
        const width = 2 * (old.used.lanes + old.used.shoulder);
        assert.ok(Math.abs((await roadOf()).used.pavement - (was.pavement ?? 0.11)) < 1e-9);
        assert.ok(below.area > top.area && below.area >= road.length * width * 0.99, "tabaka alanı");
        assert.ok(Math.abs(top.volume - top.area * 0.05) < 1e-6 && Math.abs(top.mass - top.volume * 2.4) < 1e-6);
        await panel.getByText("Ek şerit ve cepler", { exact: true }).click();
        await panel.getByRole("button", { name: "Genişletme ekle" }).click();
        await panel.getByLabel("1. Sağa (m)").fill("3");
        await panel.getByLabel("1. Giriş kaması (m)").fill("2");
        await panel.getByLabel("1. Çıkış kaması (m)").fill("2");
        await ready();
        const wide = await roadOf();
        assert.ok(wide.pavement.layers[0].area > top.area + 3, "cep alanı");
        const v = old.used.speed;
        assert.ok(Math.abs(wide.tapers[0] - (v >= 70 ? (v * 3) / 1.6 : (v * v * 3) / 155)) < 1e-9);
        assert.deepEqual((await sent()).laneChanges[0].width, [0, 3]);
        await panel.getByLabel("1. Sağa (m)").scrollIntoViewIfNeeded();
        await shot("ustyapi");
        await panel.getByRole("button", { name: "1. Genişletmeyi sil" }).click();
        await panel.getByText("Ek şerit ve cepler", { exact: true }).click();
        for (let i = 0; i < 2; i++) await panel.getByRole("button", { name: "1. Tabakayı sil" }).click();
        await panel.getByText("Üstyapı tabakaları", { exact: true }).click();
        await ready();
        assert.deepEqual(await roadOf(), old);
        assert.deepEqual(await sent(), was);
      }
      // başlangıç km'si: yol yerinde kalır, istasyonlar kayar; geçersiz ara yazım bir şey bozmaz
      {
        const [old, at, was] = [await roadOf(), await where(), (await sent()).pvis];
        const start = panel.getByLabel("Başlangıç km'si (m)");
        await start.fill("12345,");
        await start.fill("-");
        await start.fill("12345,5");
        await ready();
        assert.equal((await sent()).start, 12345.5);
        (await sent()).pvis.forEach((p, i) => assert.ok(Math.abs(p.s - was[i].s - 12345.5) < 1e-6));
        assert.ok(Math.abs((await where()) - at - 12345.5) < 1e-6);
        const now = await roadOf();
        assert.ok(Math.abs(now.length - old.length) < 1e-9 && now.pvis[0].s === 12345.5, "yol değişti");
        await page.getByRole("region", { name: /^En kesit, 12\+3/ }).waitFor();
        await shot("baslangic");
        // kesitler yuvarlak km'lere düşer: başlangıç aralığın katıysa kesitler ve kübaj aynıdır
        await start.fill("12000");
        await ready();
        const round = await roadOf();
        assert.ok(12000 % round.used.interval === 0 && round.sections === old.sections);
        assert.ok(Math.abs(round.cut - old.cut) < 1e-6 && Math.abs(round.fill - old.fill) < 1e-6, `kazı ${old.cut} → ${round.cut}`);
        // istasyon eşitliği: önce ileri, sonra geri atlar; yol ve kırmızı çizgi yerinde kalır, yazılan istasyonlar değişir
        {
          const L = round.length;
          const [p, q] = [0.3, 0.6].map((k) => Math.round((12000 + L * k) * 10) / 10);
          const back = Math.round(L * 2) / 10;
          const text = (v) => String(Math.round(v * 1e6) / 1e6);
          const field = (i, k) => panel.getByLabel(`${i}. ${k} (m)`);
          const pvi = () => Promise.all([1, 2, 3].map((i) => panel.getByLabel(`${i}. İstasyon`).inputValue()));
          const lineStart = (await sent()).pvis;
          await panel.getByText("İstasyon eşitliği", { exact: true }).click();
          await place.fill(text(p));
          await panel.getByRole("button", { name: "Eşitlik ekle" }).click();
          await ready();
          assert.deepEqual((await sent()).equations, [{ at: p, ahead: p, decreasing: false }]);
          await field(1, "İleri").fill(text(p + 5000));
          await place.fill(text(q + 5000));
          await panel.getByRole("button", { name: "Eşitlik ekle" }).click();
          assert.equal(await field(2, "Geri").inputValue(), text(q + 5000));
          await field(2, "İleri").fill(text(q + 5000 - back));
          await ready();
          const settings = await sent();
          assert.deepEqual(settings.equations.map((e) => [e.at, text(e.ahead)]), [[p, text(p + 5000)], [q, text(q + 5000 - back)]]);
          assert.deepEqual(settings.pvis, lineStart, "kırmızı çizgi kaydı");
          const jumped = await roadOf();
          assert.ok(jumped.length === L && jumped.sections >= round.sections);
          const pvis = await pvi();
          assert.equal(pvis[0], "12000");
          assert.equal(pvis[2], text(lineStart[2].s + 5000 - back));
          // iki kez geçen istasyon: bölümsüz yazılınca ilki; atlanan istasyon yoktur
          const twice = q + 5000 - back / 2;
          await place.fill(text(twice));
          await place.blur();
          await ready();
          assert.equal(await place.inputValue(), `${text(twice)}/2`);
          assert.ok(Math.abs((await sent()).station - (q - back / 2)) < 1e-6);
          await place.fill(`${text(twice)}/3`);
          await ready();
          assert.ok(Math.abs((await sent()).station - (q + back / 2)) < 1e-6);
          await place.fill(text(p + 2500));
          assert.equal(await place.getAttribute("aria-invalid"), "true", "atlanan istasyon kabul edildi");
          await place.fill(text(q + 5000 - back) + "/3");
          await ready();
          await page.getByRole("region", { name: /^En kesit, 17\+\d{3}\.\d\d = 1[67]\+\d{3}\.\d\d/ }).waitFor();
          await panel.getByRole("button", { name: "Kübajı kopyala" }).click();
          assert.equal((await page.evaluate(() => window.pano)).split("\n").filter((l) => l.split("\t")[0].includes(" = ")).length, 2);
          await field(1, "Geri").scrollIntoViewIfNeeded();
          await shot("esitlik");
          // ikinci eşitlikten sonra istasyonlar azalır: son nokta geri istasyondan küçüktür, yeri değişmez
          await panel.getByLabel("2. Bundan sonra azalır").check();
          await ready();
          assert.deepEqual((await sent()).equations.map((e) => e.decreasing), [false, true]);
          assert.deepEqual((await sent()).pvis, lineStart);
          assert.equal((await pvi())[2].split("/")[0], text(2 * q + 5000 - back - lineStart[2].s));
          await place.fill(text(q + 5000 - back - 2) + "/3");
          await ready();
          assert.ok(Math.abs((await sent()).station - (q + 2)) < 1e-6);
          await shot("azalan");
          await panel.getByLabel("2. Bundan sonra azalır").uncheck();
          await ready();
          // başlangıç kayınca eşitlik yerinde kalır, ileri istasyonu değişmez
          await start.fill("11000");
          await ready();
          assert.deepEqual((await sent()).equations.map((e) => [text(e.at), text(e.ahead)]), [[text(p - 1000), text(p + 5000)], [text(q - 1000), text(q + 5000 - back)]]);
          await panel.getByRole("button", { name: "2. Eşitliği sil" }).click();
          await panel.getByRole("button", { name: "1. Eşitliği sil" }).click();
          await place.fill(text(at + 11000));
        }
        await start.fill("");
        await ready();
        assert.deepEqual((await sent()).pvis, was);
        assert.equal(await where(), at);
      }
      await panel.getByRole("button", { name: "Kübajı kopyala" }).click();
      const table = (await page.evaluate(() => window.pano)).split("\n").map((l) => l.split("\t"));
      assert.equal(table.length, road.sections + 1);
      assert.ok(table.every((l) => l.length === 12));
      const total = Number(table.at(-1)[7].replace(",", "."));
      assert.ok(Math.abs(total - road.cut) < 0.002, `birikimli kazı ${total} / ${road.cut}`);
      await roadLine.getByRole("button", { name: "Kütle" }).click();
      await page.getByRole("region", { name: "Kütle eğrisi" }).locator("path").first().waitFor({ state: "attached" });
      await shot("kutle");
      await page.getByRole("button", { name: "Görüş", exact: true }).click();
      const sight = page.getByRole("region", { name: "Duruş görüş mesafesi" });
      await sight.getByText("Gereken").waitFor();
      assert.equal(await sight.locator("svg path").count(), 3);
      await shot("gorus");
      await sight.getByRole("button", { name: "Boy kesit" }).click();
      // some noktası taşıma
      await page.setViewportSize({ width: 1280, height: 1000 });
      await page.waitForTimeout(300);
      await panel.getByRole("button", { name: "Some noktası taşı" }).click();
      const p0 = (await sent()).pis[1];
      // pencerenin boyu değişti: somenin ekrandaki yeri imleçle bulunur
      await page.mouse.move(near[0], near[1]);
      const from = await cursor();
      const pip = [near[0] + (p0.x - from[0]) * k, near[1] - (p0.y - from[1]) * k];
      await page.mouse.click(...pip);
      await page.mouse.click(pip[0] + 4, pip[1] + 6);
      await ready();
      const p1 = (await sent()).pis[1];
      assert.ok(Math.abs(p1.x - p0.x - 4 / k) < 1.5 / k && Math.abs(p1.y - p0.y + 6 / k) < 1.5 / k, `some taşınmadı: ${JSON.stringify([p0, p1])}`);
      await page.keyboard.press("Escape");
      // geçersiz sayı işaretlenir ve gönderilmez
      const count = await page.evaluate(() => window.ayarlar.length);
      await panel.getByLabel("S2 R (m)").fill("abc");
      assert.equal(await panel.getByLabel("S2 R (m)").getAttribute("aria-invalid"), "true");
      assert.equal(await page.evaluate(() => window.ayarlar.length), count);
      // sığmayan kurp açıklanır
      await panel.getByLabel("S2 R (m)").fill("100000");
      await panel.getByText(/^S1 ile S2 arasına kurplar sığmıyor/).waitFor();
      await panel.getByLabel("S2 R (m)").fill("1");
      await roadLine.waitFor();
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\yol.dwg"));
      await panel.getByRole("button", { name: "Yolu kaydet…" }).click();
      await page.getByRole("status").getByText("3 000 nesne yazıldı.").waitFor();
      assert.match(await page.evaluate(() => window.onerilen), /-yol\.(dwg|ncz)$/);
      assert.equal(await page.evaluate(() => window.yolKaydi), true);
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      // proje: kayıt, kaydedilmemiş değişiklik uyarısı, geri açılınca aynı ayarlar ve aynı sonuç
      const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
      await mark.waitFor();
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş.pegax"));
      await page.keyboard.press("Control+s");
      await page.getByRole("status").getByText(/^Çizim artık proje dosyasının içindedir/).waitFor();
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      assert.equal(await page.evaluate(() => window.onerilen), `C:\\Projeler\\${file.replace(/\.[^.]*$/, "")}.pegax`);
      assert.equal(await page.locator(".files .file").innerText(), "iş.pegax");
      assert.equal(await mark.count(), 0);
      await shot("proje");
      // farklı adla: eski dosya kalır, sonraki kayıt yenisine gider
      const first = readFileSync(projectFile("iş.pegax"), "utf8");
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş 2.pegax"));
      await choose("Projeyi farklı adla kaydet…");
      await page.getByRole("status").getByText(/^Çizim artık proje dosyasının içindedir/).waitFor();
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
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
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      const kept = await page.evaluate(() => window.ayarlar.at(-1));
      const result = await ask({ cmd: "update", settings: kept });
      const keptLength = await row("Yol boyu");
      const layersOn = () => page.locator("aside li input:checked").count();
      const on = await layersOn();
      await panel.getByLabel("S2 R (m)").fill("-3");
      await page.keyboard.press("Control+s");
      await page.getByRole("alert").getByText(/geçersiz bir sayı/).waitFor();
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      await panel.getByLabel("S2 R (m)").fill("2");
      await mark.waitFor();
      await ready();
      // otomatik kayıt: kopyada son çalışma var, proje dosyası olduğu gibi
      const project = readFileSync(projectFile("iş.pegax"), "utf8");
      await until((c) => c[0]?.terrain.settings.road.pis[1].r === 2, "kurtarma kopyası");
      // dosyaya yolun boş listeleri yazılmaz, tek yolun sırası (0) yazılır
      const bare = ({ roadId, road, ...rest }) => ({ ...rest, roadId: roadId ?? 0, road: Object.fromEntries(Object.entries(road).filter(([k, v]) => !(["depots", "fixed", "limits", "links", "slopeRules", "strata", "types"].includes(k) && !v?.length))) });
      assert.deepEqual(bare(copies()[0].terrain.settings), bare(await page.evaluate(() => window.ayarlar.at(-1))));
      assert.equal(copies()[0].recovery.file, "C:\\x\\iş.pegax");
      assert.equal(readFileSync(projectFile("iş.pegax"), "utf8"), project);
      await page.evaluate(() => ((window.cevap = "Vazgeç"), (window.sonraki = "C:\\x\\iş.pegax")));
      const opens = await page.evaluate(() => window.ayarlar.length);
      await choose("Aç…");
      await page.waitForFunction(() => window.soruldu === 1);
      await page.evaluate(() => window.dinleyen({ event: "tauri://close-requested", id: 1 }));
      assert.deepEqual(await page.evaluate(() => [window.soruldu, !!window.kapandi, window.ayarlar.length]), [2, false, opens]);
      await page.evaluate(() => (window.cevap = "Kaydetmeden devam et"));
      await page.getByRole("button", { name: "Tümünü aç" }).click();
      await choose("Aç…");
      await page.waitForFunction((n) => window.ayarlar.length > n, opens);
      await panel.getByRole("tab", { name: "Yol" }).click();
      await roadLine.waitFor();
      await ready();
      assert.deepEqual(await page.evaluate(() => window.ayarlar.at(-1)), kept);
      assert.deepEqual({ ...(await ask({ cmd: "update", settings: kept })), ...changes }, { ...result, ...changes });
      assert.equal(await row("Yol boyu"), keptLength);
      assert.equal(await layersOn(), on);
      assert.equal(await mark.count(), 0);
      await until((c) => !c.length, "bırakılan çalışmanın kopyası");
      // kaydedilmiş proje sormadan kapanır
      await page.evaluate(() => window.dinleyen({ event: "tauri://close-requested", id: 1 }));
      assert.deepEqual(await page.evaluate(() => [window.soruldu, window.kapandi]), [3, true]);
      // LandXML: güzergâh listesi, alınamayanın nedeni, alma, kaydedip geri alma
      const importRoute = async (path) => {
        await page.evaluate((p) => (window.cizimYeri = p), path);
        await panel.getByRole("button", { name: "LandXML'den al…" }).click();
      };
      const routes = panel.getByRole("region", { name: "Dosyadaki güzergâhlar" });
      await importRoute(join(root, "testdata/sentetik.xml"));
      await routes.waitFor();
      assert.equal(await routes.getByRole("listitem").count(), 10);
      assert.ok(await routes.getByRole("button", { name: /Yarım klotoid.*0\+090\.00 yerindeki klotoid/ }).isDisabled());
      assert.ok(await routes.getByRole("button", { name: /Yumurta/ }).isEnabled());
      assert.ok(await routes.getByRole("button", { name: /Bloss.*klotoid değil \(bloss\)/ }).isDisabled());
      assert.equal(await panel.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
      await routes.scrollIntoViewIfNeeded();
      await shot("guzergahlar");
      await routes.getByRole("button", { name: /Ana yol · Kırmızı çizgi/ }).click();
      await routes.waitFor({ state: "detached" });
      assert.equal(await panel.getByLabel("S2 Klotoid (m)").inputValue(), "40");
      assert.equal(await panel.getByLabel("S2 Çıkış (m)").inputValue(), "25");
      assert.deepEqual(await Promise.all([2, 3, 4, 6].map((i) => panel.getByLabel(`S${i} Dever (%)`).inputValue())), ["5.5", "4.25", "", "7"]);
      await page.waitForFunction(() => window.ayarlar.at(-1).road?.pis.length === 7);
      await ready();
      assert.deepEqual((await sent()).pis[1].ls2, 25);
      assert.equal((await sent()).class, kept.road.class, "yolun öbür ayarları değişti");
      if (file === "sentetik.xml") {
        const got = await roadOf();
        assert.deepEqual(got.problems, []);
        await roadLine.waitFor();
        await panel.getByText(/^S2 · sapma 32\.41° · teğet [\d.]+ \/ [\d.]+ m$/).waitFor();
        await choose("Tümünü göster");
        await shot("landxml-yol");
        // yumurta eğrileri ve başlangıç km'siyle alma
        await importRoute(join(root, "testdata/sentetik.xml"));
        await routes.getByRole("button", { name: /Kavşak kolu/ }).click();
        await page.waitForFunction(() => window.ayarlar.at(-1).road?.start === 12345.678);
        await ready();
        const loop = await roadOf();
        assert.deepEqual([loop.problems, loop.curves.map((c) => [c.r, c.r2].map(Math.round))], [[], [[70, 70], [70, 40], [40, 90]]]);
        assert.equal(await panel.getByLabel("Başlangıç km'si (m)").inputValue(), "12345.678");
        assert.equal(await panel.getByLabel("S3 R2 (m)").inputValue(), "40");
        assert.equal(await panel.getByLabel("S3 Ara klotoid (m)").inputValue(), "25");
        assert.equal(await panel.getByLabel("S2 R2 (m)").count(), 0);
        await panel.getByRole("button", { name: "S2 İkinci yarıçap ekle" }).click();
        await panel.getByLabel("S2 R2 (m)").scrollIntoViewIfNeeded();
        await shot("yumurta");
        await panel.getByRole("button", { name: "S3 İkinci yarıçapı kaldır" }).click();
        await ready();
        assert.deepEqual((await sent()).pis[2].r2, null);
        assert.equal(await panel.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
        // istasyon eşitlikleriyle alma
        await importRoute(join(root, "testdata/sentetik.xml"));
        await routes.getByRole("button", { name: /Km atlamalı/ }).click();
        await page.waitForFunction(() => window.ayarlar.at(-1).road?.equations.length === 2);
        await ready();
        assert.equal(await panel.getByLabel("1. İleri (m)").inputValue(), "5150");
        assert.equal(await panel.getByLabel("2. Geri (m)").inputValue(), "5250");
        assert.equal(await panel.getByLabel("2. İstasyon").inputValue(), "5198");
        await roadLine.scrollIntoViewIfNeeded();
        await shot("esitlik-xml");
        await importRoute(join(root, "testdata/sentetik.xml"));
        await routes.getByRole("button", { name: /Ana yol · Kırmızı çizgi/ }).click();
        await page.waitForFunction(() => window.ayarlar.at(-1).road?.pis.length === 7);
        await ready();
        await page.evaluate(() => (window.kayitYolu = "C:\\x\\geri.xml"));
        await panel.getByRole("button", { name: "Yolu kaydet…" }).click();
        await page.getByRole("status").getByText("14 nesne yazıldı.").waitFor();
        await page.getByRole("button", { name: "Kapat", exact: true }).click();
        const before = await sent();
        await panel.getByRole("button", { name: "Yolu sil" }).click();
        await page.waitForFunction(() => window.ayarlar.at(-1).road === null);
        // deveri dosyadan gelen tek güzergâh, notuyla birlikte sorulur
        await importRoute(join(dirname(bin), "geri.xml"));
        await routes.getByText(/^Kurpların deveri dosyadan alınır/).waitFor();
        await routes.getByRole("button", { name: /geri/ }).click();
        await page.waitForFunction(() => window.ayarlar.at(-1).road?.pis.length === 7);
        const after = await sent();
        before.pis.forEach((p, i) => assert.ok(Math.hypot(p.x - after.pis[i].x, p.y - after.pis[i].y) < 1e-6));
        assert.deepEqual([1, 2, 5].map((i) => after.pis[i].e), [5.5, 4.25, 7]);
        // elle dever: denetime ve en kesite yansır, geçersizi işaretlenir
        await panel.getByLabel("S2 Dever (%)").fill("14");
        await ready();
        await panel.getByText(/^Uyarı Dever azamiden çok: %14\.0, en çok %8\.0/).first().waitFor();
        assert.equal((await sent()).pis[1].e, 14);
        await panel.getByLabel("S2 Dever (%)").scrollIntoViewIfNeeded();
        await shot("dever");
        await panel.getByLabel("S2 Dever (%)").fill("16");
        assert.equal(await panel.getByLabel("S2 Dever (%)").getAttribute("aria-invalid"), "true");
        await panel.getByLabel("S2 Dever (%)").fill("");
        await ready();
      }
      // güzergâhı olmayan ve LandXML olmayan dosya
      await importRoute(join(root, "README.md"));
      await page.getByRole("alert").getByText("Bu dosya bir LandXML dosyası değil.").waitFor();
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      await panel.getByRole("button", { name: "Yolu sil" }).click();
      await roadLine.waitFor({ state: "detached" });
      await ready();
      assert.equal(await sent(), null);
      await panel.getByRole("tab", { name: "Yüzey" }).click();
    }
    // panel kapanınca bindirme planda kalır, “Yüzeyi göster” ile kalkar; panel açılınca ayarlarıyla geri gelir
    await choose("Arazi");
    assert.ok((await ink()) > 500, "panel kapanınca yüzey plandan kalktı");
    const line = page.getByLabel("Komut satırı", { exact: true });
    const toggle = async () => { await line.fill("Yüzeyi göster"); await line.press("Enter"); await line.blur(); };
    await toggle();
    assert.equal(await ink(), 0, "bindirme kapanmadı");
    await toggle();
    await choose("Arazi");
    assert.ok((await ink()) > 500);
    assert.ok(await panel.getByLabel("Üçgenleri göster").isChecked());
    await page.getByRole("button", { name: "Tümünü aç" }).click();
  }
  await choose("Arazi");

  // proje, arazisi olsun olmasın: katman ve sistem geri gelir; bozuk dosya, değişmiş ve yeri değişmiş çizim
  {
    const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
    const open = () => choose("Aç…");
    const header = page.locator(".files .file");
    const first = page.locator("aside li input").first();
    await answer({ cevap: "Kaydetmeden devam et", sonraki: `C:\\Projeler\\${file}`, kayitYolu: "C:\\x\\genel.pegax" });
    await open();
    await page.waitForFunction((n) => document.querySelector(".files .file")?.innerText === n, `${basename(file)} (içe aktarıldı)`);
    const asked = await page.evaluate(() => window.soruldu ?? 0);
    const was = await first.isChecked();
    await first.click();
    await choose("Projeyi kaydet");
    await page.getByRole("status").getByText(/^Çizim artık proje dosyasının içindedir/).waitFor();
    await first.click();
    await page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" }).waitFor();
    await answer({ sonraki: "C:\\x\\genel.pegax" });
    await open();
    await page.waitForFunction((was) => document.querySelector("aside li input").checked !== was, was);
    assert.equal(await page.evaluate(() => window.soruldu), asked + 1);
    assert.equal(await page.getByRole("alert").count(), 0);
    const saved = await readProject("genel.pegax");
    writeFileSync(projectFile("bozuk.pegax"), "{");
    await answer({ sonraki: "C:\\x\\bozuk.pegax" });
    await open();
    await page.getByRole("alert").getByText(/projesi değil ya da bozuk/).waitFor();
    assert.equal(await header.innerText(), "genel.pegax");
    saved.drawing = { ...saved.drawing, relative: null, path: "D:\\eski\\cizim.ncz", hash: "0" };
    writeFileSync(projectFile("tasinan.pegax"), JSON.stringify(saved));
    await answer({ sonraki: "C:\\x\\tasinan.pegax", cizimYeri: null });
    await open();
    await page.getByRole("alert").getByText("Projenin çizimi bulunamadı: D:\\eski\\cizim.ncz").waitFor();
    assert.equal(await page.evaluate(() => window.acmaBasligi), "Projenin çizimini gösterin: cizim.ncz");
    await answer({ cizimYeri: `C:\\Projeler\\${file}` });
    await open();
    await page.getByRole("status").getByText(/^Çizim, proje kaydedildikten sonra değişmiş/).waitFor();
    assert.equal(await header.innerText(), "tasinan.pegax");
    await answer({ sonraki: `C:\\Projeler\\${file}` });
    await open();
    await page.waitForFunction((n) => document.querySelector(".files .file")?.innerText === n, `${basename(file)} (içe aktarıldı)`);
  }

  // hata iletisi; açık çizim kaybolmaz
  await page.evaluate(() => (window.sonraki = "bozuk.dxf"));
  await choose("Aç…");
  await page.getByRole("alert").getByText(/^DWG R11\/R12 sürümü okunamıyor/).waitFor();
  // "okunuyor…" yazısı iletiden bir kare sonra kalkar
  await page.waitForFunction(() => !document.querySelector(".files .file").innerText.includes("okunuyor"));
  assert.equal(await page.locator(".files .file").innerText(), `${basename(file)} (içe aktarıldı)`);

  // farklı kaydet: önerilen ad asıl dosyadan ayrı; sonuç, kayıp nesne ve hata iletileri
  const saveAs = async (path) => {
    // biçime sığmayan katman adları kayıttan önce sorulur
    await page.evaluate((p) => ((window.kayitYolu = p), (window.cevap = "Kaydet")), path);
    await choose("Çizimi farklı kaydet…");
  };
  await saveAs(null); // vazgeçildi: hata iletisi olduğu gibi kalır
  assert.ok(await page.getByRole("alert").isVisible());
  assert.equal(await page.evaluate(() => window.onerilen), `C:\\Projeler\\${file.replace(/\.[^.]*$/, "")}${/\.ncz$/i.test(file) ? "-plus.ncz" : "-2000.dwg"}`);
  await saveAs("C:\\x\\eksik.dwg");
  const status = page.getByRole("status").filter({ hasText: "kaydedildi" });
  await status.getByText(/^1\s234 nesne yazıldı\. 5 nesne yazılamadı/).waitFor();
  assert.equal(await page.getByRole("alert").count(), 0);
  await shot("kayit");
  await page.evaluate(() => (window.kayitYolu = "tam.dwg"));
  await page.keyboard.press("Control+Shift+s");
  await status.getByText("1 234 nesne yazıldı.", { exact: true }).waitFor();
  await saveAs("proje.ncz");
  await status.getByText("1 234 nesne yazıldı. 7 taramanın deseni NCZ için çok sık; yalnız sınırları yazıldı.", { exact: true }).waitFor();
  await saveAs("dolu.dwg");
  await page.getByRole("alert").getByText("Dosya yazılamadı: disk dolu").waitFor();
  assert.equal(await page.locator(".files .file").innerText(), `${basename(file)} (içe aktarıldı)`);

  const used = await drawn();
  // çizim ve düzenleme: boş çizimde araçlar, koordinat girişi, yakalama, seçim, geri alma, proje
  {
    const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
    const state = () => ask({ cmd: "edit", request: { cmd: "state" } });
    const all = async () => ask({ cmd: "edit", request: { cmd: "all", visible: (await state()).layers.map(() => true) } });
    const info = async (ids) => ask({ cmd: "edit", request: { cmd: "info", ids } });
    const edit = page.getByRole("complementary", { name: "Özellikler", exact: true });
    const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
    const command = page.getByLabel("Komut satırı", { exact: true });
    /** Aracı komut satırından seçer. */
    const tool = async (n) => {
      await command.fill(n);
      await page.keyboard.press("Enter");
      await command.blur();
    };
    const type = async (s) => {
      await command.fill(s);
      await page.keyboard.press("Enter");
    };
    /** `count`. değişiklik ekrana gelsin. */
    const settled = async (count) => {
      for (let k = 0; (await page.evaluate(() => window.cizilenDuzen ?? 0)) !== count; k++) {
        assert.ok(k < 100, `düzenleme ${count} gelmedi: ${await edit.getByRole("status").allInnerTexts()}`);
        await page.waitForTimeout(30);
      }
      await page.waitForTimeout(80);
    };
    await answer({ cevap: "Kaydetmeden devam et" });
    await choose("Yeni");
    await page.waitForFunction(() => document.querySelector(".files .file")?.innerText === "adsız");
    await edit.waitFor();
    assert.equal(await ink(), 0);
    let n = 0;
    // yazılan koordinatlar: mutlak, göreli, kutupsal (derece ve grad), imleç yönünde uzunluk
    await tool("Polyline");
    for (const s of ["500000,4400000", "@40,0", "@30<90", "@40<300g"]) await type(s);
    assert.equal(await ink() > 50, true, "taslak görünmüyor");
    await page.locator(".stage").focus().catch(() => {});
    await command.blur();
    await page.keyboard.press("c");
    await settled(++n);
    let [parcel] = await all();
    let got = await info([parcel]);
    assert.ok(Math.abs(got.area - 1200) < 1e-6 && Math.abs(got.length - 140) < 1e-6 && got.single.closed, JSON.stringify(got));
    await mark.waitFor();
    // ekran ↔ dünya, bütün çizim görünürken
    const stage = await page.locator(".stage").boundingBox();
    const [m0, m1] = [[stage.x + 100, stage.y + 100], [stage.x + 400, stage.y + 300]];
    let [w, k] = [[], 1];
    const showAll = async () => {
      await choose("Tümünü göster");
      await page.waitForTimeout(100);
      w = [];
      for (const m of [m0, m1]) {
        await page.mouse.move(...m);
        w.push(await cursor());
      }
      k = (m1[0] - m0[0]) / (w[1][0] - w[0][0]);
    };
    await showAll();
    const at = (x, y) => [m0[0] + (500000 + x - w[0][0]) * k, m0[1] - (4400000 + y - w[0][1]) * k];
    const click = async (x, y, off = 0, more) => {
      const [a, b] = at(x, y);
      await page.mouse.move(a + off, b + off);
      await page.mouse.click(a + off, b + off, more);
      await page.waitForTimeout(60);
    };
    // köşegen: uca yakın tıklanınca tam köşe yakalanır
    await tool("Polyline");
    await click(0, 0, 4);
    await click(40, 30, -4);
    await page.mouse.move(...at(20, 0).map((v, i) => v + 3 * i));
    await page.waitForTimeout(100);
    await shot("cizim-taslak");
    await page.mouse.click(...at(20, 10), { button: "right" });
    await settled(++n);
    const diagonal = (await all()).find((i) => i !== parcel);
    got = await info([diagonal]);
    assert.ok(Math.abs(got.length - 50) < 1e-9, `yakalama: ${got.length}`);
    // daire, budama: parselin içindeki yarı köşegen silinir
    await tool("Daire");
    await click(20, 15); // kesişim yok; orta noktayı yakalar
    await type("5");
    await settled(++n);
    await tool("Kırp");
    await click(20 - 1.6, 15 - 1.2);
    await settled(++n);
    const cut = await info(await all());
    assert.equal(cut.count, 4, "budama köşegeni ikiye bölmeli");
    await shot("cizim-buda");
    await page.keyboard.press("Control+z");
    await settled(++n);
    assert.equal((await info(await all())).count, 3);
    await page.keyboard.press("Control+y");
    await settled(++n);
    // pencere: soldan sağa içindekiler, sağdan sola değenler
    await page.keyboard.press("Escape");
    const drag = async (a, b) => {
      await page.mouse.move(...a);
      await page.mouse.down();
      await page.mouse.move(...b, { steps: 4 });
      await page.mouse.up();
      await page.waitForTimeout(100);
    };
    const count = () => edit.getAttribute("data-count");
    // seçim yanıtı yük altında gecikebilir: beklenen sayı süre dolana dek yoklanır
    const counted = async (n) => {
      for (let k = 0; k < 50 && (await count()) !== n; k++) await page.waitForTimeout(100);
      assert.equal(await count(), n);
    };
    await drag(at(12, 8), at(28, 22));
    await counted("1");
    assert.equal(await edit.locator("dt", { hasText: "Yarıçap" }).locator("+ dd").innerText(), "5.000 m");
    await drag(at(28, 22), at(12, 8));
    await counted("3");
    // taşıma: önce seçim, sonra iki nokta
    await tool("Taşı");
    await click(20, 15, 20);
    await type("@0,100");
    await settled(++n);
    assert.equal((await info(await all())).count, 4);
    const north = async () => Math.max(...(await ask({ cmd: "edit", request: { cmd: "outline", ids: await all() } })).flat().map((p) => p[1])) - 4400000;
    assert.ok(Math.abs((await north()) - 130) < 1e-6, `taşıma: ${await north()}`);
    await page.locator(".edit h2").first().click();
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+z");
    await settled(++n);
    assert.ok(Math.abs((await north()) - 30) < 1e-6);
    // yazılan yer ekranın dışındaydı, görünüm ona gitti
    await showAll();
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    // katman, nokta ve adın artması
    await page.locator('.ribbontabs [data-tab="home"]').click();
    const layer = page.getByRole("button", { name: /^Geçerli katman/ });
    await layer.click();
    await page.getByLabel("Yeni katman ekle").fill("NİRENGİ");
    await page.keyboard.press("Enter");
    await settled(++n);
    await page.getByRole("button", { name: "Geçerli katman: NİRENGİ" }).waitFor();
    await tool("Nokta");
    await edit.getByLabel("Ad", { exact: true }).fill("P9");
    await edit.getByLabel("Kot (m)", { exact: true }).first().fill("101,5");
    for (const s of ["500010,4400010", "500030;4400010;99,25"]) {
      await type(s);
      await settled(++n);
    }
    assert.equal(await edit.getByLabel("Ad", { exact: true }).inputValue(), "P11");
    const points = [];
    for (const i of await all()) {
      const q = (await info([i])).single;
      if (q.kind === "Point") points.push([q.name, q.vertices[0][2]]);
    }
    assert.deepEqual(points, [["P9", 101.5], ["P10", 99.25]]);
    // yazı
    await tool("Yazı");
    await settled(++n); // iki nokta, komut bitince tek adım oldu
    await edit.getByLabel("Yazı", { exact: true }).first().fill("Ada 101");
    await edit.getByLabel("Yazı yüksekliği").first().fill("3");
    await click(4, 24);
    await settled(++n);
    // tutamakla köşe taşıma: parselin alanı değişir
    await page.keyboard.press("Escape");
    await click(20, 0);
    await counted("1");
    await click(0, 0, 2);
    await type("@-10,0");
    await settled(++n);
    parcel = (await all()).at(-1);
    got = await info([parcel]);
    assert.ok(Math.abs(got.area - 1350) < 1e-6, `köşe taşıma: ${got.area}`);
    // özellik ve etiket
    await edit.getByLabel("Renk").selectOption("Sarı");
    await settled(++n);
    await edit.getByText("Değiştir", { exact: true }).click();
    await edit.getByRole("button", { name: "Alan yaz" }).click();
    await settled(++n);
    await edit.getByRole("button", { name: "Kenar uzunlukları" }).click();
    await settled(++n);
    assert.equal((await info(await all())).kinds.Text, 6);
    assert.equal(await page.locator("aside li").filter({ hasText: "NİRENGİ" }).locator("small, span").last().innerText(), "8");
    await showAll();
    await shot("cizim");
    assert.equal(await edit.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
    // ölçme
    await tool("Mesafe");
    await click(0, 30);
    await click(40, 30);
    await page.mouse.move(...at(40, 0));
    await page.waitForFunction((v) => document.querySelector(".command output").value === v, "30.000 m · 200.0000 g · toplam 70.000 m · Alan 600.00 m²");
    await shot("cizim-olcme");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await page.mouse.move(stage.x + 5, stage.y + 5);
    await page.waitForTimeout(100);
    // silme ve geri alma; açık çizim olmadan proje
    const before = await ink();
    const total = (await info(await all())).count;
    await page.keyboard.press("Control+a");
    await page.waitForTimeout(100);
    assert.equal(await count(), String(total));
    await page.keyboard.press("Delete");
    await settled(++n);
    const rest = await inkOf((v) => v === 0);
    assert.equal(rest, 0, `silinenler görünüyor; seçili ${await count()}`);
    await page.keyboard.press("Control+z");
    await settled(++n);
    assert.ok(Math.abs((await inkOf((v) => Math.abs(v - before) < before / 50)) - before) < before / 50, "geri alma");
    await answer({ kayitYolu: "C:\\x\\yeni.pegax" });
    await choose("Projeyi kaydet");
    await page.getByRole("button", { name: "Kapat", exact: true }).click();
    assert.equal(await mark.count(), 0);
    assert.equal(await page.locator(".files .file").innerText(), "yeni.pegax");
    const kept = await info(await all());
    // açık çizimi düzenleme: silinen ekrandan kalkar, geri gelir; projeyle saklanır
    await answer({ sonraki: `C:\\Projeler\\${file}` });
    await choose("Aç…");
    await page.waitForFunction((n) => document.querySelector(".files .file")?.innerText === n, `${basename(file)} (içe aktarıldı)`);
    await page.evaluate(() => (window.cizilenDuzen = 0));
    const whole = await ink();
    await page.keyboard.press("Control+a");
    await page.waitForFunction(() => document.querySelector(".edit").dataset.count !== "0");
    await page.keyboard.press("Delete");
    await settled(1);
    // kilitli katmandakiler kalır
    const locked = (await state()).layers.flatMap((l, i) => (l.locked ? [i] : []));
    const open = await ask({ cmd: "edit", request: { cmd: "all", visible: (await state()).layers.map((l) => l.visible && !l.locked) } });
    assert.equal(open.length ?? open.ids?.length, 0, "dosyadan gelen nesneler silinmedi");
    if (locked.length) assert.ok((await inkOf((v) => v < whole)) < whole);
    else assert.equal(await inkOf((v) => v === 0), 0, "silinenler görünüyor");
    await page.keyboard.press("Control+z");
    await settled(2);
    assert.equal(await inkOf((v) => v === whole), whole, "geri alınca aynı görüntü gelmeli");
    await answer({ sonraki: "C:\\x\\yeni.pegax" });
    await choose("Aç…");
    await page.waitForFunction(() => document.querySelector(".files .file")?.innerText === "yeni.pegax");
    await page.waitForTimeout(200);
    assert.deepEqual(await info(await all()), kept);
    assert.ok((await ink()) > 500, "açılan yeni çizim görünmüyor");
    assert.equal(await mark.count(), 0);
  }
  await modules({ page, file, ask, projectFile, readProject, writeProject, shot });
  // otomatik kayıt ve kurtarma: sayfa yeniden yüklenince çalışma ancak diskteki kopyadan geri gelir
  {
    const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
    const first = page.locator("aside li input").first();
    const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
    const list = page.getByRole("region", { name: "Kurtarılabilir çalışma" });
    const header = async (text) => page.waitForFunction((n) => document.querySelector(".files .file")?.innerText.replace(/^•\s*/, "") === n, text);
    // arkada kalan kaydedilmemiş sekmeler kapanınca kopyaları da gider
    await answer({ cevap: "Kaydetmeden devam et" });
    for (let k = 0; !(await page.locator(".empty").count()); k++) {
      assert.ok(k < 20, "sekmeler kapanmadı");
      await page.keyboard.press("Control+w");
      await page.waitForTimeout(200);
    }
    await until((c) => !c.length, "önceki kopyalar");
    await answer({ cevap: "Kaydetmeden devam et", sonraki: "C:\\x\\genel.pegax" });
    await choose("Aç…");
    await header("genel.pegax");
    // yazılamazsa bir kez söylenir, sonraki değişiklikte yeniden denenir
    await answer({ diskDolu: true });
    await first.click();
    await page.getByRole("alert").getByText("Dosya yazılamadı: disk dolu").waitFor();
    assert.match(await page.getByRole("alert").innerText(), /Otomatik kayıt yapılamadı/);
    await page.getByRole("button", { name: "Kapat", exact: true }).click();
    await answer({ diskDolu: false });
    await page.getByRole("button", { name: "Tümünü kapat" }).click();
    await until((c) => c.length === 1 && Object.values(c[0].layers).every((v) => !v), "yeniden deneme");
    // kaydedince kopya silinir
    await page.keyboard.press("Control+s");
    await until((c) => !c.length, "kayıttan sonra");
    await first.click();
    await until((c) => c.length === 1, "ikinci kopya");
    const copy = copies()[0];

    await page.reload();
    await list.waitFor();
    assert.match(await list.innerText(), /genel\.pegax/);
    assert.equal(await list.getByRole("listitem").count(), 1);
    await shot("kurtarma");
    // silme sorulur; vazgeçilir. Çizim açılamazsa kopya yerinde kalır
    await list.getByRole("button", { name: "Sil" }).click();
    await page.waitForFunction(() => window.soruldu === 1);
    await answer({ cizimBozuk: true });
    await list.getByRole("button", { name: "Kurtar" }).click();
    await page.getByRole("alert").getByText("Dosya okunamadı: ağ yok").waitFor();
    assert.deepEqual(copies(), [copy]);
    await answer({ cizimBozuk: false });
    await list.getByRole("button", { name: "Kurtar" }).click();
    await page.getByRole("status").getByText(/^Çalışma henüz projeye kaydedilmedi/).waitFor();
    await header("genel.pegax");
    assert.ok(await mark.isVisible());
    const on = await page.locator("aside li input:checked").count();
    assert.equal(on, 1, "kurtarılan katmanlar");
    assert.ok(await first.isChecked());
    assert.deepEqual(copies(), [copy]);
    await shot("kurtarildi");
    // kurtarılan çalışma sürer, aynı kopya güncellenir
    await page.getByRole("button", { name: "Tümünü aç" }).click();
    // dosyadaki donuk katman topluca açılınca çözülmez
    await until((c) => c.length === 1 && Object.entries(c[0].layers).every(([n, v]) => v || n === "Layer_Freeze"), "süren çalışma");
    // aynı dosya yeniden açılınca, az önce bırakılan kendi çalışması önerilmez
    await answer({ cevap: "Kaydetmeden devam et", sonraki: "C:\\x\\genel.pegax" });
    const asked = await page.evaluate(() => window.soruldu);
    await choose("Aç…");
    await until((c) => !c.length, "bırakılan");
    assert.equal(await page.evaluate(() => window.soruldu), asked + 1);
    assert.equal(await mark.count(), 0);
    await page.getByRole("button", { name: "Tümünü aç" }).click();
    await until((c) => c.length === 1, "çift tıklamadan önce");

    // çift tıklama: çöken çalışma sorulur. Kayıtlı hali açılınca kopya durur, kurtarılınca çalışma gelir
    const doubleClick = async () => {
      await page.evaluate(() => sessionStorage.setItem("baslangic", "c:/X/genel.pegax"));
      await page.reload();
    };
    await doubleClick();
    await header("genel.pegax");
    assert.equal(await page.evaluate(() => window.soruldu), 1);
    assert.equal(await mark.count(), 0);
    assert.equal(copies().length, 1);
    await page.addInitScript(() => (window.cevap ??= "Kurtar"));
    await doubleClick();
    await page.getByRole("status").getByText(/^Çalışma henüz projeye kaydedilmedi/).waitFor();
    assert.ok(await mark.isVisible());
    assert.equal(await page.locator("aside li input:not(:checked)").count(), await page.locator("aside li .frozen").count());
    // sorulup bırakılınca, pencere kapanmadan kopya silinir
    await answer({ cevap: "Kaydetmeden devam et" });
    await page.evaluate(() => window.dinleyen({ event: "tauri://close-requested", id: 1 }));
    await page.waitForFunction(() => window.kapandi);
    assert.equal(copies().length, 0);
    await page.reload();
    await page.getByText("Açık çizim yok").waitFor();
    await page.waitForTimeout(300);
    assert.equal(await list.count(), 0);
  }

  assert.deepEqual(problems, []);
  console.log(`✓ arayüz (${engine} → ${used}, ${file}): ${full} piksel; açma, koordinat, yakınlaştırma, kaydırma, katman, arazi (${choices.length} kaynak: düzeltme, kesit, hacim, yol), koordinat sistemi, proje, hata iletisi, kaydetme, çizim ve düzenleme, kurtarma`);
} catch (e) {
  if (shots) await page.screenshot({ path: join(shots, `${engine}-hata.png`) });
  console.error(problems);
  throw e;
} finally {
  await stop();
}
