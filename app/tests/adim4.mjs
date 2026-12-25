/**
 * Şartname T6.01–T6.14 (temel çizim) ve T7.01–T7.27 (değiştirme), ekrandan. Yazılan koordinatla çizilenin geometrisi 1e-9 m,
 * önizleme ile onay sonrası geometri bit bit karşılaştırılır. Ötelemenin doğruluğu (T7.05), Helmert (T7.12), dosyaya gidip
 * gelme (T6.14) ve hesaplara etki ayrıca `crates/pegax-edit/tests/{cizim,degistir}.rs` ve `crates/pegax-project/tests/bagli.rs`'dedir.
 * Kullanım: node tests/adim4.mjs [test ya da bölüm adı: ciz, degistir, duzenle, tutamac, etki]
 */
import { circle, dxf, line, need, pixels, poly, text } from "./adim1-arac.mjs";
import { all, E, N, near, only, problems, same, session } from "./oturum.mjs";

const TOL = 1e-9;
const P = (x, y) => `${E + x},${N + y}`;
const rad = (d) => (d * Math.PI) / 180;
const sum = (l) => l.reduce((a, b) => a + b, 0);
const gauss = (p) => Math.abs(sum(p.map((a, i) => { const b = p[(i + 1) % p.length]; return (a[0] - p[0][0]) * (b[1] - p[0][1]) - (b[0] - p[0][0]) * (a[1] - p[0][1]); }))) / 2;
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** Çizim ve değiştirme testlerinin ortak işleri. */
function bench(o) {
  const { page, edit, type, ids, info, calm, move } = o;
  const aside = page.locator("aside.edit");
  const added = async (before) => (await ids()).filter((i) => !before.includes(i));
  const b = {
    aside, added,
    tooling: page.locator("aside.edit .tooling"),
    /** Komutu yazılanlarla çalıştırır; eklenenler. */
    make: async (...list) => { const before = await ids(); for (const s of list) await type(s); return added(before); },
    single: async (id) => { need(id !== undefined, "nesne yok"); return (await info([id])).single; },
    /** Yerel köşeler: E, N çıkarılmış. */
    local: (v) => v.map(([x, y]) => [x - E, y - N]),
    lines: async (list) => edit({ cmd: "outline", ids: list }),
    field: (label) => aside.getByLabel(label, { exact: true }).first(),
    set: async (label, v) => { const f = b.field(label); await f.fill(String(v)); await page.waitForTimeout(30); },
    option: async (id) => { await page.locator(`aside.edit .tooling [data-command="option:${id}"]`).click(); await page.waitForTimeout(60); },
    /** Seçenek açıksa kapatır; araç yeniden seçilince eski hali durur. */
    off: async (...list) => { for (const id of list) { const k = page.locator(`aside.edit .tooling [data-command="option:${id}"]`); if ((await k.getAttribute("aria-pressed")) === "true") await k.click(); } },
    pick: async (list) => { await page.evaluate(() => {}); await calm(); for (const [x, y] of list) await o.click(x, y); },
    trial: async () => {
      for (let k = 0; k < 40; k++) {
        const s = await b.tooling.getAttribute("data-trial").catch(() => "");
        if (s) return JSON.parse(s);
        await page.waitForTimeout(25);
      }
      throw new Error("önizleme yok");
    },
    /** İmleç yerindeyken denenen isteğin çizgileri ile tıkladıktan sonra çizilenler aynı olmalı. */
    twice: async (what, x, y, act = () => o.click(x, y), selector = "") => {
      await move(x - 0.3, y + 0.2); await move(x, y);
      const r = selector ? JSON.parse(await page.locator(selector).getAttribute("data-trial")) : await b.trial();
      const shown = await edit({ cmd: "preview", request: r });
      need(shown.lines.length, `${what}: önizleme boş`);
      const [before, ghosts] = [await ids(), (await edit({ cmd: "state" })).revision];
      await act();
      need((await edit({ cmd: "state" })).revision !== ghosts, `${what}: uygulanmadı (${await aside.locator('[role="status"]').innerText().catch(() => "")})`);
      const now = await added(before);
      same(JSON.stringify(await b.lines(now)), JSON.stringify(shown.lines), `${what}: önizleme farklı`);
      return { made: now, request: r, shown };
    },
  };
  return b;
}

