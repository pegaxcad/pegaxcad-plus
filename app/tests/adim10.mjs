/**
 * Şartname T16.01–T16.04 ve Bölüm 16'nın satırları, ekrandan. Farkın ve nesnelerin geometrisi çekirdektedir
 * (`crates/pegax-project/tests/sahne.rs`), yer ve kot okuma `uc_boyut.mjs`, simülasyon `saha.mjs`.
 * Kullanım: node tests/adim10.mjs [test ya da bölüm adı: renk, gorunum, kesit, milyon]
 */
import { writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { need, table } from "./adim1-arac.mjs";
import { jobs } from "./kutu.mjs";
import { menu, start } from "./ortam.mjs";

const PORT = Number(process.env.PORT ?? 4571);
const only = process.argv[2] ?? "";
const all = [];
const problems = [];
const [X, Y] = [466000, 4205000];
/** `referans/sentetik_3b.py` */
const rise = (x, y) => 100 + 0.05 * x + 0.02 * y;
const gap = (x) => 0.05 * x - 5;
const med = (l) => [...l].sort((a, b) => a - b)[l.length >> 1];

async function session(file, terrain, f, { modules = {}, settings } = {}) {
  // tuval 587 × 663 pikseldir: ölçüler bu boyda yapılır, panellerin ölçüsünden bağımsızdır
  const env = await start({ file, port: PORT, viewport: { width: 1157, height: 953 } });
  const { page, ask, projectFile } = env;
  page.setDefaultTimeout(15000);
  const path = "C:\\x\\uc.pegax";
  const choices = await ask({ cmd: "choices" });
  const source = (name) => choices.find((c) => c.layer === name && (!terrain.kind || c.source.kind === terrain.kind)).source;
  const t = { ground: source(terrain.ground), ...(terrain.reference ? { reference: { kind: "surface", source: source(terrain.reference) } } : {}) };
  await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: true, terrain: t, modules } });
  await page.evaluate(([path, s]) => ((window.sonraki = path), s && localStorage.setItem("gorunum3b", JSON.stringify(s))), [path, settings]);
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").getByText("TIN", { exact: true }).first().waitFor({ timeout: 60000 }); // bir milyon üçgende uzun sürer
  await menu(page)("3B görünüm");
  const panel = page.locator(".solid");
  const setup = async (f) => { await jobs(page).fill("3B görünüm ayarları", f); await settled(); };
  const canvas = page.locator(".solid canvas");
  const settled = async (where = page) => {
    await page.waitForTimeout(150);
    await where.locator('.solid canvas[data-ready="hazır"]').waitFor({ timeout: 60000 });
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  };
  await settled();
  if (process.env.OLCU) console.log("tuval", await canvas.boundingBox());
  const o = {
    env, page, ask, panel, setup, canvas, settled,
    box: () => canvas.boundingBox(),
    /** İmlecin altında okunan yer ve kot (yazıldığı basamakla). */
    read: async (x, y) => {
      await page.mouse.move(x, y);
      await settled();
      return (await page.locator("footer .coord output").allInnerTexts()).map((v) => Number(v.replace(/\s/g, "")));
    },
    /** Ekrandaki pikseller, [r, g, b]. */
    pixels: async (points) => {
      const png = (await page.screenshot()).toString("base64");
      return page.evaluate(async ([b64, points]) => {
        const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
        const c = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
        c.drawImage(bmp, 0, 0);
        return points.map(([x, y]) => [...c.getImageData(Math.floor(x), Math.floor(y), 1, 1).data].slice(0, 3));
      }, [png, points]);
    },
    colors: (names) => page.evaluate((names) => names.map((n) => {
      const v = parseInt(getComputedStyle(document.documentElement).getPropertyValue(`--${n}`).trim().slice(1), 16);
      return [v >> 16, (v >> 8) & 255, v & 255];
    }), names),
    /** Verilen rengin tuvaldeki piksel sayısı (`off` kanal farkına kadar). */
    count: async (name, off = 6) => {
      const [c] = await o.colors([name]);
      const b = await o.box();
      const png = (await page.screenshot({ clip: b })).toString("base64");
      return page.evaluate(async ([b64, c, off]) => {
        const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
        const g = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
        g.drawImage(bmp, 0, 0);
        const p = g.getImageData(0, 0, bmp.width, bmp.height).data;
        let n = 0;
        for (let i = 0; i < p.length; i += 4) if (c.every((v, k) => Math.abs(p[i + k] - v) <= off)) n++;
        return n;
      }, [png, c, off]);
    },
    only: async (on) => {
      await setup(async (box) => { for (const k of ["Gölgelendirme", "Eşyükselti çizgileri", "Çizimi araziye ser", "Kotlu nesneler", "Üçgen kenarları", "Yapılar", "Kesit düzlemi"]) await box.getByLabel(k, { exact: true }).setChecked(on.includes(k)); });
    },
    /** Hazır bakış, komut paletinden. */
    view: async (name, wait = true) => {
      await page.keyboard.press("Control+k");
      await page.locator(".palette input").fill(name);
      await page.locator(".palette [role=option]").filter({ has: page.getByText(name, { exact: true }) }).first().click();
      if (wait) await settled();
    },
    /** Küpün o an görünen yüzünden ya da köşesinden. */
    cube: async (name) => { await page.locator(`.viewcube button[title="${name}"]`).first().click(); await settled(); },
    lift: async (v) => { await setup((box) => box.getByLabel("Düşey abartma").fill(String(v))); },
  };
  const { test, rows } = table(async (id) => {
    if (process.env.EKRAN) await page.screenshot({ path: join(process.env.EKRAN, `adim10-${id}.png`) });
  });
  o.test = (id, ...rest) => (!/^T/.test(only) || only.split(",").includes(id) ? test(id, ...rest) : undefined);
  try {
    await f(o);
  } finally {
    problems.push(...env.problems);
    all.push(...rows);
    await env.stop();
  }
}
const close = (a, b, tol, what) => need(a.every((v, k) => Math.abs(v - b[k]) <= tol), `${what}: ${a} / ${b}`);
/** Tuvalin ortasındaki bir ızgaranın noktaları. */
const grid = (b, n, from = 0.25, to = 0.75) => Array.from({ length: n * n }, (_, k) => [Math.round(b.x + b.width * (from + ((to - from) * (k % n)) / (n - 1))) + 0.5, Math.round(b.y + b.height * (from + ((to - from) * Math.floor(k / n)) / (n - 1))) + 0.5]);

