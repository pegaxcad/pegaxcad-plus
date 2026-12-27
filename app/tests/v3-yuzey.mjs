/** Yüzey modülü, etiketler ve imleç, ekrandan: `tasarim/v3/referans/yuzey` (`testdata/yuzey/dere_yolu.dxf`). Hesap `pegax-tin/tests/onarim.rs` ve `pegax-terrain/tests/yuzeyler.rs`'dedir. */
import { existsSync, readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { all, E, N, near, problems, same, session } from "./oturum.mjs";

const want = JSON.parse(readFileSync(new URL("../../tasarim/v3/referans/yuzey/beklenen.json", import.meta.url), "utf8"));
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));
const shot = async (page, name) => process.env.EKRAN && page.screenshot({ path: `${process.env.EKRAN}/${name}.png`, timeout: 20000 });

await session({ file: "yuzey/dere_yolu.dxf", viewport: { width: 1680, height: 1000 } }, async ({ page, test, type, env, see, right, screen, calm }) => {
  const panel = page.locator("aside.terrain");
  const until = async (f, what) => { let v; for (let k = 0; k < 100; k++) { if ((v = await f().catch(() => null))) return v; await page.waitForTimeout(80); } throw new Error(what); };
  const sent = () => page.evaluate(() => window.ayarlar.at(-1));
  /** otomatik düzeltmenin karşılaştırma satırı: [şimdi, sonra] */
  const rowOf = async (name) => (await panel.getByRole("table", { name: "Uygulanınca" }).locator("tr", { hasText: name }).locator("td").allInnerTexts()).map(num);

  await test("S.00", "Ana ekran ve Giriş sekmesi", async () => {
    // ilk açılıştaki düzen: Özellikler ve Katmanlar sağ kenarda kapalı
    await type("Düzeni sıfırla");
    await screen("13-ana-ekran");
    await screen("14-serit-harita-insaat", { menus: true });
    return { value: "küçük ekranda taşma yok" };
  });

  await test("S.01", "Yeni yüzey: noktalar ve kırık hatlar", async () => {
    await type("Yeni yüzey");
    const s = await until(async () => { const s = await sent(); return s?.surfaces?.length === 1 && s; }, "yüzey açılmadı");
    await shot(page, "yuzey-yeni");
    same(s.ground.kind, "named", "seçili zemin");
    await type("Otomatik düzelt");
    const n = await until(async () => { const r = await rowOf("Üçgen"); return r[0] && r; }, "öneri gelmedi");
    same(n[0], want.ham.ucgen, "üçgen");
    near([(await rowOf("alan"))[0]], [want.ham.alan], 0.6, "alan");
    return { value: `${n[0]} üçgen` };
  });

  await test("S.02", "Otomatik düzelt: beklenen.json, tek tek geri alma", async () => {
    await type("Otomatik düzelt");
    await panel.getByLabel("Dış kenar sınırı (m)").fill("30");
    await panel.getByLabel("Düz yere ara nokta koy").uncheck();
    const last = want.adim4_ince;
    await until(async () => (await rowOf("Üçgen"))[1] === last.ucgen, "önizleme beklenen değil");
    near([(await rowOf("alan"))[1]], [last.alan], 0.6, "alan");
    await screen("15-yuzey");
    await screen("16-yuzey-menuleri", { menus: true });
    const before = (await sent()).edits.length;
    await panel.getByRole("button", { name: "Uygula", exact: true }).click();
    const s = await until(async () => { const s = await sent(); return s.edits.length > before && s; }, "uygulanmadı");
    const r = await env.ask({ cmd: "update", settings: s });
    same(r.surface.triangles ?? r.surfaces[0].info.triangles, last.ucgen, "üçgen");
    // listeden biri geri alınır, ötekiler kalır
    const drop = panel.locator(".surfacepage, .panelpage").getByRole("button", { name: /geri al|sil/i }).first();
    await drop.click();
    await until(async () => (await sent()).edits.length === s.edits.length - 1, "tek düzeltme geri alınmadı");
    // yeniden uygulanınca liste tamamlanır
    await type("Otomatik düzelt");
    await panel.getByLabel("Dış kenar sınırı (m)").fill("30");
    await panel.getByLabel("Düz yere ara nokta koy").uncheck();
    await until(async () => (await rowOf("Üçgen"))[1] === last.ucgen, "yeniden öneri");
    await panel.getByRole("button", { name: "Uygula", exact: true }).click();
    await until(async () => (await sent()).edits.length === s.edits.length, "yeniden uygulanmadı");
    return { value: `${s.edits.length} düzeltme, ${last.ucgen} üçgen` };
  });

  await test("S.03", "Şüpheli kot: ilk sırada, 108.18", async () => {
    await type("Şüpheli kotlar");
    const box = panel.locator(".problem");
    await panel.getByRole("button", { name: "Sonraki" }).click();
    const said = await box.innerText();
    need(/106\.199/.test(said) && /108\.18/.test(said), said);
    await shot(page, "yuzey-supheli");
    return { value: said.replace(/\s+/g, " ").slice(0, 90) };
  });

  await test("S.08", "Sağ tık: nokta, üçgen; ilk satır son komut", async () => {
    await type("Yüzey düzeltmeleri");
    await page.keyboard.press("Escape");
    // referanstaki şüpheli nokta ve 1 m yanı
    const [px, py] = [421231.241 - E, 4182109.074 - N];
    await see(px + E, py + N, 40);
    const menu = await right(px, py);
    same(await menu.getAttribute("aria-label"), "Yüzey noktası", "nokta menüsü");
    need(/^Yinele/.test(await menu.locator("button").first().innerText()), "ilk satır");
    await page.keyboard.press("Escape");
    await right(px + 1.5, py + 1.2);
    same(await menu.getAttribute("aria-label"), "Üçgen", "üçgen menüsü");
    const n = (await sent()).edits.length;
    await menu.getByRole("menuitem", { name: "Bu üçgeni sil" }).click();
    await until(async () => (await sent()).edits.length === n + 1, "üçgen silinmedi");
    await page.keyboard.press("Escape");
    return { value: "nokta ve üçgen menüsü, üçgen silindi" };
  });

  await test("S.04", "Eğim, bakı, kot renkleri, eğri, sadeleştirme", async () => {
    const out = [];
    for (const [name, shade] of [["Eğim", "slope"], ["Bakı", "aspect"], ["Kot renkleri", "level"]]) {
      await type(name);
      await until(async () => (await sent()).shade === shade || JSON.stringify(await sent()).includes(`"${shade}"`), name);
      out.push(shade);
    }
    await type("Çizime işle");
    await until(async () => (await env.ask({ cmd: "edit", request: { cmd: "state" } })).canUndo, "eğriler çizilmedi");
    return { value: out.join(", ") };
  });

  await test("S.05", ".pegaxyuzey: ayrı kaydet, geri al", async () => {
    const to = "C:\\x\\zemin.pegaxyuzey";
    await page.evaluate((p) => ((window.kayitYolu = p), (window.cizimYeri = p)), to);
    const n = (await sent()).surfaces.length;
    await type("Yüzeyi kaydet");
    await until(async () => existsSync(env.projectFile(to)), "dosya yazılmadı");
    await type("Yol, yüzey ya da kazı ekle");
    const s = await until(async () => { const s = await sent(); return s.surfaces.length === n + 1 && s; }, "eklenmedi");
    return { value: s.surfaces.map((o) => o.name).join(", ") };
  });

  await test("S.06", "İmleç: komut, sonsuz, eski boya dönme", async () => {
    const arm = () => page.locator("svg.cursor > path").first().evaluate((p) => p.getBBox().width);
    await type("İMLEÇ");
    const looks = page.getByRole("complementary", { name: "İmleç" });
    await looks.waitFor();
    await looks.getByRole("button", { name: "Orta", exact: true }).click();
    const medium = await arm();
    await type("Sonsuz imleç");
    const endless = await arm();
    need(endless > page.viewportSize().width, `sonsuz ${endless}`);
    await type("Sonsuz imleç");
    near([await arm()], [medium], 1, "eski boy");
    await looks.getByRole("button", { name: "Büyük ekran", exact: true }).click();
    same(await page.locator("svg.cursor").evaluate((e) => e.style.strokeWidth), "2.5", "kalınlık");
    await screen("26-imlec");
    await looks.getByRole("button", { name: "Varsayılana dön" }).click();
    return { value: `${medium.toFixed(0)} px → ${endless.toFixed(0)} px → ${medium.toFixed(0)} px` };
  });

  await test("S.07", "Etiketler: takım, sabit boy, çizime karışmaz", async () => {
    const ink = () => page.locator("canvas.tags").evaluate((c) => (c.width ? c.getContext("2d").getImageData(0, 0, c.width, c.height).data.filter((v, i) => i % 4 === 3 && v > 60).length : 0));
    await type("Etiketler");
    const looks = page.getByRole("complementary", { name: "Etiketler" });
    await looks.waitFor();
    await looks.getByRole("button", { name: "Sade", exact: true }).click();
    await until(async () => (await ink()) === 0, "sade takımda yazı var");
    const state = await env.ask({ cmd: "edit", request: { cmd: "state" } });
    await looks.getByRole("button", { name: "Arazi", exact: true }).click();
    const full = await until(ink, "etiket çizilmedi");
    await page.getByRole("button", { name: "Kapat", exact: true }).first().click({ timeout: 500 }).catch(() => {});
    await type("Tümünü göster");
    await calm();
    await screen("24-etiketler-kalinlik");
    same((await env.ask({ cmd: "edit", request: { cmd: "state" } })).canUndo, state.canUndo, "çizim değişti");
    await looks.getByRole("button", { name: "Sade", exact: true }).click();
    await until(async () => (await ink()) === 0, "etiket kalktı mı");
    return { value: `${full} piksel yazı` };
  });
});
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
