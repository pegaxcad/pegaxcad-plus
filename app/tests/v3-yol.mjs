/** Yol modülü, ekrandan: `tasarim/v3/referans/yol` durumları (`testdata/yol/dere.dxf`). Hesap `crates/pegax-calc/tests/referans.rs` ve `pegax-project/tests/yollar.rs`'dedir. */
import { existsSync, readFileSync } from "node:fs";
import { held, need } from "./adim1-arac.mjs";
import { jobs, props } from "./kutu.mjs";
import { all, near, problems, same, session } from "./oturum.mjs";

const read = (n) => JSON.parse(readFileSync(new URL(`../../tasarim/v3/referans/yol/${n}.json`, import.meta.url), "utf8"));
const [want, fresh] = [read("beklenen"), read("yeni")];
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));

await session({ file: "yol/dere.dxf", viewport: { width: 1680, height: 1000 } }, async ({ page, test, type, env, click, see, right, screen, ids, info, chosen, calm, prompt }) => {
  const { box: win, open, ok, close } = jobs(page), { side } = props(page);
  const path = "C:\\x\\dere.pegax";
  const ground = (await env.ask({ cmd: "choices" })).find((c) => c.layer === "ZEMIN").source;
  await env.ask({ cmd: "projectSave", path: env.projectFile(path), work: { crs: 5255, visible: [], terrainOpen: true, terrain: { ground, maxEdge: 60, road: { ...fresh, pis: fresh.pis.map((p) => ({ ...p })) } }, modules: {} } });
  await page.evaluate((p) => (window.sonraki = p), path);
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").getByText("ZEMIN").first().waitFor({ timeout: 30000 });
  const until = async (f, what) => { let v; for (let k = 0; k < 100; k++) { if ((v = await f().catch(() => null))) return v; await page.waitForTimeout(80); } throw new Error(what); };
  const wants = (text, what) => until(async () => (await prompt()).includes(text), what);
  /** Yolların karşılaştırma tablosu. */
  const lines = async () => {
    await type("Seçenek karşılaştır"); await wants("Karşılaştır", "ne yapılacağı sorulmadı"); await type(""); await win.waitFor();
    const rows = win.locator("tbody tr");
    await rows.first().waitFor();
    const r = (await rows.evaluateAll((l) => l.map((r) => [...r.cells].map((c) => c.innerText)))).map((r) => ({ name: r[0], length: num(r[1]), cut: num(r[2]), fill: num(r[3]), breach: r[4] }));
    await close();
    return r;
  };
  const profile = () => open("Kırmızı çizgi");
  await profile();
  const bands = page.getByRole("region", { name: "Uygunluk bantları" });
  await bands.waitFor({ timeout: 30000 });

  await test("Y.01", "Dere kurbu: hata bantta, düzeltmesi tek tıkla", async () => {
    const [l] = await lines();
    await profile();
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
    await ok();
    const [n] = await until(async () => { const v = await lines(); return Math.abs(v[0].cut - want.duzeltilmis.kazi) < 0.8 && v; }, "düzeltilmiş hacim");
    near([n.fill], [want.duzeltilmis.dolgu], 0.8, "dolgu");
    return { value: `K 14.03 → hata yok; kazı ${l.cut} → ${n.cut} m³` };
  });

  await test("Y.02", "Şev kuralları ve şeridi", async () => {
    await open("Şev kuralları");
    const panel = win;
    await panel.getByLabel("Kural takımı").selectOption({ label: "Örnek: toprak ve kaya" });
    await panel.getByRole("button", { name: "Sınır ekle" }).click();
    for (const [name, v] of [["Başlangıç km", "0+560"], ["Bitiş km", "0+700"], ["Eksenden uzaklık (m)", "12"]]) {
      const box = panel.getByRole("region", { name: "Yer yetmezse" }).getByLabel(name);
      await box.fill(v);
      await box.press("Tab"); // Enter kutuyu onaylar
    }
    await page.getByRole("img", { name: "Eksendeki kazı ve dolgu yüksekliği" }).click({ position: { x: 613, y: 40 } });
    const strip = page.getByRole("region", { name: "Hangi km’de hangi şev" });
    await strip.waitFor();
    const rules = await until(async () => { const v = new Set(await strip.locator("[data-rule]").evaluateAll((l) => l.map((e) => e.dataset.rule))); return v.size > 1 && v; }, "şerit tek renk");
    await screen("18-yol-sev-kurallari"); await ok();
    const [l] = await lines();
    const k = want.sev_kurallari;
    near([l.cut, l.fill], [k.kazi, k.dolgu], 0.002 * k.kazi, "kurallı hacim");
    return { value: `${rules.size} kural görünüyor; kazı ${l.cut}, dolgu ${l.fill} m³` };
  });

  await test("Y.06", "Sağ tık: yol, some ve düşey some", async () => {
    const [a] = fresh.pis.slice(1);
    const [b] = fresh.pis;
    await calm(); await see(b.x, b.y, 500);
    // eksende yolun çizgisi de durur: platformun kenarına basılır
    const wide = (fresh.lanes ?? 3.5) + (fresh.shoulder ?? 1);
    const [p, q] = fresh.pis.map((v) => [v.x, v.y]), far = Math.hypot(q[0] - p[0], q[1] - p[1]);
    const edge = [p[0] + ((q[0] - p[0]) * 10 - (q[1] - p[1]) * wide) / far, p[1] + ((q[1] - p[1]) * 10 + (q[0] - p[0]) * wide) / far];
    let m = await right(edge[0] - 500000, edge[1] - 4400000);
    same(await m.getAttribute("aria-label"), "Yol", "yol");
    need(/^Yinele/.test(await m.locator("button").first().innerText()), "ilk satır");
    await page.keyboard.press("Escape");
    // yol seçilince someleri görünür
    await see(a.x, a.y, 200);
    m = await right(a.x - 500000, a.y - 4400000);
    same(await m.getAttribute("aria-label"), "Some noktası", "some");
    await page.keyboard.press("Escape");
    await profile();
    const spot = await page.locator("svg .point:not(.end)").nth(1).boundingBox();
    await held(page, spot.x + spot.width / 2, spot.y + spot.height / 2);
    same(await page.locator(".menu.context").getAttribute("aria-label"), "Düşey some", "düşey some");
    await page.keyboard.press("Escape"); await close();
    await see(421165, 4182195, 2000);
    return { value: "üç menü" };
  });

  await test("Y.07", "K ile kurp, kot sabitleme, depo", async () => {
    const road = async () => { const s = await page.evaluate(() => window.ayarlar.at(-1)); return s.roads?.length ? (s.roads.find((r) => r.id === s.roadId) ?? s.roads[0]).road : s.road; };
    await calm();
    // K yazılınca kurbun boyu eğim farkından bulunur: L = K · |g2 − g1|
    await type("Düşey kurp");
    await type("Km");
    const p = (await road()).pvis;
    await type(String(p[1].s));
    await type("");
    await type("K");
    await type("20");
    await until(async () => (await road()).pvis[1].k === 20, "K yazılmadı");
    await type("");
    const r = (await env.ask({ cmd: "update", settings: await page.evaluate(() => window.ayarlar.at(-1)) })).road.pvis;
    const g = (i) => ((r[i + 1].z - r[i].z) / (r[i + 1].s - r[i].s)) * 100;
    near([r[1].l], [20 * Math.abs(g(1) - g(0))], 0.3, "K ile boy");
    await type("Kot sabitle");
    await type("Km");
    await type("600");
    await type("125");
    await until(async () => (await road()).fixed?.length === 1, "kot sabitlenmedi");
    same((await road()).fixed[0], [600, 125], "sabit kot");
    await type("");
    await open("Depo, ariyet, sınıf");
    await win.getByRole("button", { name: "Yer ekle" }).click(); await ok();
    await until(async () => (await road()).depots?.[0]?.volume === -1000, "depo eklenmedi");
    return { value: `K 20 → L ${r[1].l.toFixed(2)} m` };
  });

  await test("Y.03", "Çizimdeki çizgiden al: ikinci yol", async () => {
    // eksenin düz yeri; seçilen çizgi yaylarıyla yola döner
    const n = (await lines()).length;
    await type("Çizimdeki çizgiden al");
    await click(421165 - 500000, 4182195 - 4400000);
    await type("");
    const v = await until(async () => { const v = await lines(); return v.length === n + 1 && v.at(-1).length > 0 && v; }, "yol kurulmadı");
    // düz kesimler ve yaylar, klotoidsiz: kapalı formül
    near([v.at(-1).length], [1191.839], 0.06, "boy");
    return { value: `${v.at(-1).name}: ${v.at(-1).length} m` };
  });

  await test("Y.04", "Seçenek, bölme ve birleştirme", async () => {
    const before = await lines();
    const own = before.find((l) => l.name.startsWith("●"));
    await type("Seçenek karşılaştır"); await wants("Kopyasını ekle", "kopyalama seçeneği yok"); await type("Kopyasını ekle"); await type(""); await win.waitFor(); await close();
    const two = await until(async () => { const v = await lines(); return v.length === before.length + 1 && v.every((l) => l.length > 0) && v; }, "seçenek eklenmedi");
    near([two.at(-1).cut], [own.cut], 1, "kopya aynı değil");
    await type("Yolu böl");
    await type(""); // birden çok yol var: geçerli olan
    await type("Km");
    await type("600");
    const three = await until(async () => { const v = await lines(); return v.length === before.length + 2 && v.every((l) => l.length > 0) && v; }, "bölünmedi");
    const parts = three.filter((l) => / [12]$/.test(l.name) && l.length < 700);
    near([parts.reduce((a, l) => a + l.length, 0)], [own.length], 0.2, "boylar");
    return { value: three.map((l) => `${l.name} ${l.length}`).join(", ") };
  });

  await test("Y.08", "Kütle eğrisi penceresi açıkken nesne seçilir, silinir, geri alınır", async () => {
    await calm();
    const all = await ids();
    const [x, y] = (await info([all.at(-1)])).single.vertices[0];
    await see(x, y, 2000);
    await open("Kütle eğrisi");
    // ortada açılan pencere nesnenin üstündeyse başlığından çekilir
    const head = await win.locator(":scope > header").boundingBox();
    await page.mouse.move(head.x + 200, head.y + 15); await page.mouse.down(); await page.mouse.move(210, 120, { steps: 5 }); await page.mouse.up();
    await click(x - 500000, y - 4400000);
    same((await chosen()).length, 1, "pencere açıkken seçim");
    await page.keyboard.press("Delete");
    await until(async () => (await ids()).length === all.length - 1, "silinmedi");
    await page.keyboard.press("Control+z");
    await until(async () => (await ids()).length === all.length, "geri alınmadı");
    need(await win.isVisible(), "pencere kapandı"); await close();
    return { value: "seç, sil, geri al" };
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
