/**
 * Kübaj, temel kazısı ve arazi düzenleme ekranlarının testi (`testdata/kazi/saha.dxf`, beklenen değerler tasarımdaki örnek hesaplar ve
 * kapalı formüller). EKRAN=<klasör> verilirse görüntüler tasarımla alt alta yazılır; kübajınki tasarımın kendi çiziminden.
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { layersOpen, menu, start, treeOpen } from "./ortam.mjs";

const shots = process.env.EKRAN;
const [X, Y] = [465000, 4204000];
const ring = (x0, y0, x1, y1) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(([x, y]) => [X + x, Y + y]);

async function open(file, port, viewport, ground, modules, more = {}) {
  const env = await start({ file, port, viewport, scale: 1 });
  const { page, ask, projectFile } = env;
  page.setDefaultTimeout(8000);
  const path = "C:\\x\\saha.pegax";
  const terrain = { ground: (await ask({ cmd: "choices" })).find(ground).source, ...more };
  await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: true, terrain, modules } });
  await page.evaluate((path) => (window.sonraki = path), path);
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").waitFor({ timeout: 30000 }); // üç oturum birden açılır
  const choose = menu(page);
  /** Kübaj komut akışıdır; ekranı “Ayrıntılı” seçeneğinden açılır. */
  const pick = async (item) => {
    await choose(item);
    const line = page.getByLabel("Komut satırı", { exact: true });
    const answer = async (v) => { const was = await page.locator(".command .ask").innerText(); await line.fill(v); await line.press("Enter"); await page.waitForFunction((w) => document.querySelector(".command .ask")?.innerText !== w, was); };
    // platformlar projede hazırdır: seçim ve kamyon kapısı boş geçilir
    if (item === "Arazi düzenleme") return void (await answer(""), await answer(""));
    if (item !== "Kübaj hesapla") return;
    // tasarım kotu sorulur; sınır sorusundaki seçenek ayrıntılı ekranı açar
    await line.fill("920");
    await line.press("Enter");
    await page.locator(".command .ask button", { hasText: "Ayrıntılı kübaj" }).click();
    const design = space.getByLabel("Proje yüzeyi").first();
    await design.selectOption({ label: await design.locator("option", { hasText: "Yatay" }).textContent() });
  };
  const b64 = (f) => `data:image/png;base64,${readFileSync(f).toString("base64")}`;
  /** Ekranın görüntüsü, üstünde tasarımı. */
  const shot = async (name, design) => {
    if (!shots) return;
    const png = join(shots, `saha-${name}.png`);
    await page.screenshot({ path: png });
    if (!design) return;
    const both = await page.context().browser().newPage();
    await both.setViewportSize({ width: viewport.width, height: 600 });
    await both.setContent(`<body style="margin:0;background:#fff;font:600 20px sans-serif"><p style="margin:8px">Tasarım</p><img width=${viewport.width} src="${b64(join(import.meta.dirname, "../../tasarim/tasarim/ekranlar", design))}"><p style="margin:8px">Uygulama</p><img width=${viewport.width} src="${b64(png)}"></body>`);
    await both.screenshot({ path: join(shots, `saha-${name}-karsilastirma.png`), fullPage: true });
    await both.close();
  };
  const space = page.locator(".space");
  const number = async (l) => Number((await l.innerText()).replace(/[^\d.,−-]/g, "").replace("−", "-"));
  /** Ad – değer satırının değeri. */
  const fact = (name) => space.locator("dt", { hasText: name }).first().locator("+ dd");
  const total = (kind) => space.locator(`.total.${kind} b`);
  /** Sayı beklenen değere gelene kadar bekler: hesap arkada yenilenir. */
  const near = async (l, want, tol, what) => {
    let v = NaN;
    for (let k = 0; k < 60; k++) {
      v = await number(l).catch(() => NaN);
      if (Math.abs(v - want) <= tol) return v;
      await page.waitForTimeout(50);
    }
    assert.fail(`${what}: ${v}, beklenen ${want} ± ${tol}`);
  };
  const type = async (name, value) => {
    const f = space.getByLabel(`${name}, değer`).first();
    await f.fill(value);
    await f.press("Enter");
  };
  const clean = async () => assert.equal(await space.getByText(/\{\d\}|undefined|NaN/).count(), 0, "eksik metin");
  const report = async (button, file) => {
    await page.evaluate((f) => (window.kayitYolu = `C:\\x\\${f}`), file);
    await space.getByRole("button", { name: button, exact: true }).click();
    await page.getByRole("status").getByText(`${file} kaydedildi`).waitFor();
    await page.getByRole("button", { name: "Kapat", exact: true }).click();
    return readFileSync(projectFile(file), "latin1");
  };
  const close = async () => {
    try {
      assert.deepEqual(env.problems, []);
    } finally {
      await env.stop();
    }
  };
  const guard = async (f) => {
    try {
      await f();
    } catch (e) {
      if (shots) await page.screenshot({ path: join(shots, `saha-hata-${port}.png`) });
      console.error(e, env.problems);
      await env.stop();
      throw e;
    }
    await close();
  };
  return { ...env, pick, shot, space, fact, total, near, type, clean, report, guard };
}

