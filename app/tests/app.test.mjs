/**
 * Arayüz uçtan uca testi: gerçek çizim → Rust çekirdeği → ikili tampon → derlenmiş arayüz (Chromium).
 * Yalnız Tauri IPC'si taklit edilir. Önce: npm run build ve cargo build --release -p pegax-io -p pegax-terrain --example ekran --example arazi
 * CIZICI=webgpu: WebGPU ile çizilmeli. CIZICI=otomatik: WebGPU denenir, koparsa uygulama WebGL2 ile sürdürmeli
 * (CI makinesinin yazılım ekran kartında WebGPU çöküyor). EKRAN=<klasör> verilirse ekran görüntüleri yazılır.
 */
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createReadStream, existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { createInterface } from "node:readline";
import { chromium } from "playwright";
import { preview } from "vite";
import { modules } from "./moduller.mjs";

const root = join(import.meta.dirname, "../..");
const file = process.env.DOSYA ?? "RÖLEVE VE ÖLÇÜ KROKİSİ.dxf";
const engine = process.env.CIZICI ?? "webgl2";
const port = Number(process.env.PORT) || (engine !== "webgl2" ? 4178 : 4179);
const shots = process.env.EKRAN;

const bin = join(mkdtempSync(join(tmpdir(), "pegax-")), "a.bin");
execFileSync(join(root, "target/release/examples/ekran"), [join(root, "testdata", file), bin]);

// arazi hesapları Rust çekirdeğinden gelir: satır başına bir istek, bir yanıt
const terrain = spawn(join(root, "target/release/examples/arazi"), [join(root, "testdata", file), join(dirname(bin), "kurtarma")], { stdio: ["pipe", "pipe", "inherit"] });
const replies = createInterface({ input: terrain.stdout })[Symbol.asyncIterator]();
let queue = Promise.resolve();
const ask = (q) => (queue = queue.then(async () => (terrain.stdin.write(`${JSON.stringify(q)}\n`), JSON.parse((await replies.next()).value))));

