/**
 * 0.4.1: kayıttaki her komut başlatılır. Sağda ya da yüzen panel açılmaz, çizim alanının boyu değişmez; açılan tek şey ortadaki iletişim
 * kutusu ya da sonuç penceresidir ve Esc onu kapatır. `node tests/v41-komutlar.mjs yazi|serit|sag|duzen`; `PARCA=0/4`, `KOMUT=a,b`, `EKRAN=klasör`.
 */
import { mkdirSync } from "node:fs";
import { all, problems, session } from "./oturum.mjs";
import { built } from "./proje.mjs";

const way = process.argv[2] ?? "yazi";
const [part, of] = (process.env.PARCA ?? "0/1").split("/").map(Number);
const shots = process.env.EKRAN;
if (shots) mkdirSync(shots, { recursive: true });
const VALLEY = [421000, 4182000];
/** Düzeni değiştirmek bu komutların işidir; sağda panel yine açılmaz. */
/** Komut arama ekranın üstünde açılır. */
const TOP = "search";
const LAYOUT = /^(panel:|window:|spaceSite|spaceDraw|work|layoutReset|panes_|commandHistory)/;
const wrong = [];
const bad = (s) => (console.log(`   ✗ ${s}`), wrong.push(s));
let done = 0;

/** Ekranda duranlar: eski paneller, sağa yapışık her şey, pencereler. */
const look = (page) => page.evaluate(() => {
  const seen = (e) => e.checkVisibility?.({ visibilityProperty: true }) && e.getBoundingClientRect().width > 0;
  const box = (e) => e.getBoundingClientRect();
  const stage = document.querySelector(".canvas");
  const c = stage ? box(stage) : { x: 0, width: 0, right: innerWidth };
  const windows = [...document.querySelectorAll("[role=dialog]")].filter((e) => seen(e) && !e.closest(".menu") && !e.classList.contains("floatwin"));
  return {
    old: [...document.querySelectorAll('.floatwin:not(:has([data-panel="layers"], [data-panel="explorer"], [data-panel="side"], [data-panel="command"])), aside.terrain, [data-panel="terrain"], [data-panel="tool"]')].filter(seen).map((e) => e.className || e.dataset.panel),
    right: [...document.querySelectorAll(".dockgroup.right, .right.dockgroup")].filter(seen).length,
    width: Math.round(c.width),
    windows: windows.map((e) => { const b = box(e); return { name: e.getAttribute("aria-label") ?? "", job: e.dataset.job ?? "", result: e.classList.contains("resultwin"), dx: Math.round(b.x + b.width / 2 - innerWidth / 2), dy: Math.round(b.y + b.height / 2 - innerHeight / 2) }; }),
    screen: !!document.querySelector(".space:not(.framed)"), sheet: !!document.querySelector(".paperview"), solid: !!document.querySelector(".solid canvas"), menu: [...document.querySelectorAll(".menu")].some(seen),
  };
});

