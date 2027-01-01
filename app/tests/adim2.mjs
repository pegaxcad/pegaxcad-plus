/**
 * Şartname T2.01–T2.19 (komut sistemi, kısayollar, fare, sağ tık) ve T17.04 (güncel değil işareti).
 * T17.01, T17.03, T17.05, T17.06 `crates/pegax-project/tests/gerial.rs`'de, T17.02 `crates/pegax-graph`'tadır.
 */
import { circle, dxf, frames, held, high, line, need, pixels, poly, table, tools } from "./adim1-arac.mjs";
import { jobs } from "./kutu.mjs";
import { layersOpen, start } from "./ortam.mjs";

const PORT = Number(process.env.PORT ?? 4381);
const only = process.argv[2];
const [E, N] = [500000, 4400000];
const all = [];
const problems = [];
const same = (a, b, what) => need(JSON.stringify(a) === JSON.stringify(b), `${what}: ${JSON.stringify(a)} ≠ ${JSON.stringify(b)}`);
const near = (a, b, tol, what) => need(Math.abs(a - b) <= tol, `${what}: ${a} / ${b}`);

async function session(options, f) {
  const env = await start({ port: PORT, viewport: { width: 1480, height: 900 }, scale: Number(process.env.OLCEK ?? 1), ...options });
  const { page } = env;
  page.setDefaultTimeout(5000);
  const box = page.getByLabel("Komut satırı", { exact: true });
  /** Süren iş ve açık pencere kalmasın. */
  const calm = async () => {
    for (let k = 0; k < 3; k++) await page.keyboard.press("Escape");
    await box.evaluate((e) => e.blur());
    for (let k = 0; k < 2; k++) await page.keyboard.press("Escape");
    await frames(page, 3);
  };
  const { test, rows } = table(async (id) => {
    if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/${id}.png` });
    await calm();
  });
  const ask = (q) => page.evaluate((q) => window.arazi(q), q);
  const edit = async (request) => {
    const r = await ask({ cmd: "edit", request });
    if (r?.code) throw new Error(JSON.stringify(r));
    return r;
  };
  const visible = Array(20).fill(true);
  const o = {
    ...tools(page), page, env, box, calm, ask, edit,
    test: (id, ...rest) => (!only || id.startsWith(only) ? test(id, ...rest) : undefined),
    ids: () => edit({ cmd: "all", visible }),
    info: (ids) => edit({ cmd: "info", ids }),
    outlines: async (ids) => edit({ cmd: "outline", ids }),
    /** Komut satırına yazar. */
    type: async (s) => {
      // Playwright boş `fill`'de Delete'e basar; o da seçimi siler
      if (s || (await box.inputValue())) await box.fill(s);
      else await box.focus();
      await box.press("Enter");
      await page.waitForTimeout(90);
    },
    prompt: async () => ((await page.locator(".command .ask").count()) ? page.locator(".command .ask").innerText() : ""),
    log: async () => page.locator(".command .log > *").allInnerTexts(),
    /** Seçili nesne sayısı. */
    count: async () => Number(await page.locator("aside.edit").getAttribute("data-count")),
    /** Çizimi başlangıca döndürür. */
    clean: async () => {
      await calm();
      for (let k = 0; k < 60 && (await edit({ cmd: "state" })).canUndo; k++) await page.keyboard.press("Control+z"), await page.waitForTimeout(40);
      await calm();
      await page.keyboard.press("Home"); // yazılan koordinat görünümü kaydırmış olabilir
      await frames(page, 3);
    },
    menu: async (x, y, options = {}) => {
      await page.mouse.move(x, y);
      await page.waitForTimeout(60);
      for (const k of options.modifiers ?? []) await page.keyboard.down(k);
      await held(page, x, y);
      for (const k of options.modifiers ?? []) await page.keyboard.up(k);
      const m = page.locator(".menu.context");
      await m.waitFor().catch((e) => { throw new Error(`menü açılmadı (${new Error().stack.split("\n")[4].trim()}): ${e.message}`); });
      // bütün iç öbekler açılır
      const subs = {};
      for (const s of await m.locator(".into").all()) {
        const before = await m.locator("[data-command]").count();
        await s.click();
        const name = await s.locator(".name").innerText();
        const rows = await s.evaluate((e) => { const l = []; for (let n = e.nextElementSibling; n?.dataset?.command; n = n.nextElementSibling) l.push(n.querySelector(".name").innerText); return l; });
        const added = (await m.locator("[data-command]").count()) - before;
        subs[name] = rows.slice(0, added);
        await s.click();
      }
      return { names: await m.locator("> button .name").allInnerTexts(), subs, commands: await m.locator("[data-command]").evaluateAll((l) => l.map((e) => e.dataset.command)), title: await m.getAttribute("aria-label"), box: m };
    },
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

/** Şartnamenin kısayol tablosu: yazılan, başlaması gereken komut, komut satırındaki istem (araçlarda) ya da geldiği adım. */
const SHORTS = [
  ["L", "Çizgi", "Başlangıç noktası"], ["PL", "Polyline", "Başlangıç noktası"], ["C", "Daire", "Merkez"], ["A", "Yay", "Başlangıç noktası"], ["REC", "Dikdörtgen", "Köşe"], ["POL", "Düzgün çokgen", "Merkez ya da kenar sayısı"],
  ["H", "Tarama", "Taranacak alanın içi"], ["PO", "Nokta", "Yeri"], ["SPL", "Eğri (spline)", "Başlangıç noktası"],
  ["E", "Sil"], ["M", "Taşı", "Nesneleri seçin"], ["CO", "Kopyala", "Nesneleri seçin"], ["O", "Ofset", "Ötelenecek çizgi"], ["TR", "Kırp", "Kırpılacak parça"], ["EX", "Uzat", "Uzatılacak uç"], ["MI", "Aynala", "Nesneleri seçin"], ["S", "Esnet", "Esnetilecek köşeleri"],
  ["RO", "Döndür", "Nesneleri seçin"], ["SC", "Ölçekle", "Nesneleri seçin"], ["AR", "Dizi", "Nesneleri seçin"], ["F", "Köşe yuvarla", "İlk çizgi"], ["CHA", "Pah", "İlk çizgi ya da pah"], ["X", "Patlat"], ["PE", "Çoklu çizgi düzenle", "Nesneleri seçin"], ["J", "Birleştir"], ["BR", "Kır", "Kırılacak nesnede"],
  ["DI", "Mesafe", "Başlangıç noktası"], ["AA", "Alan", "Başlangıç noktası"], ["LI", "Listele"], ["ID", "Koordinat oku", "Yeri"],
  ["LA", "Katmanlar"], ["MA", "Özellik eşle", "Örnek nesne"], ["I", "Blok ekle", "Yeri"], ["B", "Blok tanımla", "Nesneleri seçin"], ["MT", "Çok satırlı yazı", "Köşe"], ["DT", "Yazı", "Yeri"], ["DIM", "Akıllı ölçü", "Nesne ya da ilk nokta"], ["MLD", "İşaret çizgisi", "Okun ucu"],
  ["Z", "Pencereyle yakınlaştır"], ["P", "Kaydır"],
];

async function commandTests() {
  // kare parsel, iki çizgi, daire: yerleri ve ölçüleri elle bilinir
  const file = dxf("komut.dxf", [["0", 7], ["PARSEL", 2], ["HAT", 3]], [
    poly("PARSEL", [[E, N], [E + 40, N], [E + 40, N + 30], [E, N + 30]], true), line("HAT", E + 50, N, E + 90, N), line("HAT", E + 50, N + 30, E + 90, N + 30), circle("0", E + 70, N + 15, 5),
  ]);
  await session({ file, settings: { quickRight: false } }, async (o) => {
    const { page, box, test, type, prompt, log, calm, ids, info, outlines, link, count, run, menu, clean, edit } = o;
    const start = await ids();
    const added = async () => (await ids()).filter((i) => !start.includes(i));
    const click = async (x, y, more) => { await page.mouse.click(...(await link()).screen(x, y), more); await page.waitForTimeout(110); };
    const empty = async () => (await link()).screen(E + 45, N + 15);

    let registry = [];
    await test("T2.01", "Tek komut kaydı", async () => {
      // kaydın kendisi: kısayollar penceresi bütün komutları listeler
      await run("Kısayollar…");
      registry = await page.locator(".keys tbody tr").evaluateAll((l) => l.map((r) => ({ id: r.dataset.command, title: r.cells[0].innerText, other: r.cells[1].innerText, short: r.querySelector("input").value, key: r.querySelector(".key").innerText })));
      await calm();
      const known = new Set(registry.map((c) => c.id));
      const seen = {};
      const stray = [];
      const collect = async (where, root, some) => {
        const l = await root.evaluateAll((l) => l.map((e) => [e.dataset.command ?? "", e.innerText.trim() || e.title, e.classList.contains("into")])).then((l) => (some ? l.filter((r) => !r[2]) : l));
        need(l.length || some, `${where} boş`);
        seen[where] = (seen[where] ?? 0) + l.length;
        for (const [id, name] of l) if (!known.has(id)) stray.push(`${where}: ${name}`);
      };
      // her düğmenin menüsü, iç öbekleriyle
      const menus = async (tops) => {
        for (const b of await tops.locator("[aria-haspopup=menu]:enabled").all()) {
          await b.click();
          const m = page.locator(".menu.fixed");
          for (const s of await m.locator(".into").all()) { await s.click(); await collect("menü", m.locator("button:not(.into)")); await s.click(); }
          if (!(await m.locator(".into").count())) await collect("menü", m.locator("button:not(.into)"));
          else await collect("menü", m.locator("button"), true);
          await page.keyboard.press("Escape");
        }
      };
      await menus(page.locator(".ribbontabs")); await menus(page.locator(".explorer")); await menus(page.locator(".layers"));
      await collect("başlık", page.locator("header [data-command], header button:not([data-command]):not([aria-haspopup]):not(.shut, .quit)")); await menus(page.locator("header"));
      const tabs = page.locator(".ribbontabs [role=tab]");
      for (let i = 0; i < (await tabs.count()); i++) { await tabs.nth(i).click(); await collect("şerit", page.locator(".ribbon button:not([aria-haspopup]):not([role=tab]):not([data-later])")); await menus(page.locator(".groups")); }
      await tabs.first().click();
      await click(E + 20, N);
      await collect("bağlam çubuğu", page.locator(".quick button"));
      await calm();
      await collect("durum çubuğu", page.locator("footer button[data-command]"));
      const both = async (where, x, y) => { const m = await menu(x, y); for (const id of m.commands) if (!known.has(id)) stray.push(`${where}: ${id}`); seen["sağ tık"] = (seen["sağ tık"] ?? 0) + m.commands.length; await page.keyboard.press("Escape"); };
      await both("boş", ...(await empty()));
      await click(E + 20, N);
      await both("seçim", ...(await empty()));
      await both("tutamaç", ...(await link()).screen(E, N));
      await calm();
      need(new Set(registry.map((c) => c.id)).size === registry.length, `kimliği yinelenen var: ${registry.map((c) => c.id).filter((id, i, l) => l.indexOf(id) !== i)}`);
      need(!stray.length, `kayıtta yok: ${[...new Set(stray)].join(", ")}`);
      return { value: `kayıtta olmayan öğe 0; ${registry.length} komut; ${Object.entries(seen).map(([k, n]) => `${k} ${n}`).join(", ")}` };
    });

    await test("T2.02", "Otomatik tamamlama", async () => {
      await box.focus();
      await page.evaluate(() => {
        window.sureler = [];
        let from = 0;
        addEventListener("beforeinput", () => (from = performance.now()), true);
        // liste belgeye girdikten sonraki karede ekrandadır
        new MutationObserver(() => from && document.querySelector(".menu.suggest [role=option]") && (window.sureler.push(performance.now() - from), (from = 0))).observe(document.querySelector(".command"), { childList: true, subtree: true });
      });
      for (const c of "çdkpystobnamrgh".repeat(2)) { await page.keyboard.press("Backspace"); await frames(page); await page.keyboard.type(c); await frames(page); }
      const times = await page.evaluate(() => window.sureler);
      await calm();
      need(times.length >= 25, `ölçüm sayısı ${times.length}`);
      return { ok: Math.max(...times) <= 30, value: `en çok ${Math.max(...times).toFixed(1)} ms, %95 ${high(times).toFixed(1)} ms (${times.length} ilk harf)` };
    });

    const first = async (s) => {
      await box.fill(s);
      await frames(page, 1);
      return page.evaluate(() => document.querySelector(".menu.suggest [role=option]")?.dataset.command ?? "");
    };
    await test("T2.03", "Yazım düzeltme", async () => {
      const want = { POLYLNE: "editLine", cizgi: "editSegment", ofset: "editOffset", OTELE: "editOffset", dikdortgn: "editRect" };
      const got = {};
      for (const s of Object.keys(want)) got[s] = await first(s);
      await box.fill("");
      same(got, want, "ilk öneri");
      return { value: Object.entries(got).map(([k, v]) => `${k} → ${v}`).join(", ") };
    });

    await test("T2.04", "İki dil", async () => {
      need(registry.length, "önce T2.01");
      // geri alınacak ve yinelenecek adım olsun
      for (const y of [50, 55]) { for (const s of ["PO", `${E},${N + y}`]) await type(s); await calm(); }
      await page.keyboard.press("Control+z");
      await page.waitForTimeout(150);
      const wrong = [];
      let n = 0;
      for (const c of registry) {
        const [a, b] = [await first(c.title), await first(c.other)];
        // şimdi çalışamayan komut önerilmez (açık sekme, geri alınacak adım yok)
        if (!a && !b) continue;
        n++;
        if (a !== b || a !== c.id) wrong.push(`${c.title} (${a || "–"}) / ${c.other} (${b || "–"})`);
      }
      await box.fill("");
      need(!wrong.length, `${wrong.length} komut farklı: ${wrong.slice(0, 8).join("; ")}`);
      // araçlar gerçekten başlatılır
      const tools = registry.filter((c) => /^edit(Segment|Line|Circle|Arc|Rect|Regular|Point|Move|Copy|Offset|Trim|Extend|Mirror|Rotate|Scale|Fillet|Split|Measure|Area|Identify|Match)$/.test(c.id));
      for (const c of tools) {
        const seen = [];
        for (const name of [c.title, c.other]) { await type(name); seen.push(await prompt()); await calm(); }
        need(seen[0] && seen[0] === seen[1], `${c.title}: ${seen}`);
      }
      await clean();
      return { value: `${n} komut iki adıyla aynı kayda gider (${registry.length - n} komut o anda kapalı); ${tools.length} araç iki adıyla başlatıldı` };
    });

    await test("T2.05", "Seçenekler", async () => {
      const result = async (close) => {
        const before = await ids();
        for (const s of ["PL", `${E},${N + 50}`, "@20,0", "@0,10"]) await type(s);
        await close();
        await page.waitForTimeout(150);
        const l = (await ids()).filter((i) => !before.includes(i));
        const i = await info(l);
        const v = await outlines(l);
        return { n: l.length, closed: i.single?.closed, area: i.area, v };
      };
      need((await (async () => { for (const s of ["PL", `${E},${N + 50}`, "@20,0", "@0,10"]) await type(s); return prompt(); })()).includes("[Yay/Kapat/Geri al]"), "seçenekler istemde yok");
      const badge = await page.locator(".badge").innerText();
      need(badge.includes("Sonraki nokta"), `imleç yanında yok: ${badge}`);
      await calm();
      const a = await result(() => page.locator(".command .ask button", { hasText: "Kapat" }).click());
      const b = await result(() => type("K"));
      await clean();
      same(a, b, "tıklama ve harf");
      near(a.area, 100, 1e-9, "alan");
      return { value: `ikisi de ${a.n} kapalı çizgi, ${a.area.toFixed(3)} m², köşeler bit bit aynı` };
    });

    await test("T2.06", "Hesaplı giriş", async () => {
      await type("L");
      await type(`${E + 5},${N + 15}`);
      const l = await link();
      await page.mouse.move(...l.screen(E + 45, N + 15));
      await frames(page, 3);
      await type("12.5*2+0.3");
      await type("");
      const [id] = await added();
      const { length } = await info([id]);
      // panel alanı da işlem kabul eder
      await type("O");
      const field = page.locator("aside.edit").getByLabel("Öteleme (m)").first();
      await field.fill("3/4");
      need((await prompt()).includes("<0.75>") || (await prompt()).includes("<3/4>"), `ofset istemi: ${await prompt()}`);
      await clean();
      near(length, 25.3, 1e-9, "uzunluk");
      return { value: `${length.toFixed(9)} m` };
    });

    await test("T2.07", "Tekrar", async () => {
      await type("C");
      await type(`${E + 20},${N + 60}`);
      await type("7.5");
      need(!(await prompt()), `daire bitmedi: ${await prompt()}`);
      await calm();
      await page.keyboard.press("Enter");
      await page.waitForTimeout(100);
      need((await prompt()).startsWith("Merkez"), `Enter: ${await prompt()}`);
      await type(`${E + 60},${N + 60}`);
      need((await prompt()).includes("<7.5>"), `varsayılan: ${await prompt()}`);
      await type("");
      const l = await added();
      need(l.length === 2, `${l.length} daire`);
      const r = await Promise.all(l.map(async (i) => (await info([i])).length / 2 / Math.PI));
      await calm();
      await page.keyboard.press(" ");
      await page.waitForTimeout(100);
      need((await prompt()).startsWith("Merkez"), "Boşluk");
      await clean();
      near(r[1], 7.5, 1e-9, "yarıçap");
      return { value: `Enter ve Boşluk daireyi yeniden başlattı; boş Enter yarıçapı 7.5 aldı (ölçülen ${r[1].toFixed(6)} m)` };
    });

    await test("T2.08", "Geçmiş", async () => {
      await type("REC");
      await calm();
      const h = async () => (await page.locator(".command .log").boundingBox()).height;
      const short = await h();
      await page.keyboard.press("F2");
      await frames(page, 3);
      const tall = await h();
      await page.locator(".command .log button", { hasText: "Dikdörtgen" }).last().click();
      await page.waitForTimeout(100);
      const p = await prompt();
      await calm();
      await page.keyboard.press("F2");
      need(tall > 2 * short, `geçmiş büyümedi: ${short} → ${tall}`);
      need(p.startsWith("Köşe"), `istem: ${p}`);
      return { value: `geçmiş ${short} → ${tall} piksel; satıra tıklayınca Dikdörtgen yeniden başladı` };
    });

    await test("T2.09", "Makro", async () => {
      // beş adım: polyline, daire, seç–taşı, ölçekle, sil
      const steps = async () => {
        for (const s of ["PL", `${E},${N + 50}`, "@20,0", "@0,10*1.5", "K"]) await type(s);
        for (const s of ["C", `${E + 40},${N + 60}`, "4"]) await type(s);
        await click(E + 70, N + 20); // daire
        for (const s of ["M", `${E},${N}`, "@3.3,1/3"]) await type(s);
        await click(E + 20, N); // parsel
        for (const s of ["SC", `${E},${N}`, "1.1"]) await type(s);
        await calm();
        await click(E + 70, N); // çizgi
        await page.keyboard.press("Delete");
        await page.waitForTimeout(150);
        await calm();
      };
      const shape = async () => { const l = await ids(); return { kinds: (await info(l)).kinds, v: await outlines(l), layers: await Promise.all(l.map(async (i) => { const x = await info([i]); return [x.layer, x.length]; })) }; };
      await calm();
      const before = await shape();
      await run("Makro kaydet");
      await steps();
      const byHand = await shape();
      need(JSON.stringify(byHand) !== JSON.stringify(before), "adımlar bir şey yapmadı");
      await run("Makro kaydını bitir…");
      await page.getByRole("dialog").locator("input").first().fill("Beş adım");
      await page.keyboard.press("Enter");
      await page.getByRole("dialog").waitFor({ state: "detached" });
      await run("Kısayollar…");
      await page.getByLabel("Komut ya da tuş ara").fill("Makro: Beş adım");
      await page.getByLabel("Tuş: Makro: Beş adım", { exact: true }).click();
      await page.keyboard.press("Shift+F7");
      await frames(page, 3);
      await clean();
      same(await shape(), before, "geri alınan çizim");
      const { revision } = await edit({ cmd: "state" });
      await page.keyboard.press("Shift+F7");
      for (let k = 0; k < 60 && (await edit({ cmd: "history" })).steps.at(-1)?.cmd !== "macro"; k++) await page.waitForTimeout(50);
      const played = await shape();
      const h = await edit({ cmd: "history" });
      same(played, byHand, "oynatılan");
      await calm();
      await page.keyboard.press("Control+z");
      await page.waitForTimeout(200);
      same(await shape(), before, "tek geri alma");
      return { value: `Shift+F7'ye bağlandı; türler, katmanlar ve bütün köşeler elle yapılanla bit bit aynı; geçmişte tek adım (${h.steps.at(-1).name}), tek Ctrl+Z hepsini geri aldı`, note: `başlangıç numarası ${revision}` };
    });

    const bad = [];
    await test("T2.10", "Kısayollar", async () => {
      await clean();
      const good = [];
      const check = async (name, f) => {
        try {
          const why = await f();
          (why ? bad : good).push(why ? `${name}: ${why}` : name);
        } catch (e) { bad.push(`${name}: ${String(e.message).split("\n")[0]}`); }
        await page.locator(".dialog").count().then((n) => n && page.keyboard.press("Escape"));
        await calm();
      };
      for (const [s, title, ask] of SHORTS) {
        await check(s, async () => {
          await type(s);
          // araçta sondan ikinci satır, öteki işte son satır ya da ondan önceki
          const fresh = (await log()).slice(-3).filter((x) => x.startsWith("›")).slice(-1);
          const p = await prompt();
          if (!fresh[0]?.startsWith(`› ${title}`)) return `başlayan ${fresh[0]}`;
          if (ask && !p.startsWith(ask)) return `istem ${p}`;
          if (s === "LA") { const ok = await page.locator(".page").count(); await page.locator(".page").getByRole("button", { name: "Çizime dön" }).first().click().catch(() => {}); return ok ? "" : "ekran açılmadı"; }
          return "";
        });
      }
      // etkisiyle: seçim isteyenler
      await check("E (seçimle)", async () => { await click(E + 70, N); await type("E"); return (await ids()).length === start.length - 1 ? "" : "silmedi"; });
      await clean();
      await clean();
      await check("H (seçimle)", async () => { await click(E + 20, N); await type("H"); const l = await added(); const i = await info(l); return l.length === 1 && i.kinds.Hatch === 1 && (await outlines(l))[0].length >= 4 ? "" : JSON.stringify(i); });
      await clean();
      /** Tuşun etkisi yavaş makinede gecikir: neden kalmayana kadar, en çok 3 sn yoklar. */
      const settle = async (f) => {
        let why = await f();
        for (let k = 0; k < 30 && why; k++) { await page.waitForTimeout(100); why = await f(); }
        return why;
      };
      const key = (k, f) => check(k, async () => { await page.keyboard.press(k.replace("Ctrl", "Control")); await page.waitForTimeout(120); return settle(f); });
      const scale = async () => (await link()).scale;
      await check("Z+E", async () => { const [cx, cy] = await empty(); await page.mouse.move(cx, cy); const a = await scale(); await page.mouse.wheel(0, -600); await frames(page, 3); const b = await scale(); await type("Z"); await type("E"); await frames(page, 4); return b > a * 1.2 && Math.abs((await scale()) / a - 1) < 0.02 ? "" : `${a} → ${b} → ${await scale()}`; });
      const modes = async () => JSON.parse(await page.evaluate(() => localStorage.kipler ?? "{}"));
      const store = await page.evaluate(() => Object.keys(localStorage).find((k) => /"ortho"/.test(localStorage[k])));
      for (const [k, m] of [["F3", "snap"], ["F7", "mesh"], ["F8", "ortho"], ["F9", "grid"], ["F10", "polar"], ["F12", "tip"]]) {
        const was = await page.evaluate(([s, m]) => (s ? JSON.parse(localStorage[s])[m] : null), [store, m]);
        await key(k, async () => { const now = await page.evaluate(([s, m]) => JSON.parse(localStorage[s ?? Object.keys(localStorage).find((k) => /"ortho"/.test(localStorage[k]))])[m], [store, m]); return was === null ? (typeof now === "boolean" ? "" : "kip yok") : now === !was ? "" : `${was} → ${now}`; });
        await page.keyboard.press(k);
        await frames(page, 2);
      }
      void modes;
      const track = page.locator('footer [data-command="modeTrack"]');
      await key("F11", async () => ((await track.getAttribute("aria-pressed")) === "false" ? "" : "izleme kapanmadı"));
      await page.keyboard.press("F11");
      await check("Ctrl+1", async () => { await page.keyboard.press("Control+1"); await frames(page, 3); const n = await page.locator("aside.properties:visible").count(); await page.keyboard.press("Control+1"); await frames(page, 3); const m = await page.locator("aside.properties:visible").count(); return n === 0 && m > 0 ? "" : `panel ${n} ${m}`; });
      await key("Ctrl+A", async () => ((await count()) === start.length ? "" : `${await count()} seçili`));
      await check("Delete, Ctrl+Z, Ctrl+Y", async () => {
        await click(E + 70, N);
        for (const [k, want] of [["Delete", start.length - 1], ["Control+z", start.length], ["Control+y", start.length - 1], ["Control+z", start.length]]) {
          await page.keyboard.press(k);
          const why = await settle(async () => { const n = (await ids()).length; return n === want ? "" : `${k} sonrası ${n} nesne, beklenen ${want}`; });
          if (why) return why;
        }
        return "";
      });
      await check("Esc", async () => { await type("C"); await page.keyboard.press("Escape"); await page.waitForTimeout(80); await box.evaluate((e) => e.blur()); await page.keyboard.press("Escape"); await page.waitForTimeout(80); return (await prompt()) ? "komut sürüyor" : ""; });
      await key("Ctrl+K", async () => ((await page.locator(".palette").count()) ? "" : "arama açılmadı"));
      await check("Ctrl+S", async () => { await page.evaluate(() => (window.kayitYolu = "C:\\x\\komut.pegax")); await page.keyboard.press("Control+s"); await page.getByRole("status").getByText(/komut|Çizim dosyasını/).first().waitFor(); return ""; });
      need(!bad.length, bad.join("; "));
      return { value: `${good.length} kısayol doğru komutu başlattı` };
    });

    await test("T2.11", "Kısayol çakışması", async () => {
      await run("Kısayollar…");
      const d = page.getByRole("dialog");
      const key = d.getByLabel("Tuş: Daire", { exact: true });
      const was = await key.innerText();
      await d.getByLabel("Komut ya da tuş ara").fill("Daire");
      await key.click();
      await page.keyboard.press("F8");
      const text = await d.getByRole("alert").innerText();
      need(text.includes("F8") && text.includes("Orto"), `uyarı: ${text}`);
      need((await key.innerText()) === was, "onaysız atandı");
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/cakisma.png` });
      await d.getByRole("button", { name: "Vazgeç", exact: true }).click();
      need((await key.innerText()) === was, "vazgeçince atandı");
      await key.click();
      await page.keyboard.press("F8");
      await d.getByRole("button", { name: "Yine de ata" }).click();
      need((await key.innerText()) === "F8", "onayla atanmadı");
      await d.getByRole("button", { name: "Varsayılana dön" }).click();
      need((await key.innerText()) === was, "varsayılana dönmedi");
      await calm();
      return { value: `“${text.split("\n")[0]}”; onaysız atanmadı, onayla atandı` };
    });

    await test("T2.12", "Esc", async () => {
      for (const s of ["L", `${E},${N + 50}`, "@10,0", "@0,10", "@10,0"]) await type(s);
      await page.mouse.move(...(await link()).screen(E + 60, N + 70));
      await frames(page, 3);
      await page.locator(".stage").evaluate((e) => document.activeElement?.blur());
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
      const l = await added();
      const lengths = await Promise.all(l.map(async (i) => (await info([i])).length));
      const p = await prompt();
      await clean();
      same(lengths.map((v) => Math.round(v * 1e9) / 1e9), [10, 10, 10], "parçalar");
      need(!p, `komut sürüyor: ${p}`);
      return { value: `${l.length} parça kaldı (${lengths.map((v) => v.toFixed(3)).join(", ")} m), imleçteki yarım parça gitti` };
    });

    await test("T2.13", "Geri adım", async () => {
      for (const s of ["L", `${E},${N + 50}`, "@10,0", "@0,10"]) await type(s);
      const { revision } = await edit({ cmd: "state" });
      await box.evaluate((e) => e.blur());
      await page.keyboard.press("Control+z");
      await page.waitForTimeout(100);
      const p = await prompt();
      await type("@5,0");
      await type("");
      const l = await added();
      const v = (await Promise.all(l.map(async (i) => (await outlines([i]))[0]))).map((q) => q.at(-1).map((x, i) => Math.round((x - [E, N][i]) * 1e6) / 1e6));
      await clean();
      need(p.startsWith("Sonraki nokta"), `komut sürmüyor: ${p}`);
      same(v, [[10, 50], [15, 50]], "parça uçları");
      return { value: `son köşe geri alındı, komut sürdü; sonraki parça (10, 50) noktasından başladı`, note: `çizim değişmedi: ${revision}` };
    });

    await test("T2.14", "Şeffaf komut", async () => {
      for (const s of ["L", `${E},${N + 50}`, "@10,0"]) await type(s);
      const a = (await link()).scale;
      await page.mouse.wheel(0, -300);
      await frames(page, 3);
      await type("Z");
      const l = await link();
      const [p, q] = [l.screen(E - 5, N + 40), l.screen(E + 45, N + 65)];
      await page.mouse.click(...p);
      await page.mouse.click(...q);
      await frames(page, 4);
      const b = (await link()).scale;
      await layersOpen(page);
      await page.getByLabel("HAT katmanını aç/kapat", { exact: true }).click();
      await frames(page, 3);
      const off = await page.getByLabel("HAT katmanını aç/kapat", { exact: true }).isChecked();
      const now = await prompt();
      await type("@0,10");
      await type("");
      const n = (await added()).length;
      await page.getByLabel("HAT katmanını aç/kapat", { exact: true }).click();
      await clean();
      await run("Tümünü göster");
      need(Math.abs(b / a - 1) > 0.05 && !off, `ölçek ${a} → ${b}, katman ${off}`);
      need(now.startsWith("Sonraki nokta") && n === 2, `istem ${now}, ${n} parça`);
      return { value: `ölçek ${a.toFixed(2)} → ${b.toFixed(2)} piksel/m, HAT kapandı; komut sürdü ve ikinci parça eklendi` };
    });

    await test("T2.15", "Geçersiz girdi", async () => {
      await type("DI");
      await type(`${E},${N}`);
      const before = await prompt();
      await page.evaluate(() => { const a = Element.prototype.animate; window.yanip = 0; Element.prototype.animate = function (...x) { if (this.closest?.(".command")) window.yanip++; return a.apply(this, x); }; });
      await type("abc");
      const [after, last, flash] = [await prompt(), (await log()).at(-1), await page.evaluate(() => window.yanip)];
      await calm();
      need(before && before === after, `istem ${before} → ${after}`);
      need(last.includes("abc") && flash > 0, `uyarı ${last}, yanıp sönme ${flash}`);
      return { value: `“${last}”; istem aynı: “${after}”, kırmızı yanıp söndü` };
    });

    await test("T2.16", "Sağ tık menüleri", async () => {
      await clean();
      for (const s of ["L", "C", "A", "REC", "PO", "PL"]) { await type(s); await calm(); }
      const a = await menu(...(await empty()));
      await page.keyboard.press("Escape");
      same(a.names, ["Polyline", "Nokta", "Dikdörtgen", "Yay", "Daire", "Yapıştır", "Tümünü seç", "Sorguyla seç", "Nokta", "Yüzey", "Yol", "Kazı", "Altyapı", "Görünüm", "Ayarlar…"], "boş");
      same(a.subs.Görünüm, ["Yakınlaştır", "Kaydır", "Tümünü göster"], "görünüm");
      await page.keyboard.press("Control+a");
      await page.waitForTimeout(120);
      const b = await menu(...(await empty()));
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/sagtik.png` });
      await page.keyboard.press("Escape");
      same(b.names.slice(6, 12), ["Öteki komutlar", "Nokta", "Yüzey", "Yol", "Kazı", "Altyapı"], "modüller");
      same(b.names.slice(12), ["Kopyala", "Kes", "Sil", "Benzerini seç", "Seçimi daralt", "Yalıt", "Gizle", "Çizim sırası", "Özellikler"], "seçim");
      need(b.subs["Seçimi daralt"].length === 3 && b.subs["Çizim sırası"].length >= 4, JSON.stringify(b.subs));
      await calm();
      for (const s of ["PL", `${E},${N + 50}`, "@10,0", "@0,10"]) await type(s);
      const c = await menu(1000, 300);
      await page.keyboard.press("Escape");
      same(c.names, ["Bitir", "Son girdiyi geri al", "Yay", "Kapat", "Tek seferlik yakalama", "İptal"], "komut");
      same(c.subs["Tek seferlik yakalama"], ["Uç", "Orta", "Merkez", "Nokta", "Çeyrek", "Kesişim", "Dik", "En yakın", "Teğet", "Görünen kesişim", "Ekleme noktası", "Ağırlık merkezi", "Parsel köşesi", "Eksende km", "Yüzey kotu", "Uzantı", "Paralel"], "yakalama");
      need((await prompt()).startsWith("Sonraki nokta"), "Esc menüyü değil komutu kapattı");
      await clean();
      await click(E + 20, N);
      const g = await menu(...(await link()).screen(E, N));
      same(g.names, ["Köşeyi taşı", "Bu kenara köşe ekle", "Köşeyi sil", "Yaya çevir", "Düz çizgiye çevir"], "tutamaç");
      await g.box.locator('[data-command="grip_arc"]').click();
      await page.waitForTimeout(150);
      const bent = (await info([(await ids()).at(-1)])).area;
      // 40 m kirişli çeyrek çemberin parçası: L²/4·(π/2 − 1)
      need(Math.abs(Math.abs(bent - 1200) - 400 * (Math.PI / 2 - 1)) < 1e-6, `yay: ${bent}`);
      await clean();
      await type("LA");
      await page.locator(".page").waitFor();
      const row = page.locator(".page tr, .page [role=row]").filter({ hasText: "HAT" }).first();
      await row.click({ button: "right" });
      const m = page.locator(".menu.context");
      await m.waitFor();
      const t = await m.locator("button .name").allInnerTexts();
      await page.keyboard.press("Escape");
      await page.locator(".page").getByRole("button", { name: "Çizime dön" }).first().click();
      same(t, ["Geçerli yap", "Yalıt", "Yeniden adlandır", "Birleştir", "Ötekileri soldur", "Yalıtmayı bitir"], "katman");
      return { value: `beş menü tabloyla birebir; seçimde üstte ${b.names.slice(0, 6).join(", ")}`, note: "seçim menüsünün altında ayrıca “Öteki komutlar” öbeği var; tutamaçta “yaya çevir” denendi" };
    });

    await test("T2.17", "Shift+sağ tık", async () => {
      await type("L");
      await page.keyboard.down("Shift");
      const m = await menu(...(await empty()));
      await page.keyboard.up("Shift");
      need(m.title === "Tek seferlik yakalama" && m.names.length === 17, `${m.title}: ${m.names}`);
      // merkez: imleç dairenin çevresindeyken merkez yakalanır, uç değil
      await m.box.getByText("Merkez", { exact: true }).click();
      await click(E + 70, N + 20);
      await type("@10,0");
      await type("");
      const [id] = await added();
      const v = (await outlines([id]))[0][0];
      await clean();
      near(v[0], E + 70, 1e-9, "merkez x"); near(v[1], N + 15, 1e-9, "merkez y");
      return { value: `${m.names.join(", ")}; Merkez seçilince çizgi daire merkezinden (sapma 0) başladı` };
    });

    await test("T2.18", "Tekerlek yakınlaştırma", async () => {
      const at = [700, 380];
      const a = (await link()).world(...at);
      await page.mouse.move(...at);
      for (let k = 0; k < 20; k++) { await page.mouse.wheel(0, -100); await frames(page, 1); }
      await frames(page, 3);
      const mid = await link();
      await page.mouse.move(...at);
      for (let k = 0; k < 20; k++) { await page.mouse.wheel(0, 100); await frames(page, 1); }
      await frames(page, 3);
      const l = await link();
      const b = l.world(...at);
      const drift = Math.hypot(a[0] - b[0], a[1] - b[1]) * l.scale;
      const inner = Math.hypot(...mid.world(...at).map((v, i) => v - a[i])) * mid.scale;
      need(mid.scale / l.scale > 5, `yakınlaşmadı: ${mid.scale / l.scale}`);
      return { ok: drift < 1 && inner < 1, value: `20 içeri 20 dışarı: ${drift.toExponential(1)} piksel; en yakında ${inner.toExponential(1)} piksel (×${(mid.scale / l.scale).toFixed(1)})` };
    });

    await test("T2.19", "Orta tuş", async () => {
      await run("Tümünü göster");
      const a = await link();
      await page.mouse.move(700, 400);
      await page.mouse.down({ button: "middle" });
      await page.mouse.move(800, 450, { steps: 4 });
      await page.mouse.move(850, 470);
      await page.mouse.up({ button: "middle" });
      await frames(page, 3);
      const b = await link();
      const [p, q] = [a.world(700, 400), b.world(850, 470)];
      const slip = Math.hypot(p[0] - q[0], p[1] - q[1]) * a.scale;
      await page.waitForTimeout(600);
      await page.mouse.dblclick(700, 400, { button: "middle" });
      await frames(page, 4);
      const c = await link();
      const back = Math.hypot(...c.world(700, 400).map((v, i) => v - p[i])) * a.scale;
      return { ok: slip < 1 && back < 1, value: `(150, 70) piksel sürüklendi, imleç altındaki nokta ${slip.toExponential(1)} piksel kaydı; çift tık bütün çizime döndü (fark ${back.toExponential(1)} piksel)` };
    });
  });
}

