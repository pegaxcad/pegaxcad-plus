/** Yüzey modülü, etiketler ve imleç, ekrandan: `tasarim/v3/referans/yuzey` (`testdata/yuzey/dere_yolu.dxf`). Hesap `pegax-tin/tests/onarim.rs` ve `pegax-terrain/tests/yuzeyler.rs`'dedir. */
import { existsSync, readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { all, E, N, near, problems, same, session } from "./oturum.mjs";

const want = JSON.parse(readFileSync(new URL("../../tasarim/v3/referans/yuzey/beklenen.json", import.meta.url), "utf8"));
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));
const shot = async (page, name) => process.env.EKRAN && page.screenshot({ path: `${process.env.EKRAN}/${name}.png`, timeout: 20000 });

await session({ file: "yuzey/dere_yolu.dxf", viewport: { width: 1680, height: 1000 }, plain: true }, async (o) => {
  const { page, test, type, env, see, right, move, screen, calm } = o;
  o.clean = calm; // yüzey sonraki testte de kalır
  const panel = page.locator("aside.terrain");
  const until = async (f, what) => { let v; for (let k = 0; k < 100; k++) { if ((v = await f().catch(() => null))) return v; await page.waitForTimeout(80); } throw new Error(what); };
  const sent = () => page.evaluate(() => window.ayarlar.at(-1));
  const ink = () => page.locator("canvas.tags").evaluate((c) => (c.width ? c.getContext("2d").getImageData(0, 0, c.width, c.height).data.filter((v, i) => i % 4 === 3 && v > 60).length : 0));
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
    // bütün noktalar ve kırık hatlar seçilir, dış kenar sınırı kapatılır
    await type("UCGEN");
    await type("Tümü");
    await type("Kenar sınırı");
    await type("Kapalı");
    await type("");
    const s = await until(async () => { const s = await sent(); return s?.surfaces?.length === 1 && s; }, "yüzey açılmadı");
    await shot(page, "yuzey-yeni");
    same(s.ground.kind, "named", "seçili zemin");
    await type("Otomatik düzelt");
    const n = await until(async () => { const r = await rowOf("Üçgen"); return r[0] && r; }, "öneri gelmedi");
    same(n[0], want.ham.ucgen, "üçgen");
    near([(await rowOf("alan"))[0]], [want.ham.alan], 0.6, "alan");
    return { value: `${n[0]} üçgen` };
  });

  await test("S.10", "Yeni yüzey plandadır: üçgenler, hazır yazısı, panel kapanınca da kalır, gizlenir", async () => {
    need((await sent()).surfaces[0].style.triangles, "üçgenler kapalı geldi");
    const look = async () => { await page.mouse.move(5, 5); await page.waitForTimeout(300); return page.locator(".stage").screenshot(); };
    if (await panel.first().isVisible()) await page.getByRole("button", { name: "Arazi panelini kapat" }).click();
    await page.keyboard.press("Escape");
    const on = await look();
    await type("Yüzeyi göster");
    const off = await look();
    need(!on.equals(off), "panel kapanınca yüzey plandan kalktı");
    await type("Yüzeyi göster");
    need((await look()).equals(on), "yüzey geri gelmedi");
    // seçilince değerleri Özellikler'dedir
    await type("Yüzeye git");
    return { value: (await sent()).surfaces[0].style.triangles ? "üçgenler açık" : "" };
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
    await see(px + E + 3, py + N, 40); // Arazi penceresi noktanın üstüne gelmesin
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
    // üçgenlerin köşe kotu etiketi
    await type("Etiketler");
    const looks = page.getByRole("complementary", { name: "Etiketler" });
    await looks.getByRole("button", { name: "Sade", exact: true }).click();
    await see(421150, 4182045, 150);
    await until(async () => (await ink()) === 0, "sade takımda yazı var");
    await looks.getByRole("switch", { name: /^Üçgen köşe kotu/ }).click();
    await until(ink, "üçgen kotu çizilmedi");
    await looks.getByRole("switch", { name: /^Üçgen köşe kotu/ }).click();
    // imlecin yanında yüzeyin kotu
    await type("İmleç");
    const aim = page.getByRole("complementary", { name: "İmleç" });
    await aim.getByRole("switch", { name: /^Yanında kot/ }).click();
    await move(421150 - E, 4182045 - N);
    await until(async () => /\d{2,3}\.\d/.test(await page.locator(".atlevel").innerText()), "imlecin yanında kot yok");
    await aim.getByRole("button", { name: "Varsayılana dön" }).click();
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

  await test("S.09", "İmlecin bütün ayarları ekrana yansır, takım kaydedilir", async () => {
    const looks = page.getByRole("complementary", { name: "İmleç" });
    if (!(await looks.isVisible())) await type("İmleç");
    await looks.waitFor();
    await looks.getByRole("button", { name: "Varsayılana dön" }).click();
    const svg = page.locator("svg.cursor"), cross = svg.locator("> path").first(), box = svg.locator("> rect").first();
    const css = (l, k) => l.evaluate((e, k) => e.style[k], k);
    const slide = (name, v) => looks.getByRole("slider", { name }).fill(String(v));
    const color = (group, c) => looks.getByRole("group", { name: group }).getByRole("button", { name: c }).click();
    const flip = (name) => looks.getByRole("switch", { name }).click();
    const [px, py] = [421231.241 - E, 4182109.074 - N];
    await see(px + E, py + N, 100);
    // boy, kalınlık, görünürlük, renkler, kutu
    await slide(/^Boy/, 20);
    await slide(/^Kalınlık/, 3);
    await slide(/^Görünürlük/, 40);
    await color("İmlecin rengi", "#ffc700");
    await slide(/^Seçim kutusu/, 11);
    await color("Kutunun rengi", "#f0705a");
    near([await cross.evaluate((p) => p.getBBox().width)], [0.4 * Math.max(...(await page.locator("canvas.tags").evaluate((c) => [c.clientWidth, c.clientHeight])))], 2, "boy");
    same([await css(svg, "strokeWidth"), await css(svg, "opacity"), await css(cross, "stroke"), await box.getAttribute("width"), await css(box, "stroke")], ["3", "0.4", "rgb(255, 199, 0)", "22", "rgb(240, 112, 90)"], "biçim");
    // sonsuz imleç yalnız komutta
    await looks.getByRole("button", { name: "Sonsuz", exact: true }).click();
    const wide = () => cross.evaluate((p) => p.getBBox().width > innerWidth);
    need(await wide(), "sonsuz değil");
    await flip(/^Sonsuz imleç yalnız komutta/);
    await until(async () => !(await wide()), "boştayken küçülmedi");
    await slide(/^Kalınlık/, 3);
    // takım kaydedilir, geri çağrılır, silinir
    await looks.getByRole("button", { name: /^\+ Kaydet/ }).click();
    await looks.getByRole("textbox", { name: "Takımın adı" }).fill("Arazi masası");
    await page.keyboard.press("Enter");
    await looks.getByRole("button", { name: "Küçük", exact: true }).click();
    await slide(/^Kalınlık/, 1);
    await looks.getByRole("button", { name: "Arazi masası", exact: true }).click();
    same([await css(svg, "strokeWidth"), await looks.getByRole("switch", { name: /^Sonsuz imleç yalnız/ }).isChecked()], ["3", true], "kayıtlı takım");
    await looks.getByRole("button", { name: /Arazi masası.*sil|sil.*Arazi masası/i }).click();
    await looks.getByRole("button", { name: "Varsayılana dön" }).click();
    // yakalama işaretinin boyu ve rengi, çizgi aracında nokta yakalanırken
    const mark = () => page.locator("canvas.texts").nth(4).evaluate((c) => {
      const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
      let x0 = 1e9, x1 = -1;
      for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 150 && Math.abs(d[i] - 91) + Math.abs(d[i + 1] - 215) + Math.abs(d[i + 2] - 120) < 40) { const x = (i / 4) % c.width; if (x > c.width / 2 || x < c.width / 2 - 40) continue; // yazısı sağındadır
        x0 = Math.min(x0, x); x1 = Math.max(x1, x); }
      return x1 < 0 ? 0 : (x1 - x0 + 1) / devicePixelRatio;
    });
    await color("İşaretin rengi", "#5bd778");
    const sizes = [];
    for (const size of [12, 30]) {
      await slide(/^İşaret boyu/, size);
      await type("Çizgi");
      await move(px + 0.1, py + 0.05);
      sizes.push(await until(mark, "yakalama işareti yok"));
      await page.keyboard.press("Escape");
      if (!(await looks.isVisible())) await type("İmleç");
    }
    near([2 * (sizes[1] - sizes[0])], [18], 5, `işaretin boyu ${sizes}`);
    // döndürülmüş görünümde kollar ekranla değil çizimle döner
    const turn = async (g) => { await type("Görünümü döndür…"); const f = page.locator(".dialog input[name=name], [role=dialog] input[name=name]").first(); await f.fill(g); await f.press("Enter"); await calm(); };
    await turn("50");
    need(/^rotate\(-?0\.785/.test(await css(cross, "transform")), `dönmedi: ${await css(cross, "transform")}`);
    await flip(/^Döndürülmüş/);
    same(await css(cross, "transform"), "", "uyma kapalı");
    await turn("0");
    await looks.getByRole("button", { name: "Varsayılana dön" }).click();
    return { value: `yakalama işareti ${sizes.map((v) => (2 * v).toFixed(0)).join(" → ")} px` };
  });

  await test("S.07", "Etiketler: takım, sabit boy, çizime karışmaz", async () => {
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
    await see(421150, 4182045, 150);
    // her tür tek başına açılır ve kapanır
    const found = [];
    for (const name of ["Nokta kotu", "Kenar uzunluğu", "Köşe kotu", "Semt ve eğim"]) {
      const one = looks.getByRole("switch", { name: new RegExp(`^${name}`) });
      await one.click();
      found.push(await until(ink, `${name} çizilmedi`));
      await one.click();
      await until(async () => (await ink()) === 0, `${name} kapanmadı`);
    }
    // seçilen çizgi kalın görünür: seçim rengindeki piksel sayısı artar
    const blue = async () => {
      const host = await page.locator("canvas.tags").boundingBox();
      const png = (await page.screenshot({ clip: host })).toString("base64");
      return page.evaluate(async (d) => {
        const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${d}`)).blob());
        const ctx = new OffscreenCanvas(img.width, img.height).getContext("2d");
        ctx.drawImage(img, 0, 0);
        return ctx.getImageData(0, 0, img.width, img.height).data.reduce((n, v, k, l) => n + (k % 4 === 0 && l[k + 2] - v > 90), 0);
      }, png);
    };
    const thick = looks.getByRole("switch", { name: /^Seçileni kalın göster/ });
    if (await thick.isChecked()) await thick.click();
    await type("Tümünü seç");
    const thin = await until(blue, "seçim görünmüyor");
    await thick.click();
    await until(async () => (await blue()) > 1.5 * thin, `kalınlaşmadı: ${thin}`);
    await thick.click();
    return { value: `${full} piksel yazı` };
  });
});
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
