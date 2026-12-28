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
const PARTS = { yuzey: surface };
for (const [k, f] of Object.entries(PARTS)) if (!process.env.BOLUM || process.env.BOLUM.split(",").includes(k)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
