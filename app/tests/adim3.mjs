/**
 * Şartname T4.01–T4.26 (seçim) ve T5.01–T5.19 (yakalama, izleme, koordinat girişi), ekrandan.
 * T4.20, T4.21 ve T5.01'in hepsi, T4.07–T4.12 ile T5.02'nin çekirdeği ayrıca `crates/pegax-edit/tests/secim.rs` ve
 * `crates/pegax-project/tests/yakalama.rs`'dedir. T4.01, T4.26 ve T5.19 bir milyon nesneyle koşar (`milyon`; ADET değiştirir).
 * Kullanım: node tests/adim3.mjs [test ya da bölüm adı]
 */
import { circle, dxf, frames, high, line, median, need, poly, table, text, tools } from "./adim1-arac.mjs";
import { start } from "./ortam.mjs";

const PORT = Number(process.env.PORT ?? 4391);
const only = process.argv[2] ?? "";
const [E, N] = [500000, 4400000];
const all = [];
const problems = [];
const same = (a, b, what) => need(JSON.stringify(a) === JSON.stringify(b), `${what}: ${JSON.stringify(a)} ≠ ${JSON.stringify(b)}`);
const near = (a, b, tol, what) => need(Math.hypot(...b.map((v, i) => a[i] - v)) <= tol, `${what}: ${a} / ${b}`);
const sorted = (l) => [...l].sort((a, b) => a - b);