/** Düzlem zeminde 40 × 30 m parsel: z = 924 + 0,05(x−20) − 0,02(y−15). */
const volume = async () => {
  const e = await open("kazi/saha.dxf", 4321, { width: 1440, height: 960 }, (c) => c.layer === "ZEMIN");
  await e.guard(async () => {
    const { page, pick, space, total, near, type, fact, report, clean } = e;
    await pick("Kübaj hesapla");
    await space.getByRole("heading", { name: "Hesap girdileri" }).waitFor();
    const list = space.getByLabel("Sınır", { exact: true });
    await list.locator("option", { hasText: "101/1" }).waitFor({ state: "attached" });
    await list.selectOption({ label: await list.locator("option", { hasText: "101/1" }).textContent() });
    // kot verilmeden: dengeli kot
    await near(fact("Dengeli kot"), 924, 0.001, "dengeli kot");
    await type("Proje kotu", "922");
    await near(total("cut"), 2400, 0.05, "kazı");
    await near(total("fill"), 0, 0.05, "dolgu");
    assert.match(await space.locator(".grid").innerText(), /En kesit 10 m\s+2.400\.0\s+0\.0/);
    await clean();
    await type("Proje kotu", "924");
    // 1200 m²'de düzgün dağılan ±1 ve ±0,3 m'lik iki eğimin pozitif kısmı: 1200·(1 + 0,3²/3)/4
    await near(total("cut"), 309, 0.05, "dengede kazı");
    await near(total("fill"), 309, 0.05, "dengede dolgu");
    assert.match(await report("Excel'e aktar", "kubaj.csv"), /Prizma;\d+,\d\d;/);
    assert.ok((await report("Rapor (PDF)", "kubaj.pdf")).startsWith("%PDF-1."));
    await space.getByRole("button", { name: "Çizime işle" }).click();
    await page.getByRole("status").getByText("Çizime işlendi").waitFor();
    await space.getByRole("button", { name: "Çizime dön" }).click();
    assert.equal(await space.count(), 0);
    await layersOpen(page);
    await page.locator(".layers li", { hasText: "KUBAJ_SIFIR" }).waitFor();
    await treeOpen(page);
    assert.ok(await page.locator(".explorer").getByText("Kübaj", { exact: true }).first().isVisible());
  });
};

