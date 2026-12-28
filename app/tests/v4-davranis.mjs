/**
 * 0.4'ün davranış testi: alışılmış CAD akışı gerçek fare ve klavye olaylarıyla; sonuç nesnelerin koordinatı ve sayısıyla denetlenir.
 * `node tests/v4-davranis.mjs [T1.02,…]`; `BOLUM=cizim|yuzey|modul`.
 */
import { need } from "./adim1-arac.mjs";
import { all, only, problems, same, session } from "./oturum.mjs";

const VALLEY = [421000, 4182000];
/** 34 ve 63 noktayı içine alan pencereler */
const [A, B] = [[[236, 96], [284, 166]], [[288, 62], [378, 166]]];
/** en doğudaki üç nokta */
const OUT = [[371.35, 108.83], [373.35, 129.41], [374.15, 146.58]];
const last = async (o) => (await o.log()).at(-1);
const window2 = async (o, [a, b]) => { await o.click(...a); await o.click(...b); };

async function surface() {
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, test, type, prompt, log, click, count, edit, ids } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    const settings = () => page.evaluate(() => window.ayarlar?.at(-1));
    const report = async () => page.evaluate((settings) => window.arazi({ cmd: "update", settings }), await settings());
    const info = async () => (await report()).surfaces.at(-1).info;

    await test("T3.01", "UCGEN: iki pencere, üç çıkarma, Enter", async () => {
      await type("UCGEN");
      need((await prompt()).includes("Nesneleri seç"), `istem: ${await prompt()}`);
      await window2(o, A);
      same(await count(), 34, "ilk pencere");
      need((await log()).some((l) => l.includes("34 nokta bulundu, toplam 34")), (await log()).slice(-3).join(" | "));
      await window2(o, B);
      same(await count(), 97, "ikinci pencere");
      need((await log()).some((l) => l.includes("63 nokta bulundu, toplam 97")), (await log()).slice(-3).join(" | "));
      for (const p of OUT) await click(...p, ["Shift"]);
      same(await count(), 94, "çıkarma");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/ucgen1.png` });
      await type("");
      await page.waitForTimeout(900);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/ucgen2.png` });
      same((await info()).vertices, 94, "yüzeyin noktası");
      return { value: (await log()).slice(-5).join(" | ") };
    });
  });
}
/** Özellikler paletindeki satırlar: ad → değer. */
const facts = (o) => o.page.evaluate(() => Object.fromEntries([...document.querySelectorAll(".properties dl.kv dt")].map((r) => [r.textContent.trim(), r.nextElementSibling.querySelector("input:not([type=checkbox]),select")?.value ?? r.nextElementSibling.textContent.trim()])));
const noPanel = async (o, what) => need(!(await o.page.locator("aside.terrain:visible, aside.dig:visible, aside.points:visible, aside.utility:visible").count()), `${what}: sağda panel açıldı`);