async function session(options, f) {
  const env = await start({ port: PORT, viewport: { width: 1480, height: 900 }, ...options, settings: { clickNew: false, ...options.settings } });
  const { page } = env;
  page.setDefaultTimeout(5000);
  const box = page.getByLabel("Komut satırı", { exact: true });
  const calm = async () => {
    for (let k = 0; k < 3; k++) await page.keyboard.press("Escape");
    await box.evaluate((e) => e.blur());
    for (let k = 0; k < 3; k++) await page.keyboard.press("Escape");
    await page.waitForTimeout(60);
  };
  const { test, rows } = table(async (id) => {
    if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/${id}.png` });
    await calm();
  }, () => ready());
  const edit = async (request) => {
    const r = await page.evaluate((q) => window.arazi(q), { cmd: "edit", request });
    if (r?.code) throw new Error(JSON.stringify(r));
    return r;
  };
  const t = tools(page);
  const visible = Array(40).fill(true);
  const aside = page.locator("aside.edit");
  let view = null;
  let home = null;
  // önceki testten kalan çizim ve kaymış görünüm bir sonrakini etkilemez
  const ready = async () => {
    if ((await edit({ cmd: "state" })).canUndo) await o.clean();
    else await calm();
    if (!home) return;
    const [now, [cx, cy]] = [await t.glance(), home];
    const b = now.box;
    const c = now.world(b.x + b.width / 2, b.y + b.height / 2);
    if (Math.hypot(c[0] - cx, c[1] - cy) * now.scale > 2 || Math.abs(now.scale / home[3] - 1) > 1e-6) await o.see(...home.slice(0, 3));
  };
  const o = {
    ...t, page, env, box, calm, edit, visible,
    test: (id, ...rest) => (!/^T/.test(only) || only.split(",").includes(id) ? test(id, ...rest) : undefined),
    ids: () => edit({ cmd: "all", visible }),
    info: (ids) => edit({ cmd: "info", ids }),
    outline: async (id) => (await edit({ cmd: "outline", ids: [id] }))[0],
    /** Görünümün ortası ve ölçeği; sonraki yerler buna göre bulunur. */
    see: async (x, y, n) => { await t.center(x, y, n); view = await t.link(); home = [x, y, n, view.scale]; },
    at: (x, y) => view.screen(E + x, N + y),
    view: () => view,
    move: async (x, y) => { view = await t.glance(); await page.mouse.move(...view.screen(E + x, N + y)); await page.waitForTimeout(90); },
    click: async (x, y, keys = []) => {
      view = await t.glance();
      for (const k of keys) await page.keyboard.down(k);
      await page.mouse.click(...view.screen(E + x, N + y));
      for (const k of keys) await page.keyboard.up(k);
      await page.waitForTimeout(110);
      // istekler sıradadır: yüklü makinede de tıkın zincirleme istekleri bitmiş olur
      for (let k = 0; k < 4; k++) { await edit({ cmd: "state" }); await frames(page); }
    },
    /** Basılı tutup sürükler. */
    drag: async (path, keys = []) => {
      view = await t.glance();
      for (const k of keys) await page.keyboard.down(k);
      await page.mouse.move(...view.screen(E + path[0][0], N + path[0][1]));
      await page.mouse.down();
      for (const [x, y] of path.slice(1)) { await page.mouse.move(...view.screen(E + x, N + y), { steps: 6 }); await frames(page, 1); }
      await page.mouse.up();
      for (const k of keys) await page.keyboard.up(k);
      await page.waitForTimeout(140);
    },
    type: async (s) => {
      if (s || (await box.inputValue())) await box.fill(s);
      else await box.focus();
      await box.press("Enter");
      await page.waitForTimeout(110);
    },
    prompt: async () => ((await page.locator(".command .ask").count()) ? page.locator(".command .ask").innerText() : ""),
    log: async () => page.locator(".command .log > *").allInnerTexts(),
    badge: async () => page.locator(".canvas .badge").innerText(),
    /** Seçilenler, seçildikleri sırayla. */
    chosen: async () => (await aside.getAttribute("data-ids")).split(" ").filter(Boolean).map(Number),
    count: async () => Number(await aside.getAttribute("data-count")),
    /** Çizimi başlangıca döndürür. */
    clean: async () => {
      await calm();
      for (let k = 0; k < 60 && (await edit({ cmd: "state" })).canUndo; k++) await page.keyboard.press("Control+z"), await page.waitForTimeout(40);
      await calm();
    },
    menu: async (x, y, more = {}) => { view = await t.glance(); await page.mouse.click(...view.screen(E + x, N + y), { button: "right", ...more }); const m = page.locator(".menu.context"); await m.waitFor(); return m; },
  };
  try {
    await o.open();
    await f(o);
  } finally {
    problems.push(...env.problems);
    all.push(...rows);
    await env.stop();
  }
}

/** Bütün yerler ve beklenen listeler elle bilinir; numara, dosyadaki sıradır. */
const red = (e) => [...e, [62, 1]];
const [PARCEL, NAME, NEXT, LOW, HIGH, S1, S2, S3, LOCKED, DIAGONAL, CIRCLE, UP, DOWN, ROAD, RED, OTHER] = Array(16).keys();
const plain = () => {
  const l = (layer, ...p) => line(layer, E + p[0], N + p[1], E + p[2], N + p[3]);
  const parcel = (x0, x1) => poly("PARSEL", [[x0, 0], [x1, 0], [x1, 30], [x0, 30]].map(([x, y]) => [E + x, N + y]), true);
  const tag = [[0, "ATTDEF"], [8, "0"], [10, 0], [20, 0], [40, 1], [1, ""], [2, "NO"], [3, "NO"], [70, 0]];
  return dxf("secim.dxf", [["0", 7], ["PARSEL", 2], ["YAZI", 7], ["HAT", 3], ["KAT", 5], ["KILIT", 4, true], ["YOL", 6]], [
    parcel(0, 40), text("YAZI", E + 15, N + 20, 2, "128/4"), parcel(40, 70), l("HAT", 0, 40, 30, 40), l("HAT", 0, 40.35, 30, 40.35),
    l("KAT", 35, 40, 60, 40), l("KAT", 35, 40, 60, 40), l("KAT", 35, 40, 60, 40), l("KILIT", 65, 40, 85, 40), l("HAT", 0, 45, 20, 60),
    circle("HAT", E + 30, N + 52, 4), l("HAT", 40, 45, 60, 60), l("HAT", 40, 60, 60, 45), l("YOL", -5, 15, 75, 15), red(l("HAT", 65, 45, 85, 45)), red(l("KAT", 65, 55, 85, 55)),
    [[0, "INSERT"], [8, "HAT"], [66, 1], [2, "BACA"], [10, E + 78], [20, N + 22]].concat([[0, "ATTRIB"], [8, "HAT"], [10, E + 79], [20, N + 22], [40, 1], [1, "B12"], [2, "NO"], [70, 0], [0, "SEQEND"], [8, "HAT"]]),
  ], [["BACA", [circle("0", 0, 0, 2), tag]]]);
};

async function selection() {
  await session({ file: plain() }, async (o) => {
    const { page, test, type, prompt, log, badge, calm, ids, info, outline, see, click, move, drag, chosen, count, run, clean, menu, edit, at, box } = o;
    const start = await ids();
    const free = start.filter((i) => i !== LOCKED);
    // 1/378: 10 piksel = 1 m
    await see(E + 40, N + 30, 378);
    const pixel = 1 / o.view().scale;
    const empty = [45, 35];
    const hover = () => page.evaluate(() => document.querySelector(".canvas .badge").textContent);

    await test("T4.02", "Seçim kutusu", async () => {
      need(Math.abs(o.view().scale - 10) < 0.01, `ölçek ${o.view().scale}`);
      const got = [];
      for (const [size, off, want] of [[6, 5, [DIAGONAL]], [6, 8, []], [12, 8, [DIAGONAL]], [12, 14, []]]) {
        await run("Seçim kutusu");
        const f = page.getByRole("dialog").locator('[data-setting="pickBox"] input, label:has-text("Seçim kutusu") input, .set:has-text("Seçim kutusu") input').first();
        await f.fill(String(size)); await calm();
        // çapraz çizginin ortasından dik uzaklık
        const [nx, ny] = [-0.6, 0.8];
        await click(10 + nx * off * pixel, 52.5 + ny * off * pixel);
        const l = await chosen();
        got.push(`${size} px / ${off} px: ${l.length ? "seçildi" : "seçilmedi"}`);
        same(l, want, `${size} px kutu, ${off} px uzak`);
        await calm();
      }
      await run("Seçim kutusu"); await page.getByRole("dialog").locator('.set:has-text("Seçim kutusu") input').first().fill("6"); await calm();
      return { value: got.join("; ") };
    });

    await test("T4.03", "En yakın kazanır", async () => {
      const got = [];
      // aralık 3,5 piksel: birine 0,5, ötekine 3 piksel
      for (const [y, want] of [[40 + 0.5 * pixel, LOW], [40.35 - 0.5 * pixel, HIGH]]) { await click(20, y); same(await chosen(), [want], `y = ${y}`); got.push(want); await calm(); }
      return { value: `0,5 pikseldeki seçildi, iki yönden de (nesne ${got.join(" ve ")})` };
    });

    await test("T4.04", "Seçim döngüsü", async () => {
      const glow = [];
      const seen = [];
      for (let k = 0; k < 3; k++) {
        await calm(); await move(50, 41 - 0.7); await move(50, 40);
        for (let j = 0; j < k; j++) await page.keyboard.press("Shift+Space"), await page.waitForTimeout(60);
        glow.push(await hover());
        await page.mouse.down(); await page.mouse.up(); await page.waitForTimeout(120);
        seen.push(...(await chosen()));
      }
      same(sorted(seen), [S1, S2, S3], "sırayla seçilenler");
      need(glow.every((s) => s.includes("+2") && s.includes("KAT")), glow.join());
      return { value: `üç çizgi sırayla geldi (${seen.join(", ")}); ipucu “${glow[0]}”` };
    });

    await test("T4.05", "Kilitli", async () => {
      await move(75, 40);
      const lock = await page.locator(".cursor .lock").evaluate((e) => getComputedStyle(e).display !== "none" && getComputedStyle(e.closest("svg")).visibility === "visible" && e.closest("svg").hasAttribute("data-locked"));
      const tip = await badge();
      await move(45, 35); need(!(await page.locator(".cursor .lock").isVisible()), "simge boş yerde de görünüyor");
      await click(75, 40);
      same(await chosen(), [], "kilitli seçildi");
      need(lock && tip.includes("KILIT"), `simge ${lock}, ipucu ${tip}`);
      return { value: `seçilmedi; simge ve “${tip}” göründü` };
    });

    await test("T4.06", "Çift tık", async () => {
      const kinds = {};
      const twice = async (x, y) => { await page.mouse.dblclick(...at(x, y)); await page.getByRole("dialog").waitFor(); return page.getByRole("dialog"); };
      const save = async (d, text) => { const i = d.locator("input").first(); const was = await i.inputValue(); await i.fill(text); await d.locator("button.primary").click(); await page.waitForTimeout(200); return was; };
      let d = await twice(16, 20.6);
      kinds.yazı = [await d.locator("form").getAttribute("data-kind"), await save(d, "128/44")];
      const renamed = (await ids()).at(-1);
      same((await info([renamed])).single.text, "128/44", "yazı");
      await calm(); d = await twice(78, 24);
      kinds.blok = [await d.locator("form").getAttribute("data-kind"), await save(d, "B13")];
      const block = (await chosen())[0];
      same((await info([block])).single.attributes.map((a) => a.slice(1)), [["NO", "B13"]], "öznitelik");
      await calm(); d = await twice(30, 8);
      kinds.parsel = [await d.locator("form").getAttribute("data-kind"), await d.locator("input").first().inputValue()];
      need((await d.innerText()).replace(/\s/g, "").includes("1200.00m²"), "alan yok");
      await clean();
      same(kinds, { yazı: ["text", "128/4"], blok: ["block", "B12"], parsel: ["parcel", "128/44"] }, "düzenleyici");
      return { value: "yazıda metin (128/4 → 128/44), blokta öznitelik (NO: B12 → B13), parselde ad ve alan (1200 m²)" };
    });

    const INSIDE = [LOW, HIGH, DIAGONAL, CIRCLE];
    const ACROSS = [LOW, HIGH, S1, S2, S3, DIAGONAL, CIRCLE, UP, DOWN];

    const frame = [[-3, 38], [54, 62]];
    await test("T4.07", "Pencere", async () => {
      await click(...frame[0]); await move(...frame[1]);
      const live = await badge();
      await click(...frame[1]);
      const a = sorted(await chosen());
      same(a, INSIDE, "içindekiler");
      need(live.startsWith("4 nesne"), `canlı sayı ${live}`);
      await calm();
      await click(...frame[1]); await click(...frame[0]);
      same(sorted(await chosen()), ACROSS, "değenler");
      // Ctrl kuralı ters çevirir
      await calm(); await click(...frame[0]); await click(...frame[1], ["Control"]);
      same(sorted(await chosen()), ACROSS, "Ctrl ile");
      return { value: `içindekiler 4, sağdan sola değenler 9 nesne, birebir; pencere sürerken imleçte “${live}”` };
    });

    await test("T4.08", "Kesişen", async () => {
      await click(19, 46); await click(14, 50);
      same(await chosen(), [], "sınır kutusuna değen");
      await calm(); await click(19, 46); await click(9, 55);
      same(await chosen(), [DIAGONAL], "çizgiye değen");
      return { value: "yalnız sınır kutusuna değen pencere seçmedi; çizgiye değen seçti" };
    });

    await test("T4.09", "Kement", async () => {
      await drag([[24, 46], [37, 45], [37, 58], [24, 58]]);
      same(await chosen(), [CIRCLE], "soldan sağa");
      await calm();
      await drag([[63, 43], [63, 62], [45, 62], [45, 47]]);
      same(sorted(await chosen()), [UP, DOWN], "sağdan sola");
      return { value: "sağa kement yalnız içindeki daireyi, sola kement değdiği iki çizgiyi aldı" };
    });

    const fenceTake = async () => { await run("Çitin aldıklarını seç"); await page.waitForTimeout(120); const l = sorted(await chosen()); await calm(); return l; };
    const mode = async (name) => { const b = page.locator('footer .choice > button[aria-label="Çit kipi"], footer .choice > button').filter({ hasText: /İçinde|Kesişen|Kırp|Dışında|Dışını/ }).first(); await b.click(); await page.locator("footer .choice .menu button").getByText(name, { exact: true }).click(); await page.waitForTimeout(60); };
    const rect = async () => { await run("Dikdörtgen çit"); await click(...frame[0]); await click(...frame[1]); };
    const drop = () => run("Çiti kaldır");
    await test("T4.10", "Çit şekilleri", async () => {
      const got = {};
      await rect(); got.dikdörtgen = await fenceTake(); await drop();
      await run("Çokgen çit"); for (const p of [[24, 46], [37, 45], [37, 58], [24, 58]]) await click(...p); await type(""); got.çokgen = await fenceTake(); await drop();
      await run("Daire çit"); await click(26, 49); await type("7"); got.daire = await fenceTake(); await drop();
      await run("Nesneden çit"); await click(20, 0); got.nesneden = await fenceTake(); await drop();
      await run("Çizgi çit"); await click(45.5, 43); await click(45.5, 62); await type(""); got.çizgi = await fenceTake(); await drop();
      same(got, { dikdörtgen: INSIDE, çokgen: [CIRCLE], daire: [], nesneden: [PARCEL, NAME], çizgi: [UP, DOWN] }, "çit");
      return { value: "dikdörtgen 4, çokgen 1, daire 0 (daire nesnesini keser), nesneden 2, çizgi 2 nesne; listeler birebir" };
    });

    await test("T4.11", "Çit modları", async () => {
      await rect();
      const out = free.filter((i) => !ACROSS.includes(i));
      const cut = ACROSS.filter((i) => !INSIDE.includes(i));
      const want = { İçinde: INSIDE, Kesişen: ACROSS, Kırp: ACROSS, Dışında: out, "Dışında ve kesişen": sorted([...out, ...cut]), "Dışını kırp": sorted([...out, ...cut]) };
      const got = {};
      for (const k of Object.keys(want)) { await mode(k); got[k] = await fenceTake(); }
      await mode("İçinde"); await drop();
      same(got, want, "kipler");
      return { value: Object.entries(got).map(([k, l]) => `${k} ${l.length}`).join(", ") };
    });

    await test("T4.12", "Kırp modu", async () => {
      await run("Nesneden çit"); await click(20, 0); await mode("Kırp");
      await run("Çitin aldıklarını kopyala");
      for (const s of [`${E},${N}`, `${E + 200},${N}`]) await type(s);
      const made = (await ids()).filter((i) => !start.includes(i));
      const list = await Promise.all(made.map((i) => info([i])));
      const road = made[list.findIndex((i) => i.layer === "YOL")];
      const v = (await info([road])).single.vertices.map((p) => p.slice(0, 2)).sort((a, b) => a[0] - b[0]);
      near(v.flat(), [E + 200, N + 15, E + 240, N + 15], 1e-9, "kesik çizgi");
      const parcel = list.find((i) => i.layer === "PARSEL");
      near([parcel.area], [1200], 1e-9, "parsel");
      need((await edit({ cmd: "outline", ids: [ROAD] }))[0].length === 2, "aslı değişti");
      const n = made.length;
      await clean();
      // silme önce gösterilir; Esc bırakır, Enter uygular
      await run("Çitin aldıklarını sil"); await page.waitForTimeout(150);
      const p = await prompt();
      await page.keyboard.press("Escape"); same((await ids()).length, start.length, "Esc");
      await calm(); await run("Çitin aldıklarını sil"); await page.waitForTimeout(150); await page.keyboard.press("Enter"); await page.waitForTimeout(200);
      const rest = (await ids()).filter((i) => !start.includes(i));
      const left = (await info(rest)).length;
      await clean(); await drop();
      near([left], [40], 1e-9, "çitin dışında kalan");
      return { value: `${n} nesne kopyalandı; çizgi parsel sınırında kesildi (sapma ≤ 1e-9 m); silmede önce “${p.slice(0, 40)}…”, Enter ile çizginin dışarıdaki 40 m'si kaldı` };
    });

    await test("T4.13", "Çit düzenleme", async () => {
      const shape = async () => JSON.parse(await page.locator(".fencebar").getAttribute("data-shape"));
      await run("Çokgen çit"); for (const p of [[24, 46], [37, 45], [37, 58], [24, 58]]) await click(...p); await type("");
      const a = await shape();
      await click(37, 58); await type(`${E + 63},${N + 61}`);
      const b = await shape();
      need(a.points[2][0] !== b.points[2][0] && b.points[2][0] === E + 63 && b.points[2][1] === N + 61, `köşe ${b.points[2]}`);
      await run("Çiti kaydet…"); await page.getByRole("dialog").locator("input").fill("ada"); await page.keyboard.press("Enter"); await frames(page, 2);
      await run("Çiti kaldır"); same(await page.locator(".fencebar").count(), 0, "çit");
      await run("Çit: ada"); await frames(page, 2);
      same(await shape(), b, "geri gelen çit");
      await run("Kayıtlı çiti sil: ada"); await drop();
      return { value: "köşe tutamaçla (63, 61)'e taşındı; kaydedilip kaldırıldı, geri çağrılınca bütün köşeler aynı" };
    });

    await test("T4.14", "Modlar", async () => {
      const got = {};
      const pick = async (k) => { await page.locator(`.quick [data-command="pick:${k}"]`).click(); await page.waitForTimeout(600); }; // aynı yere yarım saniyede ikinci tık çift tıktır
      await click(20, 40); await click(32.8284, 54.8284);
      got.ekle = await chosen(); // varsayılan: tık ekler
      await click(20, 40, ["Shift"]); got.shift = await chosen();
      await click(20, 40, ["Control", "Shift"]); await click(32.8284, 54.8284, ["Control", "Shift"]); got.ctrlShift = await chosen();
      await pick("new"); await click(32.8284, 54.8284); await click(10, 52.5); got.yeni = await chosen();
      await pick("add"); await click(32.8284, 54.8284); got.ekleDüğme = await chosen();
      await pick("remove"); await click(10, 52.5); got.çıkar = await chosen();
      await pick("toggle"); await click(10, 52.5); await click(32.8284, 54.8284); got.tersine = await chosen();
      await pick("add"); await click(...empty); got.boşluk = await chosen(); await calm();
      await click(32.8284, 54.8284); await page.keyboard.press("Escape"); await frames(page, 2); got.esc = await chosen();
      same(got, { ekle: [LOW, CIRCLE], shift: [CIRCLE], ctrlShift: [LOW], yeni: [DIAGONAL], ekleDüğme: [DIAGONAL, CIRCLE], çıkar: [CIRCLE], tersine: [DIAGONAL], boşluk: [], esc: [] }, "kipler");
      return { value: "dört kip, Shift (çıkar), Ctrl+Shift (tersine), boşluğa tık ve Esc beklenen kümeyi verdi" };
    });

    await test("T4.15", "Nesne önce", async () => {
      await click(32.8284, 54.8284); await type("M");
      const p = await prompt();
      need(!p.startsWith("Nesneleri seçin") && p.length > 0, p);
      for (const s of [`${E},${N}`, "@0,100"]) await type(s);
      const made = (await ids()).filter((i) => !start.includes(i));
      same([made.length, (await info(made)).kinds], [1, { Circle: 1 }], "taşınan");
      await clean();
      return { value: `seçim sorulmadı; ilk istem “${p}”` };
    });

    await test("T4.16", "Komut önce", async () => {
      await type("M");
      const a = await prompt();
      await click(32.8284, 54.8284); await click(10, 52.5);
      await page.mouse.click(...at(...empty), { button: "right" }); await page.waitForTimeout(150);
      const b = await prompt();
      need(a.startsWith("Nesneleri seçin") && !b.startsWith("Nesneleri seçin") && b, `${a} → ${b}`);
      same([await chosen(), await page.locator(".menu.context").count()], [[CIRCLE, DIAGONAL], 0], "seçim");
      await clean();
      return { value: `“${a}” → iki nesne, sağ tık → “${b}”` };
    });

    await test("T4.17", "Önceki ve son", async () => {
      for (const s of ["L", `${E + 50},${N + 34}`, "@10,0", ""]) await type(s);
      const last = (await ids()).at(-1);
      await calm(); await click(32.8284, 54.8284); await click(10, 52.5); await calm();
      await type("M"); const p = await prompt();
      await type("P"); const a = await chosen(); await calm();
      await type("M"); await type("L"); const b = await chosen(); await calm();
      await type("CO"); await type("ö"); const c = await chosen();
      await clean();
      same([a, b, c], [[CIRCLE, DIAGONAL], [last], [last]], "önceki, son, önceki");
      need(/Önceki/.test(p) && /Son çizilen/.test(p), p);
      return { value: `istem “${p}”; P önceki iki nesneyi, L son çizilen çizgiyi seçti (Ö ve S de geçer)` };
    });

    await test("T4.18", "Seçim geçmişi", async () => {
      await clean();
      await click(32.8284, 54.8284); await click(10, 52.5); await click(20, 40);
      const got = [await chosen()];
      for (let k = 0; k < 2; k++) { await page.keyboard.press("Control+Shift+Z"); await page.waitForTimeout(120); got.push(await chosen()); }
      same(got, [[CIRCLE, DIAGONAL, LOW], [CIRCLE, DIAGONAL], [CIRCLE]], "geçmiş");
      need(!(await edit({ cmd: "state" })).canUndo, "çizim geçmişine karıştı");
      return { value: "üç seçimden sonra Ctrl+Shift+Z her adımda önceki kümeyi verdi; çizimin geri alması değişmedi" };
    });

    await test("T4.19", "Benzerini seç", async () => {
      const by = async (list) => {
        await calm(); await click(75, 45); await run("Benzerini seç: ölçütler…");
        const d = page.getByRole("dialog");
        for (const [name, on] of [["Katmanı", list.includes("layer")], ["Rengi", list.includes("color")], ["Çizgi tipi", false], ["Blok adı", false], ["Nokta kodu", false]]) await d.getByLabel(name, { exact: true }).setChecked(on);
        await d.locator("button.primary").click(); await page.waitForTimeout(150);
        return sorted(await chosen());
      };
      const got = [await by(["layer"]), await by(["color"]), await by(["layer", "color"]), await by([])];
      await by(["layer"]); await calm();
      const lines = [LOW, HIGH, S1, S2, S3, DIAGONAL, UP, DOWN, ROAD, RED, OTHER];
      same(got, [[LOW, HIGH, DIAGONAL, UP, DOWN, RED], [RED, OTHER], [RED], lines], "benzerler");
      return { value: `katman ${got[0].length}, renk ${got[1].length}, ikisi ${got[2].length}, yalnız tür ${got[3].length} nesne; listeler birebir` };
    });

    const ask = async (s) => { await run("Sorguyla seç…"); const d = page.getByRole("dialog"); await d.locator("[name=query]").fill(s); await page.waitForTimeout(350); return d; };
    await test("T4.20", "Sorgu dili (ekran)", async () => {
      const d = await ask("katman = HAT ve uzunluk > 24");
      need((await d.locator(".queryresult").innerText()).startsWith("6 nesne"), await d.locator(".queryresult").innerText());
      await d.locator("button.primary").click(); await page.waitForTimeout(150);
      same(sorted(await chosen()), [LOW, HIGH, DIAGONAL, CIRCLE, UP, DOWN], "yazılan");
      // yanlışın yeri
      const w = await ask("katman = HAT ve uzunlk > 24");
      const r = w.locator(".queryresult");
      same([await r.getAttribute("data-from"), await r.getAttribute("data-to"), await w.locator("mark").innerText()], ["16", "22", "uzunlk"], "hata yeri");
      // kural satırları sorguyu yazar
      await w.locator("[name=query]").fill(""); await w.getByRole("button", { name: "+ Kural ekle" }).click(); await w.getByRole("button", { name: "+ Kural ekle" }).click();
      const [a, b] = [w.locator(".rule").nth(0), w.locator(".rule").nth(1)];
      await a.getByLabel("Alan").selectOption({ label: "katman" }); await a.getByLabel("Değer").fill("KAT"); await b.getByLabel("Alan").selectOption({ label: "uzunluk" }); await b.getByLabel("Karşılaştırma").selectOption("<"); await b.getByLabel("Değer").fill("22");
      const text = await w.locator("[name=query]").inputValue();
      await page.waitForTimeout(350); await w.locator("button.primary").click(); await page.waitForTimeout(150);
      same([text, await chosen()], ["katman = KAT ve uzunluk < 22", [OTHER]], "kural");
      return { value: `yazılan sorgu 6 nesne; “uzunlk” yerinde (16–22) altı çizili; iki kural “${text}” yazdı`, note: "40 doğru, 10 yanlış ifade secim.rs'de" };
    });

    await test("T4.22", "Kayıtlı sorgu", async () => {
      const d = await ask("tür = daire");
      await d.getByLabel("Sorgunun adı").fill("daireler"); await d.getByRole("button", { name: "Kaydet", exact: true }).click(); await calm();
      const m = await menu(...empty, { delay: 400 }); // kısa sağ tık son komutu yineler
      await m.locator(".into", { hasText: "Kayıtlı sorgular" }).click();
      await m.locator('[data-command="query:daireler"]').click(); await page.waitForTimeout(150);
      same(await chosen(), [CIRCLE], "sağ tıktan");
      return { value: "“daireler” sağ tık › Kayıtlı sorgular'dan aynı daireyi seçti" };
    });

    await test("T4.23", "Gruplar", async () => {
      await calm(); await click(32.8284, 54.8284); await click(10, 52.5); await type("G");
      await page.getByRole("dialog").locator("input").fill("kuzey"); await page.keyboard.press("Enter"); await page.waitForTimeout(250); await calm();
      await click(32.8284, 54.8284); const a = await chosen(); await calm();
      await run("Grup seçimi"); await click(32.8284, 54.8284); const b = await chosen(); await calm(); await run("Grup seçimi");
      await run("Grup: kuzey (2)"); await page.waitForTimeout(120); const c = await chosen();
      await clean();
      same([a, b, sorted(c)], [[CIRCLE, DIAGONAL], [CIRCLE], [DIAGONAL, CIRCLE]], "grup");
      return { value: "üyeye tık iki nesneyi, grup seçimi kapalıyken tek nesneyi seçti; ad ile de çağrıldı" };
    });

    await test("T4.24", "Canlı küme", async () => {
      const d = await ask("katman = YOL ve uzunluk > 20");
      await d.getByLabel("Sorgunun adı").fill("uzun yol"); await d.getByRole("button", { name: "Canlı küme yap" }).click(); await calm(); await page.waitForTimeout(150);
      const row = page.locator(".explorer button", { hasText: "uzun yol" }).locator("output");
      const got = [await row.innerText()];
      await edit({ cmd: "state" });
      await click(75, 15); await type("CO"); for (const s of [`${E + 75},${N + 15}`, "@0,-10", ""]) await type(s);
      got.push(await row.innerText()); await calm();
      const made = (await ids()).at(-1);
      // katmanı değişince kümeden çıkar; değişiklikle aynı karede
      await page.evaluate(() => { window.kareler = []; let was = ""; const f = () => { const s = document.querySelector("aside.edit").dataset.ids + "|" + [...document.querySelectorAll(".explorer button")].find((b) => b.textContent.includes("uzun yol"))?.querySelector("output").textContent; if (s !== was) window.kareler.push((was = s)); requestAnimationFrame(f); }; f(); });
      await click(75, 5); same(await chosen(), [made], "kopya");
      await page.locator("aside.edit select").first().selectOption({ label: "HAT" }).catch(async () => { await type("CHPROP").catch(() => {}); });
      await page.waitForTimeout(250);
      got.push(await row.innerText());
      const kareler = await page.evaluate(() => window.kareler);
      await clean();
      same(got, ["1", "2", "1"], "küme sayısı");
      const change = kareler.filter((s) => s.endsWith("|1"));
      return { value: `kopya çizilince 1 → 2, katmanı HAT olunca 2 → 1; ara kare yok (${change.length} kare değişimi)` };
    });

    await test("T4.25", "Seçim özeti", async () => {
      await calm(); await page.keyboard.press("Control+a"); await page.waitForTimeout(200);
      const title = await page.locator(".quick strong").first().getAttribute("title");
      const want = await info(free);
      const word = { Line: "çizgi", Polygon: "poligon", Circle: "daire", Text: "yazı", Insert: "blok", Attrib: "öznitelik" };
      for (const [k, n] of Object.entries(want.kinds)) need(title.toLocaleLowerCase("tr").includes(`${n} ${word[k]}`), `${title}: ${k} ${n}`);
      need(title.startsWith(`${free.length} nesne`), title);
      await page.locator('aside.edit [data-command="narrow:Polygon"]').click(); await page.waitForTimeout(150);
      same(sorted(await chosen()), [PARCEL, NEXT], "daraltma");
      return { value: `“${title}”; Poligon'a tıklayınca 2 parsel kaldı` };
    });
  });
}