const pit = async () => {
  const e = await open("kazi/saha.dxf", 4322, { width: 1440, height: 1000 }, (c) => c.layer === "ZEMIN");
  await e.guard(async () => {
    const { page, pick, space, total, near, type, fact, shot, report, clean } = e;
    await pick("Temel kazısı");
    // alan çizimden gösterilir, sonra kotu yazılır
    const line = page.getByLabel("Komut satırı", { exact: true });
    await page.mouse.click(648, 617);
    await page.locator(".properties").getByText("Kapalı polyline (1)").waitFor();
    await line.press("Enter");
    await page.locator(".command .ask", { hasText: /kot/i }).waitFor();
    await line.fill("921.2");
    await line.press("Enter");
    await space.waitFor();
    assert.match(await space.getByLabel("Temel", { exact: true }).locator("option:checked").innerText(), /TEMEL/);
    const parcel = space.getByLabel("Parsel sınırı", { exact: true });
    await parcel.selectOption({ label: await parcel.locator("option", { hasText: "101/1" }).textContent() });
    assert.equal(await space.getByLabel("Temel alt kotu, değer").inputValue(), "921.20");
    // tasarımdaki örnek
    await near(total("cut"), 1709.7, 3, "kazı");
    await near(fact("Kazı taban alanı"), 468, 0.01, "taban");
    await near(fact("Kazı üst alanı"), 861.1, 3, "üst alan");
    await near(fact("Kazı taban kotu"), 921.1, 0.001, "taban kotu");
    await space.getByText("Şevler parsel sınırı içinde kalıyor.").waitFor();
    await clean();
    await shot("kazi", "6-Kazi.png");
    // A–A hattı harfinden sürüklenir
    const plan = await space.locator(".plan canvas").boundingBox();
    const at = space.getByLabel("A–A konumu (N), değer");
    const before = Number((await at.inputValue()).replace(/\s/g, ""));
    await page.mouse.move(plan.x + 18, plan.y + plan.height / 2);
    for (let dy = -30; dy <= 30; dy += 6) {
      await page.mouse.move(plan.x + 18, plan.y + plan.height / 2 + dy);
      if ((await space.locator(".plan canvas").evaluate((c) => c.style.cursor)) === "ns-resize") break;
    }
    await page.mouse.down();
    await page.mouse.move(plan.x + 40, plan.y + plan.height / 4, { steps: 5 });
    await page.mouse.up();
    await page.waitForFunction((v) => Number(document.querySelector('[aria-label="A–A konumu (N), değer"]').value.replace(/\s/g, "")) > v + 2, before);
    // derinleşince güney ve batı kenarları aşılır
    await type("Temel alt kotu", "919");
    await space.getByText(/^Güney şevi parsel sınırını \d+\.\d\d m aşıyor/).waitFor();
    await shot("kazi-tasma");
    assert.ok((await report("Rapor", "kazi.pdf")).startsWith("%PDF-1."));
    const sections = await report("Kesit seti üret", "kesit.pdf");
    assert.ok(sections.startsWith("%PDF-1."));
    await space.getByRole("button", { name: "Çizime işle" }).click();
    await page.getByRole("status").getByText("Çizime işlendi").waitFor();
  });
};

