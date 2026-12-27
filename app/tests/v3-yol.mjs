/** Yol modülü, ekrandan: `tasarim/v3/referans/yol` durumları (`testdata/yol/dere.dxf`). Hesap `crates/pegax-calc/tests/referans.rs` ve `pegax-project/tests/yollar.rs`'dedir. */
import { existsSync, readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { all, near, problems, same, session } from "./oturum.mjs";

const read = (n) => JSON.parse(readFileSync(new URL(`../../tasarim/v3/referans/yol/${n}.json`, import.meta.url), "utf8"));
const [want, fresh] = [read("beklenen"), read("yeni")];
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));

await session({ file: "yol/dere.dxf", viewport: { width: 1680, height: 1000 } }, async ({ page, test, type, env, click, see, right, screen, ids, info, chosen }) => {
  const panel = page.locator("aside.terrain");
  const path = "C:\\x\\dere.pegax";
  const ground = (await env.ask({ cmd: "choices" })).find((c) => c.layer === "ZEMIN").source;
  await env.ask({ cmd: "projectSave", path: env.projectFile(path), work: { crs: 5255, visible: [], terrainOpen: true, terrain: { ground, maxEdge: 60, road: { ...fresh, pis: fresh.pis.map((p) => ({ ...p })) } }, modules: {} } });
  await page.evaluate((p) => (window.sonraki = p), path);
  await page.keyboard.press("Control+o");
  await panel.locator(".tabs, .choice, header, div").getByText("Yol", { exact: true }).first().click().catch(async (e) => { if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol-acilis.png` }); throw e; });
  const bands = page.getByRole("region", { name: "Uygunluk bantları" });
  await bands.waitFor({ timeout: 30000 });
  const lines = async () => {
    await type("Seçenek karşılaştır");
    const rows = panel.locator(".surfacepage tbody tr");
    await rows.first().waitFor();
    return (await rows.evaluateAll((l) => l.map((r) => [...r.cells].map((c) => c.innerText)))).map((r) => ({ name: r[0], length: num(r[1]), cut: num(r[2]), fill: num(r[3]), breach: r[4] }));
  };
  const until = async (f, what) => { let v; for (let k = 0; k < 100; k++) { if ((v = await f().catch(() => null))) return v; await page.waitForTimeout(80); } throw new Error(what); };

  await test("Y.01", "Dere kurbu: hata bantta, düzeltmesi tek tıkla", async () => {
    const [l] = await lines();
    await page.locator(".surfacepage .crumb, .surfacepage .pagehead button").first().click();
    await screen("17-yol");
    await screen("19-yol-menuleri", { menus: true });
    near([l.cut, l.fill], [want.yeni.kazi, want.yeni.dolgu], 0.8, "yeni durum");
    const red = bands.getByRole("group", { name: "Düşey kurp" }).locator('[data-severity="error"]');
    same(await red.count(), 1, "hatalı parça");
    need(/0\+270.*0\+360.*K 14\.0/.test(await red.getAttribute("aria-label")), await red.getAttribute("aria-label"));
    await red.click();
    const note = page.locator(".bandnote");
    need(/KGM/.test(await note.innerText()), await note.innerText());
    await note.getByRole("button", { name: "Kurp boyunu 100 m yap" }).click();
    await until(async () => (await red.count()) === 0, "hata kalkmadı");
    const [n] = await until(async () => { const v = await lines(); return Math.abs(v[0].cut - want.duzeltilmis.kazi) < 0.8 && v; }, "düzeltilmiş hacim");
    near([n.fill], [want.duzeltilmis.dolgu], 0.8, "dolgu");
    return { value: `K 14.03 → hata yok; kazı ${l.cut} → ${n.cut} m³` };
  });

  await test("Y.02", "Şev kuralları ve şeridi", async () => {
    await type("Şev kuralları");
    await panel.getByLabel("Kural takımı").selectOption({ label: "Örnek: toprak ve kaya" });
    await panel.getByRole("button", { name: "Sınır ekle" }).click();
    for (const [name, v] of [["Başlangıç km", "0+560"], ["Bitiş km", "0+700"], ["Eksenden uzaklık (m)", "12"]]) {
      const box = panel.getByRole("region", { name: "Yer yetmezse" }).getByLabel(name);
      await box.fill(v);
      await box.press("Enter");
    }
    await page.getByRole("img", { name: "Eksendeki kazı ve dolgu yüksekliği" }).click({ position: { x: 613, y: 40 } });
    const strip = page.getByRole("region", { name: "Hangi km’de hangi şev" });
    await strip.waitFor();
    const rules = await until(async () => { const v = new Set(await strip.locator("[data-rule]").evaluateAll((l) => l.map((e) => e.dataset.rule))); return v.size > 1 && v; }, "şerit tek renk");
    await screen("18-yol-sev-kurallari");
    const [l] = await lines();
    const k = want.sev_kurallari;
    near([l.cut, l.fill], [k.kazi, k.dolgu], 0.002 * k.kazi, "kurallı hacim");
    return { value: `${rules.size} kural görünüyor; kazı ${l.cut}, dolgu ${l.fill} m³` };
  });

  await test("Y.06", "Sağ tık: yol, some ve düşey some", async () => {
    const [a] = fresh.pis.slice(1);
    await see(a.x, a.y, 200);
    let m = await right(a.x - 500000, a.y - 4400000);
    same(await m.getAttribute("aria-label"), "Some noktası", "some");
    await page.keyboard.press("Escape");
    m = await right(a.x - 500000 + 8, a.y - 4400000 - 6);
    same(await m.getAttribute("aria-label"), "Yol", "yol");
    need(/^Yinele/.test(await m.locator("button").first().innerText()), "ilk satır");
    await page.keyboard.press("Escape");
    await page.locator("svg .point").nth(1).click({ button: "right" });
    same(await page.locator(".menu.context").getAttribute("aria-label"), "Düşey some", "düşey some");
    await page.keyboard.press("Escape");
    await see(421165, 4182195, 2000);
    return { value: "üç menü" };
  });

  await test("Y.07", "K ile kurp, kot sabitleme, depo", async () => {
    const back = () => panel.locator(".surfacepage .pagehead button").first().click();
    const road = async () => { const s = await page.evaluate(() => window.ayarlar.at(-1)); return s.road ?? s.roads?.[0]?.road; };
    // K yazılınca kurbun boyu eğim farkından bulunur: L = K · |g2 − g1|
    await type("Düşey kurp");
    await panel.getByLabel("Some", { exact: false }).first().selectOption("1");
    await panel.getByLabel("K", { exact: true }).fill("20");
    await page.keyboard.press("Tab");
    const grades = async () => (await panel.locator(".surfacepage table tr td:last-child").allInnerTexts()).map(num);
    const l = await until(async () => { const v = num(await panel.getByLabel(/^Kurp boyu/).getAttribute("placeholder")); const [a, b] = await grades(); return Math.abs(v - 20 * Math.abs(b - a)) < 0.3 && v; }, "K ile boy bulunmadı");
    // R = 100 K
    same(await panel.getByLabel(/^R/).first().inputValue(), "2000", "R");
    await back();
    await type("Kot sabitle");
    await panel.getByLabel("Kot", { exact: true }).fill("125");
    await panel.getByRole("button", { name: "Kotu sabitle" }).click();
    await until(async () => (await road()).fixed?.length === 1, "kot sabitlenmedi");
    await back();
    await type("Depo, ariyet, sınıf");
    await panel.getByRole("button", { name: "Yer ekle" }).click();
    await until(async () => (await road()).depots?.[0]?.volume === -1000, "depo eklenmedi");
    await back();
    return { value: `K 20 → L ${l} m` };
  });

  await test("Y.03", "Çizimdeki çizgiden al: ikinci yol", async () => {
    // eksenin düz yeri; seçilen çizgi yaylarıyla yola döner
    const n = (await lines()).length;
    await type("Çizimdeki çizgiden al");
    await click(421165 - 500000, 4182195 - 4400000);
    const v = await until(async () => { const v = await lines(); return v.length === n + 1 && v.at(-1).length > 0 && v; }, "yol kurulmadı");
    // düz kesimler ve yaylar, klotoidsiz: kapalı formül
    near([v.at(-1).length], [1191.839], 0.06, "boy");
    return { value: `${v.at(-1).name}: ${v.at(-1).length} m` };
  });

  await test("Y.04", "Seçenek, bölme ve birleştirme", async () => {
    const before = await lines();
    const own = before.find((l) => l.name.startsWith("●"));
    await panel.getByRole("button", { name: "Bu yolu kopyala" }).click();
    const two = await until(async () => { const v = await lines(); return v.length === before.length + 1 && v.every((l) => l.length > 0) && v; }, "seçenek eklenmedi");
    near([two.at(-1).cut], [own.cut], 1, "kopya aynı değil");
    await type("Yolu böl");
    await panel.getByLabel("İstasyon").first().fill("0+600");
    await panel.getByLabel("İstasyon").first().press("Enter");
    await panel.locator(".surfacepage .applyrow button").click();
    const three = await until(async () => { const v = await lines(); return v.length === before.length + 2 && v.every((l) => l.length > 0) && v; }, "bölünmedi");
    const parts = three.filter((l) => / [12]$/.test(l.name) && l.length < 700);
    near([parts.reduce((a, l) => a + l.length, 0)], [own.length], 0.2, "boylar");
    return { value: three.map((l) => `${l.name} ${l.length}`).join(", ") };
  });

  await test("Y.08", "Yol paneli açıkken nesne seçilir, silinir, geri alınır", async () => {
    await panel.locator(".surfacepage .crumb, .surfacepage .pagehead button").first().click();
    await panel.locator('.roadsteps [data-step="route"]').waitFor();
    const all = await ids();
    const [x, y] = (await info([all.at(-1)])).single.vertices[0];
    await type("Tümünü göster");
    await click(x - 500000, y - 4400000);
    same((await chosen()).length, 1, "panel açıkken seçim");
    await page.keyboard.press("Delete");
    await until(async () => (await ids()).length === all.length - 1, "silinmedi");
    await page.keyboard.press("Control+z");
    await until(async () => (await ids()).length === all.length, "geri alınmadı");
    need(await panel.first().isVisible(), "panel kapandı");
    return { value: "seç, sil, geri al" };
  });

  await test("Y.09", "Yol adımları: Netpro sırası, adımlar arası geçiş, kesit tablosu", async () => {
    const back = panel.locator(".surfacepage .crumb, .surfacepage .pagehead button");
    if (await back.count()) await back.first().click();
    await panel.locator('.roadsteps [data-step="route"]').waitFor();
    const steps = await panel.locator(".roadsteps [data-step]").evaluateAll((l) => l.map((e) => e.dataset.step));
    same(steps, ["project", "route", "curve", "profile", "platform", "super", "slope", "cross", "volume", "mass", "check", "all"], "sıra");
    const go = (s) => panel.locator(`.roadsteps [data-step="${s}"]`).click();
    await go("route");
    need((await panel.getByRole("table", { name: "Some noktaları" }).locator("tbody tr").count()) >= 2, "some tablosu");
    await go("cross");
    const rows = panel.locator(".stationtable tbody tr.pick");
    await rows.nth(3).click();
    need(/sel/.test(await rows.nth(3).getAttribute("class")), "satır kesiti değiştirmedi");
    const km = await rows.nth(3).locator("td").first().innerText();
    await page.getByText(new RegExp(`En kesit.*${km.replace("+", "\\+")}`)).first().waitFor();
    await panel.locator(".steprow .primary").click();
    same(await panel.locator('.roadsteps [aria-current="step"]').getAttribute("data-step"), "volume", "sonraki adım");
    return { value: `${steps.length - 1} adım; ${km}` };
  });

  await test("Y.05", ".pegaxyol: ayrı kaydet, geri al", async () => {
    const to = "C:\\x\\dere.pegaxyol";
    await page.evaluate((p) => (window.kayitYolu = p), to);
    const n = (await lines()).length;
    await type("Yolu kaydet");
    await until(async () => existsSync(env.projectFile(to)), "dosya yazılmadı");
    await page.evaluate((p) => (window.cizimYeri = p), to);
    await type("Yol, yüzey ya da kazı ekle");
    const v = await until(async () => { const v = await lines(); return v.length === n + 1 && v.at(-1).length > 0 && v; }, "eklenmedi");
    return { value: v.at(-1).name };
  });
});
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