const drawing = {
  name: "cizim",
  configurePreviewServer: (s) => void s.middlewares.use("/__cizim", (_, res) => createReadStream(bin).pipe(res)),
};
const server = await preview({ root: join(root, "app"), preview: { port }, plugins: [drawing] });
const crash = ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-webgpu-adapter=swiftshader"]; // ilk karede kopar
const args = engine === "otomatik" ? crash : engine === "webgpu" ? ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-vulkan=swiftshader", "--use-angle=vulkan", "--use-webgpu-adapter=swiftshader"] : ["--use-gl=angle", "--use-angle=swiftshader"];
const browser = await chromium.launch({ args });
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: shots ? 2 : 1 });
  const problems = [];
  page.on("pageerror", (e) => problems.push(String(e)));
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
  await page.exposeFunction("arazi", ask);
  await page.exposeFunction("landxmlYaz", (args) => ask({ ...args, cmd: "save", path: projectFile(args.path) }));
  // proje dosyaları gerçekten yazılır ve okunur (Rust); C:\x\ad.pegax geçici klasördeki ad.pegax'tır
  const projectFile = (path) => join(dirname(bin), path.split(/[\\/]/).pop());
  await page.exposeFunction("proje", async (cmd, args) => {
    const r = await ask({ ...args, cmd, ...(args.path && { path: projectFile(args.path) }) });
    return cmd === "projectSave" ? args.path : r;
  });
  // modüllerin yazdığı dosyalar da geçici klasöre gider
  await page.exposeFunction("gorev", (q) => ask({ cmd: "task", task: { ...q, ...(q.path && { path: projectFile(q.path) }), ...(q.job?.path && { job: { ...q.job, path: projectFile(q.job.path) } }) } }));
  /** Diskteki kurtarma kopyaları. */
  const copies = () => {
    const dir = join(dirname(bin), "kurtarma");
    return existsSync(dir) ? readdirSync(dir).filter((n) => /^\d.*\.pegax$/.test(n)).map((n) => JSON.parse(readFileSync(join(dir, n), "utf8"))) : [];
  };
  const until = async (ok, what) => {
    for (let k = 0; !ok(copies()); k++) {
      assert.ok(k < 100, `${what}: ${JSON.stringify(copies()).slice(0, 300)}`);
      await page.waitForTimeout(100);
    }
  };
  await page.exposeFunction("araziTampon", async (cmd, more) => {
    const path = `${bin}.arazi`;
    await ask({ cmd, path, ...more });
    return readFileSync(path).toString("base64");
  });
  await page.addInitScript(
    ([engine, file]) => {
      localStorage.setItem("cizici", engine);
      window.sonraki = `C:\\Projeler\\${file}`;
      Object.defineProperty(navigator, "clipboard", { value: { writeText: async (s) => void (window.pano = s) } });
      // tuval son temizlendiğinden beri çizilen çizgilerin renkleri
      const { clearRect, stroke } = CanvasRenderingContext2D.prototype;
      Object.assign(CanvasRenderingContext2D.prototype, {
        clearRect(...a) { this.cizilen = []; clearRect.apply(this, a); },
        stroke(...a) { (this.cizilen ??= []).push(this.strokeStyle); stroke.apply(this, a); },
      });
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "main" } },
        transformCallback: (f) => ((window.dinleyen = f), 1),
        invoke: async (cmd, args) => {
          if (cmd === "plugin:event|listen") return args.event === "tauri://close-requested" ? 1 : 0;
          if (cmd === "plugin:event|unlisten") return;
          if (cmd === "plugin:window|destroy") return void (window.kapandi = true);
          if (cmd === "plugin:dialog|message") return (window.soruldu = (window.soruldu ?? 0) + 1), window.cevap;
          if (cmd === "plugin:dialog|open") return (window.acmaBasligi = args.options.title), args.options.title ? window.cizimYeri : window.sonraki;
          if (cmd === "startup_file") {
            const path = sessionStorage.getItem("baslangic");
            sessionStorage.removeItem("baslangic");
            return path;
          }
          if (cmd === "project_save") return window.proje("projectSave", args);
          if (cmd === "project_restore") return window.proje("projectRestore", args);
          if (cmd.startsWith("recovery_")) {
            if (cmd === "recovery_write" && window.diskDolu) throw { code: "save_io", detail: "disk dolu" };
            const r = await window.proje(cmd.replace(/_(.)/, (_, c) => c.toUpperCase()), args ?? {});
            if (r.code) throw r;
            return r;
          }
          if (cmd === "project_open") {
            const r = await window.proje("projectOpen", args);
            if (r.code) throw r;
            return r;
          }
          if (cmd === "plugin:dialog|save") return (window.onerilen = args.options.defaultPath), window.kayitYolu;
          if (cmd === "save_drawing") {
            if (args.path.includes("dolu")) throw { code: "save_io", detail: "disk dolu" };
            return { written: 1234, dropped: args.path.includes("eksik") ? 5 : 0, outlined: args.path.endsWith(".ncz") ? 7 : 0 };
          }
          if (cmd === "crs_list")
            return [[5254, "ITRF96 TM30", "Türkiye"], [32635, "WGS84 UTM 35N", ""], [2320, "ED50 / TM30", "Türkiye"], ...Array.from({ length: 150 }, (_, i) => [9000 + i, `Deneme ${i}`, "Utopya"])];
          if (cmd === "locate") {
            window.istek = (window.istek ?? 0) + 1;
            window.suren = (window.suren ?? 0) + 1;
            window.enCok = Math.max(window.enCok ?? 0, window.suren);
            await new Promise((r) => setTimeout(r, 30));
            window.suren--;
            window.son = args;
            return args.epsg === 2320 ? null : { lat: 39.5, lon: 30.25, inside: args.epsg === 5254, undulation: 37.456, model: "TG-20" };
          }
          if (cmd === "terrain_choices") return window.arazi({ cmd: "choices" });
          if (cmd === "terrain_at") return window.arazi({ cmd: "at", ...args });
          if (cmd === "terrain_pick") return window.arazi({ cmd: "pick", ...args });
          if (cmd === "drawing_notes") return window.arazi({ cmd: "notes" });
          if (cmd === "landxml_routes") {
            const r = await window.arazi({ cmd: "routes", path: args.path });
            if (r.code) throw r;
            return r;
          }
          if (cmd === "terrain_save" && args.path.endsWith(".xml")) return window.landxmlYaz(args);
          if (cmd === "terrain_save") return (window.kaydedilen = args.path), (window.yolKaydi = args.road), { written: 3000, dropped: 0, outlined: 0 };
          if (cmd === "terrain_overlay" || cmd === "terrain_sections" || cmd === "terrain_road")
            return Uint8Array.from(atob(await window.araziTampon(cmd.slice(8))), (c) => c.charCodeAt(0)).buffer;
          if (cmd === "terrain_update") {
            (window.ayarlar ??= []).push(args.settings);
            await new Promise((r) => setTimeout(r, window.gecikme ?? 0));
            return window.arazi({ cmd: "update", settings: args.settings });
          }
          const buffer = async (cmd, more) => Uint8Array.from(atob(await window.araziTampon(cmd, more)), (c) => c.charCodeAt(0)).buffer;
          if (cmd === "edit") {
            const r = await window.arazi({ cmd: "edit", request: args.request });
            if (r?.code === "edit") throw r;
            return r;
          }
          if (cmd === "show_output") return void (window.gosterilen = args.path);
          if (cmd === "task") {
            const r = await window.gorev(args.task);
            if (r?.code) throw r;
            return r;
          }
          if (cmd === "edit_view") {
            const b = await buffer("view", { redraw: args.redraw });
            window.cizilenDuzen = (window.cizilenDuzen ?? 0) + 1;
            return b;
          }
          if (cmd !== "open_drawing") throw new Error(cmd);
          if (args.path === null) return buffer("blank");
          if (window.cizimBozuk) throw { code: "io", detail: "ağ yok" };
          if (args.path === "bozuk.dxf") throw { code: "dwg_version", detail: "R11/R12" };
          await window.arazi({ cmd: "open" });
          return (await fetch("/__cizim")).arrayBuffer();
        },
      };
    },
    [engine, file],
  );
  if (process.env.AYRINTI) page.on("console", (m) => console.log(m.type(), m.text()));
  await page.goto(`http://localhost:${port}`);
  const changes = { overlayChanged: 0, sectionsChanged: 0, roadChanged: 0 };
  const footer = page.locator("footer");
  const shot = (n) => shots && page.screenshot({ path: join(shots, `${engine}-${n}.png`) });
  /** Tuvalin (yazısız) zeminden farklı piksel sayısı. */
  const ink = async () => {
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    const png = (await page.locator(".canvas").screenshot()).toString("base64");
    return page.evaluate(async (b64) => {
      const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
      const c = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
      c.drawImage(bmp, 0, 0);
      const p = c.getImageData(0, 0, bmp.width, bmp.height).data;
      let n = 0;
      for (let i = 0; i < p.length; i += 4) if (Math.abs(p[i] - 0x11) + Math.abs(p[i + 1] - 0x14) + Math.abs(p[i + 2] - 0x17) > 30) n++;
      return n;
    }, png);
  };
  const cursor = async () => (await page.locator("footer output").allInnerTexts()).slice(0, 2).map(Number);

  await page.getByRole("heading", { name: "Açık çizim yok" }).waitFor();
  await shot("bos");
  await page.keyboard.press("Control+o");
  await page.locator("aside li").first().waitFor();
  await footer.getByText({ webgpu: "WebGPU", webgl2: "WebGL2", otomatik: /WebGPU|WebGL2/ }[engine]).waitFor();
  // WebGPU ilk karelerden sonra kopabilir: geçiş olacaksa bitmesi beklenir (olmazsa WebGPU ile sürer)
  if (engine === "otomatik") await footer.getByText("WebGL2").waitFor({ timeout: 5000 }).catch(() => {});
  assert.equal(await page.locator("header .file").innerText(), basename(file));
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
    await page.waitForFunction((w) => [...document.querySelectorAll("footer output")].slice(2).map((o) => o.value).join(" ") === w, want);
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
  assert.equal(await pick.innerText(), "ED50 / TM30");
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
  assert.equal(await pick.innerText(), "WGS84 UTM 35N");
  await page.mouse.move(700, 450);
  await place("39.50000000° 30.25000000° 37.46 m (TG-20)");
  assert.ok(await footer.getByText("alan dışı").isVisible());
  assert.equal(await page.evaluate(() => localStorage.getItem("koordinatSistemi")), "32635");
  await pick.blur();
  // dar pencerede uzun durum çubuğu çizim alanını taşırmaz
  await page.setViewportSize({ width: 800, height: 800 });
  assert.equal(await page.locator(".stage").evaluate((e) => e.getBoundingClientRect().right), 800);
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
  await page.getByRole("button", { name: "Arazi" }).click();
  if (!choices.length) await panel.getByText(/^Bu çizimde yüzey kaynağı yok/).waitFor();
  else {
    await page.getByRole("button", { name: "Tümünü kapat" }).click();
    await panel.getByText("Plan alanı").waitFor();
    await ready();
    const area = await row("Plan alanı");
    const report = await ask({ cmd: "update", settings: { ground: choices[0].source, breaklines: true } });
    assert.equal(area, `${report.surface.area.toLocaleString("tr", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} m²`);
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
    assert.equal(await row("Dolgu"), "0,0 m³");
    assert.notEqual(await row("Kazı"), "0,0 m³");
    await shot("arazi");
    // imleçte kot: yüzeyin üstünde bir yer aranır
    const stage = await page.locator(".stage").boundingBox();
    const heights = [];
    for (let i = 1; i < 60; i++) {
      await page.mouse.move(stage.x + (stage.width * (i % 10)) / 10, stage.y + (stage.height * i) / 60);
      await page.waitForTimeout(15);
      heights.push(await panel.locator("output").first().innerText());
    }
    const seen = heights.filter((h) => h !== "–").map((h) => Number(h.replace(/[^\d,-]/g, "").replace(",", ".")));
    assert.ok(seen.length && seen.every((z) => z >= report.surface.zMin - 0.001 && z <= report.surface.zMax + 0.001), `imleç kotu: ${heights}`);
    // düzeltme: imlecin altındaki köşenin kotu; hacim yenilenir, Ctrl+Z geri alır
    await page.evaluate(() => (window.gecikme = 0));
    const [m0, m1] = [[stage.x + 100, stage.y + 100], [stage.x + 500, stage.y + 400]];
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
    const tr = (n, d) => n.toLocaleString("tr", { minimumFractionDigits: d, maximumFractionDigits: d, useGrouping: false });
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
    await page.mouse.click(chart.x + chart.width * 0.7, chart.y + 60);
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
    await page.getByRole("status").getByText("3.000 nesne yazıldı.").waitFor();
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
      const shown = (v, digits, unit) => `${v.toLocaleString("tr", { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${unit}`;
      assert.equal(await row("Yol boyu"), shown(road.length, 2, "m"));
      assert.equal(await row("Kazı"), shown(road.cut, 1, "m³"));
      assert.equal(await row("Dolgu"), shown(road.fill, 1, "m³"));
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
        assert.equal(await row("Sıyırma"), shown(stripped.strip, 1, "m³"));
        assert.equal(await row("Sıyırma alanı"), shown(stripped.cross.strip, 2, "m²"));
        await page.getByRole("region", { name: /^En kesit/ }).getByText("Sıyrılmış", { exact: true }).waitFor();
        const corners = async () => (await roadCross.locator("path").first().getAttribute("d")).match(/[ML]/g).length;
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
        assert.ok((await corners()) >= plain);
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
          const text = (v) => String(Math.round(v * 1e6) / 1e6).replace(".", ",");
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
          await page.getByRole("region", { name: /^En kesit, 17\+\d{3},\d\d = 1[67]\+\d{3},\d\d/ }).waitFor();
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
      await page.getByRole("button", { name: "Boy kesit" }).click();
      // some noktası taşıma
      await panel.getByRole("button", { name: "Some noktası taşı" }).click();
      const p0 = (await sent()).pis[1];
      await page.mouse.click(near[0], near[1] + 8);
      await page.mouse.click(near[0] + 4, near[1] + 14);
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
      await page.getByRole("status").getByText("3.000 nesne yazıldı.").waitFor();
      assert.match(await page.evaluate(() => window.onerilen), /-yol\.(dwg|ncz)$/);
      assert.equal(await page.evaluate(() => window.yolKaydi), true);
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      // proje: kayıt, kaydedilmemiş değişiklik uyarısı, geri açılınca aynı ayarlar ve aynı sonuç
      const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
      await mark.waitFor();
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş.pegax"));
      await page.keyboard.press("Control+s");
      await page.getByRole("status").getByText(/^Çizim dosyasını silmeyin/).waitFor();
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      assert.equal(await page.evaluate(() => window.onerilen), `C:\\Projeler\\${file.replace(/\.[^.]*$/, "")}.pegax`);
      assert.equal(await page.locator("header .file").innerText(), `iş.pegax — ${file}`);
      assert.equal(await mark.count(), 0);
      await shot("proje");
      // farklı adla: eski dosya kalır, sonraki kayıt yenisine gider
      const first = readFileSync(projectFile("iş.pegax"), "utf8");
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş 2.pegax"));
      await page.getByRole("button", { name: "Projeyi farklı adla kaydet…" }).click();
      await page.getByRole("status").getByText(/^Çizim dosyasını silmeyin/).waitFor();
      await page.getByRole("button", { name: "Kapat", exact: true }).click();
      assert.equal(await page.evaluate(() => window.onerilen), "C:\\x\\iş.pegax");
      assert.equal(await page.locator("header .file").innerText(), `iş 2.pegax — ${file}`);
      assert.equal(readFileSync(projectFile("iş.pegax"), "utf8"), first);
      assert.equal(readFileSync(projectFile("iş 2.pegax"), "utf8"), first);
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\iş.pegax"));
      await page.keyboard.press("Control+Alt+s");
      await page.getByRole("status").getByText(/^Çizim dosyasını silmeyin/).waitFor();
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
      assert.deepEqual(copies()[0].terrain.settings, await page.evaluate(() => window.ayarlar.at(-1)));
      assert.equal(copies()[0].recovery.file, "C:\\x\\iş.pegax");
      assert.equal(readFileSync(projectFile("iş.pegax"), "utf8"), project);
      await page.evaluate(() => ((window.cevap = "Vazgeç"), (window.sonraki = "C:\\x\\iş.pegax")));
      const opens = await page.evaluate(() => window.ayarlar.length);
      await page.getByRole("button", { name: "Aç", exact: true }).click();
      await page.waitForFunction(() => window.soruldu === 1);
      await page.evaluate(() => window.dinleyen({ event: "tauri://close-requested", id: 1 }));
      assert.deepEqual(await page.evaluate(() => [window.soruldu, !!window.kapandi, window.ayarlar.length]), [2, false, opens]);
      await page.evaluate(() => (window.cevap = "Kaydetmeden devam et"));
      await page.getByRole("button", { name: "Tümünü aç" }).click();
      await page.getByRole("button", { name: "Aç", exact: true }).click();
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
      assert.ok(await routes.getByRole("button", { name: /Yarım klotoid.*0\+090,00 yerindeki klotoid/ }).isDisabled());
      assert.ok(await routes.getByRole("button", { name: /Yumurta/ }).isEnabled());
      assert.ok(await routes.getByRole("button", { name: /Bloss.*klotoid değil \(bloss\)/ }).isDisabled());
      assert.equal(await panel.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
      await routes.scrollIntoViewIfNeeded();
      await shot("guzergahlar");
      await routes.getByRole("button", { name: /Ana yol · Kırmızı çizgi/ }).click();
      await routes.waitFor({ state: "detached" });
      assert.equal(await panel.getByLabel("S2 Klotoid (m)").inputValue(), "40");
      assert.equal(await panel.getByLabel("S2 Çıkış (m)").inputValue(), "25");
      assert.deepEqual(await Promise.all([2, 3, 4, 6].map((i) => panel.getByLabel(`S${i} Dever (%)`).inputValue())), ["5,5", "4,25", "", "7"]);
      await page.waitForFunction(() => window.ayarlar.at(-1).road?.pis.length === 7);
      await ready();
      assert.deepEqual((await sent()).pis[1].ls2, 25);
      assert.equal((await sent()).class, kept.road.class, "yolun öbür ayarları değişti");
      if (file === "sentetik.xml") {
        const got = await roadOf();
        assert.deepEqual(got.problems, []);
        await roadLine.waitFor();
        await panel.getByText(/^S2 · sapma 32,41° · teğet [\d,]+ \/ [\d,]+ m$/).waitFor();
        await page.getByRole("button", { name: "Tümünü göster" }).click();
        await shot("landxml-yol");
        // yumurta eğrileri ve başlangıç km'siyle alma
        await importRoute(join(root, "testdata/sentetik.xml"));
        await routes.getByRole("button", { name: /Kavşak kolu/ }).click();
        await page.waitForFunction(() => window.ayarlar.at(-1).road?.start === 12345.678);
        await ready();
        const loop = await roadOf();
        assert.deepEqual([loop.problems, loop.curves.map((c) => [c.r, c.r2].map(Math.round))], [[], [[70, 70], [70, 40], [40, 90]]]);
        assert.equal(await panel.getByLabel("Başlangıç km'si (m)").inputValue(), "12345,678");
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
        await panel.getByText(/^Uyarı Dever azamiden çok: %14,0, en çok %8,0/).first().waitFor();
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
    // panel kapanınca bindirme kalkar, açılınca ayarlarıyla geri gelir
    await page.getByRole("button", { name: "Arazi" }).click();
    assert.equal(await ink(), 0, "bindirme kapanmadı");
    await page.getByRole("button", { name: "Arazi" }).click();
    assert.ok((await ink()) > 500);
    assert.ok(await panel.getByLabel("Üçgenleri göster").isChecked());
    await page.getByRole("button", { name: "Tümünü aç" }).click();
  }
  await page.getByRole("button", { name: "Arazi" }).click();

  // proje, arazisi olsun olmasın: katman ve sistem geri gelir; bozuk dosya, değişmiş ve yeri değişmiş çizim
  {
    const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
    const open = () => page.getByRole("button", { name: "Aç", exact: true }).click();
    const header = page.locator("header .file");
    const first = page.locator("aside li input").first();
    await answer({ cevap: "Kaydetmeden devam et", sonraki: `C:\\Projeler\\${file}`, kayitYolu: "C:\\x\\genel.pegax" });
    await open();
    await page.waitForFunction((n) => document.querySelector("header .file").innerText === n, basename(file));
    const asked = await page.evaluate(() => window.soruldu ?? 0);
    const was = await first.isChecked();
    await first.click();
    await page.getByRole("button", { name: "Projeyi kaydet" }).click();
    await page.getByRole("status").getByText(/^Çizim dosyasını silmeyin/).waitFor();
    await first.click();
    await page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" }).waitFor();
    await answer({ sonraki: "C:\\x\\genel.pegax" });
    await open();
    await page.waitForFunction((was) => document.querySelector("aside li input").checked !== was, was);
    assert.equal(await page.evaluate(() => window.soruldu), asked + 1);
    assert.equal(await page.getByRole("alert").count(), 0);
    const saved = JSON.parse(readFileSync(projectFile("genel.pegax"), "utf8"));
    writeFileSync(projectFile("bozuk.pegax"), "{");
    await answer({ sonraki: "C:\\x\\bozuk.pegax" });
    await open();
    await page.getByRole("alert").getByText(/projesi değil ya da bozuk/).waitFor();
    assert.equal(await header.innerText(), `genel.pegax — ${file}`);
    saved.drawing = { ...saved.drawing, relative: null, path: "D:\\eski\\cizim.ncz", hash: "0" };
    writeFileSync(projectFile("tasinan.pegax"), JSON.stringify(saved));
    await answer({ sonraki: "C:\\x\\tasinan.pegax", cizimYeri: null });
    await open();
    await page.getByRole("alert").getByText("Projenin çizimi bulunamadı: D:\\eski\\cizim.ncz").waitFor();
    assert.equal(await page.evaluate(() => window.acmaBasligi), "Projenin çizimini gösterin: cizim.ncz");
    await answer({ cizimYeri: `C:\\Projeler\\${file}` });
    await open();
    await page.getByRole("status").getByText(/^Çizim, proje kaydedildikten sonra değişmiş/).waitFor();
    assert.equal(await header.innerText(), `tasinan.pegax — ${file}`);
    await answer({ sonraki: `C:\\Projeler\\${file}` });
    await open();
    await page.waitForFunction((n) => document.querySelector("header .file").innerText === n, basename(file));
  }

  // hata iletisi; açık çizim kaybolmaz
  await page.evaluate(() => (window.sonraki = "bozuk.dxf"));
  await page.getByRole("button", { name: "Aç", exact: true }).click();
  await page.getByRole("alert").getByText(/^DWG R11\/R12 sürümü okunamıyor/).waitFor();
  assert.equal(await page.locator("header .file").innerText(), basename(file));

  // farklı kaydet: önerilen ad asıl dosyadan ayrı; sonuç, kayıp nesne ve hata iletileri
  const saveAs = async (path) => {
    await page.evaluate((p) => (window.kayitYolu = p), path);
    await page.getByRole("button", { name: "Farklı kaydet" }).click();
  };
  await saveAs(null); // vazgeçildi: hata iletisi olduğu gibi kalır
  assert.ok(await page.getByRole("alert").isVisible());
  assert.equal(await page.evaluate(() => window.onerilen), `C:\\Projeler\\${file.replace(/\.[^.]*$/, "")}${/\.ncz$/i.test(file) ? "-plus.ncz" : "-2000.dwg"}`);
  await saveAs("C:\\x\\eksik.dwg");
  const status = page.getByRole("status").filter({ hasText: "kaydedildi" });
  await status.getByText(/^1\.234 nesne yazıldı\. 5 nesne yazılamadı/).waitFor();
  assert.equal(await page.getByRole("alert").count(), 0);
  await shot("kayit");
  await page.evaluate(() => (window.kayitYolu = "tam.dwg"));
  await page.keyboard.press("Control+Shift+s");
  await status.getByText("1.234 nesne yazıldı.", { exact: true }).waitFor();
  await saveAs("proje.ncz");
  await status.getByText("1.234 nesne yazıldı. 7 taramanın deseni NCZ için çok sık; yalnız sınırları yazıldı.", { exact: true }).waitFor();
  await saveAs("dolu.dwg");
  await page.getByRole("alert").getByText("Dosya yazılamadı: disk dolu").waitFor();
  assert.equal(await page.locator("header .file").innerText(), basename(file));

  const used = await footer.getByText(/WebGPU|WebGL2/).innerText();
  // çizim ve düzenleme: boş çizimde araçlar, koordinat girişi, yakalama, seçim, geri alma, proje
  {
    const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
    const state = () => ask({ cmd: "edit", request: { cmd: "state" } });
    const all = async () => ask({ cmd: "edit", request: { cmd: "all", visible: (await state()).layers.map(() => true) } });
    const info = async (ids) => ask({ cmd: "edit", request: { cmd: "info", ids } });
    const edit = page.getByRole("complementary", { name: "Çizim", exact: true });
    const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
    const tool = (n) => edit.getByRole("button", { name: n, exact: true }).click();
    const type = async (s) => {
      await edit.getByLabel("Koordinat ya da uzunluk").fill(s);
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
    await page.getByRole("button", { name: "Yeni", exact: true }).click();
    await edit.waitFor();
    assert.equal(await page.locator("header .file").innerText(), "adsız");
    assert.equal(await ink(), 0);
    let n = 0;
    // yazılan koordinatlar: mutlak, göreli, kutupsal (derece ve grad), imleç yönünde uzunluk
    await tool("Çizgi");
    for (const s of ["500000,4400000", "@40,0", "@30<90", "@40<300g"]) await type(s);
    assert.equal(await ink() > 50, true, "taslak görünmüyor");
    await page.locator(".stage").focus().catch(() => {});
    await edit.getByLabel("Koordinat ya da uzunluk").blur();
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
      await page.getByRole("button", { name: "Tümünü göster" }).click();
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
    // araç seçili kalır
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
    await tool("Buda");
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
    const count = () => edit.locator("h2 small").innerText();
    // seçim yanıtı yük altında gecikebilir: beklenen sayı süre dolana dek yoklanır
    const counted = async (n) => {
      for (let k = 0; k < 50 && (await count()) !== n; k++) await page.waitForTimeout(100);
      assert.equal(await count(), n);
    };
    await drag(at(12, 8), at(28, 22));
    await counted("1");
    assert.equal(await edit.locator("dt", { hasText: "Yarıçap" }).locator("+ dd").innerText(), "5,000 m");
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
    await edit.getByLabel("Yeni katman ekle").fill("NİRENGİ");
    await page.keyboard.press("Enter");
    await settled(++n);
    assert.equal(await edit.getByLabel("Yeni nesnelerin katmanı").inputValue(), "NİRENGİ");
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
    await edit.getByText("Ölçü yazıları").click();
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
    await tool("Ölç");
    await click(0, 30);
    await click(40, 30);
    await page.mouse.move(...at(40, 0));
    await page.waitForFunction((v) => document.querySelector(".edit .measure").textContent === v, "30,000 m · 200,0000 g · toplam 70,000 m · Alan 600,00 m²");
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
    assert.equal(await ink(), 0, "silinenler görünüyor");
    await page.keyboard.press("Control+z");
    await settled(++n);
    assert.ok(Math.abs((await ink()) - before) < before / 50, "geri alma");
    await answer({ kayitYolu: "C:\\x\\yeni.pegax" });
    await page.getByRole("button", { name: "Projeyi kaydet" }).click();
    await page.getByRole("button", { name: "Kapat", exact: true }).click();
    assert.equal(await mark.count(), 0);
    assert.equal(await page.locator("header .file").innerText(), "yeni.pegax");
    const kept = await info(await all());
    // açık çizimi düzenleme: silinen ekrandan kalkar, geri gelir; projeyle saklanır
    await answer({ sonraki: `C:\\Projeler\\${file}` });
    await page.getByRole("button", { name: "Aç", exact: true }).click();
    await page.waitForFunction((n) => document.querySelector("header .file").innerText === n, basename(file));
    if (file === "sentetik.xml") await page.getByRole("button", { name: "Kapat", exact: true }).click();
    await page.evaluate(() => (window.cizilenDuzen = 0));
    const whole = await ink();
    await page.keyboard.press("Control+a");
    await page.waitForFunction(() => document.querySelector(".edit h2 small"));
    await page.keyboard.press("Delete");
    await settled(1);
    assert.equal(await ink(), 0, "dosyadan gelen nesneler silinmedi");
    await page.keyboard.press("Control+z");
    await settled(2);
    assert.equal(await ink(), whole, "geri alınca aynı görüntü gelmeli");
    await answer({ sonraki: "C:\\x\\yeni.pegax" });
    await page.getByRole("button", { name: "Aç", exact: true }).click();
    await page.waitForFunction(() => document.querySelector("header .file").innerText === "yeni.pegax");
    await page.waitForTimeout(200);
    assert.deepEqual(await info(await all()), kept);
    assert.ok((await ink()) > 500, "açılan yeni çizim görünmüyor");
    assert.equal(await mark.count(), 0);
    await page.getByRole("button", { name: "Çizim", exact: true }).click();
    await edit.waitFor({ state: "hidden" });
  }
  await modules({ page, file, ask, projectFile, shot });
  // otomatik kayıt ve kurtarma: sayfa yeniden yüklenince çalışma ancak diskteki kopyadan geri gelir
  {
    const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
    const first = page.locator("aside li input").first();
    const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
    const list = page.getByRole("region", { name: "Kurtarılabilir çalışma" });
    const header = async (text) => page.waitForFunction((n) => document.querySelector("header .file").innerText.replace("• ", "") === n, text);
    await until((c) => !c.length, "önceki kopyalar");
    await answer({ cevap: "Kaydetmeden devam et", sonraki: "C:\\x\\genel.pegax" });
    await page.getByRole("button", { name: "Aç", exact: true }).click();
    await header(`genel.pegax — ${file}`);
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
    await header(`genel.pegax — ${file}`);
    assert.ok(await mark.isVisible());
    const on = await page.locator("aside li input:checked").count();
    assert.equal(on, 1, "kurtarılan katmanlar");
    assert.ok(await first.isChecked());
    assert.deepEqual(copies(), [copy]);
    await shot("kurtarildi");
    // kurtarılan çalışma sürer, aynı kopya güncellenir
    await page.getByRole("button", { name: "Tümünü aç" }).click();
    await until((c) => c.length === 1 && Object.values(c[0].layers).every((v) => v), "süren çalışma");
    // aynı dosya yeniden açılınca, az önce bırakılan kendi çalışması önerilmez
    await answer({ cevap: "Kaydetmeden devam et", sonraki: "C:\\x\\genel.pegax" });
    const asked = await page.evaluate(() => window.soruldu);
    await page.getByRole("button", { name: "Aç", exact: true }).click();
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
    await header(`genel.pegax — ${file}`);
    assert.equal(await page.evaluate(() => window.soruldu), 1);
    assert.equal(await mark.count(), 0);
    assert.equal(copies().length, 1);
    await page.addInitScript(() => (window.cevap ??= "Kurtar"));
    await doubleClick();
    await page.getByRole("status").getByText(/^Çalışma henüz projeye kaydedilmedi/).waitFor();
    assert.ok(await mark.isVisible());
    assert.equal(await page.locator("aside li input:not(:checked)").count(), 0);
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
} finally {
  terrain.kill();
  await browser.close();
  await server.close();
}