async function colours() {
  await session("uc_boyut/nesneler.dxf", { ground: "ZEMIN", reference: "TASARIM", kind: "points" }, async (o) => {
    const { page, panel, setup, test } = o;
    await test("T16.02", "Kota göre renk, ölçekle birebir", async () => {
      await setup((box) => box.getByLabel("Zemin rengi").selectOption("height"));
      await o.only([]);
      await o.view("Üstten bak");
      const ramp = await o.colors(["height-0", "height-1", "height-2", "height-3"]);
      const [low, high] = [rise(0, 0), rise(200, 160)];
      // ölçekte yazan kotlar
      const legend = (await page.locator(".solid .legend:not(.parts) li").allInnerTexts()).map((s) => parseFloat(s));
      close(legend, [high, low + (2 * (high - low)) / 3, low + (high - low) / 3, low], 0.051, "ölçek");
      let [worst, n] = [0, 0];
      const spots = grid(await o.box(), 5);
      const colours = await o.pixels(spots);
      for (const [i, s] of spots.entries()) {
        const [x, y, z] = await o.read(...s);
        if (Number.isNaN(z)) continue;
        need(Math.abs(z - rise(x - X, y - Y)) < 0.011, `kot ${z}`);
        const f = (3 * (rise(x - X, y - Y) - low)) / (high - low);
        const k = Math.min(2, Math.floor(f));
        const want = ramp[k].map((v, c) => v + (ramp[k + 1][c] - v) * (f - k));
        worst = Math.max(worst, ...want.map((v, c) => Math.abs(v - colours[i][c])));
        n++;
      }
      need(n >= 20 && worst <= 1.5, `${n} yer, en büyük kanal farkı ${worst}`);
      return { value: `${n} yerde piksel, ölçekten hesaplanan renkle aynı: en büyük kanal farkı ${worst.toFixed(1)}/255` };
    });
    await test("T16.02b", "Eğime göre renk", async () => {
      await setup((box) => box.getByLabel("Zemin rengi").selectOption("slope"));
      await o.settled();
      // düzlemin eğimi √(0,05² + 0,02²) = %5,4: ikinci sınıf
      const [want] = await o.colors(["slope-1"]);
      for (const c of await o.pixels(grid(await o.box(), 3))) close(c, want, 1, "eğim rengi");
      need((await page.locator(".solid .legend:not(.parts) li").allInnerTexts()).includes("%5–15"), "ölçek");
      return { value: "%5,4 eğimli düzlemin her yeri %5–15 renginde" };
    });
    await test("T16.03", "Kazı-dolgu farkının renk eşikleri", async () => {
      await setup(async (box) => {
        await box.getByLabel("Zemin rengi").selectOption("difference");
        await box.getByLabel("Eşik aralığı (m)").fill("1,5");
      });
      await o.settled();
      const names = Array.from({ length: 7 }, (_, i) => `diff-${i}`);
      const bands = await o.colors(names);
      const s = 1.5;
      const legend = await page.locator(".solid .legend:not(.parts) li").allInnerTexts();
      need(legend.length === 7 && legend[0].includes("Kazı > 3") && legend[3].includes("±0.2") && legend[6].includes("Dolgu > 3"), legend.join(" | "));
      const b = await o.box();
      const spots = Array.from({ length: 41 }, (_, k) => [Math.round(b.x + b.width * (0.2 + 0.015 * k)) + 0.5, Math.round(b.y + b.height / 2) + 0.5]);
      const colours = await o.pixels(spots);
      const seen = new Set();
      let n = 0;
      for (const [i, p] of spots.entries()) {
        const [x] = await o.read(...p);
        if (Number.isNaN(x)) continue;
        const d = gap(x - X);
        // okunan yer cm'ye yuvarlıdır: eşiğe 1 cm'den yakın yer sayılmaz
        if ([0.1 * s, s, 2 * s].some((v) => Math.abs(Math.abs(d) - v) < 0.002)) continue;
        const far = Math.abs(d) <= 0.1 * s ? 0 : Math.abs(d) <= s ? 1 : Math.abs(d) <= 2 * s ? 2 : 3;
        const band = d > 0 ? 3 - far : 3 + far;
        close(colours[i], bands[band], 1, `x ${x - X}, fark ${d}`);
        seen.add(band);
        n++;
      }
      need(n > 20 && seen.size === 7, `${n} yer, ${[...seen]}`);
      return { value: `${n} yerde piksel, hesaplanan farkın sınıfında; 7 sınıfın hepsi görüldü (kesin hacim: sahne.rs)` };
    });
    await test("T16.04", "Düşey abartma 5×", async () => {
      await setup((box) => box.getByLabel("Zemin rengi").selectOption("height"));
      await o.only(["Kotlu nesneler"]);
      await o.lift(1);
      await o.view("Güneyden bak");
      // düz bakışta düşey çizginin (kotu 110–125) ekrandaki boyu, uzaklık değişmediğinden yalnız abartmayla değişir
      const run = async () => {
        const b = await o.box();
        const png = (await page.screenshot({ clip: b })).toString("base64");
        return page.evaluate(async (b64) => {
          const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
          const g = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
          g.drawImage(bmp, 0, 0);
          const p = g.getImageData(0, 0, bmp.width, bmp.height).data;
          let most = 0;
          for (let x = 0; x < bmp.width * 0.8; x++) for (let y = 0, n = 0; y < bmp.height; y++) {
            const i = 4 * (y * bmp.width + x);
            // çizgi iki sütuna bölünmüş olabilir: zeminden parlak ve renksiz
            const on = Math.min(p[i], p[i + 1], p[i + 2]) > 90 && Math.max(p[i], p[i + 1], p[i + 2]) - Math.min(p[i], p[i + 1], p[i + 2]) < 24;
            most = Math.max(most, (n = on ? n + 1 : 0));
          }
          return most;
        }, png);
      };
      const one = await run();
      const written = page.locator(".solid .scale");
      need((await written.innerText()).includes("×1"), "oran");
      await o.lift(5);
      need((await written.innerText()).includes("×5"), "oran");
      const five = await run();
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/bes.png` });
      need(one > 20 && Math.abs(five - 5 * one) <= 5, `${one} → ${five} piksel`);
      // okunan kot abartılmamıştır
      await o.view("Güneydoğudan izometrik");
      let n = 0;
      for (const s of grid(await o.box(), 4, 0.4, 0.6)) {
        const [x, y, z] = await o.read(...s);
        if (Number.isNaN(z)) continue;
        need(Math.abs(z - rise(x - X, y - Y)) < 0.02, `kot ${z} / ${rise(x - X, y - Y)}`);
        n++;
      }
      need(n > 6, `${n} yer`);
      return { value: `15 m'lik düşey çizgi 1×'te ${one}, 5×'te ${five} piksel; ${n} yerde okunan kot gerçek` };
    });
  });
}

