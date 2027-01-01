/**
 * Şartname T1.01–T1.06, T1.10, T1.11 (arayüz), T3.07 (bağlı pencereler) ve T3.12 (arka plan haritası).
 * T1.12 `tasarim.mjs` ile elle, T1.13 `adim1-acilis.sh` ile, T1.14 ve T3.02 `adim1-milyon.mjs` ile ölçülür.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { dxf, far, frames, hex, line, need, pixels, point, poly, rgb, table, text, tools } from "./adim1-arac.mjs";
import { menu, start } from "./ortam.mjs";

const PORT = Number(process.env.PORT ?? 4371);
const only = process.argv[2];
const near = (a, b, tol, what) => need(Math.abs(a - b) <= tol, `${what}: ${a} / ${b}`);
const all = [];
const problems = [];

/** Bir çizimle açılan pencere ve içindeki testler. */
async function session(options, f) {
  const env = await start({ port: PORT, viewport: { width: 1480, height: 900 }, ...options });
  env.page.setDefaultTimeout(8000);
  const { test, rows } = table(async (id) => {
    if (process.env.EKRAN) await env.page.screenshot({ path: `${process.env.EKRAN}/${id}.png` });
    for (let k = 0; k < 3; k++) await env.page.keyboard.press("Escape");
  });
  try {
    await f(env, tools(env.page), test);
  } finally {
    problems.push(...env.problems);
    all.push(...rows);
    await env.stop();
  }
}

/** Arayüz sözlükleri, kaynaktan. */
const source = readFileSync(join(import.meta.dirname, "../src/i18n.ts"), "utf8");
const words = (head) => {
  const i = source.indexOf(head);
  return new Function(`return ${source.slice(i + head.length - 1, source.indexOf("\n}", i) + 2)}`)();
};

