/** Ekranların küçük pencere denetimi ve tasarımla yan yana görüntüsü (`docs/v3`). */
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const DESIGN = join(import.meta.dirname, "../../tasarim/v3/ekranlar");
/** 1366 × 768 ekran: %100, %125 ve %150 ölçekte CSS pikseli. */
const SMALL = [[1366, 768], [1093, 614], [911, 512]];
const OUT = process.env.EKRANLAR;

/** Taşan, kesilen ve örtülen denetimler. */
const faults = () => {
  const out = [];
  const seen = (e) => e.checkVisibility({ checkVisibilityCSS: true }) && e.getBoundingClientRect().width > 0;
  const name = (e) => `${e.tagName.toLowerCase()} “${(e.getAttribute("aria-label") ?? e.innerText ?? "").trim().slice(0, 30)}”`;
  const root = document.scrollingElement;
  if (root.scrollWidth > innerWidth + 1 || root.scrollHeight > innerHeight + 1) out.push(`sayfa taşıyor: ${root.scrollWidth} × ${root.scrollHeight}`);
  const foot = document.querySelector("footer").getBoundingClientRect();
  if (foot.bottom > innerHeight + 1) out.push("durum çubuğu ekranın dışında");
  // sağdaki panel: denetimler yanlardan kesilmez, dikeyde kayar; Uygula hep görünür
  for (const panel of document.querySelectorAll("aside.properties, aside.dig, aside.points, aside.terrain")) {
    if (!seen(panel)) continue;
    const p = panel.getBoundingClientRect();
    if (p.right > innerWidth + 1 || p.bottom > foot.top + 1) out.push(`panel taşıyor: ${panel.className}`);
    for (const e of panel.querySelectorAll("button, input, select")) {
      if (!seen(e) || e.closest("table, svg")) continue;
      const r = e.getBoundingClientRect();
      if (r.right > p.right + 1 || r.left < p.left - 1) out.push(`${name(e)} yandan kesik`);
    }
    for (const row of panel.querySelectorAll(".applyrow")) {
      if (!seen(row)) continue;
      const b = row.querySelector("button").getBoundingClientRect();
      const at = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2);
      if (!at || !row.contains(at)) out.push(`${name(row.querySelector("button"))} görünmüyor (${Math.round(b.top)}–${Math.round(b.bottom)}, panel ${Math.round(p.bottom)})`);
    }
    // içerik uzunsa bir kaydırma kutusu vardır
    let box = panel;
    while (box && !(box.scrollHeight > box.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(box).overflowY))) box = box.parentElement;
    const last = [...panel.querySelectorAll("button, input, select")].filter(seen).at(-1)?.getBoundingClientRect();
    if (!box && last && last.bottom > p.bottom + 1 && ![...panel.querySelectorAll("*")].some((e) => /auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1)) out.push(`${panel.className} kaymıyor`);
  }
  const ribbon = [...document.querySelectorAll(".ribbon :is(.b1, .b2), .ribbon .boxes")].filter(seen).map((e) => [e, e.getBoundingClientRect()]);
  ribbon.forEach(([e, r], i) => {
    if (r.right > innerWidth + 1) out.push(`şerit: ${name(e)} ekranın dışında`);
    for (const [f, q] of ribbon.slice(i + 1)) if (Math.min(r.right, q.right) - Math.max(r.left, q.left) > 1 && Math.min(r.bottom, q.bottom) - Math.max(r.top, q.top) > 1) out.push(`şerit: ${name(e)} ile ${name(f)} üst üste`);
  });
  const bar = [...document.querySelectorAll("footer button, footer input, footer output")].filter(seen).map((e) => [e, e.getBoundingClientRect()]);
  bar.forEach(([e, r], i) => {
    if (r.right > innerWidth + 1) out.push(`durum çubuğu: ${name(e)} dışarıda`);
    for (const [f, q] of bar.slice(i + 1)) if (!e.contains(f) && !f.contains(e) && Math.min(r.right, q.right) - Math.max(r.left, q.left) > 1.5) out.push(`durum çubuğu: ${name(e)} ile ${name(f)} üst üste`);
  });
  return [...new Set(out)].slice(0, 12);
};

export async function screen(page, name, { menus = false } = {}) {
  const was = page.viewportSize();
  const size = async (w, h) => { await page.setViewportSize({ width: w, height: h }); await page.waitForTimeout(350); };
  const found = [];
  for (const [w, h] of SMALL) {
    await size(w, h);
    for (const f of await page.evaluate(faults)) found.push(`${w} × ${h}: ${f}`);
    if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/${name}-${w}.png`, timeout: 20000 });
  }
  if (OUT) {
    mkdirSync(OUT, { recursive: true });
    const shots = [];
    await size(1366, 768);
    if (!menus) await page.screenshot({ path: join(OUT, `${name}-1366.jpg`), type: "jpeg", quality: 82, timeout: 20000 });
    await size(1920, 1080);
    shots.push(await (menus ? page.locator(".ribbon").screenshot() : page.screenshot({ timeout: 20000 })));
    if (menus) for (const b of await page.locator(".ribbon .groups [aria-haspopup=menu]:enabled").all()) {
      await b.click();
      const m = page.locator(".menu.fixed");
      if (await m.count()) shots.push(await m.first().screenshot());
      await page.keyboard.press("Escape");
    }
    const other = await page.context().browser().newPage();
    const img = (d, w) => `<img src="data:image/png;base64,${d.toString("base64")}" style="${w}">`;
    await other.setViewportSize({ width: 1940, height: 100 });
    const design = readFileSync(join(DESIGN, `${name}.png`));
    const body = menus
      ? `<b>Tasarım</b><div>${img(design, "width:1920px")}</div><b>Program</b><div>${img(shots[0], "width:1920px")}</div><div style="display:flex;flex-wrap:wrap;gap:12px;align-items:start">${shots.slice(1).map((d) => img(d, "")).join("")}</div>`
      : `<div style="display:grid;grid-template-columns:960px 960px;gap:4px 12px"><b>Tasarım</b><b>Program, 1920 × 1080</b>${img(design, "width:960px")}${img(shots[0], "width:960px")}</div>`;
    await other.setContent(`<body style="margin:4px;background:#fff;font:600 16px sans-serif">${body}</body>`);
    await other.screenshot({ path: join(OUT, `${name}.jpg`), type: "jpeg", quality: 85, fullPage: true });
    await other.close();
    await page.bringToFront();
  }
  await size(was.width, was.height);
  if (found.length) throw new Error(`${name}: ${found.join("; ")}`);
}
