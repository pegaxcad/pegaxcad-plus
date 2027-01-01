/** Adım 1 testlerinin ortak araçları: sonuç tablosu, sentetik DXF, ekrandan piksel okuma. */
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** Testlerin sonucu. `value`: rapora giden ölçü; `known`: fiziksel olarak karşılanamayan, kalmış yazılan ama koşuyu bozmayan ölçüt. */
export const table = (after = async () => {}, before = async () => {}) => {
  const rows = [];
  return {
    rows,
    async test(id, title, f) {
      await before();
      try {
        const { ok = true, value, note = "", known = false } = await f();
        rows.push({ id, title, ok, value, note, known });
      } catch (e) {
        rows.push({ id, title, ok: false, value: String(e.message ?? e).split("\n").slice(0, 4).join(" "), note: "", threw: true });
      }
      if (!rows.at(-1).ok) await after(id).catch(() => {});
      const r = rows.at(-1);
      console.log(`${r.ok ? "✓" : "✗"} ${id} ${title}: ${r.value}${r.note ? ` (${r.note})` : ""}`);
    },
  };
};
export const need = (ok, what) => {
  if (!ok) throw new Error(what);
};
export const median = (v) => [...v].sort((a, b) => a - b)[v.length >> 1];
export const high = (v, p = 0.95) => [...v].sort((a, b) => a - b)[Math.min(v.length - 1, Math.floor(v.length * p))];

/** En küçük DXF: katmanlar `[ad, renk no, kilitli]`, nesneler çift dizileri, bloklar `[ad, nesneler]`. */
export function dxf(name, layers, entities, blocks = []) {
  const pair = ([c, v]) => `${c}\n${v}\n`;
  const head = [[0, "SECTION"], [2, "HEADER"], [9, "$ACADVER"], [1, "AC1015"], [0, "ENDSEC"], [0, "SECTION"], [2, "TABLES"], [0, "TABLE"], [2, "LAYER"], [70, layers.length]];
  for (const [n, color, locked] of layers) head.push([0, "LAYER"], [2, n], [70, locked ? 4 : 0], [62, color], [6, "CONTINUOUS"]);
  head.push([0, "ENDTAB"], [0, "ENDSEC"]);
  if (blocks.length) head.push([0, "SECTION"], [2, "BLOCKS"], ...blocks.flatMap(([n, l]) => [[0, "BLOCK"], [8, "0"], [2, n], [70, 2], [10, 0], [20, 0], [3, n], ...l.flat(), [0, "ENDBLK"], [8, "0"]]), [0, "ENDSEC"]);
  head.push([0, "SECTION"], [2, "ENTITIES"]);
  const path = join(mkdtempSync(join(tmpdir(), "adim1-")), name);
  const parts = [head.map(pair).join("")];
  let part = "";
  for (const e of entities) {
    for (const p of e) part += pair(p);
    if (part.length > 1e6) parts.push(part), (part = "");
  }
  parts.push(part, [[0, "ENDSEC"], [0, "EOF"]].map(pair).join(""));
  writeFileSync(path, parts.join(""));
  return path;
}
/** Basılı tutulan sağ tık: menüyü açar (kısası Enter'dır). */
export const held = async (page, x, y) => {
  await page.mouse.move(x, y);
  await page.mouse.down({ button: "right" });
  await page.waitForTimeout(260);
  await page.mouse.up({ button: "right" });
};
export const line = (layer, x0, y0, x1, y1) => [[0, "LINE"], [8, layer], [10, x0], [20, y0], [11, x1], [21, y1]];
export const circle = (layer, x, y, r) => [[0, "CIRCLE"], [8, layer], [10, x], [20, y], [40, r]];
export const text = (layer, x, y, h, s) => [[0, "TEXT"], [8, layer], [10, x], [20, y], [40, h], [1, s]];
export const poly = (layer, points, closed) => [[0, "LWPOLYLINE"], [8, layer], [90, points.length], [70, closed ? 1 : 0], ...points.flatMap(([x, y]) => [[10, x], [20, y]])];
export const point = (layer, x, y) => [[0, "POINT"], [8, layer], [10, x], [20, y], [30, 0]];
/** Dolu tarama, dikdörtgen. */
export const solid = (layer, x0, y0, x1, y1) => [
  [0, "HATCH"], [100, "AcDbEntity"], [8, layer], [100, "AcDbHatch"], [10, 0], [20, 0], [30, 0], [210, 0], [220, 0], [230, 1], [2, "SOLID"], [70, 1], [71, 0], [91, 1], [92, 3], [72, 0], [73, 1], [93, 4],
  ...[[x0, y0], [x1, y0], [x1, y1], [x0, y1]].flatMap(([x, y]) => [[10, x], [20, y]]), [97, 0], [75, 0], [76, 1], [98, 0],
];

export const frames = (page, n = 2) => page.evaluate((n) => new Promise((done) => {
  const step = () => (n-- ? requestAnimationFrame(step) : done());
  step();
}), n);