/** Uzun hesapta ekrandaki sonuçlar soluk ve işaretlidir. */
async function outdatedTest() {
  await session({ file: "Ucgen_Model.NCZ", settings: {} }, async (o) => {
    const { page, test, run } = o;
    await test("T17.04", "Güncel değil işareti", async () => {
      await layersOpen(page);
      await page.getByRole("button", { name: "Tümünü kapat" }).click();
      const { fill } = jobs(page);
      await fill("Arazi", async (box) => {
        await box.getByLabel("Üçgenleri göster").check();
        await box.getByText("Hesaplanıyor…").waitFor({ state: "detached" });
      });
      await page.waitForTimeout(800);
      const mark = page.locator(".outdated");
      need(!(await mark.count()), "hesap bitmişken işaretli");
      const b = await o.stage();
      const clip = { x: b.x + 60, y: b.y + 60, width: b.width - 160, height: b.height - 120 };
      // zeminden ayrılan bütün piksellerin toplam farkı
      const strength = async () => { const { raw } = await pixels(page, clip, ".decor, .cursor, .badge, .outdated { visibility: hidden !important }"); let sum = 0; for (let i = 0; i < raw.length; i += 4) sum += Math.abs(raw[i] - raw[0]) + Math.abs(raw[i + 1] - raw[1]) + Math.abs(raw[i + 2] - raw[2]); return sum; };
      const full = await strength();
      await page.evaluate(() => (window.gecikme = 2500));
      let from = 0;
      await fill("Arazi", async (box) => { from = Date.now(); await box.getByLabel("Eşyükselti aralığı (m)").fill("0,5"); });
      await mark.waitFor();
      const shown = Date.now() - from;
      const faint = await strength();
      const words = await mark.innerText();
      if (process.env.EKRAN) await page.screenshot({ path: `${process.env.EKRAN}/guncel-degil.png` });
      await page.evaluate(() => (window.gecikme = 0));
      await mark.waitFor({ state: "detached" });
      await page.waitForTimeout(300);
      const after = await strength();
      need(faint / full < 0.6 && after / full > 0.8, `parlaklık ${full} → ${faint} → ${after}`);
      return { value: `hesap sürerken “${words}”, ${shown} ms sonra; sonuçların parlaklığı %${((100 * faint) / full).toFixed(0)}, bitince %${((100 * after) / full).toFixed(0)}` };
    });
  });
}

if (!only || only.startsWith("T2")) await commandTests();
if (!only || only.startsWith("T17")) await outdatedTest();
if (problems.length) console.log("sayfa hataları:", problems);
const lost = all.filter((r) => !r.ok && !r.known);
console.log(`${all.filter((r) => r.ok).length}/${all.length} geçti`);
if (lost.length || problems.length) process.exit(1);