async function views() {
  await session("uc_boyut/nesneler.dxf", { ground: "ZEMIN", kind: "points" }, async (o) => {
    const { page, panel, setup, test } = o;
    const b = await o.box();
    const mid = [b.x + b.width / 2, b.y + b.height / 2];
    await test("16.1", "Fare: Shift+orta tuş döndürür, orta tuş kaydırır, tekerlek yaklaştırır", async () => {
      const middle = async () => o.read(...mid);
      const drag = async (keys, button) => {
        for (const k of keys) await page.keyboard.down(k);
        await page.mouse.move(...mid);
        await page.mouse.down({ button });
        await page.mouse.move(mid[0] + 90, mid[1] + 30, { steps: 4 });
        await page.mouse.up({ button });
        for (const k of keys) await page.keyboard.up(k);
      };
      const turn = () => page.evaluate(() => document.querySelector(".viewcube > div").style.transform);
      const [p, t0] = [await middle(), await turn()];
      await drag(["Shift"], "middle");
      const [q, t1] = [await middle(), await turn()];
      need(t0 !== t1 && Math.hypot(q[0] - p[0], q[1] - p[1]) < 1.5, `dönme: ${p} / ${q}`);
      await drag([], "middle");
      const [r, t2] = [await middle(), await turn()];
      need(t1 === t2 && Math.hypot(r[0] - q[0], r[1] - q[1]) > 5, `kaydırma: ${q} / ${r}`);
      const wide = async () => { const [a, c] = [await o.read(mid[0] - 60, mid[1]), await o.read(mid[0] + 60, mid[1])]; return Math.hypot(a[0] - c[0], a[1] - c[1]); };
      const before = await wide();
      await page.mouse.move(...mid);
      for (let k = 0; k < 4; k++) await page.mouse.wheel(0, -200);
      await o.settled();
      const after = await wide();
      need(after < 0.6 * before, `yaklaşma: ${before} → ${after}`);
      return { value: `döndürürken ortadaki yer sabit; tekerlekle 120 piksel ${before.toFixed(0)} m'den ${after.toFixed(0)} m'ye` };
    });
    await test("16.2", "Hazır bakışlar: üst, dört yan, dört köşe, küpten", async () => {
      // bakışta sağa ve ileriye gidince artan yön
      const want = { "Üstten bak": [1, 0], "Güneybatıdan izometrik": [1, -1], "Güneydoğudan izometrik": [1, 1], "Kuzeydoğudan izometrik": [-1, 1], "Kuzeybatıdan izometrik": [-1, -1] };
      for (const [name, [dx, dy]] of Object.entries(want)) {
        await o.cube(name);
        const [a, c] = [await o.read(mid[0] - 80, mid[1]), await o.read(mid[0] + 80, mid[1])];
        const l = Math.hypot(c[0] - a[0], c[1] - a[1]) * Math.hypot(dx, dy);
        close([(c[0] - a[0]) / l, (c[1] - a[1]) / l], [dx, dy].map((v) => v / Math.hypot(dx, dy) ** 2), 0.05, name); // yüzey eğimlidir: ekranda yatay iki nokta eşit uzaklıkta değildir
      }
      // yandan bakış yataydır: sağın yönü küpün dönüşünden okunur
      const right = () => page.evaluate(() => { const m = new DOMMatrix(document.querySelector(".viewcube > div").style.transform); return { m11: m.m11, m21: m.m21 }; });
      for (const [name, [x, y]] of Object.entries({ "Kuzeyden bak": [-1, 0], "Güneyden bak": [1, 0] })) {
        await o.view(name === "Kuzeyden bak" ? "Kuzeybatıdan izometrik" : "Güneybatıdan izometrik");
        await o.cube(name);
        const m = await right();
        close([m.m11, m.m21], [x, y], 1e-3, name);
      }
      // öteki yanlar komuttan
      for (const [name, y] of [["Doğudan bak", 1], ["Batıdan bak", -1]]) {
        await o.view(name);
        const m = await right();
        close([m.m11, m.m21], [0, y], 1e-3, name);
      }
      return { value: "9 bakış; yönleri okunan koordinattan ve küpten" };
    });
    await test("16.3", "Üçgen kenarları, gölgelendirme", async () => {
      await o.view("Üstten bak");
      await setup((box) => box.getByLabel("Zemin rengi").selectOption("plain"));
      await o.only([]);
      const flat = await o.count("solid-ground", 1);
      await o.only(["Üçgen kenarları"]);
      const edged = await o.count("solid-ground", 1);
      need(edged < 0.97 * flat && edged > 0.6 * flat, `kenarlar: ${flat} → ${edged}`);
      await o.only(["Gölgelendirme"]);
      const lit = await o.count("solid-ground", 1);
      need(flat > 50000 && lit < 0.01 * flat, `gölge: ${flat} → ${lit}`);
      return { value: `kenarlar ${flat - edged} piksel; gölge kapalıyken zeminin bütünü tek renk` };
    });
    await test("16.4", "Kotlu nesneler ve 3B yüzler kendi kotunda", async () => {
      await o.view("Üstten bak");
      await o.only(["Kotlu nesneler"]);
      await page.mouse.move(...mid);
      // küpün üst yüzü (150–160, 120–130) 120 m kotundadır: üstüne gelinen yer bulunur
      let found = null;
      for (let i = 0; i < 26 && !found; i++) for (let j = 0; j < 22 && !found; j++) {
        const r = await o.read(b.x + b.width * 0.5 + i * 12, b.y + b.height * 0.1 + j * 12);
        if (Math.abs(r[2] - 120) < 0.011) found = r;
      }
      need(found && found[0] - X > 149 && found[0] - X < 161 && found[1] - Y > 119 && found[1] - Y < 131, `yüz ${found}`);
      await o.only([]);
      return { value: `3B yüzün üstünde okunan: ${found.map((v) => v.toFixed(2)).join(", ")}` };
    });
    await test("16.5", "Yükseltilmiş yapılar", async () => {
      await o.only(["Yapılar"]);
      await setup(async (box) => {
        await box.getByLabel("Yapı katmanı").selectOption("BINA");
        await box.getByText("1 yapının altında zemin yok").waitFor();
      });
      await o.settled();
      // kat yazısı "B+3K": çatı, en yüksek köşedeki zeminden 9 m yukarıda
      const roof = rise(40, 30) + 9;
      let found = null;
      for (let i = 0; i < 24 && !found; i++) for (let j = 0; j < 14 && !found; j++) {
        const r = await o.read(b.x + b.width * 0.18 + i * 14, b.y + b.height * 0.6 + j * 14);
        if (Math.abs(r[2] - roof) < 0.011) found = r;
      }
      need(found, "çatı bulunamadı");
      return { value: `“B+3K” yazılı yapının çatısı ${roof.toFixed(2)} m; zemini olmayan yapı söylendi` };
    });
    await test("16.6", "Ayrı pencere", async () => {
      const [popup] = await Promise.all([page.waitForEvent("popup"), o.view("3B ayrı pencere", false)]);
      await o.settled(popup);
      need((await page.locator(".solid").count()) === 0, "ana pencerede kaldı");
      need((await popup.locator(".solid canvas").count()) === 1 && /3B görünüm/.test(await popup.title()), `pencere: ${await popup.locator(".solid canvas").count()} tuval, “${await popup.title()}”`);
      const box = await popup.locator(".solid canvas").boundingBox();
      await popup.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.waitForTimeout(200);
      const r = (await page.locator("footer .coord output").allInnerTexts()).map((v) => Number(v.replace(/\s/g, "")));
      need(!Number.isNaN(r[2]), "ayrı pencerede kot okunmadı");
      if (process.env.EKRAN) await popup.screenshot({ path: join(process.env.EKRAN, "adim10-pencere.png") });
      await o.view("3B ayrı pencere");
      await o.settled();
      need(popup.isClosed(), "pencere kapanmadı");
      // pencerenin kendisi kapatılınca da görünüm geri gelir
      const [again] = await Promise.all([page.waitForEvent("popup"), o.view("3B ayrı pencere", false)]);
      await o.settled(again);
      await again.close({ runBeforeUnload: false });
      await o.settled();
      return { value: `ayrı pencerede okunan kot ${r[2]}; iki yoldan da ana pencereye döndü` };
    });
  });
}

