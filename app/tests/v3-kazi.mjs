/** Kazı ve şev, ekrandan: çizimdeki çizgi ya da kapalı polyline alınır, köşe kotları ve şev verilir; `tasarim/v3/referans/kazi` sayıları panelde görülür. Hesap `crates/pegax-project/tests/kazi.rs`'dedir. */
import { readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { jobs, props } from "./kutu.mjs";
import { all, near, problems, same, session } from "./oturum.mjs";

const want = JSON.parse(readFileSync(new URL("../../tasarim/v3/referans/kazi/beklenen.json", import.meta.url), "utf8"));
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));

await session({ file: "kazi/bloklar.dxf" }, async (o) => {
  const { page, test, click, type, see, right, screen, chosen, calm, info, prompt } = o;
  o.clean = calm; // alanlar sonraki testte de kalır
  const { box: win, open, ok, close, fill } = jobs(page), { side, set, row, field } = props(page);
  /** Miktar tablosunun satırları: alanın adı ve hücreleri. */
  const table = async () => {
    await open("Kazı miktarları");
    const rows = await win.locator("table tbody tr").evaluateAll((l) => l.map((r) => [...r.cells].map((c) => c.innerText.trim())));
    await close();
    return rows;
  };
  const names = async () => (await table()).flatMap((r) => r.filter((c) => /^(Alan|Hat) \d+$/.test(c)));
  const idle = async () => {
    // hesap bitmeden Esc komutu geri alır
    for (let k = 0; k < 100 && (await prompt()).trim(); k++) await page.waitForTimeout(60);
    await page.waitForTimeout(300);
    await calm();
  };
  /** Komutun sonucu günlüğe yazılana kadar. */
  const drawn = async () => { for (let k = 0; k < 150; k++) { if (/^Alan \d+: kazı/.test((await o.log()).at(-1))) return; await page.waitForTimeout(80); } throw new Error("komut sonuç vermedi"); };
  /** Alanın içine sağ tıklanınca alan seçilir, değerleri Özellikler'dedir. */
  const pick = async (name, x, y) => { await idle(); same(await (await right(x, y)).getAttribute("aria-label"), "Kazı alanı", "sağ tık"); await page.keyboard.press("Escape"); await side.getByText(/^Kazı (alanı|hattı) \(1\)$/).waitFor(); same(await field("Ad").inputValue().catch(() => name), name, "seçilen alan"); };
  /** Seçili alanın kazısı: yazılan değerin hesabı bitince. */
  const cut = async () => {
    await page.waitForTimeout(250);
    for (let k = 0; k < 300 && ((await side.locator("[aria-busy=true]").count()) || !(await row("Kazı").count())); k++) await page.waitForTimeout(50);
    return num((await row("Kazı").innerText()).replace("m³", ""));
  };
  /** Alanın şevi kendi kutusunda. */
  const shape = async (f) => { await side.getByRole("button", { name: "Şev ve palye…" }).click(); await win.waitFor(); await f(win.locator(".slopeedit").first()); await ok(); };
  await fill("Arazi", async () => page.waitForTimeout(300));

  await test("K.01", "Kapalı polyline seçilip Kazı ve şev denince alınır; köşe kotu ve şevle hacmi referansla aynı", async () => {
    await see(75, 45, 900);
    await click(20, 48);
    const [id] = await chosen();
    need(id !== undefined, "plandaki çizgi seçilmedi");
    same((await info([id])).single.kind, "LwPolyline", "tür");
    // çizgi önceden seçili: seçim sorulmaz, taban kotu ve şev istenir
    await type("KAZI");
    await type("99.9");
    await type("2");
    await pick("Alan 1", 20, 60);
    await set("Tür", { label: "Kazı" });
    await cut();
    await shape(async (own) => own.getByRole("button", { name: "2:1", exact: true }).click());
    await cut();
    await set("Çalışma payı (m)", "0.5");
    const v = await cut();
    near([v], [want.dogal_zeminden_tek_tek.motor[0]], 3, "hacim");
    await screen("20-kazi");
    return { value: `${v} m³` };
  });

  await test("K.02", "Plandan başka nesne seçilir ve kazıya eklenir", async () => {
    // önce komut sonra seçim
    await type("KAZI");
    await click(50, 44);
    await type("");
    await type("99");
    await type("1");
    await idle();
    same(await names(), ["Alan 1", "Alan 2"], "alanlar");
    // planda göster: kapalı çizginin içine tıklanır
    await type("Çizgi ya da alan göster");
    await click(100, 60);
    await type(""); await type("99"); await type("1");
    await idle();
    same((await names()).length, 3, "gösterilen alan");
    return { value: "2 seçimle, 1 göstererek" };
  });

  await test("K.03", "Köşe kotu ayrı ayrı; boş köşe aradan bulunur; palyeli ve özel şev", async () => {
    await pick("Alan 1", 20, 60);
    const flat = await cut();
    // köşe kotları kendi kutusunda: aynı alanın bütün köşeleri
    const corners = async (f) => { await side.getByRole("button", { name: "Köşe kotları tablosu…" }).click(); await win.waitFor(); await f(); await ok(); };
    const level = (k, v) => corners(async () => { const f = win.getByLabel(`${k}. köşenin kotu`, { exact: true }); await f.fill(v); await f.press("Tab"); });
    await level(1, "98.9");
    const lower = await cut();
    need(lower > flat + 50, `köşe indirilince: ${flat} → ${lower}`);
    await level(2, "");
    await corners(async () => need(/^\(/.test(await win.getByLabel("2. köşenin kotu").getAttribute("placeholder")), "aradan bulunan kot yazılmadı"));
    const levels = (z) => corners(async () => {
      await win.locator(".digcorners select").selectOption("one");
      const v = win.locator(".digcorners").getByLabel("Değer (m)", { exact: true }); await v.fill(z); await v.blur();
      await win.getByRole("button", { name: "Kotları uygula" }).click();
    });
    await levels("99.9");
    near([await cut()], [flat], 0.5, "eski kot");
    await shape(async (slope) => {
      await slope.getByRole("radio", { name: "Palyeli" }).click();
      for (const [k, v] of [["Palye yüksekliği (m)", "1.5"], ["Palye eni (m)", "1"]]) { await slope.getByLabel(k).fill(v); await slope.getByLabel(k).blur(); }
    });
    const bench = await cut();
    need(bench > flat + 100, `palye: ${flat} → ${bench}`);
    // özel tanım aynı palyeyle aynı yerden başlar
    await shape(async (slope) => { await slope.getByRole("radio", { name: "Özel" }).click(); same(await slope.locator("tbody tr").count(), 3, "şev, palye, şev"); });
    const custom = await cut();
    need(custom > flat + 50 && custom < bench, `özel: ${custom}, palyeli ${bench}, düz ${flat}`);
    await shape(async (slope) => slope.getByRole("radio", { name: "Tek oran" }).click());
    near([await cut()], [flat], 1, "tek oran");
    return { value: `düz ${flat}, köşe ${lower}, palyeli ${bench}, özel ${custom}` };
  });

  await test("K.04", "Çizgiden kazı ve dolgu: sol ve sağ genişlik, ayrı şev", async () => {
    const before = (await names()).length;
    await calm();
    await type("Polyline");
    await click(12, 22); await click(60, 24); await click(130, 22);
    await page.keyboard.press("Enter");
    await calm();
    await click(36, 23);
    same((await chosen()).length, 1, "çizilen çizgi");
    await type("KAZI");
    await type("99");
    await type("1");
    await idle();
    same((await names()).length, before + 1, "hat eklendi");
    await pick("Hat 1", 90, 26.2);
    await side.getByRole("button", { name: "Köşe kotları tablosu…" }).click(); await win.waitFor();
    same(await win.locator(".digcorners tbody tr").count(), 3, "köşeler"); await ok();
    const first = await cut();
    need(first > 100, `kazı ${first}`);
    await set("Sağ genişlik (m)", "6");
    const wide = await cut();
    need(wide > first, `geniş ${first} → ${wide}`);
    await shape(async () => {
      await win.getByRole("checkbox", { name: "Sağ yanın şevi ayrı" }).check();
      await win.locator(".slopeedit", { has: page.getByRole("heading", { name: "Kazı şevi, sağ", exact: true }) }).getByRole("button", { name: "1:2", exact: true }).click();
    });
    const apart = await cut();
    need(apart > wide, `sağ şev ${wide} → ${apart}`);
    return { value: `${first} → ${wide} → ${apart} m³` };
  });

  await test("K.05", "Kenara göre şev ve rampa", async () => {
    await pick("Alan 1", 20, 60);
    const first = await cut();
    await type("Kenar düzenle");
    await click(17, 65);
    await type("3"); await drawn();
    await type("");
    await pick("Alan 1", 20, 60);
    const second = await cut();
    need(second > first + 20, `kenar şevi: ${first} → ${second}`);
    await type("Rampa");
    await click(27, 74);
    await type("");
    await type(""); await drawn();
    await type("");
    await pick("Alan 1", 20, 60);
    const third = await cut();
    need(third > second + 20, `rampa: ${second} → ${third}`);
    return { value: `${first}, kenar ${second}, rampa ${third}` };
  });

  await test("K.06", "Cetvel, çizime işleme, aplikasyon ve sade model", async () => {
    await calm();
    const rows = await table();
    need(rows.length >= 4, rows.join("\n"));
    const before = (await o.ids()).length;
    await fill("Kazı planı paftası", async () => win.getByLabel("Nereye").selectOption("drawing"));
    await page.locator(".message", { hasText: "KAZI" }).waitFor();
    const plan = (await o.ids()).length;
    need(plan > before, "plan çizilmedi");
    await fill("Kazı aplikasyonu", async () => {});
    await page.locator(".message", { hasText: "KAZI_APLIKASYON" }).waitFor({ timeout: 20000 });
    await fill("Sade üçgen model", async () => {});
    await page.locator(".message", { hasText: "üçgenden" }).waitFor({ timeout: 30000 });
    return { value: `${rows.length} satır; ${(await page.locator(".message").innerText()).split("\n").at(-1)}` };
  });

  await test("K.07", "Sağ tık: alan menüsü; nesneye bina ya da parsel denmez", async () => {
    await idle();
    const m = await right(20, 60);
    same(await m.getAttribute("aria-label"), "Kazı alanı", "alan");
    need((await m.innerText()).includes("Köşe kotları"), "menüde köşe kotları yok");
    await page.keyboard.press("Escape");
    const text = await page.evaluate(() => document.body.innerText);
    need(!/\bParsel \d|\bBina \d/.test(text), "nesne parsel ya da bina diye anılıyor");
    return { value: "Kazı alanı" };
  });
});
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