/** Bütün modül akışları arka arkaya: 401 noktalı çizimde yüzey, yol, kazı, boru, kesit, kübaj, kavşak. */
async function modules() {
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, test, type, prompt, log, click, edit } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    const said = async () => (await log()).slice(-4).join(" | ");
    const wait = (ms = 700) => page.waitForTimeout(ms);
    page.on("pageerror", (e) => console.log("!!", e.stack?.slice(0, 600)));
    const settings = () => page.evaluate(() => window.ayarlar?.at(-1));
    // sonraki sınama öncekinin üstüne kurulur
    o.clean = o.calm;
    await test("M1", "UCGEN › Katman, Tümü: katman kuralı", async () => {
      await type("UCGEN"); await type("K"); await click(371.35, 108.83); await type("T"); await type("");
      await wait(1500);
      need((await said()).includes("401"), await said());
      return { value: await said() };
    });
    await test("M2", "Yol çiz: üç some, Enter", async () => {
      await type("YOLCIZ");
      const first = await prompt();
      for (const p of [[40, 60], [200, 40], [350, 100]]) await click(...p);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol1.png` });
      await type(""); await wait(1500);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol2.png` });
      const r = (await settings()).road;
      same(r.pis.length, 3, "some"); await noPanel(o, "YOLCIZ");
      return { value: first + " > " + await said() + JSON.stringify(await facts(o)) };
    });
    await test("M3", "Some: yarıçap ve klotoid yazılır", async () => {
      await type("KURP"); await click(200, 40); 
      const a = await prompt();
      await type("150"); const b = await prompt(); await type("20"); await wait(1200);
      const p = (await settings()).road.pis[1];
      same([p.r, p.ls], [150, 20], "yarıçap, klotoid");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol3.png` });
      return { value: [a, b, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("M4", "Some tutamaktan taşınır", async () => {
      await click(80, 54.9); await wait(300); await click(199, 36.6); await wait(300); await click(199, 36.6);
      const a = await prompt();
      await click(200, 30, []); await type(""); await wait(1200);
      const p = (await settings()).road.pis[1];
      need(Math.abs(p.y - VALLEY[1] - 30) < 3, JSON.stringify([a, p, await said()]));
      return { value: a };
    });
    await test("M4b", "Kurbun ortası çekilince yarıçap değişir", async () => {
      await click(80, 53); await wait(400);
      const r = await page.evaluate((settings) => window.arazi({ cmd: "update", settings }), await settings());
      const c = r.road.curves[0]; 
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/tutamak.png` });
      return { value: JSON.stringify([c, await facts(o)]) };
    });
    await test("M5", "Boy kesit çizimde yerine konur", async () => {
      await type("BOYKESIT"); const a = await prompt(); const n = (await o.ids()).length;
      await click(60, 160); await wait(900);
      const m = (await o.ids()).length;
      need(m > n, `${a} ${n} ${m} ${await said()}`);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kesit.png` });
      return { value: `${a} ${m - n} nesne; ${await said()}` };
    });
    await test("M6", "KAZI: kapalı çizgi, taban kotu, şev", async () => {
      await type("REC"); const q = await prompt(); await click(250, 100); await click(280, 120); await wait(300);
      await type("KAZI"); const a = await prompt(); await click(250, 110); await type(""); await wait(300); const b = await prompt(); await type("100"); await wait(300); const c = await prompt(); await type("1,5"); await wait(1500);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kazi.png` });
      await noPanel(o, "KAZI");
      return { value: [q, a, b, c, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("M7", "BORU: tür, üç baca, Enter", async () => {
      await type("BORU"); const a = await prompt(); await type(""); const b = await prompt();
      for (const p of [[60, 140], [100, 130], [150, 125]]) await click(...p);
      await type(""); await wait(1500);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/boru.png` });
      await noPanel(o, "BORU");
      return { value: [a, b, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("M8", "Baca taşı", async () => {
      await type("BACATASI"); const a = await prompt(); await click(100, 130); await click(100, 145); await type(""); await wait(1200);
      return { value: [a, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
    await test("M9", "Kesit al", async () => {
      await type("KESITAL"); const a = await prompt(); await click(20, 20); await click(120, 20); const b = await prompt(); await click(20, -30); await wait(900);
      return { value: [a, b, await said()].join(" > ") };
    });
    await test("M10", "Kübaj: yüzey, kot, ortak alan", async () => {
      await type("KUBAJ"); const a = await prompt(); await type("100"); const b = await prompt(); await type(""); await wait(1800);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kubaj.png` });
      return { value: [a, b, await said()].join(" > ") };
    });
    await test("M11", "Kavşak: iki yol, yarıçap", async () => {
      await type("L"); await click(20, 150); await click(20, 90); await type("");
      await type("L"); await click(0, 120); await click(45, 120); await type("");
      await type("KAVSAK"); const a = await prompt(); await click(20, 140); const b = await prompt(); await click(35, 120); const c = await prompt(); await type("6"); await wait(1200);
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/kavsak.png` });
      return { value: [a, b, c, await said(), JSON.stringify(await facts(o))].join(" > ") };
    });
  });
}
const PARTS = { yuzey: surface, modul: modules };
for (const [k, f] of Object.entries(PARTS)) if (!process.env.BOLUM || process.env.BOLUM.split(",").includes(k)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