async function drawing() {
  const file = dxf("ciz.dxf", [["0", 7], ["PARSEL", 2], ["HAT", 3]], [
    line("HAT", E, N, E + 20, N), line("HAT", E, N, E, N + 20),
    poly("PARSEL", [[40, 0], [60, 0], [60, 20], [40, 20]].map(([x, y]) => [E + x, N + y]), true),
    poly("PARSEL", [[60, 0], [80, 0], [80, 20], [60, 20]].map(([x, y]) => [E + x, N + y]), true),
    // açık kalan sınır: sağ alt köşede 0,8 m boşluk
    poly("HAT", [[9.2, 30], [0, 30], [0, 40], [10, 40], [10, 30]].map(([x, y]) => [E + x, N + y]), false),
  ]);
  await session({ file }, async (o) => {
    const { page, test, type, prompt, ids, edit, see, click, move, drag, calm, box, run } = o;
    const { make, single, local, field, set, option, off, added, lines, tooling, twice } = bench(o);
    const start = await ids();
    const [H, V, LEFT, RIGHT] = start;
    await see(E + 40, N + 20, 378);
    const v = async (id) => local((await single(id)).vertices);

    await test("T6.01", "Çizgi zinciri", async () => {
      const a = await make("L", P(0, 50), "@10,0", "@0,10", "K");
      same(a.length, 3, "kapatılan üçgenin çizgileri");
      const back = await v(a[2]); near(back[1], [0, 50], TOL, "kapanış");
      await calm();
      const undone = await make("L", P(20, 50), "@10,0", "@0,10", "G", "@0,5", "");
      same(undone.length, 2, "G"); near((await v(undone[1]))[1], [30, 55], TOL, "G sonrası");
      const ends = {};
      for (const [k, f] of [["Enter", () => page.keyboard.press("Enter")], ["Boşluk", () => page.keyboard.press("Space")], ["sağ tık", async () => page.mouse.click(...o.view().screen(E + 45, N + 35), { button: "right" })]]) {
        const before = await ids();
        await run("Çizgi"); await click(45, 45); await click(55, 45); await f(); await page.waitForTimeout(150);
        ends[k] = (await added(before)).length === 1 && !(await tooling.count());
        await calm();
      }
      need(Object.values(ends).every(Boolean), JSON.stringify(ends));
      return { value: `kapat 3 çizgi, geri 2 çizgi; bitiren: ${Object.keys(ends).join(", ")}` };
    });
    await test("T6.02", "Çoklu çizgi", async () => {
      await type("PL"); await set("Kalınlık (m)", 0.4); await set("Bitiş kalınlığı (m)", 0.1);
      const before = await ids();
      await type(`${P(0, 50)},100`); await type(`${P(10, 50)},101`); await type(`${P(10, 56)},102`); await type("");
      const [id] = await added(before);
      const z = (await single(id)).vertices.map((p) => p[2]);
      await type("PL"); const [bent] = await make(P(40, 50), P(50, 50), "Y", P(50, 56), "Y", P(40, 56), "K");
      const s = await single(bent); need(s.curved && s.closed, "yay yok"); near([(await o.info([bent])).area], [60 + (Math.PI * 9) / 2], 1e-6, "yarım daireli alan");
      await type("PL"); await set("Kalınlık (m)", 0.4); await set("Bitiş kalınlığı (m)", 0.4);
      const [flat] = await make(P(0, 60), P(10, 60), "");
      const same2 = (await single(flat)).width;
      await type("PL"); await set("Kalınlık (m)", 0.4); await set("Bitiş kalınlığı (m)", 0.1);
      const [cone] = await make(P(20, 60), P(30, 60), "");
      const w = (await single(cone)).widths;
      await type("PL"); await set("Kalınlık (m)", 0); await set("Bitiş kalınlığı (m)", 0);
      same(z, [100, 101, 102], "köşe kotları"); near([same2], [0.4], TOL, "sabit kalınlık"); same(w?.slice(0, 2), [0.4, 0.1], "değişken kalınlık");
      return { value: `yay, sabit ${same2} m, değişken ${w.slice(0, 2).join("→")} m, kotlar ${z.join("/")}` };
    });
    await test("T6.03", "Yay", async () => {
      const at = async (id, c, r, what) => { const s = await single(id); near([s.radius], [r], TOL, `${what} yarıçap`); const l = (await lines([id]))[0]; for (const p of l) near([dist(p, [E + c[0], N + c[1]])], [r], 1e-6, what); return l; };
      await type("A"); await option("three"); const [a] = await make(P(0, 50), P(5, 55), P(10, 50)); await at(a, [5, 50], 5, "üç nokta");
      await type("A"); await option("center"); const [b] = await make(P(30, 50), P(35, 50), "90"); const lb = await at(b, [30, 50], 5, "merkez"); near(lb.at(-1), [E + 30, N + 55], 1e-6, "90°");
      await type("A"); await option("bulge"); const before = await ids(); await type(P(50, 50)); await type(P(56, 50)); await move(53, 56); await type("5"); const [c] = await added(before);
      const lc = await at(c, [53, 46], 5, "yarıçapla"); need(lc.some((p) => Math.abs(p[1] - N - 51) < 0.01), "yay imlecin yanında değil");
      const [d0] = await make("L", P(0, 60), P(10, 60), "");
      await type("A"); await option("tangent"); const [d] = await make(P(15, 65)); await at(d, [10, 65], 5, "teğet devam");
      await type("A"); await option("three"); need(d0, "çizgi");
      return { value: "üç nokta, merkez+açı, uçlar+yarıçap, teğet devam; yarıçap 1e-9 m" };
    });
    await test("T6.04", "Daire", async () => {
      const got = async (c, r, what, list) => { same(list.length, 1, what); const s = await single(list[0]); near([s.radius], [r], TOL, what); const l = (await lines(list))[0]; near([(Math.min(...l.map((p) => p[0])) + Math.max(...l.map((p) => p[0]))) / 2 - E, (Math.min(...l.map((p) => p[1])) + Math.max(...l.map((p) => p[1]))) / 2 - N], c, 1e-3, `${what} merkez`); };
      const go = async (way, ...l) => { await type("C"); await option(way); return make(...l); };
      await got([20, 50], 4, "yarıçap", await go("radius", P(20, 50), "4"));
      await got([30, 50], 2, "çap", await go("diameter", P(30, 50), "4"));
      await got([43, 50], 3, "iki nokta", await go("two", P(40, 50), P(46, 50)));
      await got([5, 55], 5, "üç nokta", await go("three", P(0, 55), P(5, 60), P(10, 55)));
      await type("C"); await option("tangents"); await set("Yarıçap (m)", 6);
      await o.home(); const before = await ids(); await click(12, 0); await twice("teğet daire", 0, 12);
      await got([6, 6], 6, "teğet-teğet", await added(before));
      await type("C"); await option("radius");
      return { value: "beş yöntem; yarıçap 1e-9 m" };
    });
    await test("T6.05", "Dikdörtgen ve çokgen", async () => {
      await type("REC"); await off("turned", "round", "bevel");
      const [a] = await make(P(0, 50), P(12, 58)); same(await v(a), [[0, 50], [12, 50], [12, 58], [0, 58]], "düz");
      await type("REC"); await option("bevel"); await set("Köşe ölçüsü (m)", 2);
      const [b] = await make(P(20, 50), P(32, 58)); const vb = await v(b); same(vb.length, 8, "pah"); near([gauss(vb)], [96 - 4 * 2], TOL, "pahlı alan");
      await type("REC"); await option("round");
      const [c] = await make(P(40, 50), P(52, 58)); const area = (await o.info([c])).area; near([area], [96 - (4 - Math.PI) * 4], 1e-7, "yuvarlak alan");
      await type("REC"); await option("round"); await option("turned");
      const [d] = await make(P(60, 50), P(64, 53), P(58, 58)); const vd = await v(d); near([dist(vd[0], vd[1])], [5], TOL, "taban"); near([(vd[1][0] - vd[0][0]) * (vd[2][0] - vd[1][0]) + (vd[1][1] - vd[0][1]) * (vd[2][1] - vd[1][1])], [0], 1e-8, "diklik");
      await type("REC"); await option("turned");
      await type("POL"); await off("outer"); const [e] = await make("6", P(10, 35 + 30), P(15, 65)); const ve = await v(e); ve.forEach((p) => near([dist(p, [10, 65])], [5], TOL, "içten"));
      await type("POL"); await option("outer"); const [f] = await make("6", P(30, 65), P(35, 65)); const vf = await v(f); vf.forEach((p) => near([dist(p, [30, 65])], [5 / Math.cos(Math.PI / 6)], TOL, "dıştan"));
      await type("POL"); await option("outer");
      return { value: "düz, pahlı, yuvarlak, döndürülmüş; altıgen iç ve dış teğet" };
    });
    await test("T6.06", "Eğri ve elips", async () => {
      const pts = [[0, 50], [8, 56], [16, 50], [24, 56]];
      await type("SPL"); await off("control"); const [a] = await make(...pts.map((p) => P(...p)), "");
      const la = (await lines([a]))[0]; const reach = Math.max(...pts.map(([x, y]) => Math.min(...la.map((p) => dist(p, [E + x, N + y]))))); need(reach < 1e-6, `geçiş noktası ${reach}`);
      await type("SPL"); await option("control"); const [b] = await make(...pts.map((p) => P(...p)), "");
      const lb = (await lines([b]))[0]; need(Math.max(...lb.map((p) => p[1])) < N + 56 - 1e-3 || dist(lb.at(-1), [E + 24, N + 56]) < 1e-6, "kontrol"); near(lb[0], [E, N + 50], 1e-6, "uç");
      need(Math.min(...lb.map((p) => dist(p, [E + 8, N + 56]))) > 0.5, "kontrol noktasından geçiyor");
      await type("SPL"); await option("control");
      await type("EL"); await off("arc"); const [c] = await make(P(40, 55), P(48, 55), "3");
      for (const p of (await lines([c]))[0]) near([((p[0] - E - 40) / 8) ** 2 + ((p[1] - N - 55) / 3) ** 2], [1], 1e-9, "elips");
      await type("EL"); await option("arc"); const [d] = await make(P(65, 55), P(73, 55), "3", P(73, 55), P(65, 58));
      const ld = (await lines([d]))[0]; near(ld[0], [E + 73, N + 55], 1e-6, "yay başı"); near(ld.at(-1), [E + 65, N + 58], 1e-6, "yay sonu"); need(Math.min(...ld.map((p) => p[1])) > N + 55 - 1e-6, "çeyrek");
      await type("EL"); await option("arc");
      return { value: `geçiş sapması ${reach.toExponential(0)} m; elips denklemi 1e-9` };
    });
    const hatchAt = async (x, y, style = {}) => {
      await type("H");
      for (const [k, val] of Object.entries({ "Desen ölçeği": 1, "Desen açısı (°)": 0, "Saydamlık (%)": 0, ...style })) if (k !== "Desen") await set(k, val);
      await field("Desen").selectOption(style.Desen ?? "SOLID");
      const before = await ids(); await click(x, y); const l = await added(before); await calm(); return l;
    };
    await test("T6.07", "Tarama", async () => {
      const [a] = await hatchAt(50, 10); same((await single(a)).fill.name, "SOLID", "düz dolgu");
      await o.ready();
      const [b] = await hatchAt(50, 10, { Desen: "ISO02W100", "Desen ölçeği": 0.05, "Desen açısı (°)": 30, "Saydamlık (%)": 40 });
      const fb = (await single(b)).fill; same([fb.name, fb.angle, fb.scale, fb.transparency], ["ISO02W100", 30, 0.05, 40], "ISO");
      const [c] = await hatchAt(70, 10, { Desen: "CAYIR", "Desen ölçeği": 1 }); same((await single(c)).fill.name, "CAYIR", "harita deseni");
      await type("H"); await type("B"); await type(P(41, 1)); const org = [await field("Başlangıç sağa").inputValue(), await field("Başlangıç yukarı").inputValue()]; await set("Başlangıç sağa", 0); await set("Başlangıç yukarı", 0); await calm();
      same(org.map(Number), [E + 41, N + 1], "başlangıç");
      await o.ready();
      await click(50, 0); await type("H"); const [d] = (await ids()).filter((i) => !start.includes(i)); need((await single(d)).bound, "nesneden tarama bağlı değil");
      // ekrandaki renk: zemin + (1 − saydamlık)·(renk − zemin)
      await o.ready();
      const seen = async () => { await calm(); await move(30, -8); const v = o.view(); const [x, y] = v.screen(E + 45, N + 15); return (await pixels(page, { x, y, width: 4, height: 4 })).raw.slice(0, 3); };
      const bare = await seen(); await hatchAt(50, 10, { "Saydamlık (%)": 0 }); const full = await seen(); await o.ready(); await hatchAt(50, 10, { "Saydamlık (%)": 60 }); const thin = await seen();
      need(full.some((v, i) => Math.abs(v - bare[i]) > 60), `dolgu görünmüyor ${bare} ${full}`);
      thin.forEach((v, i) => need(Math.abs(v - (bare[i] + 0.4 * (full[i] - bare[i]))) <= 2, `saydamlık: ${bare} / ${full} / ${thin}`));
      return { value: "ekranda %60 saydamlık ±2/255; düz, ISO02 (30°, %40 saydam), ÇAYIR, başlangıç noktası; içine tıklayarak ve nesneden" };
    });
    await test("T6.08", "Bağlı tarama", async () => {
      const [a] = await hatchAt(50, 10); need(a !== undefined, "tarama yok");
      // ana hat aynı halkayı bir kez kenar, bir kez alan olarak verir
      const size = async (i) => { const l = (await lines([i]))[0]; return gauss(l.slice(0, l.findIndex((p, k) => k && dist(p, l[0]) === 0))); };
      const before = await size(a);
      await edit({ cmd: "vertex", id: LEFT, index: 2, to: [E + 60, N + 30, 0] });
      const now = (await ids()).filter((i) => !start.includes(i)); const list = await Promise.all(now.map(async (i) => [i, (await single(i)).fill]));
      const fill = await size(list.find((i) => i[1])[0]); near([before, fill], [400, 500], 1e-6, "alan");
      // aynı adım: tek geri alma ikisini de döndürür
      await edit({ cmd: "undo" }); near([await size(a)], [400], 1e-6, "geri alma");
      return { value: `400 → ${fill.toFixed(0)} m², tek adım` };
    });
    await test("T6.09", "Açık sınır", async () => {
      await type("H"); const before = await ids(); await move(5, 35); await click(5, 35);
      same((await ids()).length, before.length, "açık sınır tarandı");
      const note = await page.locator("aside.edit .warn").innerText(); need(/1 boşluk/.test(note), note);
      // halka boşluğun ortasında: çizilen çizgilerin rengi ve pikseli
      const bad = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--bad").trim());
      const drawn = await page.evaluate(() => [...document.querySelectorAll(".canvas canvas")].flatMap((c) => c.getContext("2d")?.canvas.cizilen ?? c.getContext("2d")?.cizilen ?? []));
      need(drawn.some((c) => String(c).toLowerCase() === bad.toLowerCase()), `kırmızı çizgi yok: ${[...new Set(drawn)]}`);
      return { value: note };
    });
    await test("T6.10", "Bulut", async () => {
      const got = {};
      const cloud = async (way, f) => { await o.home(); await type("REVCLOUD"); await option(way); await set("Yay boyu (m)", 2); const before = await ids(); await f(); const l = await added(before); await calm(); same(l.length, 1, way); const s = await single(l[0]); need(s.cloud && s.curved, `${way} bulut değil`); got[way] = s.vertices.length; return l[0]; };
      await cloud("boxed", async () => { await type(P(0, 50)); await type(P(12, 58)); });
      const c = await cloud("corners", async () => { for (const p of [[20, 50], [30, 50], [25, 58]]) await type(P(...p)); await type(""); });
      await cloud("free", () => drag([[40, 45], [50, 45], [52, 50], [46, 55], [40, 50]]));
      await cloud("object", () => click(70, 0));
      // tutamak: bulutun köşesi taşınınca yaylar yeniden dizilir
      const g = (await edit({ cmd: "grips", ids: [c], limit: 10 })).filter((q) => q.kind === "vertex"); same(g.length, 3, "bulutun tutamakları");
      const r = await edit({ cmd: "grip", items: [{ id: c, kind: "vertex", index: 2 }], to: [E + 25, N + 66], copy: false, shared: false }); need(r.added.length === 1 || r.added === 1, "tutamak");
      return { value: Object.entries(got).map(([k, n]) => `${{ boxed: "dikdörtgen", corners: "çokgen", free: "serbest", object: "nesneden" }[k]} ${n} yay`).join(", ") };
    });
    await test("T6.11", "Yardımcı çizgi", async () => {
      await type("XL"); await option("through"); const a = await make(P(10, 50), P(20, 55), P(20, 50), ""); same(a.length, 2, "aynı noktadan iki doğru");
      await type("XL"); await option("horizontal"); const b = await make(P(0, 45)); await calm();
      await type("XL"); await option("through"); await calm();
      const c = await make("RAY", P(30, 50), P(40, 50), "");
      const layer = new Set(await Promise.all([...a, ...b, ...c].map(async (i) => (await o.info([i])).layer))); same([...layer], ["YARDIMCI"], "katman");
      const l = await lines([a[0]]); need(dist(l[0][0], l[0].at(-1)) > 1e5, "sonsuz değil");
      need((await edit({ cmd: "state" })).layers.some((x) => x.name === "YARDIMCI"), "katman yok");
      // seçilince türü ve özellikleri yazılır
      await o.ready(); await type("XL"); await type(P(30, 5)); await type(P(31, 5)); await calm(); await click(33, 5);
      need((await page.locator("aside.edit").innerText()).includes("Yardımcı çizgi"), "tür adı yok");
      return { value: "iki doğru, yatay, ışın; YARDIMCI katmanında (çıktıya girmediği: Rust `cizim.rs`, `bagli.rs`)" };
    });
    await test("T6.12", "Alan", async () => {
      // düzensiz beşgen: alan burada Gauss formülüyle, yazılan koordinatlardan
      const p = [[3.217, 48.113], [21.904, 46.552], [27.331, 58.94], [12.08, 66.417], [1.446, 57.209]];
      const [a] = await make("PG", ...p.map((q) => P(...q)), ""); const area = (await o.info([a])).area;
      near([area], [gauss(p)], 1e-6, "Gauss"); return { value: `${area.toFixed(6)} m², fark ${Math.abs(area - gauss(p)).toExponential(1)}` };
    });
    await test("T6.13", "Ortak köşe", async () => {
      const total = async () => { const l = await ids(); return sum(await Promise.all(l.map(async (i) => { const s = await o.info([i]); return s.layer === "PARSEL" ? s.area : 0; }))); };
      const was = await total(); await click(50, 0); await click(60, 20); await type(P(57, 26)); const now = await total();
      const changed = (await ids()).filter((i) => !start.includes(i)).length; same(changed, 2, "iki parsel birlikte");
      const areas = await Promise.all((await ids()).slice(-2).map(async (i) => (await o.info([i])).area));
      // ortak köşe dış sınırda olduğundan toplam dış çokgenin alanıdır; iç köşede ise hiç değişmez
      near([now], [gauss([[40, 0], [60, 0], [80, 0], [80, 20], [57, 26], [40, 20]])], 1e-6, "dış çokgen");
      await o.ready(); await edit({ cmd: "insertVertex", id: LEFT, x: E + 60, y: N + 10 }); const left = (await ids()).at(-1); await edit({ cmd: "insertVertex", id: RIGHT, x: E + 60, y: N + 10 }); const right = (await ids()).at(-1);
      const v0 = await v(left); const k = v0.findIndex((p) => p[0] === 60 && p[1] === 10);
      await edit({ cmd: "grip", items: [{ id: left, kind: "vertex", index: k }], to: [E + 63, N + 12], copy: false, shared: true });
      need(!(await ids()).includes(right), "komşu gelmedi"); near([await total()], [was], 1e-6, "toplam");
      return { value: `iç köşe taşındı, toplam ${was} m² kaldı; dış köşede ${areas.map((a) => a.toFixed(1)).join(" + ")}` };
    });
    void box; void prompt;
  });
}