async function interfaceTests() {
  // parselin köşeleri 99 990 ile 100 010 arasında: basamak sayısı satırdan satıra değişir
  const [E, N] = [99990, 999980];
  const file = dxf("arayuz.dxf", [["0", 7], ["PARCEL", 2], ["EDGE", 3], ["POINTS", 7]], [
    poly("PARCEL", [[E, N], [E + 40.25, N], [E + 40.25, N + 30.5], [E, N + 30.5]], true), text("PARCEL", E + 15, N + 14, 3, "128/4"),
    line("EDGE", E + 50, N, E + 90, N), point("POINTS", E + 70, N + 20),
  ]);
  await session({ file }, async ({ page }, { link, run, open }, test) => {
    await open();
    const tabs = page.locator(".ribbontabs");
    const tab = (name) => tabs.getByRole("tab", { name, exact: true });
    const quick = page.locator(".quick");
    const click = async (x, y) => { await page.mouse.click(...(await link()).screen(x, y)); await page.waitForTimeout(250); };
    const escape = async () => { for (let k = 0; k < 2; k++) await page.keyboard.press("Escape"); await frames(page); };
    const parcel = () => click(E + 20, N);

    await test("T1.01", "Çalışma düzeni", async () => {
      const names = async () => (await tabs.getByRole("tab").allInnerTexts()).join(" ");
      const all = "Giriş Ekle Açıklama Görünüm Yönet Çıktı Nokta Yüzey Yol Kazı Altyapı";
      need((await names()) === all, `sekmeler: ${await names()}`);
      const on = () => tabs.locator('[role=tab][aria-selected="true"]').innerText();
      await tab("Görünüm").click();
      // seçim sekme açmaz, değiştirmez: ne kapalı çizgi ne nokta
      await parcel();
      need((await names()) === all && (await on()) === "Görünüm", `kapalı çizgi seçilince: ${await on()}`);
      await escape();
      await click(E + 70, N + 20);
      need((await names()) === all && (await on()) === "Görünüm", `nokta seçilince: ${await on()}`);
      const color = await tab("Görünüm").evaluate((e) => { const s = getComputedStyle(e); return `${s.borderBottomColor} ${getComputedStyle(e, "::after").backgroundColor} ${s.boxShadow}`; });
      await escape();
      await tab("Giriş").click();
      return { value: `on bir sekme hep durur, seçim sekmeyi değiştirmez (${color})` };
    });

    await test("T1.02", "Komut arama", async () => {
      await page.keyboard.press("Control+k");
      const box = page.locator(".palette input");
      // girişten sonuç satırlarının değişmesine kadar geçen süre, sayfanın kendi saatiyle
      await page.evaluate(() => {
        window.sureler = [];
        let from = 0;
        document.addEventListener("input", () => (from = performance.now()), true);
        new MutationObserver(() => from && (sureler.push(performance.now() - from), (from = 0))).observe(document.querySelector(".palette"), { subtree: true, childList: true, characterData: true, attributes: true });
      });
      const first = [];
      for (const q of ["ote", "offset", "ötele"]) {
        await box.fill("");
        await box.pressSequentially(q, { delay: 90 });
        first.push(await page.locator('.palette [role="option"] .name').first().innerText());
      }
      const times = await page.evaluate(() => window.sureler);
      const worst = Math.max(...times);
      await escape();
      need(first.every((s) => s === "Ofset") && times.length >= 16 && worst <= 30, `${first}; ${times.length} tuşta en çok ${worst.toFixed(1)} ms`);
      return { value: `üçünde de ilk sırada; ${times.length} tuşta en uzun ${worst.toFixed(1)} ms`, note: "başlığı tasarımdaki gibi “Ofset”" };
    });

    await test("T1.03", "Bağlam çubuğu", async () => {
      const lists = [];
      for (const [name, at, want] of [
        ["kapalı polyline", [E + 20, N], ["Ofset", "Alanı yaz", "Kübaj sınırı yap", "Kenar uzunlukları"]],
        ["çizgi", [E + 60, N], ["Ofset", "Böl", "Uzat", "Köşe ekle", "Kenar uzunlukları"]],
        ["nokta", [E + 70, N + 20], ["Taşı", "Kopyala", "Aplikasyon", "Sil"]],
      ]) {
        await escape();
        await click(...at);
        const got = await quick.locator("button:not(.picks button)").allInnerTexts(); // kip düğmeleri (T4.14) her türde aynıdır
        need(String(got) === String(want), `${name}: ${got}`);
        lists.push(`${name}: ${got.join(", ")}`);
      }
      await escape();
      return { value: lists.join("; ") };
    });

    await test("T1.10", "Yazı tipi", async () => {
      await parcel();
      const cols = await page.locator(".properties table").first().evaluate((t) => {
        const out = {};
        for (const tr of t.querySelectorAll("tbody tr")) [...tr.cells].forEach((td, i) => {
          const walk = document.createTreeWalker(td, NodeFilter.SHOW_TEXT);
          for (let n = walk.nextNode(); n; n = walk.nextNode()) {
            const k = n.data.lastIndexOf(".");
            if (k < 0) continue;
            const r = document.createRange();
            r.setStart(n, k); r.setEnd(n, k + 1);
            (out[i] ??= []).push([n.data, r.getBoundingClientRect().left, getComputedStyle(td).fontFamily]);
          }
        });
        return Object.values(out);
      });
      need(cols.length >= 2, `sütun ${cols.length}`);
      const spread = cols.map((c) => Math.max(...c.map((v) => v[1])) - Math.min(...c.map((v) => v[1])));
      const lengths = cols.map((c) => new Set(c.map((v) => v[0].length)).size);
      const fonts = new Set(cols.flat().map((v) => v[2].split(",")[0].replaceAll('"', "")));
      need(Math.max(...lengths) > 1, "değişen basamak sayısı yok");
      need(Math.max(...spread) < 0.05 && [...fonts].every((f) => /JetBrains Mono/.test(f)), `${spread} ${[...fonts]}`);
      const loaded = await page.evaluate(() => [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family.replaceAll('"', "")));
      need(loaded.some((f) => /Inter/.test(f)) && loaded.some((f) => /JetBrains/.test(f)), `yüklü yazı tipleri ${loaded}`);
      await escape();
      return { value: `E ve N sütunlarında noktaların yatay farkı ${Math.max(...spread).toFixed(3)} piksel (${cols[0].map((v) => v[0]).slice(0, 2).join(" / ")}), ${[...fonts].join()}` };
    });

    /** Panellerin ve sekmenin yeri. */
    const shape = () => page.evaluate(() => ({
      docks: [...document.querySelectorAll(".dockgroup:not([hidden])")].map((g) => { const r = g.getBoundingClientRect(); return [g.className, ...[...g.querySelectorAll(".host")].map((h) => h.dataset.panel), ...[r.x, r.y, r.width, r.height].map(Math.round)].join(" "); }),
      tab: document.querySelector('.ribbontabs [aria-selected="true"]')?.textContent,
    }));
    const drag = async (from, to) => {
      await page.mouse.move(...from); await page.mouse.down();
      await page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 }); await page.mouse.move(...to, { steps: 4 });
      await page.mouse.up(); await frames(page, 3);
    };

    await test("T1.04", "Paneller", async () => {
      const was = await shape();
      const b = await page.locator('.host[data-panel="explorer"]').boundingBox();
      await drag([b.x + 100, b.y + 20], [1465, 600]);
      const now = await shape();
      need(JSON.stringify(now) !== JSON.stringify(was), "panel taşınmadı");
      await page.reload();
      await open();
      const back = await shape();
      need(JSON.stringify(back.docks) === JSON.stringify(now.docks), `${now.docks} → ${back.docks}`);
      return { value: `gezgin sola yapışıkken sağa taşındı; yeniden açılınca ${back.docks.length} öbek aynı yerde` };
    });

    await test("T1.05", "Çalışma alanları", async () => {
      await tab("Görünüm").click();
      const was = await shape();
      await run("Çalışma alanını kaydet");
      const d = page.getByRole("dialog");
      await d.locator("input").first().fill("Benimki");
      await d.getByRole("button", { name: "Kaydet", exact: true }).click();
      await run("Kübaj düzeni"); await page.waitForTimeout(300);
      const other = await shape();
      need(JSON.stringify(other) !== JSON.stringify(was), "düzen değişmedi");
      await run("Benimki"); await page.waitForTimeout(300);
      const back = await shape();
      need(JSON.stringify(back) === JSON.stringify(was), `${JSON.stringify(was)} → ${JSON.stringify(back)}`);
      await run("Düzeni sıfırla"); await tab("Giriş").click();
      need((await page.locator(".explorer").count()) === 0 || !(await page.locator(".explorer").isVisible()), "proje ağacı kendiliğinden açık durmamalı");
      await run("Panel: Proje gezgini");
      return { value: `Kübaj düzenine (${other.tab} sekmesi, ${other.docks.length} öbek) geçip dönünce panellerin yeri ve sekme (${back.tab}) aynı` };
    });

    await test("T1.06", "Tema", async () => {
      await page.locator("body").click({ position: { x: 5, y: 895 } }).catch(() => {});
      const sample = async () => {
        const at = async (sel, dx, dy) => { const b = await page.locator(sel).first().boundingBox(); const p = await pixels(page, { x: Math.round(b.x + (dx < 0 ? b.width + dx : dx)), y: Math.round(b.y + (dy < 0 ? b.height + dy : dy)), width: 2, height: 2 }); return hex(p.get(0, 0)); };
        const css = (sel, k) => page.locator(sel).first().evaluate((e, k) => { const c = getComputedStyle(e)[k].match(/[\d.]+/g).map(Number); return `#${c.slice(0, 3).map((v) => v.toString(16).padStart(2, "0")).join("")}`; }, k);
        return {
          serit: await at("header", 700, 3), panel: await at('.host[data-panel="explorer"]', 3, -3), cizim: await at(".canvas", 5, 300),
          metin: await css("body", "color"), ikincil: await css(".explorer .tr output, .explorer .none", "color"), kenar: await css(".ribbon", "borderBottomColor"),
        };
      };
      const dark = await sample();
      const want = { serit: "#1b2229", panel: "#262e37", metin: "#e4e6ea", ikincil: "#a9b3be", kenar: "#35404b", cizim: "#161b21" };
      const off = Object.entries(want).filter(([k, v]) => far(rgb(dark[k]), rgb(v)) > 1).map(([k, v]) => `${k} ${dark[k]} ≠ ${v}`);
      const vars = await page.evaluate(() => ["--ground", "--accent", "--select", "--good"].map((v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim().toLowerCase()));
      need(String(vars) === "#1b2229,#f5a524,#4cc9f0,#5fb36e", `${vars}`);
      need(!off.length, off.join(", "));
      const set = async (theme) => {
        await run("Ayarlar");
        await page.getByRole("group", { name: "Tema" }).locator("select").selectOption(theme);
        await escape(); await page.waitForTimeout(150);
      };
      await set("light");
      const light = await sample();
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/acik.png` });
      await set("dark");
      const lum = (h) => { const [r, g, b] = rgb(h).map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
      const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
      const ratios = [contrast(light.metin, light.panel), contrast(light.ikincil, light.panel)];
      need(lum(light.panel) > 0.7 && light.cizim === want.cizim && Math.min(...ratios) >= 4.5, `açık tema ${JSON.stringify(light)} ${ratios}`);
      return { value: `koyu temada renkler sürüm 0.4 şartnamesinin; açık temada panel ${light.panel}, metin ${light.metin} (karşıtlık ${ratios.map((r) => r.toFixed(1)).join(" ve ")})`, note: "README açık tema rengi vermez" };
    });

    await test("T1.11", "Dil", async () => {
      const [tr, en] = [words("const tr = {"), words("const en: Messages = {")];
      const missing = Object.keys(tr).filter((k) => !(k in en) || (en[k] === "" && tr[k] !== ""));
      need(!missing.length, `sözlükte eksik: ${missing}`);
      // ekrandaki yazı Türkçe sözlükte var, İngilizcede yoksa ya da Türkçe harf taşıyorsa çevrilmemiştir
      const english = new Set(Object.values(en).map((s) => s.toLocaleLowerCase("tr")));
      const turkish = Object.values(tr).map((s) => s.toLocaleLowerCase("tr")).filter((s) => !english.has(s) && /\p{L}{3}/u.test(s) && !/\{\d\}/.test(s));
      await run("Ayarlar");
      await page.getByRole("group", { name: "Dil" }).locator("select").selectOption("en");
      await page.waitForTimeout(200);
      const found = new Map();
      let seen = 0;
      const scan = async (where) => {
        const list = await page.evaluate(() => {
          const out = [];
          const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          for (let n = walk.nextNode(); n; n = walk.nextNode()) if (n.data.trim() && !n.parentElement.closest("script, style, .path, select[data-names]")) out.push(n.data.trim());
          for (const e of document.querySelectorAll("*")) for (const a of ["aria-label", "title", "placeholder", "alt"]) if (e.getAttribute(a)) out.push(e.getAttribute(a));
          return out;
        });
        seen += list.length;
        const set = new Set(turkish);
        for (const s of list) if ((/[çğışöüÇĞİŞÖÜ]/.test(s) && !/Türkiye|Türkçe|Brückner/.test(s)) || set.has(s.toLocaleLowerCase("tr"))) found.set(s, where);
      };
      await scan("settings");
      await escape();
      await scan("main");
      const menus = async (where, root) => {
        for (const m of await root.locator("[aria-haspopup=menu]:enabled").all()) {
          await m.click();
          await scan(`menu ${where}`);
          for (const s of await page.locator(".menu.fixed .into").all()) { await s.click(); await page.waitForTimeout(60); await scan(`menu ${where}`); }
          await page.keyboard.press("Escape");
        }
      };
      await menus("file", tabs); await menus("explorer", page.locator(".explorer")); await menus("view", page.locator(".viewhead"));
      for (const b of await tabs.getByRole("tab").all()) { await b.click(); await scan("ribbon"); await menus("ribbon", page.locator(".groups")); }
      await parcel(); await scan("parcel"); await escape();
      const screens = ["Terrain", "Plot", "Survey", "Cadastre", "Utilities", "Junction", "Section template", "Layers", "Volume", "Foundation pit", "Grading", "Import points / GNSS", "Utility view", "Road", "3D view"];
      const opened = [];
      for (const s of [tr.terrain, tr.plot, tr.survey, tr.cadastre, tr.utility, tr.junction, tr.layers, tr.taskImport, tr.taskVolume, tr.pit, tr.grading, tr.template, tr.utilityView, tr.roadMenu, tr.solid].map((v, i) => en[Object.keys(tr).find((k) => tr[k] === v)] ?? screens[i])) {
        await page.keyboard.press("Control+k");
        await page.locator(".palette input").fill(s);
        await scan("palette");
        const first = page.locator('.palette [role="option"]').first();
        if (!(await first.count())) { await escape(); continue; }
        opened.push(await first.locator(".name").innerText());
        await page.keyboard.press("Enter");
        await page.waitForTimeout(250);
        await scan(opened.at(-1));
        for (const d of await page.locator("details:not([open]) > summary").all()) await d.click({ timeout: 300 }).catch(() => {});
        await scan(opened.at(-1));
        await escape();
        const close = page.locator(".space header button[aria-label='Close'], .page header button[aria-label='Close']");
        if (await close.count()) await close.first().click().catch(() => {});
      }
      need(!found.size, [...found].slice(0, 25).map(([s, w]) => `“${s.slice(0, 60)}” (${w})`).join("; "));
      return { value: `${Object.keys(tr).length} anahtarın hepsi çevrili; ${new Set(opened).size + 4} ekranda ${seen} metin tarandı, Türkçe kalan 0` };
    });
  });
}

/** T3.07: tasarımdaki örnek yol; km, planda yazılan geometriden bulunur. */
async function linkedPanes() {
  await session({ file: "yol/baglanti.dxf", settings: { follow: true } }, async ({ page, ask, projectFile }, { link }, test) => {
    const O = [465000, 4204000];
    const [R, Ls, L] = [350, 90, 1364.2452];
    const P = [[0, 0], [620, 330], [1250, 60]].map(([x, y]) => [O[0] + x, O[1] + y]);
    const road = {
      pis: P.map(([x, y]) => ({ x, y, r: R, ls: Ls })), pvis: [{ s: 0, z: 943 }, { s: L / 2, z: 942, l: 200 }, { s: L, z: 955.9 }],
      speed: 80, emax: 8, lanes: 3.5, shoulder: 1, crossfall: 2.5, ditchDepth: 0, widening: false, interval: 20,
    };
    const path = "C:\\x\\Yol.pegax";
    await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: true, terrain: { ground: (await ask({ cmd: "choices" }))[0].source, road }, modules: {} } });
    await page.evaluate((p) => (window.sonraki = p), path);
    await page.locator(".empty").waitFor();
    await page.keyboard.press("Control+o");
    await page.locator(".explorer").waitFor();
    const line = page.getByLabel("Komut satırı", { exact: true });
    await line.fill("Boy kesit"); await line.press("Enter");
    await page.locator(".command .ask", { hasText: "Pencere" }).waitFor();
    await line.press("Enter");
    // pencere planı örtmesin diye köşeye çekilir ve küçültülür
    const box = page.locator(".jobwin:visible");
    const head = await box.locator(":scope > header").boundingBox();
    await page.mouse.move(head.x + 150, head.y + 12); await page.mouse.down(); await page.mouse.move(160, 30, { steps: 5 }); await page.mouse.up();
    const all = await box.boundingBox();
    await page.mouse.move(all.x + all.width - 5, all.y + all.height - 5); await page.mouse.down(); await page.mouse.move(540, 600, { steps: 5 }); await page.mouse.up();
    await page.locator(".section .hair.link").first().waitFor({ state: "attached", timeout: 20000 });
    await page.waitForTimeout(500);

    await test("T3.07", "Bağlı pencereler", async () => {
      await page.keyboard.press("Home"); await frames(page, 3);
      const l = await link();
      const unit = ([x, y], [u, v]) => { const d = Math.hypot(u - x, v - y); return [(u - x) / d, (v - y) / d, d]; };
      const [a, b] = [unit(P[0], P[1]), unit(P[2], P[1])];
      // klotoidli kurbun merkezi: Δ, kayma ve teğet boyu kapalı seriden
      const delta = Math.PI - Math.acos(a[0] * b[0] + a[1] * b[1]);
      const th = Ls / (2 * R);
      const ys = Ls * (th / 3 - th ** 3 / 42 + th ** 5 / 1320);
      const shift = ys - R * (1 - Math.cos(th));
      const bis = unit([0, 0], [-(a[0] + b[0]), -(a[1] + b[1])]);
      const C = [P[1][0] + (bis[0] * (R + shift)) / Math.cos(delta / 2), P[1][1] + (bis[1] * (R + shift)) / Math.cos(delta / 2)];
      const half = R * (delta - 2 * th) / 2;
      const kmOf = ([x, y], part) => {
        if (part === 0) return (x - P[0][0]) * a[0] + (y - P[0][1]) * a[1];
        if (part === 2) return L - ((x - P[2][0]) * b[0] + (y - P[2][1]) * b[1]);
        const u = Math.atan2(y - C[1], x - C[0]), m = Math.atan2(-bis[1], -bis[0]);
        return middle + sign * R * Math.atan2(Math.sin(u - m), Math.cos(u - m));
      };
      const tangent = (R + shift) * Math.tan(delta / 2) + Ls * (1 - th ** 2 / 10 + th ** 4 / 216) - R * Math.sin(th);
      const middle = a[2] - tangent + Ls + half;
      const mid = [C[0] - bis[0] * R, C[1] - bis[1] * R];
      const sign = (() => { const m = Math.atan2(-bis[1], -bis[0]); const u = m + 0.1; return (C[0] + R * Math.cos(u) - mid[0]) * a[0] + (C[1] + R * Math.sin(u) - mid[1]) * a[1] > 0 ? 1 : -1; })();
      // işaretin yeri olayın kendi turunda okunur: sonraki kareden önce yerindedir
      await page.evaluate(() => {
        window.isaret = [];
        addEventListener("pointermove", (e) => { const h = [...document.querySelectorAll(".section .hair.link")].find((h) => h.style.display !== "none"); isaret.push([e.clientX, e.clientY, h ? Number(h.dataset.at) : null]); });
      });
      const spots = [];
      for (let k = 1; k <= 14; k++) spots.push([[P[0][0] + a[0] * k * 30, P[0][1] + a[1] * k * 30], 0]);
      for (let k = -8; k <= 8; k++) { const m = Math.atan2(-bis[1], -bis[0]) + (0.9 * half * k) / 8 / R; spots.push([[C[0] + R * Math.cos(m), C[1] + R * Math.sin(m)], 1]); }
      for (let k = 14; k >= 1; k--) spots.push([[P[2][0] + b[0] * k * 30, P[2][1] + b[1] * k * 30], 2]);
      for (const [p] of spots) await page.mouse.move(...l.screen(...p).map(Math.round));
      const got = (await page.evaluate(() => window.isaret)).slice(-spots.length);
      need(got.length === spots.length && got.every((g) => g[2] !== null), `${got.filter((g) => g[2] === null).length}/${got.length} karede işaret yok`);
      const off = got.map(([x, y, at], i) => Math.abs(at - kmOf(l.world(x, y), spots[i][1])));
      const [straight, curve] = [Math.max(...off.filter((_, i) => spots[i][1] !== 1)), Math.max(...off.filter((_, i) => spots[i][1] === 1))];
      need(straight < 1e-3 && curve < 0.01, `km farkı doğruda ${straight}, kurpta ${curve}`);
      return { value: `${got.length} imleç yerinin hepsinde işaret aynı olayda (aynı karede); km farkı doğruda ${straight.toExponential(0)} m, kurpta ${curve.toFixed(4)} m` };
    });
  });
}

/** T3.12: yapay karolar; PROJ'un bir noktası (`crates/pegax-crs/tests/proj.txt`) karonun üstünde işaretlidir. */
async function background() {
  const [lat, lon, E, N] = [37.68, 30.6, 552927.89475, 4172149.51379];
  const file = dxf("harita.dxf", [["0", 7], ["YAPI", 7]], [poly("YAPI", [[E, N], [E + 20, N], [E + 20, N + 12], [E, N + 12]], true)]);
  await session({ file, scale: 2, settings: { mapPlot: true } }, async ({ page, projectFile }, { link, run, open, center }, test) => {
    let asked = 0;
    await page.route("https://tile.openstreetmap.org/**", (route) => {
      asked++;
      const [z, x, y] = new URL(route.request().url()).pathname.match(/\d+/g).map(Number);
      const r = (lat * Math.PI) / 180;
      const px = 256 * (((lon + 180) / 360) * 2 ** z - x);
      const py = 256 * (((1 - Math.log(Math.tan(r) + 1 / Math.cos(r)) / Math.PI) / 2) * 2 ** z - y);
      return route.fulfill({ contentType: "image/svg+xml", headers: { "access-control-allow-origin": "*" }, body: `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256"><rect width="256" height="256" fill="#404040"/><circle cx="${px}" cy="${py}" r="6" fill="#ff0000"/></svg>` });
    });
    await open();
    await test("T3.12", "Arka plan haritası", async () => {
      await run("Sokak haritası");
      await center(E, N, 500);
      await page.waitForTimeout(1200);
      const l = await link();
      const [sx, sy] = l.screen(E, N);
      const box = { x: Math.round(sx) - 60, y: Math.round(sy) - 60, width: 120, height: 120 };
      const p = await pixels(page, box, ".cursor, .badge { visibility: hidden !important }");
      let [m, x, y] = [0, 0, 0];
      for (let j = 0; j < p.h; j++) for (let i = 0; i < p.w; i++) { const [r, g, b] = p.get(i, j); const e = r > 120 && g < 90 && b < 90 ? 1 : 0; m += e; x += e * (i + 0.5); y += e * (j + 0.5); }
      need(m > 50, `işaret görünmüyor (${asked} karo)`);
      const [e, n] = l.world(box.x + x / m / p.k, box.y + y / m / p.k);
      const off = Math.hypot(e - E, n - N);
      need(off < 1, `sapma ${off}`);
      const credit = await page.locator(".credit").innerText();
      // haritalı pafta: resim PDF'e girer
      const panel = page.locator(".jobwin:visible");
      await menu(page)("Pafta");
      await panel.waitFor();
      await page.evaluate(() => (window.kayitYolu = "C:\\x\\harita.pdf"));
      await panel.locator("[data-ok]").click();
      await page.getByRole("status").getByText("harita.pdf kaydedildi").waitFor({ timeout: 30000 });
      const pdf = readFileSync(projectFile("harita.pdf"), "latin1");
      const image = pdf.match(/\/Width (\d+)[^>]*\/Height (\d+)[^>]*\/DCTDecode|\/DCTDecode[^>]*/);
      need(image && /\xff\xd8\xff/.test(pdf), "PDF'te harita resmi yok");
      return { value: `haritadaki köşe PROJ'un TM30 koordinatından ${off.toFixed(3)} m saptı; anma “${credit}”; paftada PDF'e resim olarak girdi`, note: "karolar yapaydır; internetteki gerçek karo denenmedi" };
    });
  });
}

const parts = { arayuz: interfaceTests, kesit: linkedPanes, harita: background };
for (const [name, f] of Object.entries(parts)) if (!only || only === name) await f();
if (process.env.TABLO) console.log(JSON.stringify(all));
if (problems.length) console.log("konsol:", problems);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