if (way === "duzen") {
  // 0.3.2 ve 0.4.0'ın saklanan düzenleri: eski panel hiçbir yerde çıkmaz
  const OLD = {
    "0.3.2 sağda": { left: [["explorer", "layers"]], right: [["terrain", "tool"], ["side"]], bottom: [["command"]], floats: [], spots: {}, front: ["terrain"], hidden: [], windows: [], rev: 2 },
    "0.4.0 yüzen": { left: [["side"]], right: [], bottom: [["command"]], floats: ["terrain", "tool"], spots: { terrain: { x: 900, y: 80, w: 320, h: 500 }, tool: { x: 800, y: 60, w: 320, h: 400 } }, front: [], hidden: [], windows: [], rev: 3 },
    "0.4.0 ayrı pencere": { left: [["side", "terrain"]], right: [["tool"]], bottom: [["command"]], floats: [], spots: {}, front: ["terrain"], hidden: [], windows: ["terrain"], rev: 3 },
  };
  for (const [name, layout] of Object.entries(OLD)) {
    await session({ file: "yuzey/vadi.dxf", base: VALLEY, settings: {} , plain: true }, async (o) => {
      const { page } = o;
      await page.addInitScript((l) => (localStorage.duzen = l), JSON.stringify(layout));
      await page.reload();
      await o.open();
      for (const id of ["", "Arazi", "Kazı kuralları", "Ekran etiketleri"]) {
        if (id) await o.type(id), await page.waitForTimeout(400);
        const s = await look(page);
        done++;
        if (s.old.length || s.right) bad(`${name} ${id}: ${JSON.stringify(s)}`);
        await o.calm();
      }
      const kept = await page.evaluate(() => localStorage.duzen);
      if (/terrain|"tool"/.test(kept)) bad(`${name}: düzende kaldı ${kept}`);
      if (await page.locator('[data-command="panel:terrain"], [data-command="panel:tool"]').count()) bad(`${name}: paneli açan komut duruyor`);
    });
  }
} else {
  await session({ file: "yuzey/vadi.dxf", base: VALLEY, plain: true }, async (o) => {
    const { page, type, prompt, log, click, edit, right } = o;
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    page.on("pageerror", (e) => console.log("!!", e.stack?.slice(0, 500)));
    await type("Kısayollar…");
    await page.locator(".keys tbody tr").first().waitFor();
    const rows = await page.locator(".keys tbody tr").evaluateAll((l) => l.map((r) => [r.dataset.command, r.cells[0].innerText]));
    await o.calm();
    // her komutun kendine özgü kısa adı olur: yazılan tam o komutu başlatır
    const code = new Map(rows.map(([id], i) => [id, `qx${i}z`]));
    await page.evaluate((short) => (localStorage.kisayollar = JSON.stringify({ active: 0, profiles: [{ name: "AutoCAD", short, keys: {} }] })), Object.fromEntries(code));
    await page.reload();
    await o.open();
    await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
    await built(o, (id) => code.get(id));
    const title = new Map(rows);
    // yeni sekme ve ayrı pencere açan komutlar kendi testlerindedir (sekmeler, adim1-arayuz)
    const skip = /^(window:|tabClose|tabNext|tabPrevious|new|open|drawingBlank|quit|commandRepeat|macroStop|recent:|option:|snap:|grip_|example|sample)/;
    let list = rows.map(([id]) => id).filter((id) => !skip.test(id));
    if (process.env.KOMUT) list = process.env.KOMUT.split(",");
    let start = (await edit({ cmd: "state" })).revision;
    const steps = () => page.locator("[data-steps]").getAttribute("data-steps");
    let at = await steps();
    const model = async () => {
      for (let k = 0; k < 4; k++) {
        const s = await look(page);
        if (s.windows.length || s.menu) await page.keyboard.press("Escape");
        else if (s.screen || s.sheet || s.solid) await page.getByRole("button", { name: s.screen ? "Çizime dön" : "Model", exact: true }).first().click({ timeout: 2000 }).catch(() => page.keyboard.press("Escape"));
        else break;
        await page.waitForTimeout(150);
      }
      await o.calm();
    };
    const doors = new Map();
    if (way === "serit") {
      for (const tab of await page.locator(".ribbontabs [data-tab]").evaluateAll((l) => l.map((e) => e.dataset.tab))) {
        await page.locator(`.ribbontabs [data-tab="${tab}"]`).click();
        for (const id of await page.locator(".ribbon .items button[data-command]:not([aria-haspopup]), .ribbon button.rest[data-command]").evaluateAll((l) => l.map((e) => e.dataset.command))) if (!doors.has(id)) doors.set(id, [tab, null]);
        const own = page.locator(".ribbon .groups [aria-haspopup=menu]:enabled");
        for (let k = 0; k < (await own.count()); k++) {
          await own.nth(k).click();
          for (const id of await page.locator(".menu [data-command]").evaluateAll((l) => l.map((e) => e.dataset.command))) if (!doors.has(id)) doors.set(id, [tab, k]);
          await page.keyboard.press("Escape");
        }
      }
      list = list.filter((id) => doors.has(id));
    }
    const menus = new Map();
    if (way === "sag") {
      const m = await right(200, -48);
      const names = await m.locator(".into").allInnerTexts();
      const note = async (name) => { for (const id of await m.locator("[data-command]").evaluateAll((l) => l.map((e) => e.dataset.command))) if (!menus.has(id)) menus.set(id, name); };
      await note("");
      for (let k = 0; k < names.length; k++) { await m.locator(".into").nth(k).click(); await note(k); }
      await o.calm();
      list = list.filter((id) => menus.has(id));
    }
    for (const id of list.filter((_, i) => i % of === part)) {
      try {
      await model();
      if (/^sheet(?!New|Tiles|Along|Contents)/.test(id)) { await type(code.get("sheetNew")); await page.waitForTimeout(500); }
      if (/^solid(?!$)/.test(id)) { await type(code.get("solid")); await page.waitForTimeout(700); }
      const before = await look(page);
      const lines = (await log()).length;
      if (way === "serit") {
        const [tab, k] = doors.get(id);
        await page.locator(`.ribbontabs [data-tab="${tab}"]`).click();
        if (k === null) await page.locator(`.ribbon .items button[data-command="${id}"]:not([aria-haspopup]), .ribbon button.rest[data-command="${id}"]`).first().click({ force: true });
        else {
          await page.locator(".ribbon .groups [aria-haspopup=menu]:enabled").nth(k).click();
          await page.locator(`.menu [data-command="${id}"]`).first().click({ force: true });
        }
      } else if (way === "sag") {
        const m = await right(200, -48);
        if (menus.get(id) !== "") await m.locator(".into").nth(menus.get(id)).click();
        await m.locator(`[data-command="${id}"]`).first().click({ force: true });
      } else await type(code.get(id));
      await page.waitForTimeout(160);
      for (let k = 0; k < 12 && !(await prompt()) && (await log()).length === lines; k++) await page.waitForTimeout(40);
      const s = await look(page);
      done++;
      if (shots) {
        await page.waitForTimeout(500);
        await page.screenshot({ path: `${shots}/${id.replace(/[^\w]+/g, "_")}.png` });
      }
      const say = (what) => bad(`${id} (${title.get(id)}): ${what}`);
      if (s.old.length) say(`eski panel: ${s.old}`);
      if (s.right) say("sağda panel");
      if (!LAYOUT.test(id) && s.width !== before.width) say(`çizim alanı ${before.width} → ${s.width}`);
      if (s.windows.length > 1) say(`${s.windows.length} pencere: ${s.windows.map((w) => w.name || w.job)}`);
      for (const w of s.windows) if (id !== TOP) if (Math.abs(w.dx) > 30 || Math.abs(w.dy) > 60) say(`ortada değil: ${JSON.stringify(w)}`);
      if (s.windows.length) {
        // alandaki yazı, açılan liste ilk Esc'yi alabilir
        for (let k = 0; k < 3 && (await look(page)).windows.length; k++) { await page.keyboard.press("Escape"); await page.waitForTimeout(150); }
        for (let k = 0; k < 20 && (await look(page)).windows.length; k++) await page.waitForTimeout(100);
        const left = (await look(page)).windows;
        if (left.length) console.log(await page.evaluate(() => document.activeElement.outerHTML.slice(0, 200))), say(`Esc kapatmadı: ${left.map((w) => w.name || w.job)}`);
      }
      const asked = await prompt();
      if (asked && way === "yazi") await click(265, 100);
      await o.calm();
      // kalan değişiklik geri alınır: sonraki komut aynı projede başlar
      const home = async () => (await steps()) === at && (await edit({ cmd: "state" })).revision === start;
      if (LAYOUT.test(id)) {
        // düzen baştaki haline
        await page.keyboard.press("Control+k");
        await page.locator(".palette input").fill(title.get("layoutReset"));
        await page.keyboard.press("Enter");
        await page.waitForTimeout(200);
      }
      for (let k = 0, calm = 0; k < 60 && calm < 2; k++) {
        if (await home()) calm++;
        else { calm = 0; if (k % 4 === 1) await page.keyboard.press(Number(await steps()) < Number(at) ? "Control+y" : "Control+z"); }
        await page.waitForTimeout(60);
        if (k === 59) throw new Error(`geri alınca başa dönmedi: ${await steps()} ← ${at}`);
      }
      } catch (e) {
        bad(`${id} (${title.get(id)}): ${String(e).split("\n")[0]}`);
        await page.reload().catch(() => {});
        await o.open();
        await o.see(VALLEY[0] + 200, VALLEY[1] + 66, 1500);
        await built(o, (id) => code.get(id));
        start = (await edit({ cmd: "state" })).revision;
        at = await steps();
      }
    }
  });
}
console.log(wrong.length ? `✗ ${way}: ${wrong.length} sorun\n   ${wrong.join("\n   ")}` : `✓ ${way}: ${done} durum`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || wrong.length || all.some((r) => !r.ok) ? 1 : 0;