const change = () => dxf("degistir.dxf", [["0", 7], ["HAT", 3], ["YAZI", 6], ["SINIR", 1]], [
  line("HAT", E, N, E + 20, N),                                   // 0
  line("HAT", E + 10, N - 5, E + 10, N + 5),                      // 1
  line("HAT", E + 15, N - 5, E + 15, N + 5),                      // 2
  poly("HAT", [[30, 0], [40, 0], [40, 8], [30, 8]].map(([x, y]) => [E + x, N + y]), true), // 3
  circle("HAT", E + 55, N + 4, 4),                                // 4
  text("YAZI", E + 2, N + 12, 2, "AB"),                           // 5
  line("SINIR", E, N + 20, E + 12, N + 20),                       // 6
  line("SINIR", E + 20, N + 24, E + 20, N + 40),                  // 7
  poly("HAT", [[30, 20], [50, 20], [50, 32]].map(([x, y]) => [E + x, N + y]), false), // 8
  line("HAT", E, N + 45, E + 10, N + 45), line("HAT", E, N + 45, E + 10, N + 45), line("HAT", E + 5, N + 45, E + 18, N + 45), line("SINIR", E + 30, N + 45, E + 30, N + 45), // 9 10 11 12
]);

/** `half`: testler iki koşuya bölünür, her biri kendi oturumunda. */
async function changing(half) {
  await session({ file: change() }, async (o) => {
    const { page, test: all0, type, ids, info, edit, see, click, move, drag, calm, log, prompt, run, chosen, ready: clean } = o;
    const { make, single, local, set, option, off, added, lines, twice, trial, field } = bench(o);
    const start = await ids();
    const LATE = ["T7.13", "T7.14", "T7.15", "T7.16", "T7.17", "T7.18", "T7.19"];
    const test = (id, ...rest) => (LATE.includes(id) === (half === "son") ? all0(id, ...rest) : undefined);
    const [LONG, C1, C2, BOX, RING, TEXT, L1, L2, OPEN] = start;
    await see(E + 35, N + 20, 378);
    const v = async (id) => local((await single(id)).vertices);
    const fresh = async () => (await ids()).filter((i) => !start.includes(i));
    const only1 = async (l) => { same(l.length, 1, "tek nesne"); return v(l[0]); };

    await test("T7.01", "Sil", async () => {
      await click(35, 8); await page.keyboard.press("Delete"); await page.waitForTimeout(250);
      need(!(await ids()).includes(BOX), "bağsız nesne sorulmadan silinmedi"); await clean();
      await edit({ cmd: "hatch", ids: [BOX], style: { name: "SOLID", angle: 0, scale: 1, origin: [0, 0], transparency: 0 }, layer: "0" });
      await edit({ cmd: "label", ids: [LONG], area: false, height: 1, digits: 2, layer: "0", linked: true }).catch(() => {});
      await click(30, 4); await page.keyboard.press("Delete"); await page.waitForTimeout(300);
      need((await ids()).includes(BOX), "sorulmadan silindi"); const note = (await log()).at(-1); need(/bağı kopacak 1 nesne/.test(note), note);
      await page.keyboard.press("Escape"); await page.waitForTimeout(100); need((await ids()).includes(BOX), "Esc sildi");
      await page.keyboard.press("Delete"); await page.waitForTimeout(250); await page.keyboard.press("Enter"); await page.waitForTimeout(250); need(!(await ids()).includes(BOX), "Enter silmedi");
      return { value: note };
    });
    await test("T7.02", "Taşı ve kopyala", async () => {
      await click(35, 8); await type("M"); await type(P(30, 0)); await type(P(33.5, 2.25)); near((await only1(await fresh()))[0], [33.5, 2.25], TOL, "iki nokta"); await clean();
      await click(35, 8); await type("M"); await type(P(30, 0)); await type("@5<90"); near((await only1(await fresh()))[0], [30, 5], TOL, "yön + mesafe"); await clean();
      await click(35, 8); await type("CO"); await off("series"); await type(P(30, 0)); for (const s of ["@0,10", "@0,20", "@0,30"]) await type(s); await type(""); same((await fresh()).length, 3, "çoklu"); await clean();
      await click(35, 8); await type("CO"); await option("series"); await set("Kopya sayısı", 4); await type(P(30, 0)); await type("@0,10"); const l = await fresh(); same(l.length, 3, "dizi kopyası"); near((await v(l[2]))[0], [30, 30], TOL, "dizinin sonu");
      await type("CO"); await off("series"); await calm();
      return { value: "iki nokta, yön+mesafe, çoklu, dizi" };
    });
    await test("T7.03", "Paralel taşı", async () => {
      await run("Paralel taşı"); await set("Öteleme (m)", 3); await click(5, 0); await twice("paralel", 5, 3); need(!(await ids()).includes(LONG), "kaynak kaldı"); same(await only1(await fresh()), [[0, 3], [20, 3]], "yer"); await clean();
      await run("Paralel taşı"); await type("K"); await click(5, 0); await click(5, 3); need((await ids()).includes(LONG) && (await fresh()).length === 1, "kopya"); await type("K"); await calm();
      return { value: "3 m; taşı ve kopyala" };
    });
    await test("T7.04", "Ötele", async () => {
      const go = async (...opts) => { await type("O"); await off("through", "erase", "current"); for (const k of opts) await option(k); };
      await go(); await set("Kaç kez", 1); await type("2.5"); await click(35, 8); await twice("ötele", 35, 12); near((await only1(await fresh()))[0], [27.5, -2.5], TOL, "dışa"); await clean();
      await go("through"); await click(5, 0); await type(P(3, 7.25)); near((await only1(await fresh()))[0], [0, 7.25], TOL, "noktadan"); await clean();
      await go(); await set("Kaç kez", 3); await set("Öteleme (m)", 1); await click(5, 0); await click(5, -3); const m = await fresh(); same((await Promise.all(m.map(v))).map((p) => p[0][1]).sort((a, b) => a - b), [-3, -2, -1], "çoklu"); await set("Kaç kez", 1); await clean();
      await go(); await click(5, 0); await click(5, 3); const kept = (await info(await fresh())).layer; await clean();
      await go("current"); await click(5, 0); await click(5, 3); const cur = (await info(await fresh())).layer; await clean();
      same(kept, "HAT", "kaynak katmanı"); need(cur !== "HAT", `geçerli katman ${cur}`);
      await go("erase"); await click(5, 0); await click(5, 3); need(!(await ids()).includes(LONG), "kaynak silinmedi"); await go(); await calm();
      return { value: `mesafe, noktadan geçen, 3 kez, katman ${kept}/${cur}, kaynağı sil` };
    });
    await test("T7.06", "Kırp ve uzat", async () => {
      await type("TR"); await twice("kırp", 12.5, 0); const l = await Promise.all((await fresh()).map(v)); same(l.map((p) => p.map((q) => q[0])).sort((a, b) => a[0] - b[0]), [[0, 10], [15, 20]], "kalan"); await clean();
      // Shift: aynı komutta uzatma
      await type("TR"); await click(10, 4.6, ["Shift"]); near((await only1(await fresh()))[1], [10, 20], TOL, "Shift"); await clean();
      await type("EX"); await twice("uzat", 10, 4.6); near((await only1(await fresh()))[1], [10, 20], TOL, "uzat"); await clean();
      await type("TR"); await drag([[8, 3], [18, 3]]); const cut = await fresh(); same(cut.length, 2, "çekerek kırpma"); const ys = (await Promise.all(cut.map(v))).map((p) => Math.max(p[0][1], p[1][1])); same(ys, [0, 0], "çizgiye kadar");
      return { value: `hızlı kip, çizgi çekerek 2 nesne, Shift ile uzat` };
    });
    await test("T7.07", "Köşede birleştir", async () => {
      await run("Köşede birleştir"); await click(5, 20); await twice("köşe", 20, 35); const l = await Promise.all((await fresh()).map(v)); same(l.length, 2, "iki çizgi"); need(l.every((p) => p.some((q) => dist(q, [20, 20]) < TOL)), JSON.stringify(l));
      return { value: "kesişim (20, 20); tek adım" };
    });
    await test("T7.08", "Aynala", async () => {
      await click(35, 8); await click(3, 13); same((await chosen()).length, 2, "seçim"); await type("MI"); await type(P(60, 0)); await type(P(60, 10)); const l = await fresh(); same(l.length, 2, "ayna"); need((await ids()).includes(BOX), "kaynak");
      const t = (await Promise.all(l.map(single))).find((s) => s.text === "AB"); need(t && Math.abs(t.rotation ?? 0) < 1e-9, "yazı ters"); await clean();
      await click(35, 8); await type("MI"); await type("K"); await type(P(60, 0)); await type(P(60, 10)); need(!(await ids()).includes(BOX), "kaynak silinmedi"); await click(35, 8); await type("MI"); await type("K"); await calm();
      return { value: "kaynağı koru ve sil; yazı düz okunur" };
    });
    await test("T7.09", "Döndür ve ölçekle", async () => {
      await click(35, 8); await type("RO"); await off("reference"); await type(P(30, 0)); await type("90"); near((await only1(await fresh()))[1], [30, 10], TOL, "90°"); await clean();
      // alt kenar (30,0)–(40,0), (0,0)–(3,4) doğrultusuna
      await click(35, 8); await type("RO"); await option("reference"); for (const p of [[30, 0], [30, 0], [40, 0], [30, 0], [33, 4]]) await type(P(...p)); near((await only1(await fresh()))[1], [36, 8], 1e-9, "kenarı kenara"); await clean();
      await click(35, 8); await type("RO"); await off("reference"); await type("K"); await type(P(30, 0)); await type("45"); same([(await ids()).includes(BOX), (await fresh()).length], [true, 1], "kopya"); await clean();
      await click(35, 8); await type("SC"); await off("reference"); await type(P(30, 0)); await type("1.5"); near((await only1(await fresh()))[2], [45, 12], TOL, "ölçek"); await clean();
      await click(35, 8); await type("SC"); await option("reference"); for (const p of [[30, 0], [30, 0], [40, 0]]) await type(P(...p)); await type("25"); near((await only1(await fresh()))[1], [55, 0], TOL, "referans uzunluk"); await click(35, -40).catch(() => {}); await calm();
      await click(50, 0); await calm();
      return { value: "açı, kenarı kenara, kopya, katsayı, referans uzunluk" };
    });
    await test("T7.10", "Esnet", async () => {
      await type("S"); await drag([[38, -3], [58, 10]].map(([x, y]) => [x, y])); await calm();
      await type("S"); await click(52, 12); await click(38.5, -3); await type(P(40, 0)); await type("@5,0"); const f = await fresh();
      const b = await v(f.find((i) => i !== undefined && true)); const boxes = await Promise.all(f.map(single)); const p = local(boxes.find((s) => s.closed && s.vertices.length === 4).vertices);
      same(p, [[30, 0], [45, 0], [45, 8], [30, 8]], "köşeler"); need(b, "nesne");
      return { value: `${f.length} nesne; sağ kenar 5 m gitti, sol kenar yerinde` };
    });
    await test("T7.11", "Hizala", async () => {
      await click(35, 8); await type("AL"); await off("resize"); for (const [a, b] of [[[30, 0], [0, 50]], [[40, 0], [0, 60]]]) { await type(P(...a)); await type(P(...b)); } await type(""); near((await only1(await fresh()))[2], [-8, 60], TOL, "iki çift"); await clean();
      await click(35, 8); await type("AL"); for (const [a, b] of [[[30, 0], [0, 50]], [[40, 0], [10.02, 50]], [[40, 8], [10, 58]], [[30, 8], [0, 58.02]]]) { await type(P(...a)); await type(P(...b)); } await type("");
      const l = (await log()).slice(-8); const res = l.filter((s) => /artığı/.test(s)); same(res.length, 4, "artıklar"); need(l.some((s) => /m₀ \d/.test(s)), "m₀");
      return { value: l.find((s) => /m₀/.test(s)) };
    });
    await test("T7.13", "Dizi", async () => {
      await click(35, 8); await type("AR"); await option("rows"); for (const [k, val] of [["Satır", 2], ["Sütun", 3], ["Sütun aralığı (m)", 12], ["Satır aralığı (m)", 10]]) await set(k, val);
      const r = await trial(); same([r.cmd, r.spec.rows, r.spec.columns], ["series", 2, 3], "önizleme"); await type(""); same((await fresh()).length, 5, "2×3");
      const one = (await fresh())[0]; await edit({ cmd: "state" }); await page.waitForTimeout(100);
      await calm(); const [x, y] = (await v(one))[0]; await click(x + 5, y + 8); await type("AR"); await page.waitForTimeout(150); same(await field("Sütun").inputValue(), "3", "alanlar kuraldan"); await set("Sütun", 4); await type(""); same((await fresh()).length, 7, "2×4"); 
      // kaynak değişince kopyalar yenilenir
      await edit({ cmd: "vertex", id: BOX, index: 2, to: [E + 41, N + 9, 0] }); const areas = await Promise.all((await ids()).slice(-8).map(async (i) => (await info([i])).area)); need(areas.every((a) => Math.abs(a - areas[0]) < 1e-6 && Math.abs(a - 80) > 1), `kopyalar ${areas}`); await clean();
      await click(35, 8); await type("AR"); await option("polar"); await set("Öğe sayısı", 4); await set("Toplam açı (°)", 360); await type(P(35, 20)); const pol = await Promise.all((await fresh()).map(v)); same(pol.length, 3, "kutupsal"); need(pol.some((p) => p.some((q) => dist(q, [55, 15]) < TOL)), JSON.stringify(pol[0])); await clean();
      await click(35, 8); await type("AR"); await option("along"); await set("Öğe sayısı", 5); await set("Aralık (m); boş: eşit böler", ""); await click(5, 0); same((await fresh()).length, 4, "yol boyunca"); await clean(); await click(35, 8); await type("AR"); await option("rows"); await calm();
      return { value: "2×3 → 2×4, kutupsal 4, yol boyunca 5; kaynak değişince kopyalar yenilendi" };
    });
    await test("T7.14", "Yuvarla ve pah", async () => {
      await type("F"); await type("3"); await click(35, 20); await twice("yuvarla", 50, 28); const a = await single((await fresh())[0]); need(a.curved && a.vertices.length === 4, "yuvarla"); await clean();
      await type("F"); await type("0"); await click(5, 20); await click(20, 35); need((await Promise.all((await fresh()).map(v))).every((p) => p.some((q) => dist(q, [20, 20]) < TOL)), "0 keskin"); await clean();
      await type("F"); await type("2"); await click(35, 8); await page.waitForTimeout(550); await click(35, 8); const b = await single((await fresh())[0]); same([b.curved, b.vertices.length], [true, 8], "bütün köşeler"); await clean();
      await type("CHA"); await type("2"); await click(45, 20); await twice("pah", 50, 25); const c = await v((await fresh())[0]); same(c, [[30, 20], [48, 20], [50, 22], [50, 32]], "pah");
      return { value: "3 m, 0 (keskin), bütün köşeler, 2×2 pah" };
    });
    await test("T7.15", "Patlat, birleştir, kır", async () => {
      await edit({ cmd: "hatch", ids: [BOX], style: { name: "SOLID", angle: 0, scale: 1, origin: [0, 0], transparency: 0 }, layer: "0" });
      await click(35, 8); await type("X"); await page.waitForTimeout(250); need((await ids()).includes(BOX), "uyarısız patladı"); const note = (await log()).at(-1); await type(""); await page.waitForTimeout(200); need(!(await ids()).includes(BOX), "patlamadı"); await clean();
      const s = await edit({ cmd: "add", shapes: [{ kind: "path", points: [[E + 60, N + 30, 0, 0], [E + 65, N + 30, 0, 0]] }, { kind: "path", points: [[E + 65.0004, N + 30, 0, 0], [E + 70, N + 34, 0, 0]] }], layer: "0" }); need(s, "ekle"); const pair = await fresh();
      const strict = await edit({ cmd: "join", ids: pair, tol: 1e-6 }).then(() => true, () => false); need(!strict, "tolerans dışı birleşti"); await edit({ cmd: "join", ids: pair, tol: 1e-3 }); same((await fresh()).length, 1, "birleştir"); await clean();
      await type("BR"); await click(5, 0); await twice("kır", 12, 0); same((await Promise.all((await fresh()).map(v))).map((p) => p.map((q) => Math.round(q[0]))).sort((a, b) => a[0] - b[0]), [[0, 5], [12, 20]], "iki nokta"); await clean();
      await type("BR"); await click(5, 0); await page.waitForTimeout(550); await click(5, 0); const two = await fresh(); same(two.length, 2, "tek noktada");
      return { value: `${note}; tolerans 1 mm; kır iki ve tek noktada` };
    });
    await test("T7.16", "Çoklu çizgi düzenle", async () => {
      const pe = async (k) => { await click(40, 20); await type("PE"); await option(k); await page.waitForTimeout(120); const r = await single((await fresh()).at(-1)); await clean(); return r; };
      same(local((await pe("reverse")).vertices), [[50, 32], [50, 20], [30, 20]], "ters");
      need((await pe("close")).closed, "kapat");
      await click(40, 20); await type("PE"); await set("Kalınlık (m)", 0.5); await set("Bitiş kalınlığı (m)", 0.5); await option("width"); near([(await single((await fresh())[0])).width], [0.5], TOL, "kalınlık"); await set("Kalınlık (m)", 0); await set("Bitiş kalınlığı (m)", 0); await clean();
      await edit({ cmd: "bend", id: OPEN, index: 0, arc: true }); let id = (await fresh())[0]; await click(50, 28); await type("PE"); await option("decurve"); id = (await fresh())[0]; need(!(await single(id)).curved, "düzleştir"); await clean();
      await edit({ cmd: "add", shapes: [{ kind: "path", points: [[0, 60], [5, 60], [5, 60], [9, 60]].map(([x, y]) => [E + x + 30, N + y - 25, 0, 0]) }], layer: "0" }); await click(32, 35); await type("PE"); await option("clean"); same((await v((await fresh())[0])).length, 3, "çift köşe"); await clean();
      // köşe ekle, sil: tutamak menüsü (T7.21)
      return { value: "ters çevir, kapat, kalınlık, düzleştir, çift köşe" };
    });
    await test("T7.17", "Özellik eşle", async () => {
      await type("MA"); for (const k of ["Renk", "Çizgi tipi", "Çizgi kalınlığı", "Yazı yüksekliği", "Yazı stili", "Çoklu çizgi kalınlığı", "Tarama deseni"]) await page.getByLabel(k, { exact: true }).first().uncheck();
      await click(5, 20); await click(35, 8); const only1 = await info(await fresh()); same(only1.layer, "SINIR", "katman"); await calm();
      await type("MA"); await page.getByLabel("Renk", { exact: true }).first().check(); same((await page.locator('.tooling [role="group"] input:checked').count()), 2, "seçimler durur"); await calm();
      return { value: "yalnız seçilen özellik (katman)" };
    });
    await test("T7.18", "Nesne kilidi", async () => {
      await click(35, 8); await run("Kilitle"); await page.waitForTimeout(150); const [k] = await fresh(); same((await info([k])).locked, 1, "kilit");
      await page.keyboard.press("Delete"); await page.waitForTimeout(250); need((await ids()).includes(k), "kilitli silindi");
      await type("M"); await type(P(0, 0)); await type("@5,5"); need((await ids()).includes(k), "kilitli taşındı"); await calm();
      await click(35, 8); await run("Kilidi aç"); await page.waitForTimeout(150); const free = (await fresh()).at(-1); same((await info([free])).locked, 0, "açıldı");
      await page.keyboard.press("Delete"); await page.waitForTimeout(250); need(!(await ids()).includes(free), "açılınca silinmedi");
      return { value: "silinmez, taşınmaz; açılınca silinir" };
    });
    await test("T7.19", "Çizim temizliği", async () => {
      await run("Çizim temizliği…"); const f = page.locator("form.cleaning[data-found]"); await f.waitFor(); const found = JSON.parse(await f.getAttribute("data-found"));
      same(found, { zero: 1, twin: 1, overlap: 1, vertex: 0 }, "rapor"); const before = (await ids()).length; same(before, start.length, "rapor değiştirdi");
      await f.getByRole("button", { name: "Seçilenleri düzelt" }).click(); await page.waitForTimeout(300); const l = await ids(); same(l.length, start.length - 3, "düzeltme"); const u = await v((await fresh())[0]); same([u[0][0], u[1][0]].sort((a, b) => a - b), [0, 18], "birleşen");
      return { value: `sıfır boylu ${found.zero}, çift ${found.twin}, üst üste ${found.overlap}; onaydan sonra ${l.length} nesne` };
    });
    await test("T7.26", "Önizleme = sonuç", async () => {
      const done = [];
      const go = async (name, setup, x, y) => { await setup(); await twice(name, x, y); done.push(name); await clean(); };
      const sel = async (cmd) => { await click(35, 8); await click(50.5, 4); await type(cmd); };
      await go("taşı", async () => { await sel("M"); await type(P(30, 0)); }, 33, 14);
      await go("kopyala", async () => { await sel("CO"); await type(P(30, 0)); }, 33, 14);
      await go("aynala", async () => { await sel("MI"); await type(P(60, 0)); }, 64, 11);
      await go("döndür", async () => { await sel("RO"); await off("reference"); await type(P(30, 0)); await type(P(40, 0)); }, 38, 7);
      await go("ölçekle", async () => { await sel("SC"); await off("reference"); await type(P(30, 0)); await type(P(40, 0)); }, 37, 3);
      await go("esnet", async () => { await type("S"); await click(52, 12); await click(38.5, -3); await type(P(40, 0)); }, 46, 3);
      await go("noktadan ötele", async () => { await type("O"); await option("through"); await click(35, 8); }, 25, 13);
      await type("O"); await off("through"); await calm();
      await go("uzat", async () => { await type("EX"); }, 10, 4.6);
      await go("yuvarla", async () => { await type("F"); await type("2"); await click(35, 20); }, 50, 28);
      await go("kır", async () => { await type("BR"); await click(5, 0); }, 13, 0);
      await go("kutupsal dizi", async () => { await click(35, 8); await type("AR"); await option("polar"); }, 35, 20);
      await click(35, 8); await type("AR"); await option("rows"); await calm();
      await go("dikdörtgen", async () => { await type("REC"); await off("turned", "round", "bevel"); await type(P(0, 30)); }, 12, 38);
      await go("elips", async () => { await type("EL"); await off("arc"); await type(P(10, 35)); await type(P(17, 35)); }, 10, 38);
      return { value: `${done.length} komut bit bit aynı: ${done.join(", ")}` };
    });
    void C1; void C2; void RING; void TEXT; void L1; void L2; void lines; void move; void prompt; void make;
  });
}

