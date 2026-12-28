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
/** Modül komutlarının kaydı: kaynaktan, Vite ile yüklenir. */
async function registry() {
  const { createServer } = await import("vite");
  const any = new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => "" : any), apply: () => any, construct: () => any, set: () => true });
  Object.assign(globalThis, { document: any, window: globalThis, localStorage: { getItem: () => null, setItem() {} }, addEventListener() {}, matchMedia: () => any });
  const s = await createServer({ root: new URL("..", import.meta.url).pathname, server: { middlewareMode: true, hmr: false }, logLevel: "silent", appType: "custom", optimizeDeps: { noDiscovery: true } });
  try {
    const load = (p) => s.ssrLoadModule(`/src/${p}`);
    const [{ FLOWS }, { TABS, MODULE_TABS, tabCommands }, { bindings }, i18n] = await Promise.all([load("ui/flows/index.ts"), load("ui/ribbonTabs.ts"), load("ui/keymap.ts"), load("i18n.ts")]);
    const flows = Object.keys(FLOWS);
    const tab = Object.fromEntries(TABS.flatMap((k) => tabCommands(k).map((id) => [id, k.id])).reverse());
    const module = Object.fromEntries(TABS.filter((k) => MODULE_TABS.has(k.id)).flatMap((k) => tabCommands(k).map((id) => [id, k.id])));
    return { flows, tab, module, title: Object.fromEntries(TABS.map((k) => [k.id, i18n.t(k.title)])), short: Object.fromEntries(Object.keys(tab).map((id) => [id, bindings(id).short])) };
  } finally {
    await s.close();
  }
}
/** Yazılınca çakışma: aynı kısa ad iki komutta olamaz; her modül komutunun kısa adı ve şeritte yeri vardır. */
async function names() {
  const r = await registry();
  const seen = new Map();
  const twice = Object.entries(r.short).flatMap(([id, s]) => (s && seen.has(s) ? [`${s}: ${seen.get(s)}, ${id}`] : (seen.set(s, id), [])));
  const bad = [...twice, ...r.flows.filter((id) => !r.short[id]).map((id) => `kısa adı yok: ${id}`), ...r.flows.filter((id) => !r.tab[id]).map((id) => `şeritte yeri yok: ${id}`)];
  console.log(bad.length ? `✗ T3.20 kısa adlar\n${bad.join("\n")}` : `✓ T3.20 kısa adlar: ${r.flows.length} modül komutu, ${seen.size} ad`);
  all.push({ id: "T3.20", title: "Kısa adlar çakışmaz, her komutun yeri var", ok: !bad.length, value: `${r.flows.length} komut`, note: "" });
}

