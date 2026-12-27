/** Şartname T3.01, T3.03–T3.11, T3.13 ve çizim niteliği T1.07–T1.09: sentetik çizimde, yerleri ve pikselleri okuyarak. */
import { readFileSync } from "node:fs";
import { circle, dxf, far, frames, hex, line, median, need, pixels, point, poly, rgb, solid, table, text, tools } from "./adim1-arac.mjs";
import { layersOpen, start } from "./ortam.mjs";

const [E, N] = [421500, 4182000];
const file = dxf("adim1.dxf",
  [["0", 7], ["MM", 7], ["ACIK", 2], ["KILITLI", 2, true], ["K1", 1], ["K2", 3], ["K3", 5], ["K4", 6], ["PARSEL", 8], ["NOKTA", 7], ["TARAMA", 1], ["YAZI", 3], ["DAIRE", 7], ["IKIZ", 7]],
  [
    line("MM", E, N, E + 0.001, N),
    line("ACIK", E + 20, N + 10, E + 60, N + 10), line("KILITLI", E + 20, N + 20, E + 60, N + 20),
    ...[0, 1, 2, 3].map((k) => line(`K${k + 1}`, E + 80, N + 10 + 10 * k, E + 120, N + 10 + 10 * k)),
    poly("PARSEL", [[E + 20, N + 40], [E + 60, N + 40], [E + 60, N + 80], [E + 20, N + 80]], true), text("PARSEL", E + 35, N + 58, 4, "101/7"),
    poly("K2", [[E + 80, N + 60], [E + 120, N + 60], [E + 120, N + 75]], false),
    point("NOKTA", E + 100, N + 90), text("NOKTA", E + 101, N + 91, 2, "P47"), text("NOKTA", E + 101, N + 87, 2, "922.52"),
    text("YAZI", E + 25, N + 95, 10, "HHHH"), solid("TARAMA", E + 20, N + 92, E + 60, N + 108),
    circle("DAIRE", E, N, 1000),
    line("IKIZ", E + 3, N + 3, E + 4, N + 3), line("IKIZ", E + 3, N + 3.0001, E + 4, N + 3.0001),
  ]);