/** Ekranın bir parçası: `at(x, y)` CSS pikselindeki renk. Parça büyükse hesap sayfada yapılmalıdır. */
export async function pixels(page, clip, style = "") {
  await frames(page);
  const png = (await page.screenshot({ clip, style })).toString("base64");
  const { w, h, data } = await page.evaluate(async (b64) => {
    const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
    const c = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
    c.drawImage(bmp, 0, 0);
    const p = c.getImageData(0, 0, bmp.width, bmp.height).data;
    let s = "";
    for (let i = 0; i < p.length; i += 32768) s += String.fromCharCode(...p.subarray(i, i + 32768));
    return { w: bmp.width, h: bmp.height, data: btoa(s) };
  }, png);
  const p = Buffer.from(data, "base64");
  const k = w / clip.width;
  return { w, h, k, raw: p, get: (i, j) => [p[4 * (j * w + i)], p[4 * (j * w + i) + 1], p[4 * (j * w + i) + 2]], at: (x, y) => { const i = Math.floor((x - clip.x) * k), j = Math.floor((y - clip.y) * k); return [p[4 * (j * w + i)], p[4 * (j * w + i) + 1], p[4 * (j * w + i) + 2]]; } };
}
export const hex = (c) => `#${c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
export const far = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])));
export const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));

/** Ekranla uğraşan ortak işler. */
export function tools(page) {
  const num = (s) => Number(s.replace(/\s/g, "").replace("−", "-"));
  const read = async (x, y) => {
    await page.mouse.move(x, y);
    await frames(page, 1);
    const o = page.locator("footer .coord output");
    return [num(await o.nth(0).innerText()), num(await o.nth(1).innerText())];
  };
  const stage = async () => (await page.locator(".stage .canvas").boundingBox()) ?? page.locator(".canvas").boundingBox();
  /** Ekran–dünya bağı, çizilen görünümden; `pane`: pencere. İmleç oynamaz. */
  const glance = async (pane = 0) => {
    // büyük çizim açılırken görünüm henüz yoktur
    await page.waitForFunction((i) => JSON.parse(document.querySelector(".decor")?.dataset.marks ?? "null")?.[i], pane, { timeout: 60000 });
    const b = await stage();
    const [x, y, scale, turn, left, top, w, h] = JSON.parse(await page.locator(".decor").getAttribute("data-marks"))[pane].view;
    const [c, s] = [Math.cos(turn), Math.sin(turn)];
    const [cx, cy] = [b.x + left + w / 2, b.y + top + h / 2];
    return {
      scale, turn, box: { x: b.x + left, y: b.y + top, width: w, height: h },
      world: (px, py) => { const [u, v] = [(px - cx) / scale, (cy - py) / scale]; return [x + u * c - v * s, y + u * s + v * c]; },
      screen: (e, n) => [cx + ((e - x) * c + (n - y) * s) * scale, cy + ((e - x) * s - (n - y) * c) * scale],
    };
  };
  /** [`glance`]; okunan koordinatla uyuştuğu da denetlenir. */
  const link = async (pane = 0) => {
    const l = await glance(pane);
    const at = [Math.round(l.box.x + l.box.width / 2), Math.round(l.box.y + l.box.height / 2)];
    const [seen, want] = [await read(...at), l.world(...at)];
    if (!(Math.hypot(seen[0] - want[0], seen[1] - want[1]) < 1e-3)) throw new Error(`okunan ${seen}, görünüm ${want}`);
    return l;
  };
  /** Ctrl+K'dan bir iş. */
  const run = async (name) => {
    await page.keyboard.press("Control+k");
    await page.locator(".palette input").fill(name);
    // liste süzülürken satırlar kayar: iş başa gelince seçilir
    await page.waitForFunction((name) => document.querySelector('.palette [role="option"]')?.textContent.includes(name), name, { timeout: 8000 });
    await page.keyboard.press("Enter");
    await frames(page);
  };
  const scale = async (n) => {
    const box = page.locator('footer input[name="scale"]');
    await box.fill(String(n));
    await box.press("Enter");
    await frames(page);
  };
  /** Nokta ekranın ortasına, 1/n ölçeğinde: önce uzaktan, sonra yaklaşarak kaydırılır. */
  const center = async (x, y, n) => {
    const drag = async () => {
      for (let k = 0; k < 12; k++) {
        const l = await link();
        const [cx, cy] = [Math.round(l.box.x + l.box.width / 2), Math.round(l.box.y + l.box.height / 2)];
        const [sx, sy] = l.screen(x, y);
        const d = Math.hypot(sx - cx, sy - cy);
        if (d < 1) return true;
        if (d > 2500) return false;
        const f = Math.min(1, 200 / d);
        await page.mouse.move(cx, cy);
        await page.mouse.down({ button: "middle" });
        await page.mouse.move(Math.round(cx - (sx - cx) * f / 2), Math.round(cy - (sy - cy) * f / 2));
        await page.mouse.move(Math.round(cx - (sx - cx) * f), Math.round(cy - (sy - cy) * f));
        await page.mouse.up({ button: "middle" });
        await frames(page);
      }
      return true;
    };
    for (let m = Math.max(n, 20000); m > n; m = Math.max(n, m / 100)) {
      await scale(m);
      if (!(await drag())) { await run("Tümünü göster"); await scale(m); await drag(); }
    }
    await scale(n);
    await drag();
  };
  const open = async () => {
    await page.locator(".empty").waitFor();
    await page.keyboard.press("Control+o");
    await page.locator(".files .file .name").waitFor();
    await page.locator("footer[data-renderer^=Web]").waitFor();
    await frames(page, 3);
  };
  return { num, read, stage, glance, link, run, scale, center, open };
}