async function sections() {
  await session("uc_boyut/nesneler.dxf", { ground: "ZEMIN", reference: "TASARIM", kind: "points" }, async (o) => {
    const { page, panel, setup, test } = o;
    const path = () => page.evaluate(() => window.ayarlar.at(-1).section.path);
    const grip = (name) => page.locator(".grips").getByRole("button", { name, exact: true });
    const drag = async (name, dx, dy) => {
      const g = await grip(name).boundingBox();
      await page.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
      await page.mouse.down();
      await page.mouse.move(g.x + g.width / 2 + dx, g.y + g.height / 2 + dy, { steps: 5 });
      await page.mouse.up();
      await page.waitForTimeout(400);
      await o.settled();
    };
    await test("16.7", "Kesit düzlemi taşınır, kesit penceresi bağlı", async () => {
      await o.only(["Kesit düzlemi"]);
      await grip("Kesit düzlemini taşı").waitFor();
      close((await path()).flat(), [X, Y + 80, X + 200, Y + 80], 0.01, "ilk düzlem");
      // kesit penceresi görünümün üstünde açılır; düzlemi örtmesin diye köşeye çekilir
      await jobs(page).open("Kesit al");
      const head = await page.locator(".jobwin:visible > header").boundingBox();
      await page.mouse.move(head.x + 150, head.y + 12); await page.mouse.down(); await page.mouse.move(160, 30, { steps: 5 }); await page.mouse.up();
      const all = await page.locator(".jobwin:visible").boundingBox();
      await page.mouse.move(all.x + all.width - 5, all.y + all.height - 5); await page.mouse.down(); await page.mouse.move(560, 500, { steps: 5 }); await page.mouse.up();
      const chart = page.getByRole("region", { name: "Boy kesit" });
      const scenes = async () => page.evaluate(() => window.sahneler ?? 0);
      const before = await scenes();
      await o.view("Üstten bak");
      await drag("Kesit düzlemini taşı", 25, -90);
      const p = await path();
      need(p[0][1] === p[1][1] && p[0][1] > Y + 90 && Math.abs(p[0][0] - X) < 1e-6 && Math.abs(p[1][0] - X - 200) < 1e-6, `dik taşınmadı ${JSON.stringify(p)}`);
      need((await scenes()) === before, "düzlem oynayınca yüzey yeniden istendi");
      // kesit penceresinin kotları yeni hattınkidir
      const s = await page.evaluate(() => window.arazi({ cmd: "heights", points: [] }).then(() => window.ayarlar.at(-1).section));
      const heights = await o.ask({ cmd: "heights", points: s.path });
      close(heights, s.path.map(([x, y]) => rise(x - X, y - Y)), 0.001, "uçların kotu");
      await drag("Kesit düzleminin 2. ucu", -60, 60);
      const q = await path();
      close(q[0], p[0], 1e-6, "sabit uç");
      need(Math.hypot(q[1][0] - p[1][0], q[1][1] - p[1][1]) > 10, "uç taşınmadı");
      need(await chart.count(), "kesit penceresi yok");
      return { value: `düzlem kendine dik ${(p[0][1] - Y - 80).toFixed(1)} m gitti, ucu döndürdü; kesit penceresi yeni hattı gösterir, yüzey yeniden alınmaz` };
    });
    await test("16.8", "Kesilen taraf gizlenir, imleç bağlı", async () => {
      // kesmeden önce, aynı bakışta: kenar yumuşatması tek tük pikseli bu renge yaklaştırabilir
      await o.view("Güneyden bak");
      const plain = await o.count("solid-earth", 2);
      await setup((box) => box.getByLabel("Öndeki tarafı gizle").check());
      await o.settled();
      const earth = await o.count("solid-earth", 2);
      need(plain < 10 && earth > 1500, `kesit yüzü ${plain} → ${earth}`);
      await setup((box) => box.getByLabel("Öndeki tarafı gizle").uncheck());
      await o.settled();
      // yavaş makinede yeni kare gecikebilir
      let left = earth;
      for (let k = 0; k < 20 && left !== plain; k++) { left = await o.count("solid-earth", 2); if (left !== plain) await page.waitForTimeout(150); }
      need(left === plain, `yüz kaldı: ${plain} → ${left}`);
      // kesit penceresinde gezen imleç düzlemde düşey çizgidir
      await jobs(page).open("Kesit al");
      const none = await o.count("accent", 125);
      const g = await page.getByRole("region", { name: "Boy kesit" }).locator("svg, canvas").first().boundingBox();
      await page.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
      await page.waitForTimeout(250);
      const mark = await o.count("accent", 125);
      need(mark > none + 15, `işaret ${none} → ${mark}`);
      return { value: `kesit yüzü ${earth} piksel; imlecin çizgisi ${mark - none} piksel` };
    });
  });
}