async function grips() {
  await session({ file: change() }, async (o) => {
    const { page, test, type, ids, info, edit, see, click, move, calm, badge, ready: clean, menu, chosen } = o;
    const { single, local } = bench(o);
    const start = await ids();
    const [LONG, , , BOX, RING, , , , OPEN] = start;
    await see(E + 35, N + 20, 378);
    const v = async (id) => local((await single(id)).vertices);
    const fresh = async () => (await ids()).filter((i) => !start.includes(i));
    const way = () => page.locator("aside.edit").evaluate(() => document.querySelector(".command .ask")?.innerText ?? "");

    await test("T7.20", "Tutamaçlar", async () => {
      const kinds = async (id) => { const g = await edit({ cmd: "grips", ids: [id], limit: 1000 }); return g.reduce((m, q) => ({ ...m, [q.kind]: (m[q.kind] ?? 0) + 1 }), {}); };
      const a = await kinds(BOX); same([a.vertex, a.mid], [4, 4], "kapalı çizgi"); const c = await kinds(RING); same([c.center, c.radius], [1, 4], "daire");
      const g = await edit({ cmd: "grips", ids: [BOX, RING], limit: 1 }); same(g.length, 0, "sınır");
      // ekranda: dairenin merkezinden tutup taşı
      await click(55, 8); await click(55, 4); await type(P(60, 6)); const s = await single((await fresh())[0]); near(local(s.vertices)[0], [60, 6], TOL, "merkez");
      return { value: `köşe ${a.vertex}, orta ${a.mid}, merkez ${c.center}, yarıçap ${c.radius}; sınır aşılınca 0` };
    });
    await test("T7.21", "Tutamaç menüsü", async () => {
      const act = async (x, y, name) => { await click(40, 20); await move(x, y); const m = await menu(x, y, { delay: 400 }); await m.getByText(name, { exact: true }).click(); await page.waitForTimeout(150); };
      await act(40, 20, "Bu kenara köşe ekle"); same((await v((await fresh())[0])).length, 4, "ekle"); await clean();
      await act(50, 20, "Köşeyi sil"); same((await v((await fresh())[0])).length, 2, "sil"); await clean();
      await act(40, 20, "Yaya çevir"); const c = (await fresh())[0]; need((await single(c)).curved, "yay"); await calm();
      await edit({ cmd: "bend", id: c, index: 0, arc: false }); need(!(await single((await fresh())[0])).curved, "düz"); await clean();
      await act(50, 20, "Köşeyi taşı"); await type(P(52, 18)); near((await v((await fresh())[0]))[1], [52, 18], TOL, "taşı");
      return { value: "taşı, ekle, sil, yaya ve düze çevir" };
    });
    await test("T7.22", "Tutamaçla komut", async () => {
      const seen = []; await click(35, 8); await click(30, 0);
      for (let k = 0; k < 6; k++) { seen.push(await page.locator(".command .ask").innerText()); if (k < 5) { await page.keyboard.press("Space"); await page.waitForTimeout(80); } }
      same(new Set(seen).size, 5, "beş iş"); same(seen[0], seen[5], "döngü"); await page.keyboard.press("Escape"); await calm();
      const go = async (n, f) => { await click(35, 8); await click(30, 0); for (let k = 0; k < n; k++) await page.keyboard.press("Space"); await page.waitForTimeout(80); await f(); await page.waitForTimeout(150); const l = await fresh(); const r = [l.length, (await ids()).includes(BOX), l.length ? await v(l[0]) : null]; await clean(); return r; };
      const mv = await go(1, () => type(P(33, 5))); near(mv[2][2], [43, 13], TOL, "taşı"); const ro = await go(2, () => type("90")); near(ro[2][1], [30, 10], TOL, "döndür"); const sc = await go(3, () => type("2")); near(sc[2][2], [50, 16], TOL, "ölçekle"); const mi = await go(4, () => type(P(30, 10))); near(mi[2][1], [20, 0], TOL, "aynala");
      const copy = await go(1, async () => { await click(32, 14, ["Control"]); }); same(copy.slice(0, 2), [1, true], "Ctrl kopya");
      return { value: "Esnet › Taşı › Döndür › Ölçekle › Aynala; Ctrl ile kopya" };
    });
    await test("T7.23", "Sayısal tutamaç", async () => {
      await click(5, 0); await click(20, 0); await move(27, 3); const boxes = await page.locator(".accu label").allInnerTexts(); same(boxes.length, 2, "kutular");
      await type("@5<90"); const l = await fresh(); same(l.length, 1, "çizgi"); near((await v(l[0]))[1], [20, 5], TOL, "uzunluk ve açı");
      return { value: `kutular: ${boxes.join(", ")}; @5<90` };
    });
    await test("T7.23b", "Önizleme (tutamaç)", async () => {
      await click(35, 8); await click(40, 8); await move(44, 13); await page.waitForTimeout(200);
      const outline = (await edit({ cmd: "preview", request: { cmd: "grip", items: [{ id: BOX, kind: "vertex", index: 2 }], to: [E + 44, N + 13], copy: false, shared: true } })).lines; await type(P(44, 13)); same(JSON.stringify(await edit({ cmd: "outline", ids: await fresh() })), JSON.stringify(outline), "önizleme");
      return { value: "köşe tutamağı bit bit aynı" };
    });
    void LONG; void OPEN; void info; void badge; void way; void chosen;
  });
}