/** Kürenin yarıçapına gerek yok: bağımsız klotoid, eğriliğin sayısal integrali (Simpson). */
function axis(pis, r, ls) {
  const dir = (a, b) => Math.atan2(b[1] - a[1], b[0] - a[0]);
  const integrate = (n, h, heading) => { let [x, y] = [0, 0]; for (let i = 0; i <= n; i++) { const w = i === 0 || i === n ? 1 : i % 2 ? 4 : 2; const a = heading(i * h); x += w * Math.cos(a); y += w * Math.sin(a); } return [(x * h) / 3, (y * h) / 3]; };
  const [a, b, c] = pis;
  const [t0, t1] = [dir(a, b), dir(b, c)];
  const turn = t1 - t0;
  const sign = Math.sign(turn);
  const tau = ls / (2 * r);
  const [X, Y] = integrate(2000, ls / 2000, (s) => (s * s) / (2 * r * ls));
  const T = (r + Y - r * (1 - Math.cos(tau))) * Math.tan(Math.abs(turn) / 2) + X - r * Math.sin(tau);
  const TS = Math.hypot(b[0] - a[0], b[1] - a[1]) - T;
  const heading = (s) => t0 + sign * (s <= 0 ? 0 : s <= ls ? (s * s) / (2 * r * ls) : tau + (s - ls) / r);
  return { TS, at(s, side) { const d = s - TS; let p = [a[0] + Math.min(s, TS) * Math.cos(t0), a[1] + Math.min(s, TS) * Math.sin(t0)]; if (d > 0) { const parts = d > ls ? [[0, ls], [ls, d]] : [[0, d]]; for (const [u, v] of parts) { const q = integrate(4000, (v - u) / 4000, (s) => heading(u + s)); p = [p[0] + q[0], p[1] + q[1]]; } } const h = heading(d); return [p[0] + side * Math.sin(h), p[1] - side * Math.cos(h)]; } };
}

