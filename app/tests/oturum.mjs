/** Şartname testlerinin (Adım 3, Adım 4) ortak oturumu: açılmış çizim, tıklama ve yazma, sonuçlar. */
import { screen } from "./ekran.mjs";
import { frames, held, need, table, tools } from "./adim1-arac.mjs";
import { plain, start as fake } from "./ortam.mjs";

/** `CANLI` verilirse kurulan programın kendisi sürülür. */
const start = process.env.CANLI ? (await import("./canli.mjs")).start : fake;

const PORT = Number(process.env.PORT ?? 4391);
/** çalıştırılacak test ya da bölüm */
export const only = process.argv[2] ?? "";
export const [E, N] = [500000, 4400000];
export const all = [];
export const problems = [];
export const same = (a, b, what) => need(JSON.stringify(a) === JSON.stringify(b), `${what}: ${JSON.stringify(a)} ≠ ${JSON.stringify(b)}`);
export const near = (a, b, tol, what) => need(Math.hypot(...b.map((v, i) => a[i] - v)) <= tol, `${what}: ${a} / ${b}`);
export const sorted = (l) => [...l].sort((a, b) => a - b);

export async function session(options, f) {
  const env = await start({ port: PORT, viewport: { width: 1480, height: 900 }, ...options, settings: { clickNew: false, ...options.settings } });
  const { page } = env;
  const [ox, oy] = options.base ?? [E, N];
  page.setDefaultTimeout(5000);
  // programın baştaki düzeni
  if (options.plain) await plain(page), await page.reload();
  const box = page.getByLabel("Komut satırı", { exact: true });
  const calm = async () => {
    for (let k = 0; k < 3; k++) await page.keyboard.press("Escape");
    await box.evaluate((e) => e.blur());
    for (let k = 0; k < 3; k++) await page.keyboard.press("Escape");
    await page.waitForTimeout(60);
  };
  const { test, rows } = table(async (id) => {
    // kalan testin son iletileri
    console.log("   ", [...(await page.locator("aside.edit .warn").allInnerTexts()), ...(await page.locator(".command .log > *").allInnerTexts()).slice(-4)].join(" | "));
    if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/${id}.png`, timeout: 20000 });
    await calm();
  }, () => ready());
  const edit = async (request) => {
    const r = await page.evaluate((q) => window.arazi(q), { cmd: "edit", request });
    if (r?.code) throw new Error(JSON.stringify(r));
    return r;
  };
  const t = tools(page);
  const visible = Array(40).fill(true);
  const aside = page.locator("aside.edit");
  let view = null;
  let home = null;
  // önceki testten kalan çizim ve kaymış görünüm bir sonrakini etkilemez
  const ready = async () => {
    if ((await edit({ cmd: "state" })).canUndo) await o.clean();
    else await calm();
    await back();
  };
  /** Kaymış görünüm ilk yerine döner. */
  const back = async () => {
    if (!home) return;
    const [now, [cx, cy]] = [await t.glance(), home];
    const b = now.box;
    const c = now.world(b.x + b.width / 2, b.y + b.height / 2);
    if (Math.hypot(c[0] - cx, c[1] - cy) * now.scale > 2 || Math.abs(now.scale / home[3] - 1) > 1e-6) await o.see(...home.slice(0, 3));
  };
  const o = {
    ...t, page, env, ready: () => ready(), home: () => back(), box, calm, edit, visible,
    test: (id, ...rest) => (!/^T/.test(only) || only.split(",").includes(id) ? test(id, ...rest) : undefined),
    ids: () => edit({ cmd: "all", visible }),
    info: (ids) => edit({ cmd: "info", ids }),
    outline: async (id) => (await edit({ cmd: "outline", ids: [id] }))[0],
    /** Görünümün ortası ve ölçeği; sonraki yerler buna göre bulunur. */
    see: async (x, y, n) => { await t.center(x, y, n); view = await t.link(); home = [x, y, n, view.scale]; },
    at: (x, y) => view.screen(ox + x, oy + y),
    view: () => view,
    move: async (x, y) => { view = await t.glance(); await page.mouse.move(...view.screen(ox + x, oy + y)); await page.waitForTimeout(90); },
    click: async (x, y, keys = []) => {
      view = await t.glance();
      for (const k of keys) await page.keyboard.down(k);
      await page.mouse.click(...view.screen(ox + x, oy + y));
      for (const k of keys) await page.keyboard.up(k);
      await page.waitForTimeout(110);
      // istekler sıradadır: yüklü makinede de tıkın zincirleme istekleri bitmiş olur
      for (let k = 0; k < 4; k++) { await edit({ cmd: "state" }); await frames(page); }
    },
    /** Basılı tutup sürükler. */
    drag: async (path, keys = []) => {
      view = await t.glance();
      for (const k of keys) await page.keyboard.down(k);
      await page.mouse.move(...view.screen(ox + path[0][0], oy + path[0][1]));
      await page.mouse.down();
      for (const [x, y] of path.slice(1)) { await page.mouse.move(...view.screen(ox + x, oy + y), { steps: 6 }); await frames(page, 1); }
      await page.mouse.up();
      for (const k of keys) await page.keyboard.up(k);
      await page.waitForTimeout(140);
    },
    type: async (s) => {
      if (s || (await box.inputValue())) await box.fill(s);
      else await box.focus();
      await box.press("Enter");
      await page.waitForTimeout(110);
    },
    prompt: async () => page.evaluate(() => document.querySelector(".command .ask")?.innerText ?? ""),
    log: async () => page.locator(".command .log > *").allInnerTexts(),
    badge: async () => page.locator(".canvas .badge").innerText(),
    /** Seçilenler, seçildikleri sırayla. */
    chosen: async () => (await aside.getAttribute("data-ids")).split(" ").filter(Boolean).map(Number),
    count: async () => Number(await aside.getAttribute("data-count")),
    /** Çizimi başlangıca döndürür. */
    clean: async () => {
      await calm();
      for (let k = 0; k < 60 && (await edit({ cmd: "state" })).canUndo; k++) await page.keyboard.press("Control+z"), await page.waitForTimeout(40);
      await calm();
    },
    /**
     * Tasarımdaki ekranın karşılığı. 1366 × 768'de %100, %125 ve %150 ölçekte hiçbir şey taşmaz, kesilmez ya da üst üste binmez.
     * `EKRANLAR` klasörüne tasarımla yan yana (1920 × 1080) ve küçük ekranda görüntüsü yazılır; `menus`: şeridin açılan menüleri de.
     */
    screen: (name, more) => screen(page, name, more),
    /** uzun sağ tık: modül menüsü */
    right: async (x, y) => { await o.move(x, y); await page.mouse.down({ button: "right" }); await page.waitForTimeout(260); await page.mouse.up({ button: "right" }); const m = page.locator(".menu.context"); await m.waitFor(); return m; },
    menu: async (x, y, more = {}) => { view = await t.glance(); for (const k of more.modifiers ?? []) await page.keyboard.down(k); await held(page, ...view.screen(ox + x, oy + y)); for (const k of more.modifiers ?? []) await page.keyboard.up(k); const m = page.locator(".menu.context"); await m.waitFor(); return m; },
  };
  try {
    await o.open();
    await f(o);
  } finally {
    problems.push(...env.problems);
    all.push(...rows);
    await env.stop();
  }
}
