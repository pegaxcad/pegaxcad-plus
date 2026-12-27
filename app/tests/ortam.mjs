/** Test ortamı: derlenmiş arayüz Chromium'da, çekirdek yan süreçte (`arazi` örneği); yalnız Tauri IPC'si taklit edilir. */
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createReadStream, existsSync, mkdtempSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { chromium } from "playwright";
import { preview } from "vite";

const root = join(import.meta.dirname, "../..");

/** Ekrandaki sayı: basamaklar boşlukla (bölünmeyen) ayrılır, ondalık noktadır. */
export const shown = (v, digits) => {
  const [whole, rest] = v.toFixed(digits).split(".");
  return whole.replace(/\B(?=(\d{3})+(?!\d))/g, "\u00a0") + (rest ? `.${rest}` : "");
};
/** Soldaki sekmelerden katman panelini öne getirir. */
export const layersOpen = (page) => page.locator(".dockgroup.left .docktabs").getByRole("tab", { name: "Katmanlar" }).click();
/** Soldaki sekmelerden proje ağacını öne getirir. */
export const treeOpen = (page) => page.locator(".dockgroup.left .docktabs").getByRole("tab", { name: "Proje" }).click();
/** Çalışma alanı: "Harita ve inşaat" ya da "Çizim". */
export const spaceOf = async (page, name) => {
  await page.locator("button.spacepicker").click();
  await page.locator(".menu").getByRole("menuitemcheckbox", { name }).or(page.locator(".menu").getByRole("menuitem", { name })).first().click();
};
/** Şeritteki yeri: sekmesi ve komutu. Burada olmayan iş Dosya menüsündedir. */
const PLACES = {
  "Tümünü göster": ["view", "zoomAll"], Katmanlar: ["home", "layers"], "3B görünüm": ["view", "solid"],
  "Nokta / GNSS içe aktar": ["insert", "taskImport"], "Kübaj hesapla": ["analyze", "taskVolume"], Yol: ["home", "roadMenu"], "Altyapı ekranı": ["home", "utilityView"],
  Arazi: ["home", "terrain"], Pafta: ["output", "plot"], Ölçü: ["survey", "survey"], Kadastro: ["analyze", "cadastre"], Kavşak: ["home", "junction"], "Kesit şablonu": ["output", "template"],
};
/** Büyük düğmenin açılan menüsünde duranlar. */
const UNDER = { Altyapı: ["home", "utilityView", "Altyapı"] };
/** Şeritten ya da Dosya menüsünden bir iş. */
export const menu = (page) => async (item) => {
  // tek temel raporu ile taşıma ve simülasyon, kazı modülünün içindedir
  const inDig = { "Temel kazısı": ["pit", "Tek temel raporu"], "Arazi düzenleme": ["grading", "Taşıma"] }[item];
  if (inDig) {
    await page.locator('.ribbontabs [data-tab="analyze"]').click();
    await page.locator(`.ribbon .items [data-command="${inDig[0]}"]`).click();
    await page.locator(".dig").waitFor();
    const line = page.getByLabel("Komut satırı", { exact: true });
    await line.fill(inDig[1]);
    return line.press("Enter");
  }
  if (item in UNDER) {
    const [tab, id, name] = UNDER[item];
    await page.locator(`.ribbontabs [data-tab="${tab}"]`).click();
    await page.locator(".ribbon .items .split", { has: page.locator(`[data-command="${id}"]`) }).locator(".arrow").click();
    return page.locator(".menu.fixed").getByText(name, { exact: true }).click();
  }
  if (item in PLACES) {
    const [tab, id] = PLACES[item];
    await page.locator(`.ribbontabs [data-tab="${tab}"]`).click();
    return page.locator(`.ribbon .items [data-command="${id}"]`).click();
  }
  await page.getByRole("button", { name: "Dosya", exact: true }).click();
  if (item === "Çizimi farklı kaydet…") await page.getByRole("menu", { name: "Dosya" }).getByText("Dışa aktar", { exact: true }).click();
  await page.locator(".menu.fixed").locator("button", { has: page.getByText(item, { exact: true }) }).click();
};