/** Yüzeyi, kübajı, kesiti ve yolu olan çizimde etki önizlemesi. */
async function effects() {
  const height = (x, y) => 100 + 0.03 * x + 0.02 * y;
  const grid = [];
  for (let i = 0; i <= 10; i++) for (let j = 0; j <= 6; j++) grid.push([[0, "POINT"], [8, "ZEMIN"], [10, E + 20 * i], [20, N + 20 * j], [30, height(20 * i, 20 * j)]]);
  await session({ file: dxf("etki.dxf", [["0", 7], ["ZEMIN", 8], ["HAT", 3]], [...grid, line("HAT", E + 30, N + 30, E + 50, N + 30)]) }, async (o) => {
    const { page, env, test, type, edit, ids, see, move, click, calm } = o;
    const panel = page.locator("aside.edit .effects");
    const road = { pis: [[10, 50], [190, 70]].map(([x, y]) => ({ x: E + x, y: N + y, r: 0, ls: 0 })), pvis: [], speed: 30, emax: 8, lanes: 3.5, shoulder: 1, crossfall: 2.5, ditchDepth: 0, widening: false, interval: 20 };
    const terrain = { ground: (await env.ask({ cmd: "choices" }))[0].source, reference: { kind: "level", z: 102 }, section: { path: [[E, N + 50], [E + 200, N + 50]], station: null, half: 10 }, road };
    const path = "C:\\x\\Etki.pegax";
    await env.ask({ cmd: "projectSave", path: env.projectFile(path), work: { crs: 5254, visible: [], terrainOpen: false, terrain, modules: {} } });
    await page.evaluate((p) => (window.sonraki = p), path);
    await page.keyboard.press("Control+o");
    await page.locator(".explorer button", { hasText: /m³/ }).first().waitFor({ timeout: 15000 });
    await calm();
    await see(E + 100, N + 60, 260);
    await test("T7.25", "Etki önizlemesi", async () => {
      const revision = async () => (await edit({ cmd: "state" })).revision;
      const [was, count] = [await revision(), (await ids()).length];
      // yüzeyin noktası taşınırken, ikinci tıktan önce
      await click(100, 60); await type("M"); await type(P(100, 60)); await move(103, 62);
      await panel.waitFor();
      same(await panel.getAttribute("data-effects"), "surface contours volume sections road", "nokta");
      const text = (await panel.locator("li").allInnerTexts()).join(", ");
      same(text, "arazi yüzeyi, eşyükselti eğrileri, kübaj, kesitler, yol", "metin");
      same([await revision(), (await ids()).length], [was, count], "onaydan önce çizim değişti");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/etki.png` });
      await calm();
      // yüzeye girmeyen çizgi hiçbir hesabı etkilemez
      await click(40, 30); await type("M"); await type(P(40, 30)); await move(43, 33); await page.waitForTimeout(250);
      same(await panel.locator("li").count(), 0, "çizgi");
      return { value: `nokta: ${text}; HAT çizgisi: etki yok` };
    });
  });
}

const PARTS = { ciz: drawing, degistir: () => changing("ilk"), duzenle: () => changing("son"), tutamac: grips, etki: effects };
if (process.env.BOLUM) await PARTS[process.env.BOLUM]();
else if (PARTS[only]) await PARTS[only]();
else for (const f of Object.values(PARTS)) await f();
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
if (process.env.RAPOR) (await import("node:fs")).writeFileSync(process.env.RAPOR, all.map((r) => `| ${r.id} | ${r.title} | ${r.ok ? "✓" : "✗"} | ${r.value}${r.note ? ` (${r.note})` : ""} |`).join("\n") + "\n");
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