/** 501 001 nokta, 1 000 000 üçgen. */
function million() {
  const out = [];
  const [nx, ny] = [1001, 501];
  for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) out.push(`0\nPOINT\n8\nZEMIN\n10\n${X + 5 * i}\n20\n${Y + 5 * j}\n30\n${(100 + 40 * Math.sin(i / 60) * Math.cos(j / 45) + 6 * Math.sin(i / 7 + j / 9)).toFixed(3)}`);
  const f = join(tmpdir(), "milyon-ucgen.dxf");
  writeFileSync(f, `0\nSECTION\n2\nENTITIES\n${out.join("\n")}\n0\nENDSEC\n0\nEOF\n`);
  return f;
}
async function heavy() {
  await session(million(), { ground: "ZEMIN", kind: "points" }, async (o) => {
    const { page, test } = o;
    await test("T16.01", "Bir milyon üçgenli yüzeyi döndürme", async () => {
      const b = await o.box();
      const n = await page.evaluate(() => Number(document.querySelector(".solid canvas").dataset.triangles));
      need(n >= 999000, `${n} üçgen`);
      const chip = await page.evaluate(() => {
        const gl = document.createElement("canvas").getContext("webgl2");
        return String(gl.getParameter(gl.getExtension("WEBGL_debug_renderer_info")?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER));
      });
      const soft = /swiftshader|llvmpipe|software/i.test(chip);
      await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
      await page.mouse.down();
      // süre, çizimin bitmesi beklenerek ölçülür (readPixels): tarayıcının kare sayacı, geride kalan ekran kartını göstermez
      const list = await page.evaluate(async ([x, y]) => {
        const el = document.querySelector(".solid canvas");
        const gl = el.getContext("webgl2");
        const frame = () => new Promise((r) => requestAnimationFrame(r));
        const [out, one] = [[], new Uint8Array(4)];
        const until = performance.now() + 12000;
        for (let k = 0; k < 120 && performance.now() < until; k++) {
          await frame();
          el.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, pointerId: 1, isPrimary: true, clientX: x + 3 * ((k % 60) + 1), clientY: y + (k % 20), buttons: 1 }));
          await frame();
          const t = performance.now();
          gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, one);
          out.push([performance.now() - t, el.dataset.coarse === "true"]);
        }
        return out;
      }, [b.x + b.width / 2, b.y + b.height / 2]);
      await page.mouse.up();
      const of = (coarse) => list.filter((l) => l[1] === coarse).map((l) => l[0]);
      const [full, thin] = [of(false), of(true)];
      await o.settled();
      await page.waitForTimeout(400);
      const rest = await page.evaluate(() => document.querySelector(".solid canvas").dataset.coarse);
      need(rest === "false", "durunca bütün yüzey çizilmedi");
      const value = `${n} üçgen; bütün yüzeyle kare ${full.length ? med(full).toFixed(1) : "–"} ms, seyreltilmişle ${thin.length ? med(thin).toFixed(1) : "–"} ms (${chip.slice(0, 60)})`;
      // ekran kartı yoksa hedef ölçülemez; seyreltmenin işe yaradığı denetlenir
      if (soft) need(thin.length > 5 && med(thin) < 0.7 * med(full), value);
      else need(med(list.map((l) => l[0])) <= 17.5, value);
      return { value, note: soft ? "ekran kartı yok: 60 kare/s hedefi bu makinede ölçülemez" : undefined };
    });
  });
}

const PARTS = { renk: colours, gorunum: views, kesit: sections, milyon: heavy };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