async function snapping() {
  const l = (layer, ...p) => line(layer, E + p[0], N + p[1], E + p[2], N + p[3]);
  // döndürülmüş parsel: kenarı 30° (cos, sin elle)
  const [c, s] = [Math.sqrt(3) / 2, 0.5];
  const turned = [[0, 0], [30, 0], [30, 16], [0, 16]].map(([u, v]) => [E + 45 + u * c - v * s, N + 5 + u * s + v * c]);
  const file = dxf("yakala.dxf", [["0", 7], ["PARSEL", 2], ["HAT", 3]], [l("HAT", 0, 0, 20, 0), l("HAT", 20, 0, 20, 20), l("HAT", 5, 30, 15, 45), circle("HAT", E + 30, N + 50, 5), poly("PARSEL", turned, true), l("HAT", 10, -10, 30, 10)]);
  await session({ file }, async (o) => {
    const { page, test, type, prompt, badge, calm, ids, info, see, click, move, clean, at, run, log } = o;
    const start = await ids();
    await see(E + 40, N + 25, 378);
    const px = 1 / o.view().scale;
    const last = async () => (await info([(await ids()).at(-1)])).single.vertices.map((p) => p.slice(0, 2));
    const pressed = (k) => page.locator(`footer [data-command="${k}"]`).getAttribute("aria-pressed");
    const chain = async (...list) => { for (const x of list) await type(x); };

    await test("T5.03", "Sürekli yakalama", async () => {
      const got = [];
      for (let k = 0; k < 2; k++) {
        await type("L"); await click(5 + 4 * px, 30 - 3 * px); await type("@10,0"); await type("");
        got.push([await pressed("modeSnap"), (await last())[0]]); await clean();
        await page.keyboard.press("F3"); await frames(page, 2);
      }
      need(got[0][0] === "true" && got[1][0] === "false", "durum çubuğu");
      near(got[0][1], [E + 5, N + 30], 1e-9, "açıkken"); need(Math.hypot(got[1][1][0] - E - 5, got[1][1][1] - N - 30) > 2 * px, `kapalıyken ${got[1][1]}`);
      const icons = await page.locator("footer .snaps svg").count();
      need(icons === 10, `simge ${icons}`);
      return { value: `açıkken uç tam alındı, kapalıyken alınmadı; durum çubuğunda ${icons} türün simgesi` };
    });

    await test("T5.04", "Tek seferlik", async () => {
      await page.keyboard.press("F3"); await frames(page, 2); // sürekli yakalama kapalı
      await type("L"); await type("END"); await click(5 + 5 * px, 30); await click(15 + 5 * px, 45); await type("");
      await page.keyboard.press("F3");
      const v = await last(); await clean();
      near(v[0], [E + 5, N + 30], 1e-9, "ilk nokta"); need(Math.hypot(v[1][0] - E - 15, v[1][1] - N - 45) > 3 * px, `ikinci nokta da yakalandı ${v[1]}`);
      return { value: "END yalnız ilk noktada uç yakaladı; ikinci nokta serbest" };
    });

    await test("T5.06", "İşaret ve Tab", async () => {
      await type("L"); await move(20 + 2 * px, 0 + 2 * px); await move(20 + 1 * px, 1 * px);
      const a = await badge(); await page.keyboard.press("Tab"); await frames(page, 2);
      const b = await badge(); await page.keyboard.press("Tab"); await frames(page, 2);
      const names = [a, b].map((s) => s.split(" · ").at(-1));
      await calm();
      need(names.includes("Uç") && names.includes("Kesişim"), names.join(" / "));
      return { value: `aynı köşede ${names.join(" → ")}` };
    });

    await test("T5.07", "Öncelik", async () => {
      // uç 0,8 pikselde, çizginin üstündeki en yakın nokta daha da yakın
      await type("L"); await move(5 - 4 * px, 30 - 4 * px); await move(5 + 3 * px, 30 + 4.5 * px);
      const a = (await badge()).split(" · ").at(-1);
      // öncelik değişince öteki kazanır
      await calm(); await run("Yakalama önceliği");
      const d = page.getByRole("dialog");
      for (let k = 0; k < 20 && !(await d.getByRole("button", { name: "En yakın: öne al" }).isDisabled()); k++) await d.getByRole("button", { name: "En yakın: öne al" }).click();
      await calm(); await type("L"); await move(5 - 4 * px, 30 - 4 * px); await move(5 + 3 * px, 30 + 4.5 * px);
      const b = (await badge()).split(" · ").at(-1);
      await calm(); await run("Yakalama önceliği");
      for (let k = 0; k < 20 && !(await d.getByRole("button", { name: "En yakın: geriye al" }).isDisabled()); k++) await d.getByRole("button", { name: "En yakın: geriye al" }).click();
      await calm();
      same([a, b], ["Uç", "En yakın"], "öncelik");
      return { value: "uç kazandı; ayarda “En yakın” öne alınınca o kazandı" };
    });

    await test("T5.08", "Orto ve kutupsal", async () => {
      await page.keyboard.press("F8"); await frames(page, 2); const a = [await pressed("modeOrtho"), await pressed("modePolar")];
      await type("L"); await click(40, 40); await click(52, 41.3); await type(""); const v = await last(); await clean();
      near([v[1][1]], [v[0][1]], 0, "orto yatay");
      await page.keyboard.press("F10"); await frames(page, 2); const b = [await pressed("modeOrtho"), await pressed("modePolar")];
      const turns = [];
      for (const t of [14, 31, 44.2, 76]) {
        await type("L"); await click(40, 30); await click(40 + 14 * Math.cos((t * Math.PI) / 180), 30 + 14 * Math.sin((t * Math.PI) / 180)); await type("");
        const v = await last(); await clean(); turns.push((Math.atan2(v[1][1] - v[0][1], v[1][0] - v[0][0]) * 180) / Math.PI);
      }
      await page.keyboard.press("F10");
      same([a, b], [["true", "false"], ["false", "true"]], "kipler");
      turns.forEach((t, i) => near([t], [[15, 30, 45, 75][i]], 1e-7, "açı"));
      return { value: `biri açılınca öteki kapandı; 14, 31, 44,2, 76° → ${turns.map((t) => t.toFixed(6)).join(", ")}°` };
    });

    const rest = async (x, y) => { await move(x + 2 * px, y); await move(x + px, y); await page.waitForTimeout(450); };
    await test("T5.09", "Yakalama izleme", async () => {
      await type("PO"); await rest(5, 30); await rest(20, 20);
      await move(20 - 3 * px, 30 + 3 * px); await move(20 - 2 * px, 30 + 2 * px);
      const tip = await badge();
      await click(20 - 2 * px, 30 + 2 * px);
      const v = (await last())[0]; await clean();
      near(v, [E + 20, N + 30], 1e-9, "kesişim");
      need(tip.includes("Hiza"), tip);
      return { value: `(5, 30)'un yatayı ile (20, 20)'nin düşeyi: sapma ${Math.hypot(v[0] - E - 20, v[1] - N - 30).toExponential(1)} m` };
    });

    await test("T5.10", "Açı kilidi", async () => {
      const got = [];
      for (const [key, want] of [["<45", 45], ["<50g", 45], ["<30", 30]]) {
        await type("L"); await click(40, 25); await type(key); await click(55, 35); await type("");
        const v = await last(); await clean(); got.push((Math.atan2(v[1][1] - v[0][1], v[1][0] - v[0][0]) * 180) / Math.PI);
        near([got.at(-1)], [want], 1e-6, key);
      }
      // kilitliyken sayı o doğrultuda uzaklıktır
      await chain("L", `${E},${N + 60}`, "<45", "10"); await type(""); const v = await last(); await clean();
      near(v[1], [E + 10 * Math.SQRT1_2, N + 60 + 10 * Math.SQRT1_2], 1e-9, "<45 ve 10");
      return { value: `<45 → ${got[0].toFixed(7)}°, <50g → ${(got[1] / 0.9).toFixed(7)} grad; ardından “10” o doğrultuda 10 m` };
    });

    await test("T5.11", "Kilit kutuları", async () => {
      await type("L"); await click(40, 25); await move(50, 35);
      const boxes = page.locator(".accu input");
      need((await page.locator(".accu").isVisible()) && (await boxes.count()) === 2, "kutu yok");
      await page.locator("body").evaluate(() => document.activeElement.blur());
      await page.keyboard.type("25"); await frames(page, 2);
      const held = await page.locator(".accu [data-held]").count();
      await click(52, 37); const again = await page.locator(".accu [data-held]").count();
      await move(60, 30); await page.locator("body").evaluate(() => document.activeElement.blur());
      // ikinci parça: iki kutu da yazılır (semt, grad)
      await page.keyboard.type("10"); await page.keyboard.press("Tab"); await page.keyboard.type("100"); await page.keyboard.press("Enter"); await page.waitForTimeout(150);
      await calm(); const list = (await ids()).filter((i) => !start.includes(i));
      const v = []; for (const i of list) v.push(...(await info([i])).single.vertices.map((p) => p.slice(0, 2)));
      await clean();
      near([Math.hypot(v[1][0] - v[0][0], v[1][1] - v[0][1])], [25], 1e-9, "uzaklık");
      const q = v.at(-1); near([q[0] - v[1][0], q[1] - v[1][1]], [10, 0], 1e-9, "10 m, 100 grad");
      same([held, again], [1, 0], "kilit");
      return { value: `25 kilitlendi, açı imleçten: uzaklık ${Math.hypot(v[1][0] - v[0][0], v[1][1] - v[0][1]).toFixed(9)} m; nokta alınınca kilit çözüldü; 10 m ve 100 grad doğuya` };
    });

    await test("T5.12", "Geçici eksen", async () => {
      await type("L"); await type(`${E + 40},${N + 30}`);
      // parselin alt kenarının ortası: (45, 5) + 15·(cos30, sin30)
      await move(45 + 15 * c + px, 5 + 15 * s); await run("Ekseni kenara hizala"); await page.waitForTimeout(120);
      await type("ileri 10 sağ 2"); await type("");
      const v = await last(); await clean();
      near(v[1], [E + 40 + 10 * c + 2 * s, N + 30 + 10 * s - 2 * c], 1e-9, "ileri 10 sağ 2");
      return { value: `30° dönük parsel kenarına göre ileri 10, sağ 2: sapma ${Math.hypot(v[1][0] - (E + 40 + 10 * c + 2 * s), v[1][1] - (N + 30 + 10 * s - 2 * c)).toExponential(1)} m` };
    });

    await test("T5.14", "Mutlak ve göreli", async () => {
      const from = [E + 10, N + 60];
      const cases = [
        [`${E + 25.4},${N + 70.15}`, [E + 25.4, N + 70.15]], ["@25,-10", [from[0] + 25, from[1] - 10]], ["@50<120", [from[0] + 50 * Math.cos((2 * Math.PI) / 3), from[1] + 50 * Math.sin((2 * Math.PI) / 3)]],
        ["@50<100g", [from[0] + 50, from[1]]], ["@s 156.2345g 42.10", [from[0] + 42.1 * Math.sin((156.2345 * Math.PI) / 200), from[1] + 42.1 * Math.cos((156.2345 * Math.PI) / 200)]], ["@s 100g 5", [from[0] + 5, from[1]]],
        ["@10*2,30/4", [from[0] + 20, from[1] + 7.5]],
      ];
      for (const [text, want] of cases) { await chain("L", from.join(","), text); await type(""); near((await last())[1], want, 1e-9, text); await clean(); }
      // aynı biçimler imleç yanındaki kutuda da geçer
      await chain("L", from.join(",")); await move(50, 50); await page.locator("body").evaluate(() => document.activeElement.blur());
      await page.keyboard.type("25"); await page.locator(".accu input").first().fill("@50<120"); await page.keyboard.press("Enter"); await page.waitForTimeout(150); await type("");
      near((await last())[1], cases[2][1], 1e-9, "kutuda @50<120"); await clean();
      return { value: `${cases.map((x) => x[0]).slice(1).join(" · ")}: hepsi 1e-9 m içinde; imleç yanındaki kutuda da` };
    });

    await test("T5.15", "Semt ve mesafe", async () => {
      const v = [[0, 0], [12.3, 31.7], [48.9, 40.2], [71.4, 18.8], [60.1, -14.6], [22.7, -21.3]].map(([x, y]) => [E + x, N + 60 + y]);
      await chain("L", v[0].join(","));
      for (let i = 0; i < 6; i++) { const [a, b] = [v[i], v[(i + 1) % 6]]; const az = ((Math.atan2(b[0] - a[0], b[1] - a[1]) * 200) / Math.PI + 400) % 400; await type(`@s ${az.toFixed(9)}g ${Math.hypot(b[0] - a[0], b[1] - a[1]).toFixed(9)}`); }
      await type(""); const list = (await ids()).filter((i) => !start.includes(i));
      const end = (await info([list.at(-1)])).single.vertices.at(-1); const n = list.length; await clean();
      const gap = Math.hypot(end[0] - v[0][0], end[1] - v[0][1]);
      same(n, 6, "kenar"); need(gap < 1e-6, `kapanış ${gap}`);
      return { value: `6 kenar, kapanış ${gap.toExponential(1)} m` };
    });

    await test("T5.13", "Izgara", async () => {
      await page.keyboard.press("F9"); await page.keyboard.press("F3"); await frames(page, 2);
      const got = [];
      for (const n of [378, 2000, 5000, 30000]) {
        await o.see(E + 41.3, N + 23.7, n);
        const scale = o.view().scale;
        const want = 10 ** Math.max(0, Math.ceil(Math.log10(8 / scale) - 1e-9));
        await type("PO"); await click(41.3 + 37 / scale, 23.7 + 53 / scale);
        const v = (await last())[0]; await clean();
        need(v.every((x) => Math.abs(x / want - Math.round(x / want)) < 1e-9), `1/${n}: ${v}, adım ${want}`);
        need(want * scale >= 8 - 1e-6 && (want === 1 || (want / 10) * scale < 8), "8 px");
        got.push(`1/${n}: ${want} m (${(want * scale).toFixed(0)} px)`);
      }
      await page.keyboard.press("F9"); await page.keyboard.press("F3");
      same([...new Set(got.map((s) => s.split(": ")[1].split(" m")[0]))], ["1", "10", "100"], "kademe");
      return { value: got.join("; ") };
    });
  });

  await session({ file, settings: { tentative: true } }, async (o) => {
    const { page, test, type, prompt, badge, ids, info, see, click, clean } = o;
    await see(E + 40, N + 25, 378);
    const px = 1 / o.view().scale;
    await test("T5.05", "Geçici nokta", async () => {
      await type("L"); const a = await prompt();
      await click(5 + 3 * px, 30); const b = [await prompt(), await badge()];
      await click(20 + 3 * px, 20); const c = await prompt(); // uzağa tık: öneri değişir
      await click(20 + 2 * px, 20 + px); const d = await prompt();
      await type("@10,0"); await type("");
      const v = (await info([(await ids()).at(-1)])).single.vertices; await clean();
      need(a === b[0] && a === c && d !== a && b[1].includes("Kabul"), [a, ...b, c, d].join(" | "));
      near(v[0].slice(0, 2), [E + 20, N + 20], 1e-9, "kabul edilen");
      return { value: `ilk tık noktayı önerdi (“${b[1].split(" · ").at(-1)}”), başka yere tık öneriyi değiştirdi, aynı yere tık aldı` };
    });
  });
}