const grading = async () => {
  const pad = (name, z, ...r) => ({ name, ring: ring(...r), z, fall: 180 });
  const o = (x, y, w, h) => [200 + x, y, 200 + w, h];
  const settings = {
    pads: [pad("P1 · Blok A", 102, ...o(15, 12, 55, 37)), pad("P2 · Blok B", 108.5, ...o(70, 42, 110, 67)), pad("P3 · Otopark", 110.5, ...o(112, 75, 147, 97))],
    parcel: { name: "102/1", ring: ring(...o(5, 5, 155, 105)) }, section: Y + 50,
  };
  const e = await open("kazi/saha.dxf", 4323, { width: 1440, height: 1000 }, (c) => c.layer === "ZEMIN", { grading: settings });
  await e.guard(async () => {
    const { page, pick, space, total, near, fact, type, shot, report, clean } = e;
    await pick("Arazi düzenleme");
    await near(total("cut"), 2429.6, 15, "kazı");
    await near(total("fill"), 1712.4, 15, "dolgu");
    const haul = space.locator(".grid.two");
    assert.match(await haul.innerText(), /P1\s+P2\s+9\d\d/);
    assert.match(await haul.innerText(), /P1\s+Döküm \(saha dışı\)\s+7\d\d/);
    await clean();
    await shot("arazi", "9-Arazi.png");
    // platform sürüklenir: hacim değişir, geri yazılınca eski sonuç gelir
    const canvas = space.locator(".plan canvas");
    const plan = await canvas.boundingBox();
    // görünüm: parsel 150 × 100 ve payı; P2'nin ortası (90, 54.5)
    const cut = await total("cut").innerText();
    const k = Math.min(plan.width / 169, plan.height / 119);
    const mid = [plan.x + plan.width / 2 + 10 * k, plan.y + plan.height / 2 + 0.5 * k];
    const p2 = [mid[0] - 10 * k, mid[1] + 4 * k];
    await page.mouse.move(...p2);
    assert.equal(await canvas.evaluate((c) => c.style.cursor), "move");
    await page.mouse.down();
    await page.mouse.move(p2[0] - 14 * k, p2[1], { steps: 6 });
    await page.mouse.up();
    await page.waitForFunction((v) => document.querySelector(".space .total.cut b").innerText !== v, cut);
    // kot tutamağı: 50 piksel yukarı = +1,00 m (şartname T7.24)
    const z = space.getByLabel("Kot", { exact: true }).nth(1);
    const [was, moved] = [Number(await z.inputValue()), await total("cut").innerText()];
    const knob = [mid[0] - 14 * k, mid[1] + 27];
    await page.mouse.move(...knob);
    assert.equal(await canvas.evaluate((c) => c.style.cursor), "ns-resize");
    await page.mouse.down();
    await page.mouse.move(knob[0], knob[1] - 50, { steps: 5 });
    await page.mouse.up();
    await page.waitForFunction((v) => document.querySelector(".space .total.cut b").innerText !== v, moved);
    assert.ok(Math.abs(Number(await z.inputValue()) - was - 1) < 0.026, `kot ${was} → ${await z.inputValue()}`);
    await space.getByRole("button", { name: "Alternatif olarak kaydet" }).click();
    await space.getByText("Alternatif A").waitFor();
    // dengeleme: fark kapanır
    await space.getByRole("button", { name: "Kazı ve dolguyu dengele" }).click();
    await page.waitForFunction(() => {
      const v = [...document.querySelectorAll(".space .total b")].map((b) => Number(b.innerText.replace(/[^\d.]/g, "")));
      return Math.abs(v[0] - v[1]) < 25;
    });
    await space.getByRole("button", { name: "Yükle" }).click();
    // simülasyon
    await space.getByRole("tab", { name: "3B simülasyon" }).click();
    await space.locator('.plan canvas[data-ready="hazır"]').waitFor();
    await near(fact("Günlük üretim"), 640, 0, "günlük üretim");
    const time = space.getByLabel("Zaman", { exact: true });
    await time.fill("0.45");
    await space.getByText(/^Gün \d+\.\d \/ \d+\.\d · %45$/).waitFor();
    assert.match(await fact("Kazı kademe kotu").innerText(), /^\d+\.\d\d m$/);
    await page.waitForTimeout(200);
    await clean();
    await shot("arazi-3b");
    await space.getByRole("button", { name: "Oynat" }).click();
    await page.waitForFunction(() => Number(document.querySelector("#isZamani").value) > 0.55);
    await space.getByRole("button", { name: "Durdur" }).click();
    await type("Ekskavatör", "2");
    await near(fact("Günlük üretim"), 1280, 0, "iki ekskavatör");
    await space.getByRole("tab", { name: "Plan ve kesit" }).click();
    assert.ok((await report("Rapor", "arazi.pdf")).startsWith("%PDF-1."));
    await space.getByRole("button", { name: "Çizime işle" }).click();
    await page.getByRole("status").getByText("Çizime işlendi").waitFor();
  });
};

/** Tasarımın kübaj ekranı: aynı çizim, 128/4 parseli, +922,50. */
const compare = async () => {
  const e = await open("tasarim/PROJE1_SINCAN.dxf", 4324, { width: 1440, height: 960 }, (c) => /ESYUKSELTI/.test(c.layer));
  await e.guard(async () => {
    const { pick, space, near, type, fact, shot, clean } = e;
    await pick("Kübaj hesapla");
    const list = space.getByLabel("Sınır", { exact: true });
    await list.locator("option", { hasText: "128/4" }).waitFor({ state: "attached" });
    await list.selectOption({ label: await list.locator("option", { hasText: "128/4" }).textContent() });
    await near(fact("Dengeli kot"), 922.5, 1, "dengeli kot");
    await type("Proje kotu", "922.50");
    await space.locator(".charthead").waitFor();
    await e.page.waitForTimeout(500);
    await clean();
    await shot("kubaj", "4-Kubaj.png");
  });
};

const results = await Promise.allSettled([volume(), pit(), grading(), ...(shots ? [compare()] : [])]);
const failed = results.filter((r) => r.status === "rejected");
failed.forEach((r) => console.error(r.reason));
if (failed.length) process.exit(1);
console.log("✓ kübaj, temel kazısı, arazi düzenleme ekranları");
