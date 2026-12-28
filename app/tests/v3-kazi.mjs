/** Kazı ve şev, ekrandan: çizimdeki çizgi ya da kapalı polyline alınır, köşe kotları ve şev verilir; `tasarim/v3/referans/kazi` sayıları panelde görülür. Hesap `crates/pegax-project/tests/kazi.rs`'dedir. */
import { readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { menu } from "./ortam.mjs";
import { all, near, problems, same, session } from "./oturum.mjs";

const want = JSON.parse(readFileSync(new URL("../../tasarim/v3/referans/kazi/beklenen.json", import.meta.url), "utf8"));
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));

await session({ file: "kazi/bloklar.dxf" }, async (o) => {
  const { page, test, click, type, see, right, screen, chosen, calm, info, prompt } = o;
  o.clean = calm; // alanlar sonraki testte de kalır
  const panel = page.locator("aside.dig");
  const settled = async () => {
    await page.waitForTimeout(250);
    await page.locator('.dig .panelpage[aria-busy="false"]').waitFor({ timeout: 30000 });
    await page.waitForTimeout(50);
  };
  const row = async (name) => (await panel.locator(".digareas tr", { hasText: name }).locator("td").allInnerTexts());
  const amounts = async () => Object.fromEntries((await panel.locator(".stagesum > div").allInnerTexts()).map((s) => [s.split("\n")[0].trim(), num(s.split("\n").at(-1).replace("m³", ""))]));
  const field = async (label, value) => {
    const f = panel.getByLabel(label, { exact: true });
    await f.fill(value);
    await f.press("Enter");
    await f.blur();
  };
  /** Alanın bütün köşelerine aynı kot. */
  const levels = async (z) => {
    await panel.locator(".digcorners select").selectOption("one");
    await panel.locator(".digcorners").getByLabel("Değer (m)", { exact: true }).fill(z);
    await panel.locator(".digcorners").getByLabel("Değer (m)", { exact: true }).blur();
    await panel.getByRole("button", { name: "Kotları uygula" }).click();
    await settled();
  };
  /** Kazı ve şev penceresinin baş sayfası: miktar tablosundan geri dönülür. */
  const open = async () => {
    // hesap bitmeden Esc komutu geri alır
    for (let k = 0; k < 100 && (await prompt()).trim(); k++) await page.waitForTimeout(60);
    await page.waitForTimeout(300);
    await calm();
    await type("Kazı miktarları");
    await settled();
    await panel.locator(".panelhead button").first().click();
    await panel.locator(".digareas.list").waitFor();
  };
  const section = (name) => panel.locator(".slopeedit", { has: page.getByRole("heading", { name, exact: true }) });
  await menu(page)("Arazi");
  await page.locator(".explorer").getByText("TIN", { exact: true }).waitFor();
  await page.getByRole("button", { name: "Arazi panelini kapat" }).click();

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
    await open();
    await panel.locator(".digareas.list tr", { hasText: "Alan 1" }).click();
    await panel.locator(".digcorners tbody tr").nth(3).waitFor();
    await panel.getByRole("checkbox", { name: "Zemin alçaksa dolgu da yapılsın" }).uncheck();
    await section("Kazı şevi").getByRole("button", { name: "2:1", exact: true }).click();
    await panel.getByRole("button", { name: "Diğer ayarlar" }).click();
    await field("Çalışma payı (m)", "0.5");
    await open();
    near([num((await row("Alan 1"))[2])], [want.dogal_zeminden_tek_tek.motor[0]], 3, "hacim");
    await screen("20-kazi");
    return { value: (await row("Alan 1")).join(" ") };
  });

  await test("K.02", "Panel açıkken plandan başka nesne seçilir ve kazıya eklenir", async () => {
    // önce komut sonra seçim
    await type("KAZI");
    await click(50, 44);
    await type("");
    await type("99");
    await type("1");
    await open();
    same(await panel.locator(".digareas.list tbody tr", { hasText: /^Alan/ }).count(), 2, "alan sayısı");
    // planda göster: kapalı çizginin içine tıklanır
    await panel.getByRole("button", { name: "Planda göster" }).click();
    await click(100, 60);
    await settled();
    same(await panel.locator(".digareas.list tbody tr", { hasText: /^Alan/ }).count(), 3, "gösterilen alan");
    return { value: "2 seçimle, 1 göstererek" };
  });

  await test("K.03", "Köşe kotu ayrı ayrı; boş köşe aradan bulunur; palyeli ve özel şev", async () => {
    await panel.locator(".digareas.list tr", { hasText: "Alan 1" }).click();
    const cut = async () => (await settled(), num((await row("Alan 1"))[2]));
    const flat = await cut();
    await field("1. köşenin kotu", "98.9");
    const lower = await cut();
    need(lower > flat + 50, `köşe indirilince: ${flat} → ${lower}`);
    await field("2. köşenin kotu", "");
    need(/^\(/.test(await panel.getByLabel("2. köşenin kotu").getAttribute("placeholder")), "aradan bulunan kot yazılmadı");
    await levels("99.9");
    near([await cut()], [flat], 0.5, "eski kot");
    const slope = section("Kazı şevi");
    await slope.getByRole("radio", { name: "Palyeli" }).click();
    await slope.getByLabel("Palye yüksekliği (m)").fill("1.5"); await slope.getByLabel("Palye yüksekliği (m)").blur();
    await slope.getByLabel("Palye eni (m)").fill("1"); await slope.getByLabel("Palye eni (m)").blur();
    const bench = await cut();
    need(bench > flat + 100, `palye: ${flat} → ${bench}`);
    // özel tanım aynı palyeyle aynı yerden başlar
    await slope.getByRole("radio", { name: "Özel" }).click();
    same(await slope.locator("tbody tr").count(), 3, "şev, palye, şev");
    const custom = await cut();
    need(custom > flat + 50 && custom < bench, `özel: ${custom}`);
    await slope.getByRole("radio", { name: "Tek oran" }).click();
    near([await cut()], [flat], 1, "tek oran");
    return { value: `düz ${flat}, köşe ${lower}, palyeli ${bench}, özel ${custom}` };
  });

  await test("K.04", "Çizgiden kazı ve dolgu: sol ve sağ genişlik, ayrı şev", async () => {
    const before = await panel.locator(".digareas.list tbody tr").count();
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
    await open();
    same(await panel.locator(".digareas.list tbody tr").count(), before + 1, "hat eklendi");
    await panel.locator(".digareas.list tr", { hasText: "Hat 1" }).click();
    same(await panel.locator(".digcorners tbody tr").count(), 3, "köşeler");
    await levels("99");
    const cut = async () => (await settled(), num((await row("Hat 1"))[2]));
    const first = await cut();
    need(first > 100, `kazı ${first}`);
    await field("Sağ genişlik (m)", "6");
    const wide = await cut();
    need(wide > first, `geniş ${first} → ${wide}`);
    await panel.getByRole("checkbox", { name: "Sağ yanın şevi ayrı" }).check();
    await section("Kazı şevi, sağ").getByRole("button", { name: "1:2", exact: true }).click();
    const apart = await cut();
    need(apart > wide, `sağ şev ${wide} → ${apart}`);
    return { value: `${first} → ${wide} → ${apart} m³` };
  });

  await test("K.05", "Kenara göre şev ve rampa", async () => {
    const cut = async () => { await open(); await panel.locator(".digareas.list tr", { hasText: "Alan 1" }).click(); await settled(); return num((await row("Alan 1"))[2]); };
    const first = await cut();
    await panel.locator(".panelhead button").first().click(); // pencere kenarın üstünü örtmesin
    await type("Kenar düzenle");
    await click(17, 65);
    await type("3");
    await type("");
    const second = await cut();
    need(second > first + 20, `kenar şevi: ${first} → ${second}`);
    await panel.locator(".panelhead button").first().click();
    await type("Rampa");
    await click(27, 74);
    await type("");
    await type("");
    await type("");
    const third = await cut();
    need(third > second + 20, `rampa: ${second} → ${third}`);
    return { value: `${first}, kenar ${second}, rampa ${third}` };
  });

  await test("K.06", "Cetvel, çizime işleme, aplikasyon ve sade model", async () => {
    await calm();
    await type("Kazı miktarları");
    await settled();
    const table = await panel.locator(".grid tbody tr").allInnerTexts();
    need(table.length >= 4, table.join("\n"));
    await panel.getByRole("button", { name: "Çizime işle" }).click();
    await page.locator(".message", { hasText: "KAZI" }).waitFor();
    await type("Aplikasyon");
    await panel.getByRole("button", { name: "Çizime ekle" }).first().click();
    await page.locator(".message", { hasText: "KAZI_APLIKASYON" }).waitFor({ timeout: 20000 });
    await panel.getByRole("button", { name: "Çizime ekle" }).nth(1).click();
    await page.locator(".message", { hasText: "üçgenden" }).waitFor({ timeout: 30000 });
    return { value: `${table.length} satır; ${(await page.locator(".message").innerText()).split("\n").at(-1)}` };
  });

  await test("K.07", "Sağ tık: alan menüsü; nesneye bina ya da parsel denmez", async () => {
    await open();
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
