/**
 * Arayüz uçtan uca testi: gerçek çizim → Rust çekirdeği → ikili tampon → derlenmiş arayüz (Chromium).
 * Yalnız Tauri IPC'si taklit edilir. Önce: npm run build ve cargo build --release -p pegax-io -p pegax-terrain --example ekran --example arazi
 * CIZICI=webgpu: WebGPU ile çizilmeli. CIZICI=otomatik: WebGPU denenir, koparsa uygulama WebGL2 ile sürdürmeli
 * (CI makinesinin yazılım ekran kartında WebGPU çöküyor). EKRAN=<klasör> verilirse ekran görüntüleri yazılır.
 */
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { terrain } from "./app-arazi.mjs";
import { layersOpen, menu, start } from "./ortam.mjs";

const root = join(import.meta.dirname, "../..");
const file = process.env.DOSYA ?? "RÖLEVE VE ÖLÇÜ KROKİSİ.dxf";
const engine = process.env.CIZICI ?? "webgl2";
const port = Number(process.env.PORT) || (engine !== "webgl2" ? 4178 : 4179);
const shots = process.env.EKRAN;

const env = await start({ file, engine, port, viewport: { width: 1280, height: 800 }, scale: shots ? 2 : 1 });
const { page, problems, ask, copies, until, projectFile, readProject, writeProject, stop } = env;
try {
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

  // arazi ve yol
  const sources = await terrain({ env, file, root, choose, ink, cursor, shot });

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
  console.log(`✓ arayüz (${engine} → ${used}, ${file}): ${full} piksel; açma, koordinat, yakınlaştırma, kaydırma, katman, arazi (${sources} kaynak: düzeltme, kesit, hacim, yol), koordinat sistemi, proje, hata iletisi, kaydetme, çizim ve düzenleme, kurtarma`);
} catch (e) {
  if (shots) await page.screenshot({ path: join(shots, `${engine}-hata.png`) });
  console.error(problems);
  throw e;
} finally {
  await stop();
}