const env = await start({ file, port: Number(process.env.PORT ?? 4361), viewport: { width: 1280, height: 800 }, scale: 2, settings: { digits: 4 } });
const { page, problems } = env;
page.setDefaultTimeout(8000);
const { read, link, run, scale, center, open, num } = tools(page);
const { test, rows } = table(async (id) => {
  if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/${id}.png` });
  for (let k = 0; k < 3; k++) await page.keyboard.press("Escape");
  const close = page.locator(".dialog header button");
  if (await close.count()) await close.first().click();
});
/** pyproj: Proj('EPSG:5254').get_factors(…).meridian_convergence, E 421500 N 4182000 */
const CONVERGENCE = -0.545675608403483;
const CLEAN = ".cursor, .canvas .badge, .decor { visibility: hidden !important }";
const footerScale = async () => num(await page.locator('footer input[name="scale"]').inputValue());
const ground = rgb("#111316");
const layerBox = (name) => page.locator("aside li").filter({ has: page.getByText(name, { exact: true }) }).locator("input").first();
/** Parlaklık fazlası, satır boyunca toplam. */
const excess = (p, i0, i1, j) => { let s = 0; for (let i = i0; i < i1; i++) s += Math.max(...p.get(i, j).map((v, k) => v - ground[k])); return s / (i1 - i0); };
const escape = async (n = 3) => { for (let k = 0; k < n; k++) await page.keyboard.press("Escape"); await frames(page); };
const near = (a, b, tol, what) => need(Math.abs(a - b) <= tol, `${what}: ${a} / ${b}`);
/** Görünümün ortası ve ölçeği. */
const seen = async () => {
  const l = await link();
  const [x, y] = l.world(l.box.x + l.box.width / 2, l.box.y + l.box.height / 2);
  return { x, y, scale: l.scale, turn: l.turn, w: l.box.width / l.scale, h: l.box.height / l.scale };
};
try {
  await open();
  await layersOpen(page);
  await page.locator("aside li").first().waitFor();

  await test("T3.01", "Yakınlaştırma türleri", async () => {
    await page.keyboard.press("Home");
    await frames(page, 3);
    let s = await seen();
    // tümü: 2000 m çaplı daire, boyu ekranın %94'ü
    near(2000 / s.h, 0.94, 0.002, "tümü"); near(s.x, E, 2, "tümü x"); near(s.y, N, 2, "tümü y");
    const all = s;
    await center(E + 70, N + 60, 1000);
    const l = await link();
    const [a, b] = [l.screen(E + 20, N + 80), l.screen(E + 60, N + 40)];
    await run("Pencereyle yakınlaştır");
    await page.mouse.click(...a); await page.mouse.click(...b);
    await frames(page, 3);
    s = await seen();
    near(s.x, E + 40, 0.3, "pencere x"); near(s.y, N + 60, 0.3, "pencere y"); near(Math.min(s.w, s.h), 40, 0.5, "pencere boyu");
    const win = s;
    const k = (await link()).screen(E + 20, N + 60);
    await page.mouse.click(...k);
    await page.waitForFunction(() => document.querySelector(".edit").dataset.count === "1");
    await run("Seçilene yakınlaştır");
    await frames(page, 3);
    s = await seen();
    near(40 / Math.min(s.w, s.h), 0.8, 0.003, "seçilenin payı"); near(s.x, E + 40, 0.05, "seçilen x");
    const fill = 40 / Math.min(s.w, s.h);
    await page.keyboard.press("Alt+ArrowLeft"); await frames(page, 3);
    s = await seen();
    near(s.scale / win.scale, 1, 1e-3, "önceki ölçek"); near(s.x, win.x, 0.05, "önceki x");
    await page.keyboard.press("Alt+ArrowRight"); await frames(page, 3);
    near(40 / Math.min((s = await seen()).w, s.h), 0.8, 0.003, "sonraki");
    await scale(500);
    near((await seen()).scale, (96 / 25.4) * 2, 0.01, "1/500");
    await escape();
    return { value: `tümü %${((2000 / all.h) * 100).toFixed(1)}, pencere ortası ${Math.hypot(win.x - E - 40, win.y - N - 60).toFixed(3)} m sapma, seçilen %${(fill * 100).toFixed(1)}, önceki/sonraki aynı, 1/500 = 7.559 piksel/m` };
  });

  await test("T3.03", "Sınırsız kaydırma", async () => {
    await page.keyboard.press("Home"); await frames(page, 3);
    const b = (await link()).box;
    const [cx, cy] = [b.x + b.width / 2, b.y + b.height / 2];
    await scale(20_000_000);
    await page.mouse.move(cx + 200, cy);
    const from = (await seen()).x;
    // 200 piksel ≈ 1058 km = kapsamın 529 katı
    await page.mouse.move(cx, cy); await page.mouse.down({ button: "middle" }); await page.mouse.move(cx - 200, cy, { steps: 5 }); await page.mouse.up({ button: "middle" });
    await scale(1000);
    const s = await seen();
    need((s.x - from) / 2000 > 100, `kayma ${s.x - from}`);
    await page.keyboard.press("Home"); await frames(page, 3);
    const back = await seen();
    near(back.x, E, 2, "dönüş");
    return { value: `kapsamın ${Math.round((s.x - from) / 2000)} katı, ileti yok, Home geri getirdi` };
  });

  await test("T3.04", "Büyük koordinat", async () => {
    await center(E + 0.0005, N, 0.01);
    const l = await link();
    const [a, b] = [l.screen(E, N), l.screen(E + 0.001, N)];
    // çizginin ekrandaki uçları, çizilen pikselden
    const row = async () => {
      const y = Math.round(l.box.y + l.box.height / 2);
      const p = await pixels(page, { x: l.box.x, y: y - 60, width: l.box.width, height: 120 }, CLEAN);
      let [x0, x1, sum, w] = [Infinity, -Infinity, 0, 0];
      for (let j = 0; j < p.h; j++) for (let i = 0; i < p.w; i++) if (far(p.get(i, j), ground) > 90) [x0, x1, sum, w] = [Math.min(x0, i), Math.max(x1, i), sum + j, w + 1];
      return { x0: l.box.x + x0 / p.k, x1: l.box.x + (x1 + 1) / p.k, y: y - 60 + (sum / w + 0.5) / p.k };
    };
    const r = await row();
    const [p, q] = [await read(r.x0, r.y), await read(r.x1, r.y)];
    const err = Math.max(Math.abs(p[0] - E), Math.abs(q[0] - E - 0.001), Math.abs(p[1] - N), Math.abs(q[1] - N));
    need(err <= 1e-4, `okuma ${err}: ${p} ${q} (${a} ${b})`);
    // birer piksel kaydırınca çizgi de tam birer piksel gider
    const steps = [];
    const [cx, cy] = [l.box.x + l.box.width / 2, l.box.y + l.box.height / 2 + 150];
    let last = r;
    for (let k = 0; k < 8; k++) {
      await page.mouse.move(cx, cy); await page.mouse.down({ button: "middle" }); await page.mouse.move(cx + 10, cy); await page.mouse.move(cx + 11, cy); await page.mouse.up({ button: "middle" });
      const now = await row();
      steps.push(Math.abs(now.x0 - last.x0 - 11), Math.abs(now.y - last.y));
      last = now;
    }
    const shake = Math.max(...steps);
    need(shake <= 0.5, `titreme ${steps}`);
    return { value: `okuma hatası ${err.toExponential(1)} m, 8 kaydırmada en büyük sapma ${shake.toFixed(2)} piksel, 1 mm = ${(r.x1 - r.x0).toFixed(0)} piksel` };
  });

  await test("T1.07", "Çizgi kalitesi", async () => {
    // 1:1'de 0,1 mm = 0,38 CSS pikselidir: ekranın çözünürlüğünün altında. Ayrıldığı ölçek ve aralık ölçülür
    const mid = (v, j) => { const k = [-2, -1, 0, 1, 2].map((d) => [j + d, v[j + d] ?? 0]); return k.reduce((a, [i, e]) => a + i * e, 0) / k.reduce((a, [, e]) => a + e, 0); };
    const gap = async (n) => {
      await center(E + 3.5, N + 3.00005, 100); await center(E + 3.5, N + 3.00005, 1); await center(E + 3.5, N + 3.00005, n);
      const l = await link();
      const [x, y] = [l.box.x + l.box.width / 2, Math.round(l.box.y + l.box.height / 2)];
      const p = await pixels(page, { x: x - 2, y: y - 20, width: 4, height: 40 }, CLEAN);
      const v = Array.from({ length: p.h }, (_, j) => excess(p, 2, 6, j));
      const top = Math.max(...v);
      const peaks = v.map((e, j) => (e > top * 0.6 && e >= (v[j - 1] ?? 0) && e > (v[j + 1] ?? 0) ? j : -1)).filter((j) => j >= 0);
      const dip = peaks.length > 1 ? Math.min(...v.slice(peaks[0], peaks.at(-1))) / top : 1;
      return { peaks, dip, k: p.k, mm: peaks.length > 1 ? ((mid(v, peaks.at(-1)) - mid(v, peaks[0])) / p.k / l.scale) * 1000 : 0 };
    };
    const one = await gap(1);
    const close = await gap(0.1);
    need(close.peaks.length === 2 && close.dip < 0.1, `10:1 ${JSON.stringify(close)}`);
    near(close.mm, 0.1, 0.02, "aralık");
    // 1:1'de yayın her pikseli tam daireye uzaklığıyla; kiriş olsaydı sapardı
    const arc = async (n, deg) => {
      const [c, s] = [Math.cos((deg * Math.PI) / 180), Math.sin((deg * Math.PI) / 180)];
      const at = [E + 1000 * c, N + 1000 * s];
      for (const m of [5000, 100, n]) if (m >= n) await center(...at, m);
      const l = await link();
      const w = 400;
      const box = { x: Math.round(l.box.x + l.box.width / 2 - w / 2), y: Math.round(l.box.y + l.box.height / 2 - w / 2), width: w, height: w };
      const p = await pixels(page, box, CLEAN);
      const off = [];
      for (let i = 0; i < p.w; i += 7) {
        let [m, sum] = [0, 0];
        for (let j = 0; j < p.h; j++) { const e = Math.max(0, Math.max(...p.get(i, j).map((v, k) => v - ground[k])) - 12); m += e; sum += e * j; }
        if (m < 200) continue;
        const [x, y] = l.world(box.x + (i + 0.5) / p.k, box.y + (sum / m + 0.5) / p.k);
        off.push((Math.hypot(x - E, y - N) - 1000) * l.scale);
      }
      const mean = median(off);
      return Math.max(...off.map((v) => Math.abs(v - mean)));
    };
    const [flat, tilt] = [await arc(1, 90), await arc(1, 63)];
    // 1:100000'de r = 37,8 piksel: bütün çevre
    await center(E, N, 5000); await center(E, N, 100000);
    const l = await link();
    const [cx, cy] = l.screen(E, N);
    const p = await pixels(page, { x: cx - 45, y: cy - 45, width: 90, height: 90 }, CLEAN);
    const rs = [];
    for (let d = 0; d < 360; d += 3) {
      let [m, sum] = [0, 0];
      for (let r = 33; r < 43; r += 0.125) {
        const e = Math.max(0, Math.max(...p.at(cx + r * Math.cos((d * Math.PI) / 180), cy + r * Math.sin((d * Math.PI) / 180)).map((v, k) => v - ground[k])));
        m += e; sum += e * r;
      }
      if (m) rs.push(sum / m);
    }
    const mean = median(rs);
    const wave = Math.max(...rs.map((r) => Math.abs(r - mean)));
    need(rs.length === 120 && Math.max(flat, tilt) < 0.5 && wave < 0.5, `yay sapması ${flat} ${tilt} ${wave}`);
    return {
      ok: one.peaks.length === 2 && one.dip < 0.8, known: true,
      value: `daire: 1:1'de en çok ${Math.max(flat, tilt).toFixed(2)}, 1:100000'de ${wave.toFixed(2)} piksel sapma; ikiz çizgi: 10:1'de ayrı, ölçülen aralık ${close.mm.toFixed(3)} mm, 1:1'de ${one.peaks.length} tepe`,
      note: "1:1'de 0,1 mm 0,38 pikseldir",
    };
  });

  await test("T1.08", "Kilitli katman", async () => {
    await center(E + 40, N + 15, 500);
    const l = await link();
    const sum = async (y) => {
      const [x, sy] = l.screen(E + 40, y);
      const p = await pixels(page, { x: Math.round(x) - 20, y: Math.round(sy) - 6, width: 40, height: 12 }, CLEAN);
      return Array.from({ length: p.h }, (_, j) => excess(p, 0, p.w, j)).reduce((a, b) => a + b);
    };
    const read1 = async () => (await sum(N + 20)) / (await sum(N + 10));
    const r = await read1();
    near(r, 0.4, 0.03, "opaklık");
    await page.evaluate(() => 0);
    return { value: `kilitli / açık parlaklık = ${r.toFixed(3)}` };
  });

  await test("T1.09", "Vurgulama ve seçim renkleri", async () => {
    await escape();
    await center(E + 100, N + 25, 500);
    const l = await link();
    const profile = async (x, y, what) => {
      const [sx, sy] = l.screen(x, y);
      const p = await pixels(page, { x: Math.round(sx) - 10, y: Math.round(sy) - 8, width: 20, height: 16 }, `${CLEAN}`);
      const v = Array.from({ length: p.h }, (_, j) => p.get(20, j));
      const best = v.reduce((a, b) => (far(b, ground) > far(a, ground) ? b : a));
      return { what, color: best, width: v.reduce((s, c) => s + far(c, ground), 0) / (255 - ground[0]) / p.k };
    };
    // K4 (macenta) yatay çizgi: durağan, üzerine gelinmiş, seçili
    const y = N + 40;
    await page.mouse.move(l.box.x + 5, l.box.y + 200); await page.waitForTimeout(200);
    const still = await profile(E + 105, y, "durağan");
    const [hx, hy] = l.screen(E + 95, y);
    await page.mouse.move(hx, hy); await page.waitForTimeout(400);
    const hover = await profile(E + 105, y, "üstünde");
    near(hover.width - still.width, 1, 0.25, `kalınlaşma ${still.width} → ${hover.width}`);
    await page.mouse.click(hx, hy);
    await page.waitForFunction(() => document.querySelector(".edit").dataset.count === "1");
    await page.mouse.move(l.box.x + 5, l.box.y + 200); await page.waitForTimeout(300);
    const picked = await profile(E + 105, y, "seçili");
    need(far(picked.color, rgb("#4cc9f0")) <= 6, `seçili ${hex(picked.color)}`);
    const grip = async () => {
      const [gx, gy] = l.screen(E + 80, y).map(Math.round);
      const p = await pixels(page, { x: gx - 8, y: gy - 8, width: 16, height: 16 }, CLEAN);
      // ortadan 2 piksel yukarısı: tutamacın içi, çizginin dışı
      const row = Array.from({ length: p.w }, (_, i) => p.get(i, 11));
      return { in: p.get(13, 13), edge: p.at(gx - 3.75, gy - 2.25), size: ((l) => (l.length ? l.at(-1) - l[0] + 1 : 0) / p.k)(row.flatMap((c, i) => (far(c, ground) > 40 ? [i] : []))) };
    };
    const g = await grip();
    need(far(g.in, ground) <= 2 && far(g.edge, rgb("#4cc9f0")) <= 6 && g.size === 8, `tutamaç ${hex(g.in)} ${hex(g.edge)} ${g.size}`);
    await page.mouse.move(...l.screen(E + 80, y)); await page.waitForTimeout(300);
    const hot = await grip();
    need(far(hot.in, rgb("#f5a524")) <= 6, `sıcak tutamaç ${hex(hot.in)}`);
    await escape();
    // parlaklık: rengi doymamış parsel çizgisinde ölçülür
    const m = await center(E + 40, N + 80, 500).then(link);
    const gray = async () => { const [sx, sy] = m.screen(E + 45, N + 80); const p = await pixels(page, { x: Math.round(sx) - 4, y: Math.round(sy) - 6, width: 8, height: 12 }, CLEAN); return Array.from({ length: p.h }, (_, j) => p.get(8, j)).reduce((a, b) => (far(b, ground) > far(a, ground) ? b : a)); };
    await page.mouse.move(m.box.x + 5, m.box.y + 5); await page.waitForTimeout(400);
    const g0 = await gray();
    await page.mouse.move(...m.screen(E + 30, N + 80)); await page.waitForTimeout(400);
    const g1 = await gray();
    const gain = g1[0] / g0[0];
    // pencere: soldan sağa ve sağdan sola
    const windowed = async (dir) => {
      const c = await center(E + 150, N - 60, 1000).then(link);
      const [x, y] = [c.box.x + c.box.width / 2, c.box.y + c.box.height / 2];
      await page.mouse.move(x - 60 * dir, y - 40); await page.mouse.down(); await page.mouse.move(x, y); await page.mouse.move(x + 60 * dir, y + 40); await page.waitForTimeout(150);
      const p = await pixels(page, { x: x - 70, y: y - 50, width: 140, height: 100 }, CLEAN);
      const fill = p.at(x, y);
      const edge = Array.from({ length: 200 }, (_, i) => p.at(x - 50 + i / 2, y - 40)).map((c) => far(c, ground));
      const edges = Array.from({ length: 100 }, (_, i) => p.at(x - 50 + i, y - 40));
      await page.mouse.up(); await page.waitForTimeout(150);
      await escape();
      return { fill, dash: edge.filter((v) => v < 60).length / edge.length, edge: edges.reduce((a, b) => (far(b, ground) > far(a, ground) ? b : a)) };
    };
    const [inside, crossing] = [await windowed(1), await windowed(-1)];
    const tint = (c) => rgb(c).map((v, i) => ground[i] + 0.1 * (v - ground[i]));
    need(far(inside.fill, tint("#4cc9f0")) <= 3 && far(inside.edge, rgb("#4cc9f0")) <= 12 && inside.dash === 0, `pencere ${hex(inside.fill)} ${hex(inside.edge)} ${inside.dash}`);
    need(far(crossing.fill, tint("#3fb950")) <= 3 && far(crossing.edge, rgb("#3fb950")) <= 12 && crossing.dash > 0.2, `kesişen ${hex(crossing.fill)} ${hex(crossing.edge)} ${crossing.dash}`);
    near(gain, 1.2, 0.03, `parlaklık ${hex(g0)} ${hex(g1)}`);
    return { value: `üstünde +${(hover.width - still.width).toFixed(2)} piksel, parlaklık ×${gain.toFixed(2)}; seçili ${hex(picked.color)}; tutamaç ${g.size} piksel ${hex(g.in)}/${hex(g.edge)}, sıcak ${hex(hot.in)}; pencere ${hex(inside.fill)}/${hex(inside.edge)}, kesişen ${hex(crossing.fill)}/${hex(crossing.edge)} kesik` };
  });

  await test("T3.05", "Kayıtlı görünüm", async () => {
    await center(E + 100, N + 25, 750);
    await layerBox("K1").uncheck();
    const was = await seen();
    await run("Görünümü kaydet");
    await page.getByRole("dialog").getByLabel("Ad", { exact: true }).fill("Yakın");
    await page.getByRole("dialog").getByLabel("Kısayol").selectOption("1");
    await page.getByRole("dialog").getByRole("button", { name: "Kaydet", exact: true }).click();
    await layerBox("K1").check(); await layerBox("K2").uncheck();
    await page.keyboard.press("Home"); await frames(page, 3);
    await page.keyboard.press("Alt+1"); await frames(page, 3);
    const now = await seen();
    const states = [await layerBox("K1").isChecked(), await layerBox("K2").isChecked()];
    near(now.x, was.x, 1e-3, "x"); near(now.y, was.y, 1e-3, "y"); near(now.scale / was.scale, 1, 1e-6, "ölçek");
    need(!states[0] && states[1] && (await footerScale()) === 750, `${states} ${await footerScale()}`);
    await layerBox("K1").check();
    return { value: `yer farkı ${Math.hypot(now.x - was.x, now.y - was.y).toFixed(4)} m, ölçek 1/750, katmanlar aynı (Alt+1)` };
  });

  const colors = { K1: [255, 0, 0], K2: [0, 255, 0], K3: [0, 0, 255], K4: [255, 0, 255] };
  const panes = async (n) => (await run(["Tek", "İki", "Üç", "Dört"][n - 1] + " pencere"), frames(page, 3));
  /** Rengin kanal deseni: kenarı yumuşatılmış soluk piksel de sayılır. */
  const like = (r, g, b, color) => color.every((v, i) => (v ? [r, g, b][i] > 100 : [r, g, b][i] < 50));
  const inkIn = async (i, color) => {
    const b = await page.locator(".pane").nth(i).boundingBox();
    const p = await pixels(page, { x: Math.round(b.x) + 3, y: Math.round(b.y) + 3, width: Math.round(b.width) - 6, height: Math.round(b.height) - 6 }, CLEAN);
    let k = 0;
    for (let q = 0; q < p.raw.length; q += 4) if (like(p.raw[q], p.raw[q + 1], p.raw[q + 2], color)) k++;
    return k;
  };
  const focus = async (i) => { const b = await page.locator(".pane").nth(i).boundingBox(); await page.mouse.click(b.x + b.width - 30, b.y + b.height - 90); await escape(1); };

  await test("T3.06", "Çoklu pencere", async () => {
    await center(E + 100, N + 25, 1000);
    await panes(4);
    need((await page.locator(".pane").count()) === 4, "dört pencere yok");
    for (let i = 0; i < 4; i++) { await focus(i); await layerBox(`K${i + 1}`).uncheck(); }
    const seenInk = [];
    for (let i = 0; i < 4; i++) {
      await focus(i);
      const on = [];
      for (let k = 1; k <= 4; k++) on.push(await layerBox(`K${k}`).isChecked());
      need(on.every((v, k) => v === (k !== i)), `pencere ${i + 1}: ${on}`);
      const ink = [];
      for (const c of Object.values(colors)) ink.push(await inkIn(i, c));
      need(ink.every((v, k) => (v > 0) === (k !== i)), `pencere ${i + 1} pikselleri: ${ink}`);
      seenInk.push(ink.filter((v) => v).length);
      await layerBox(`K${i + 1}`).check();
    }
    return { value: `her pencerede yalnız kapatılan katman yok (${seenInk.join(", ")} renk), kutular birbirini etkilemedi` };
  });

  await test("T3.10", "Pencere ayarları", async () => {
    await panes(1);
    await center(E + 100, N + 90, 200);
    await panes(2);
    /** Noktanın sağındaki yazının pikselleri. */
    const label = async (i) => {
      const b = await page.locator(".pane").nth(i).boundingBox();
      const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
      const p = await pixels(page, { x: x - 60, y: y - 40, width: 130, height: 80 }, CLEAN);
      let k = 0;
      for (let q = 0; q < p.raw.length; q += 4) if (far([p.raw[q], p.raw[q + 1], p.raw[q + 2]], ground) > 60) k++;
      return k;
    };
    // imleç ortadaki noktanın üstünde kalmasın: vurgu, geldiği ana göre sayımı değiştirir
    const aside = async () => { const b = await page.locator(".pane").nth(0).boundingBox(); await page.mouse.move(b.x + b.width - 30, b.y + b.height - 90); await page.waitForTimeout(250); };
    await aside();
    const was = [await label(0), await label(1)];
    await focus(0); await run("Nokta numaraları"); await aside();
    const now = [await label(0), await label(1)];
    await run("Nokta numaraları");
    need(now[0] < was[0] - 40 && now[0] > 100 && now[1] === was[1], `${was} → ${now}`);
    return { value: `1. pencerede ${was[0]} → ${now[0]} boyalı piksel, 2. pencerede ${was[1]} → ${now[1]}` };
  });

  await test("T3.08", "Görüntü kümesi", async () => {
    await panes(1); await center(E + 70, N + 55, 1000); await escape();
    const l = await link();
    const box = { x: l.box.x + 60, y: l.box.y + 60, width: l.box.width - 120, height: l.box.height - 160 };
    const shot = async () => (await page.mouse.move(l.box.x + 5, l.box.y + 300), await page.waitForTimeout(250), (await pixels(page, box, CLEAN)).raw);
    const was = await shot();
    const count = (p) => { let k = 0; for (let q = 0; q < p.length; q += 4) if (far([p[q], p[q + 1], p[q + 2]], ground) > 40) k++; return k; };
    await page.mouse.click(...l.screen(E + 95, N + 40));
    await page.waitForFunction(() => document.querySelector(".edit").dataset.count === "1");
    await run("Yalnız seçileni göster"); await page.waitForTimeout(400); await escape();
    const only = await shot();
    await page.keyboard.press("F6"); await page.waitForTimeout(400);
    const back = await shot();
    let diff = 0;
    for (let q = 0; q < was.length; q++) if (was[q] !== back[q]) diff++;
    need(count(only) < count(was) / 3 && count(only) > 50 && diff === 0, `boyalı ${count(was)} → ${count(only)}, geri alınca ${diff} bayt farklı`);
    return { value: `boyalı piksel ${count(was)} → ${count(only)}; F6'dan sonra ${diff} bayt fark` };
  });

  await test("T3.09", "Çizim sırası", async () => {
    await center(E + 40, N + 100, 400); await escape();
    const l = await link();
    const green = async () => { const [a, b] = [l.screen(E + 22, N + 107), l.screen(E + 58, N + 93)]; await page.mouse.move(l.box.x + 5, l.box.y + 300); const p = await pixels(page, { x: Math.round(a[0]), y: Math.round(a[1]), width: Math.round(b[0] - a[0]), height: Math.round(b[1] - a[1]) }, CLEAN); let g = 0, r = 0; for (let q = 0; q < p.raw.length; q += 4) { const c = [p.raw[q], p.raw[q + 1], p.raw[q + 2]]; if (far(c, [0, 255, 0]) < 60) g++; if (far(c, [255, 0, 0]) < 60) r++; } return [g, r]; };
    const settle = () => page.waitForTimeout(500);
    await page.mouse.click(...l.screen(E + 22, N + 92)); await settle();
    need((await page.locator(".edit").getAttribute("data-count")) === "1", "tarama seçilmedi");
    await run("Öne getir"); await settle(); await escape();
    const over = await green();
    await run("Taramaları arkaya"); await settle(); await run("Yazıları öne"); await settle();
    const under = await green();
    need(over[0] === 0 && over[1] > 500 && under[0] > 500, `tarama önde ${over}, sonra ${under}`);
    return { value: `tarama öndeyken yazının ${over[0]} pikseli, toplu işten sonra ${under[0]} pikseli üstte` };
  });

  await test("T3.11", "Kuzey oku ve ölçek çubuğu", async () => {
    await center(E + 40, N + 40, 1000);
    const marks = async () => JSON.parse(await page.locator(".decor").getAttribute("data-marks"))[0];
    const { north: n0 } = await marks();
    await run("Görünümü döndür");
    await page.getByRole("dialog").locator("input").fill("40");
    await page.getByRole("dialog").getByRole("button", { name: "Kaydet", exact: true }).click();
    await frames(page, 3);
    const l = await link();
    const { north: n1, bar, px } = await marks();
    near((l.turn * 200) / Math.PI, 40, 0.01, "dönüklük");
    const conv = CONVERGENCE;
    const turnedBy = n1 - n0;
    near(((turnedBy % 360) + 540) % 360 - 180, 36, 0.02, "okun dönmesi");
    near(Math.abs(((n0 + 540) % 360) - 180), Math.abs(conv), 0.01, "coğrafi kuzey");
    near(bar * l.scale, px, 0.2, "çubuk");
    // çubuk ekrandan da ölçülür
    const p = await pixels(page, { x: l.box.x + l.box.width - px - 160, y: l.box.y + l.box.height - 36, width: px + 20, height: 6 }, ".cursor, .badge, .canvas > canvas:not(.decor) { visibility: hidden !important }");
    let best = 0;
    for (let j = 0; j < p.h; j++) { let [a, b] = [-1, -1]; for (let i = 0; i < p.w; i++) if (far(p.get(i, j), ground) > 150) { if (a < 0) a = i; b = i; } best = Math.max(best, (b - a) / p.k); }
    near(best, px, 2, "çizilen çubuk");
    await run("Kuzey yukarı");
    return { value: `görünüm 40 grad dönünce ok 36.00°'den ${Math.abs(Math.abs(turnedBy) - 36).toFixed(3)}° saptı; coğrafi kuzey farkı ${Math.abs(((n0 + 540) % 360) - 180).toFixed(4)}° (pyproj ${Math.abs(conv).toFixed(4)}°); çubuk ${bar} m = ${px.toFixed(1)} piksel, çizilen ${best.toFixed(1)}` };
  });

  await test("T3.13", "Ölçeğe göre ekran", async () => {
    await center(E + 100, N + 50, 1000);
    const l = await link();
    const mm = (100 * l.scale) / (96 / 25.4);
    near(mm, 100, 2, "100 m");
    // başka ölçülmüş ekran: 400 piksellik çizgi 80 mm
    await run("Ekran ölçüsü");
    const d = page.getByRole("dialog");
    await d.locator(".ruler input").fill("80"); await d.locator(".ruler button").click(); await page.keyboard.press("Escape");
    await scale(1000);
    const again = (100 * (await link()).scale) / 5;
    near(again, 100, 2, "ölçülen ekranda 100 m");
    return { value: `96 dpi ekranda ${mm.toFixed(2)} mm, 127 dpi olarak ölçülen ekranda ${again.toFixed(2)} mm`, note: "gerçek ekranda cetvelle ölçülmedi" };
  });
  const bad = problems.filter((p) => !/favicon/.test(p));
  if (bad.length) console.log("konsol:", bad.slice(0, 5));
} finally {
  if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/adim1.png` });
  await env.stop();
}
process.exitCode = rows.some((r) => !r.ok && !r.known) ? 1 : 0;