export async function start({ file, engine = "webgl2", port, viewport, scale = 1, settings = {}, flags = [] }) {

  const bin = join(mkdtempSync(join(tmpdir(), "pegax-")), "a.bin");
  execFileSync(join(root, "target/release/examples/ekran"), [resolve(root, "testdata", file), bin]);

  // arazi hesapları Rust çekirdeğinden gelir: satır başına bir istek, bir yanıt
  const terrain = spawn(join(root, "target/release/examples/arazi"), [resolve(root, "testdata", file), join(dirname(bin), "kurtarma")], { stdio: ["pipe", "pipe", "inherit"] });
  const replies = createInterface({ input: terrain.stdout })[Symbol.asyncIterator]();
  let queue = Promise.resolve();
  const ask = (q) => (queue = queue.then(async () => {
    terrain.stdin.write(`${JSON.stringify(q)}\n`);
    const { value } = await replies.next();
    if (value === undefined) throw new Error(`arazi süreci kapandı: ${JSON.stringify(q).slice(0, 600)}`);
    return JSON.parse(value);
  }));

  const drawing = {
    name: "cizim",
    configurePreviewServer: (s) => void s.middlewares.use("/__cizim", (_, res) => createReadStream(bin).pipe(res)),
  };
  const server = await preview({ root: join(root, "app"), preview: { port }, plugins: [drawing] });
  const crash = ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-webgpu-adapter=swiftshader"]; // ilk karede kopar
  const args = engine === "otomatik" ? crash : engine === "webgpu" ? ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-vulkan=swiftshader", "--use-angle=vulkan", "--use-webgpu-adapter=swiftshader"] : ["--use-gl=angle", "--use-angle=swiftshader"];
  const browser = await chromium.launch({ args: [...args, ...flags] });
  let stopping = false;
  // kapanışta sırada bekleyen istek kapanmış sürece yazılabilir; test sürerken kopan süreç yine hatadır
  terrain.stdin.on("error", (e) => {
    if (!stopping) throw e;
  });
  const stop = async () => {
    stopping = true;
    // önce tarayıcı: açık sayfa, süreç kapandıktan sonra istek göndermesin
    await browser.close();
    terrain.kill();
    await server.close();
  };
  const page = await browser.newPage({ viewport, deviceScaleFactor: scale });
  const problems = [];
  page.on("pageerror", (e) => problems.push(String(e)));
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
  await page.exposeFunction("arazi", ask);
  await page.exposeFunction("landxmlYaz", (args) => ask({ ...args, cmd: "save", path: projectFile(args.path) }));
  // proje dosyaları gerçekten yazılır ve okunur (Rust); C:\x\ad.pegax geçici klasördeki ad.pegax'tır
  const projectFile = (path) => join(dirname(bin), path.split(/[\\/]/).pop());
  await page.exposeFunction("projeYeri", projectFile);
  await page.exposeFunction("proje", async (cmd, args) => {
    const r = await ask({ ...args, cmd, ...(args.path && { path: projectFile(args.path) }) });
    return cmd === "projectSave" ? args.path : r;
  });
  /** Kaydedilen projenin içeriği, 0.2'nin JSON'u gibi; `writeProject` onu eski biçimde yeni bir dosyaya yazar. */
  const readProject = (path) => ask({ cmd: "projectJson", path: projectFile(path) });
  const writeProject = (path, v) => {
    const file = projectFile(path);
    if (v.drawing.path === file) {
      renameSync(file, `${file}.cizim.pegax`);
      v = { ...v, drawing: { ...v.drawing, path: `${file}.cizim.pegax` } };
    }
    writeFileSync(file, JSON.stringify(v));
  };
  // modüllerin yazdığı dosyalar da geçici klasöre gider
  const place = (job) => job && { ...job, ...(job.path && { path: projectFile(job.path) }), ...(job.folder && { folder: join(dirname(bin), /standartlar/.test(job.folder) ? "standartlar" : /paketler/.test(job.folder) ? "paketler" : "sablonlar") }), ...(Array.isArray(job.list) && job.do === "set" && { list: job.list.map((r) => ({ ...r, path: projectFile(r.path) })), base: job.base && projectFile(job.base) }), ...(job.job && { job: place(job.job) }) };
  await page.exposeFunction("gorev", (q) => ask({ cmd: "task", task: { ...q, ...(q.path && { path: projectFile(q.path) }), ...(q.job && typeof q.job === "object" && { job: place(q.job) }) } }));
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
    ([engine, file, ayarlar]) => {
      localStorage.setItem("cizici", engine);
      // geçiş ve bağlı pencere, ölçülen yeri değiştirir; onları sınayan test açar
      localStorage.ayarlar ??= JSON.stringify({ animate: false, follow: false, quickRight: true, clickNew: true, hiddenLayer: "keep", watch: false, pxmm: 96 / 25.4, ...ayarlar });
      // ağaç ile katmanlar solda aynı yerde, özellikler sağda sabit: tuvalin yeri test boyunca oynamasın
      localStorage.duzen ??= JSON.stringify({ left: [["explorer", "layers"]], right: [["terrain"], ["tool"], ["side"]], bottom: [["command"]], front: ["explorer"], hidden: [], windows: [], rev: 2 });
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
          const buffer = async (cmd, more) => Uint8Array.from(atob(await window.araziTampon(cmd, more)), (c) => c.charCodeAt(0)).buffer;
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
          if (cmd === "tab_select") return void (await window.arazi({ cmd: "tabSelect", tab: args.tab }));
          if (cmd === "tab_close") return void (await window.arazi({ cmd: "tabClose", tab: args.tab }));
          if (cmd === "tabs_reset") return void (await window.arazi({ cmd: "tabsReset" }));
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
          if (cmd === "crs_points") return window.arazi({ cmd: "crsPoints", ...args });
          if (cmd === "crs_convergence") return window.arazi({ cmd: "crsConvergence", ...args });
          if (cmd === "detail") return buffer("detail", { area: args.area });
          if (cmd === "user_name") return "deneme";
          if (cmd === "sample_open") return (window.ornek = args.name), `C:\\veri\\ornekler\\${args.name}.dxf`;
          if (cmd === "drawing_glimpse") return window.seyrek ? buffer("glimpse", { drawing: window.seyrek }) : new ArrayBuffer(0);
          if (cmd === "comparison") return buffer("comparison", {});
          if (cmd.startsWith("backup_")) {
            const r = await window.proje(cmd.replace(/_(.)/, (_, c) => c.toUpperCase()), args ?? {});
            if (r.code) throw r;
            return r;
          }
          if (cmd === "references") return buffer("references", {});
          if (cmd === "glow") return buffer("glow", { ids: args.ids });
          if (cmd === "terrain_choices") return window.arazi({ cmd: "choices" });
          if (cmd === "terrain_at") return window.arazi({ cmd: "at", ...args });
          if (cmd === "terrain_heights") return window.arazi({ cmd: "heights", ...args });
          if (cmd === "plugin:path|resolve_directory") return "C:\\veri";
          if (cmd === "plugin:path|join") return args.paths.join("\\");
          if (cmd === "plugin:app|version") return "0.0.0";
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
          if (cmd === "terrain_cross") return buffer("cross", args);
          if (cmd === "terrain_interrupt") return void (window.birakilan = (window.birakilan ?? 0) + 1);
          if (cmd === "terrain_update") {
            (window.ayarlar ??= []).push(args.settings);
            await new Promise((r) => setTimeout(r, window.gecikme ?? 0));
            return window.arazi({ cmd: "update", settings: args.settings });
          }
          if (cmd === "scene") return (window.sahneler = (window.sahneler ?? 0) + 1), buffer("scene", args);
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
          if (args.path === null) return buffer("blank", { tab: args.tab });
          if (window.cizimBozuk) throw { code: "io", detail: "ağ yok" };
          if (args.path === "bozuk.dxf") throw { code: "dwg_version", detail: "R11/R12" };
          if (window.acmaGecikme) await new Promise((r) => setTimeout(r, window.acmaGecikme));
          // proje dosyası çizimini içinde taşır: gerçekten okunur
          if (args.path.endsWith(".pegax")) return buffer("openFile", { tab: args.tab, drawing: await window.projeYeri(args.path) });
          await window.arazi({ cmd: "open", tab: args.tab });
          return (await fetch("/__cizim")).arrayBuffer();
        },
      };
    },
    [engine, file, settings],
  );
  if (process.env.AYRINTI) page.on("console", (m) => console.log(m.type(), m.text()));
  await page.goto(`http://localhost:${port}`);
  return { page, problems, ask, bin, copies, until, projectFile, readProject, writeProject, stop };
}