/** Her modül komutu `way` yolundan başlar; sağda panel açılmaz; Esc çizimi ve projeyi eski haline döndürür. */
const everyCommand = (way) => async () => {
  const r = await registry();
  const [part, of] = (process.env.PARCA ?? "0/1").split("/").map(Number);
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, type, prompt, log, click, edit, right } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    page.on("pageerror", (e) => console.log("!!", e.stack?.slice(0, 400)));
    await built(o);
    const save = async () => {
      const path = "C:\\x\\komut.pegax";
      await page.evaluate((p) => (window.kayitYolu = p), path);
      await page.keyboard.press("Control+s");
      await page.waitForTimeout(900);
      const p = await o.env.readProject(path);
      return { terrain: p.terrain, dig: p.modules.dig, utility: p.modules.utility, junction: p.modules.junction };
    };
    const before = await save();
    const start = (await edit({ cmd: "state" })).revision;
    const steps = () => page.locator("[data-steps]").getAttribute("data-steps");
    const at = await steps();
    const drops = {};
    const list = (process.env.KOMUT?.split(",") ?? r.flows).filter((id) => way !== "sag" || r.module[id]).filter((_, i) => i % of === part);
    const wrong = [];
    const seen = [];
    for (const id of list) {
      await o.calm();
      const lines = (await log()).length;
      if (way === "yazi") await type(r.short[id]);
      else if (way === "serit") {
        await page.locator(`.ribbon [data-tab="${r.tab[id]}"]`).click();
        const own = page.locator(`.ribbon .items [data-command="${id}"], .ribbon button.rest[data-command="${id}"]`).first();
        if (await own.count()) await own.click();
        else {
          const doors = page.locator(".ribbon .groups [aria-haspopup=menu]");
          if (!drops[r.tab[id]]) {
            drops[r.tab[id]] = {};
            for (let k = 0; k < (await doors.count()); k++) {
              await doors.nth(k).click();
              for (const x of await page.locator(".menu [data-command]").evaluateAll((l) => l.map((e) => e.dataset.command))) drops[r.tab[id]][x] ??= k;
              await page.keyboard.press("Escape");
            }
          }
          const k = drops[r.tab[id]][id];
          if (k === undefined) { wrong.push(`${id}: şeritte yok`); continue; }
          await doors.nth(k).click();
          await page.locator(`.menu [data-command="${id}"]`).first().click();
        }
      } else {
        const m = await right(200, -48);
        await m.getByRole("menuitem", { name: r.title[r.module[id]], exact: true }).click();
        await m.locator(`[data-command="${id}"]`).first().click();
      }
      await page.waitForTimeout(120);
      for (let k = 0; k < 20 && !(await prompt()) && (await log()).length === lines; k++) await page.waitForTimeout(50);
      const asked = await prompt();
      const tail = (await log()).slice(-2).join(" | ");
      if (await page.locator("aside.terrain:visible, .floatwin:visible").count()) wrong.push(`${id}: pencere açıldı (${tail})`);
      if (!asked && tail.includes("Anlaşılmadı")) wrong.push(`${id}: tanınmadı`);
      if (!asked && tail.includes("Beklenmeyen")) wrong.push(`${id}: ${tail}`);
      seen.push([id, asked || tail]);
      // ilk tıklamadan sonra da bırakılabilir
      if (asked) await click(265, 100);
      const still = await prompt();
      await o.calm();
      await page.waitForTimeout(80);
      const now = (await edit({ cmd: "state" })).revision;
      const mark = await steps();
      // bir değer ya da bir tıkla biten komut (`asked` kalmadı) ve hemen biten komut tek adımdır: Ctrl+Z geri alır
      if (still && (now !== start || mark !== at)) wrong.push(`${id}: Esc çizimi döndürmedi`);
      if (mark !== at || now !== start) { await page.keyboard.press("Control+z"); await page.waitForTimeout(400); }
      if ((await steps()) !== at || (await edit({ cmd: "state" })).revision !== start) { wrong.push(`${id}: Ctrl+Z eski haline döndürmedi`); break; }
    }
    await o.calm();
    const after = await save();
    for (const k of Object.keys(before)) if (JSON.stringify(before[k]) !== JSON.stringify(after[k])) wrong.push(`${k} değişti: ${difference(before[k], after[k])}`);
    if (process.env.DOKUM) for (const [id, s] of seen) console.log("  ", id, "›", s);
    console.log(wrong.length ? `✗ ${way}: ${list.length} komut\n   ${wrong.join("\n   ")}` : `✓ ${way}: ${list.length} komut başladı, Esc eski hale döndürdü`);
    all.push({ id: `T3.2 ${way}`, title: `Modül komutları: ${way}`, ok: !wrong.length, value: `${list.length} komut`, note: wrong.join("; ") });
  });
};
const difference = (a, b, at = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return "";
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return `${at}: ${JSON.stringify(a)?.slice(0, 80)} → ${JSON.stringify(b)?.slice(0, 80)}`;
  return [...new Set([...Object.keys(a), ...Object.keys(b)])].map((k) => difference(a[k], b[k], `${at}.${k}`)).filter(Boolean).slice(0, 4).join(", ");
};
/** Üzerinde komutların deneneceği proje: yüzey, yol, kazı, şebeke, kavşak. */
async function built(o) {
  const { type, click, page } = o;
  const wait = (ms = 500) => page.waitForTimeout(ms);
  await type("UCGEN"); await type("K"); await click(371.35, 108.83); await type("T"); await type(""); await wait(1000);
  await type("YOLCIZ"); for (const p of [[40, 60], [200, 40], [350, 100]]) await click(...p); await type(""); await wait(900);
  await type("REC"); await click(250, 100); await click(280, 120); await wait(200);
  await type("KAZI"); await click(250, 110); await type(""); await type("100"); await type("1"); await wait(900);
  await type("BORU"); await type(""); for (const p of [[60, 140], [100, 130], [150, 125]]) await click(...p); await type(""); await wait(900);
  await o.calm();
}
const PARTS = { yuzey: surface, modul: modules, adlar: names, yazi: everyCommand("yazi"), serit: everyCommand("serit"), sag: everyCommand("sag") };
for (const [k, f] of Object.entries(PARTS)) if (!process.env.BOLUM || process.env.BOLUM.split(",").includes(k)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