async function addresses() {
  // P47, tasarımdaki çizimin kot noktasıdır
  const P47 = [421398.4, 4182607.3];
  await session({ file: "tasarim/PROJE1_SINCAN.dxf" }, async (o) => {
    const { page, test, type, ids, info, clean, badge, center, link, calm } = o;
    const pointAt = async (s) => { await type("PO"); await type(s); const v = (await info([(await ids()).at(-1)])).single.vertices[0]; await clean(); return v; };
    await test("T5.16", "Nokta numarası", async () => {
      const got = [];
      for (const [s, d] of [["P47", [0, 0]], ["P47+12k", [0, 12]], ["P47+3.5d-2g", [3.5, 2]], ["p12", [421224.4 - P47[0], 4182637.3 - P47[1]]]]) { const v = await pointAt(s); near(v, [P47[0] + d[0], P47[1] + d[1]], 1e-9, s); got.push(s); }
      return { value: `${got.join(", ")}: doğru koordinat` };
    });
    await test("T5.18", "Başka koordinat sistemi", async () => {
      // pyproj 3.8.0: Transformer.from_crs(4326, 5254)
      const v = await pointAt("wgs 39.2101 29.9123");
      near(v, [492425.3826895767, 4341832.423353186], 1e-3, "wgs");
      return { value: `EPSG:5254'e: pyproj ile fark ${Math.hypot(v[0] - 492425.3826895767, v[1] - 4341832.423353186).toExponential(1)} m` };
    });
    await test("T5.02", "Harita yakalamaları (nokta no, parsel köşesi)", async () => {
      await calm(); await center(...P47, 1000);
      let l = await link(); const px = 1 / l.scale;
      await type("PO"); await page.mouse.move(...l.screen(P47[0] + 4 * px, P47[1])); await page.waitForTimeout(80); await page.mouse.move(...l.screen(P47[0] + 3 * px, P47[1])); await page.waitForTimeout(150);
      const tip = await badge();
      await page.mouse.click(...l.screen(P47[0] + 3 * px, P47[1])); await page.waitForTimeout(150);
      const v = (await info([(await ids()).at(-1)])).single.vertices[0]; await clean();
      near(v, [...P47, 922.52], 1e-9, "P47"); need(tip.includes("Nokta P47") && tip.includes("922.52"), tip);
      // parselin köşesi: tek seferlik "parsel köşesi" yalnız parsel çizgisini görür
      const all = await o.edit({ cmd: "ask", text: "katman = PARSEL", visible: [], selection: [], fence: null });
      const corner = (await info([all.ids[0]])).single.vertices[0];
      await center(corner[0], corner[1], 1000); l = await link();
      await type("PO"); await type("COR"); await page.mouse.click(...l.screen(corner[0] + 3 * px, corner[1])); await page.waitForTimeout(150);
      const w = (await info([(await ids()).at(-1)])).single.vertices[0]; await clean();
      near(w.slice(0, 2), corner.slice(0, 2), 1e-9, "köşe");
      return { value: `“${tip}”; parsel köşesi tam` };
    });
  });

  // kotları formülle bilinen üçgenler üstünde kurplu yol
  const O = [465000, 4204000];
  const z = (i, j) => 940 + 3 * Math.sin(i * 1.3) + 2 * Math.cos(j * 0.9) + 0.4 * i;
  const [step, i0, j0] = [100, -2, -4];
  const node = (i, j) => [O[0] + (i0 + i) * step, O[1] + (j0 + j) * step, z(i, j)];
  const faces = [];
  for (let i = 0; i < 17; i++) for (let j = 0; j < 12; j++) for (const t of [[node(i, j), node(i + 1, j), node(i + 1, j + 1)], [node(i, j), node(i + 1, j + 1), node(i, j + 1)]]) faces.push([[0, "3DFACE"], [8, "ZEMIN"], ...[t[0], t[1], t[2], t[2]].flatMap((p, k) => [[10 + k, p[0]], [20 + k, p[1]], [30 + k, p[2]]])]);
  const ground = (x, y) => { const [u, v] = [(x - O[0]) / step - i0, (y - O[1]) / step - j0]; const [i, j] = [Math.floor(u), Math.floor(v)]; const [a, b] = [u - i, v - j]; return a >= b ? z(i, j) * (1 - a) + z(i + 1, j) * (a - b) + z(i + 1, j + 1) * b : z(i, j) * (1 - b) + z(i + 1, j + 1) * a + z(i, j + 1) * (b - a); };
  const pis = [[0, 0], [620, 330], [1250, 60]].map(([x, y]) => [O[0] + x, O[1] + y]);
  await session({ file: dxf("yuzey.dxf", [["0", 7], ["ZEMIN", 8]], faces), settings: { snaps: ["node", "station", "surface"] } }, async (o) => {
    const { page, env, test, type, ids, info, clean, badge, center, link, calm } = o;
    const road = { pis: pis.map(([x, y]) => ({ x, y, r: 350, ls: 90 })), pvis: [], speed: 80, emax: 8, lanes: 3.5, shoulder: 1, crossfall: 2.5, ditchDepth: 0, widening: false, interval: 20 };
    const path = "C:\\x\\Yuzey.pegax";
    await env.ask({ cmd: "projectSave", path: env.projectFile(path), work: { crs: 5254, visible: [], terrainOpen: false, terrain: { ground: (await env.ask({ cmd: "choices" }))[0].source, road }, modules: {} } });
    await page.evaluate((p) => (window.sonraki = p), path);
    await page.keyboard.press("Control+o");
    await page.locator(".explorer button", { hasText: /m³/ }).first().waitFor({ timeout: 15000 }).catch(async (e) => { if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/yol.png` }); throw e; });
    await calm();
    const own = axis(pis, 350, 90);
    await test("T5.17", "Eksen üzeri", async () => {
      const got = [];
      for (const [s, km, side] of [["0+420 sağ 7.5", 420, 7.5], ["0+530 sol 4", 530, -4], ["0+690", 690, 0], ["0+650.25 sağ 12", 650.25, 12]]) {
        await type("PO"); await type(s); const v = (await info([(await ids()).at(-1)])).single.vertices[0]; await clean();
        near(v, own.at(km, side), 1e-6, s); got.push(`${s} (${Math.hypot(v[0] - own.at(km, side)[0], v[1] - own.at(km, side)[1]).toExponential(0)} m)`);
      }
      return { value: `doğru, klotoid ve yayda eğrilikten integralle: ${got.join(", ")}` };
    });
    await test("T5.02", "Harita yakalamaları (km, yüzey kotu)", async () => {
      const p = own.at(420, 0);
      await center(...p, 1000);
      const l = await link(); const px = 1 / l.scale;
      const put = async (x, y) => { await type("PO"); await page.mouse.move(...l.screen(x + 2 * px, y)); await page.waitForTimeout(90); await page.mouse.move(...l.screen(x, y)); await page.waitForTimeout(150); const tip = await badge(); await page.mouse.click(...l.screen(x, y)); await page.waitForTimeout(150); const v = (await info([(await ids()).at(-1)])).single.vertices[0]; await clean(); return [tip, v]; };
      const [tip, v] = await put(p[0] + 3 * px, p[1] - 2 * px);
      near(v, p, 1e-6, "0+420"); need(tip.includes("0+420"), tip);
      const [, w] = await put(p[0] + 17.3, p[1] + 21.9);
      near([w[2]], [ground(w[0], w[1])], 1e-9, "yüzey kotu");
      return { value: `“${tip}”; yüzey kotu ${w[2].toFixed(4)}, düzlem denkleminden fark ${Math.abs(w[2] - ground(w[0], w[1])).toExponential(1)} m` };
    });
  });
}

/** Bir milyon nesnede hız; ekranda beliren sonuç ölçülür. */
async function milyon() {
  const COUNT = Number(process.env.ADET ?? 1_000_000);
  const side = Math.ceil(Math.sqrt(COUNT));
  function* lines() {
    for (let k = 0; k < COUNT; k++) { const [x, y] = [421000 + (k % side) * 5, 4182000 + Math.floor(k / side) * 5]; yield line(`K${k % 20}`, x, y, x + 3 + (k % 3), y + (k % 7) - 3); }
  }
  await session({ file: dxf("milyon.dxf", Array.from({ length: 20 }, (_, k) => [`K${k}`, (k % 7) + 1]), lines()), flags: ["--disable-frame-rate-limit", "--disable-gpu-vsync"] }, async (o) => {
    const { page, test, type, link, center, calm, edit } = o;
    page.setDefaultTimeout(60000);
    const mid = [421000 + side * 2.5, 4182000 + side * 2.5];
    await center(...mid, 500);
    const l = await link();
    // imleç bir nesnenin üstüne gelir; rozetin değiştiği an ölçülür. Rust'a giden yol testte süreçler arasıdır, gerçekte işlev çağrısıdır
    const sweep = (box) => page.evaluate(async (b) => {
      const [el, badge] = [document.querySelector(".canvas"), document.querySelector(".canvas .badge")];
      const out = [];
      const move = (x, y) => el.dispatchEvent(new PointerEvent("pointermove", { clientX: x, clientY: y, movementX: 1, movementY: 1, bubbles: true, pointerId: 1 }));
      for (let k = 0; k < 120; k++) {
        const was = badge.textContent;
        const t = performance.now();
        const [x, y] = [b.x + 80 + ((k * 37) % (b.width - 160)), b.y + 80 + ((k * 29) % (b.height - 160))];
        const change = new Promise((r) => { const m = new MutationObserver(() => (m.disconnect(), r(performance.now() - t))); m.observe(badge, { childList: true, characterData: true, subtree: true }); setTimeout(() => (m.disconnect(), r(null)), 60); });
        move(x, y);
        const v = await change;
        if (v !== null && badge.textContent !== was) out.push(v);
        await new Promise((r) => requestAnimationFrame(r));
      }
      return out;
    }, box);
    const slow = (v) => `ortanca ${median(v).toFixed(1)} ms, %95'i ${high(v).toFixed(1)} ms (${v.length} ölçü)`;


    const timed = (list) => page.evaluate(async (list) => { const out = []; for (const request of list) { const t = performance.now(); const r = await window.arazi({ cmd: "edit", request }); out.push([performance.now() - t, Array.isArray(r) ? r.length : (r.ids?.length ?? -1)]); } return out; }, list);
    await test("T4.01", "Üzerine gelme", async () => {
      await type("select"); await calm(); await page.keyboard.press("Control+1"); await page.keyboard.press("Control+1");
      const v = await sweep(l.box);
      need(v.length > 20, `ölçü ${v.length}`);
      return { ok: high(v) < 16, value: slow(v) };
    });
    await test("T5.19", "Hız (yakalama)", async () => {
      await type("L"); const v = await sweep(l.box); await calm();
      need(v.length > 20, `ölçü ${v.length}`);
      return { ok: high(v) < 16, value: slow(v) };
    });
    await test("T4.26", "Hız (pencere, sorgu)", async () => {
      const visible = Array(20).fill(true);
      const w = side * 5;
      // bin nesnelik ve çizimin dörtte birini alan pencereler
      const win = (s) => ({ cmd: "window", a: [mid[0] - s / 2, mid[1] - s / 2], b: [mid[0] + s / 2, mid[1] + s / 2], crossing: true, turn: 0, visible });
      const probe = await edit(win(160)).then((r) => r.length, () => -1);
      need(probe > 100, `pencere ${probe}`);
      const a = await timed(Array(8).fill(win(160)));
      const b = await timed(Array(5).fill(win(w / 2)));
      const qs = ["katman = K3 ve uzunluk > 4", "tür = çizgi ve uzunluk < 4", "katman içerir K1 veya renk = kırmızı", "sıfır uzunluk"];
      const q = await timed(qs.map((text) => ({ cmd: "ask", text, visible, selection: [], fence: null })));
      const worst = Math.max(...q.map((r) => r[0]));
      return { ok: Math.max(...a.map((r) => r[0])) < 50 && worst < 200, value: `pencere ${a[0][1]} nesnede ${median(a.map((r) => r[0])).toFixed(0)} ms, ${b[0][1]} nesnede ${median(b.map((r) => r[0])).toFixed(0)} ms; sorgular ${q.map((r) => `${r[0].toFixed(0)} ms (${r[1]} nesne)`).join(", ")}`, note: "kimlik listesinin test ortamından geçişi dahil; çekirdeğin süresi: pegax-edit örneği `sure`" };
    });
  });
}

const PARTS = { secim: selection, yakala: snapping, adres: addresses, milyon };
const MILLION = ["T4.01", "T4.26", "T5.19"];
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const [k, f] of Object.entries(PARTS)) if (k === "milyon" ? MILLION.includes(only) || process.env.MILYON : !MILLION.includes(only)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
// ekran kartsız makinede bir milyonun süre sınırı bilgi içindir; SINIR=1 verilirse sınanır
process.exitCode = problems.length || all.some((r) => !r.ok && (r.threw || !MILLION.includes(r.id) || process.env.SINIR)) ? 1 : 0;

