/**
 * Ölçü, kadastro, altyapı ve kavşak komutları uçtan uca: ayar kutusu, akış, sonuç penceresi, çizime yazma, dosya.
 * Beklenen sayılar üreteçlerden (`referans/sentetik_*.py`) elle bulunur. Kullanım: node tests/moduller.mjs [olcu|kadastro|altyapi|kavsak]
 */
import { copyFileSync, readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { jobs, props } from "./kutu.mjs";
import { all, only, problems, same, session } from "./oturum.mjs";

/** Oturumun modül testlerinde kullandığı eller. */
function hands(o) {
  const { page, env, type, prompt } = o;
  const j = jobs(page);
  const until = async (f, what) => { let v; for (let k = 0; k < 120; k++) { if ((v = await f().catch(() => null))) return v; await page.waitForTimeout(60); } throw new Error(`${what}; istem: ${await prompt()}; son: ${(await page.locator(".command .log > *").allInnerTexts()).slice(-3).join(" | ")}`); };
  const h = {
    ...j, until,
    answer: (v) => page.evaluate((v) => Object.assign(window, v), v),
    /** İstem gelince yanıtı yazılır. */
    say: async (ask, v) => { await until(async () => (await prompt()).includes(ask), `“${ask}” sorulmadı`); await type(v); },
    asked: (ask) => until(async () => (await prompt()).includes(ask), `“${ask}” sorulmadı`),
    said: (re) => until(async () => (await page.locator(".command .log > *").allInnerTexts()).some((l) => re.test(l)), `yazılmadı: ${re}`),
    /** Komutu çalıştırıp sonuç penceresini bekler. */
    result: async (title) => { await j.box.filter({ has: page.locator(".result") }).waitFor({ timeout: 15000 }); if (title) same(await j.box.getAttribute("aria-label"), title, "pencere"); },
    row: (re) => j.box.getByRole("row", { name: re }).first(),
    text: (re) => j.box.getByText(re).first(),
    // etiketin metni seçenekleri de içerir
    select: (label, v) => j.box.locator("label", { hasText: new RegExp(`^${label}`) }).locator("select").first().selectOption(v),
    csv: async (file) => {
      await h.answer({ kayitYolu: `C:\\x\\${file}` });
      await j.box.getByRole("button", { name: "Dışa aktar…" }).click();
      return until(async () => readFileSync(env.projectFile(file), "utf8"), `${file} yazılmadı`);
    },
    /** Katmandaki nesne sayısı; yoksa 0. */
    layer: async (name) => { const ids = await o.ids(); const info = ids.length ? await o.info(ids) : null; return info?.layers?.[name] ?? 0; },
    /** Kaydedip yeniden açar. */
    reopen: async (file) => {
      await h.answer({ kayitYolu: `C:\\x\\${file}`, sonraki: `C:\\x\\${file}`, cevap: "Kaydetmeden devam et" });
      await o.calm();
      await page.keyboard.press("Control+s");
      await page.waitForFunction(() => !document.querySelector(".dirty"));
      return env.ask({ cmd: "projectRead", path: env.projectFile(file) }).catch(() => null);
    },
  };
  return h;
}
const sections = {
  olcu: async (o, h) => {
    const { page, env, type, test } = o;
    const { open, ok, box, say, said, result, row, text, answer, until } = h;
    for (const n of ["noktalar.csv", "poligon.gsi"]) copyFileSync(new URL(`../../testdata/olcu/${n}`, import.meta.url), env.projectFile(n));
    const book = box.getByLabel("Ölçü defteri");
    const write = async (v) => { await open("Ölçü"); await book.fill(v); await ok(); };
    let good = "";
    await test("M.01", "Alet dosyası deftere, dengeleme, çizime ekleme, rapor", async () => {
      await answer({ cizimYeri: "C:\\x\\noktalar.csv" });
      await open("Ölçü");
      await box.getByRole("button", { name: "Alet dosyası aç…" }).click();
      await page.locator(".message").getByText(/tanınan bir alet dosyası değil/).waitFor();
      await answer({ cizimYeri: "C:\\x\\poligon.gsi" });
      await box.getByRole("button", { name: "Alet dosyası aç…" }).click();
      await until(async () => (await book.inputValue()).includes("AGAC"), "defter dolmadı");
      good = `K B 465310,5 4204120,25 112,5\nK E 465905 4204220 130\n${await book.inputValue()}`;
      await book.fill(good);
      await ok();
      await type("Dengeleme");
      await say("Noktalar çizime eklensin mi", "");
      await said(/^8 nokta OLCU_NOKTA/);
      await result("Dengeleme");
      await text(/Uyuşumsuz ölçü yok/).waitFor();
      await row(/^d1 /).waitFor();
      const report = await h.csv("rapor.csv");
      need(/P1;[^;]+;465140,\d+;4203810,\d+;/.test(report), report.slice(-900));
      // yeniden ekleme yineleme yapmaz
      await type("Dengeleme");
      await say("Noktalar çizime eklensin mi", "");
      await said(/^4 nokta .* 4 eski nokta değiştirildi/);
      await result();
      return { value: "8 nokta eklendi; ikinci kez 4'ü yenilendi, yineleme yok" };
    });
    await test("M.02", "Kaba hata bulunur, eksik defter söylenir", async () => {
      await write(good.replace(/^(D P1[^]*?\nP2 \S+ \S+) (\d+)/m, (_, a, b) => `${a} ${Number(b) + 3}`));
      await type("Dengeleme"); await say("Noktalar çizime eklensin mi", "Hayır"); await result();
      await text(/uyuşumsuz ölçü var/).waitFor();
      await write("D A\nyok");
      await type("Dengeleme");
      await said(/koordinatı bilinen nokta yok/);
      return { value: "3 m'lik hata işaretlendi" };
    });
    await test("M.03", "Poligon: geçki, kapanma, yönetmelik sınırı", async () => {
      await write(good);
      const route = async (points, ahead) => {
        await type("Poligon hesabı");
        await say("Geçki noktaları", points); await say("Başta bakılan", "B"); await say("Sonda bakılan", ahead);
      };
      await route("A P1 P3 C", "E");
      await said(/P1 noktasında önceki ve sonraki noktaya birlikte bakan duruş yok/);
      await route("A P1 P2 P3 C", "E");
      await say("Noktalar çizime eklensin mi", "Hayır"); await result();
      await text(/yönetmelik sınırları içinde/).waitFor();
      await text(/335\.4 cc/).waitFor();
      return { value: "açı kapanması 335.4 cc" };
    });
    await test("M.04", "Dönüşüm ve aplikasyon listesi", async () => {
      await write(good);
      await type("Dengeleme"); await say("Noktalar çizime eklensin mi", ""); await result();
      const before = (await o.info([(await o.ids()).at(-1)])).single.vertices[0];
      await open("Dönüştür", "editTransform");
      await box.getByLabel(/^Ortak noktalar/).fill("a 465000 4204000 465010 4204020\nb 465500 4204000 465510 4204020");
      await text("1.00000000").waitFor();
      await ok();
      const after = (await o.info([(await o.ids()).at(-1)])).single.vertices[0];
      need(Math.hypot(after[0] - before[0] - 10, after[1] - before[1] - 20) < 1e-6, `${before} → ${after}`);
      await answer({ kayitYolu: "C:\\x\\liste.csv" });
      await open("Aplikasyon");
      await h.select("Ayraç", { label: "Noktalı virgül" });
      await ok();
      const list = readFileSync(env.projectFile("liste.csv"), "utf8");
      need(/^\ufeff?P1;\d+[.,]\d{3};\d+[.,]\d{3};/m.test(list), list.slice(0, 200));
      return { value: "10 m doğu, 20 m kuzey; liste yazıldı" };
    });
  },

  kadastro: async (o, h) => {
    const { page, env, type, click, test } = o;
    const { fill, box, say, said, result, text, select, close } = h;
    const settings = (f = async () => {}) => fill("Parsel ayarları", async () => { await select("Parsel katmanı", "PARSEL"); await select("Parsel numaraları", "PARSEL_NO"); await f(); });
    await test("M.11", "Parsel listesi ve yanılma sınırı", async () => {
      await settings(() => box.getByLabel("Tapu yüzölçümleri").fill("101/1 4810,50\n101/2 7300\n9/9 1"));
      await type("Parsel listesi"); await result("Parsel listesi");
      await text("5 parsel, toplam 23 957.08 m²").waitFor();
      await text("1 parselde fark yanılma sınırını aşıyor.").waitFor();
      await text("Çizimde bulunmayan parsel: 9/9").waitFor();
      return { value: "5 parsel, 23 957.08 m²" };
    });
    const split = async (by, sizes) => {
      await type("Parsel ayır (ifraz)");
      await say("Bölme", ""); await say("Ölçüt", by); await say("Değerler", sizes);
      await h.asked("Parselin içine"); await click(60, 66);
    };
    await test("M.12", "İfraz ve tevhit", async () => {
      await settings();
      await split("Alanlar (m²)", "1000 99999");
      await said(/İstenen toplam parselden büyük; parselde 6720.00 var/);
      await split("Alanlar (m²)", "1000 2000,5");
      await say("3 parçaya ayrılsın mı", "");
      await said(/^101\/3 3 parçaya bölündü/);
      await type("Parsel listesi"); await result();
      const areas = (await box.getByRole("row").allInnerTexts()).filter((r) => r.startsWith("101/3-")).map((r) => r.split("\t")[1]);
      same(areas.map((v) => v.replace(/\s/g, " ")), ["1 000.00", "2 000.50", "3 719.50"], "alanlar");
      await close();
      await type("Parsel birleştir (tevhit)");
      // parçalar cepheye dik: A solda 1000/56 m, B onun yanında 2000,5/56 m
      await h.asked("parsel"); await click(9, 80); await click(30, 80); await h.asked("2 parsel"); await type("");
      await said(/^2 parsel birleştirildi/);
      await type("Parsel listesi"); await result();
      await text("6 parsel, toplam 23 957.08 m²").waitFor();
      return { value: "1000 + 2000.50 + 3719.50; birleşince 6 parsel" };
    });
    await test("M.13", "Kamulaştırma", async () => {
      await settings();
      await type("Parselden kamulaştırma");
      await h.asked("Kamulaştırma sınırının"); await click(100, 30);
      await say("Çizileceği katman", "");
      await said(/^KAMULASTIRMA katmanına eklendi/);
      await result("Parselden kamulaştırma");
      await text("3 parselden toplam 1 980.00 m²").waitFor();
      return { value: "3 parselden 1 980.00 m²" };
    });
    await test("M.14", "18. madde: oran, sınır, dağıtım cetveli", async () => {
      await settings(() => box.getByLabel("Tapu yüzölçümleri").fill(""));
      const arrange = (limit) => fill("18. madde ayarları", async () => {
        await select("İmar parselleri", "IMAR"); await select("İmar parsel numaraları", "IMAR_NO"); await select("Düzenleme sınırı", "SINIR");
        const ours = box.getByLabel("UMUMI", { exact: true });
        if (!(await ours.isVisible())) await box.locator("summary").first().click();
        await ours.check();
        await box.getByLabel("En büyük kesinti (%)").fill(limit);
      });
      await arrange("10");
      await type("Dağıtım cetveli"); await say("Çizileceği katman", "Çizme"); await result("Dağıtım cetveli");
      await text(/Gereken oran 0\.1810345: sınırı aşan 1\s880\.00 m²/).waitFor();
      await close();
      await arrange("45");
      await type("Dağıtım cetveli"); await say("Çizileceği katman", ""); await said(/^DAGITIM katmanına eklendi/); await result();
      same(await box.getByText(/Gereken oran/).count(), 0, "sınır aşılmadı");
      const sheet = await h.csv("dagitim.csv");
      need(/0,1810345/.test(sheet) && /1\/1;2612,50;101\/1;2612,50;1\/1/.test(sheet), sheet);
      return { value: "DOP 0.1810345; 1/1 parseli 101/1'e bütün" };
    });
  },

  altyapi: async (o, h) => {
    const { env, type, click, test, page } = o;
    const { fill, box, say, said, result, row, text, select, close, answer } = h;
    const { set } = props(page);
    const tab = (name) => box.getByRole("button", { name, exact: true }).click();
    const sewer = (more = async () => {}) => fill("Altyapı", async () => {
      await tab("Atıksu"); await select("Boru çizgileri", "KANAL"); await select("Baca adları", "KANAL_NO");
      await box.getByLabel("Nüfus").fill("20000"); await box.getByLabel("Toplama alanı (ha)").fill("3"); await more();
    });
    const ground = async () => { await fill("Arazi", async () => { const s = box.locator("select").first(); await s.selectOption({ label: await s.locator("option", { hasText: "ZEMIN" }).first().innerText() }); }); };
    /** Birden çok hat varken türü sorulur. */
    const kind = async (name) => { for (let k = 0; k < 20; k++) { if ((await o.prompt()).includes("Hat türü")) return type(name); await page.waitForTimeout(50); } };
    await test("M.21", "Atıksu: zeminsiz baca söylenir, debi tebliğden", async () => {
      await sewer();
      await type("Şebeke raporu");
      await said(/9 bacanın zemin kotu yok/);
      await ground();
      await type("Şebeke raporu"); await result("Şebeke raporu");
      // 20000·100/86400·19,905/20000^0,2 + 0,3
      await text(/^8 boru, 432\.83 m; çıkışta 63\.87 L\/s/).waitFor();
      await row(/^B1 99\.70/).waitFor();
      const sheet = await h.csv("kanal.csv");
      need(/Ø[^]*MEVCUT/.test(sheet), sheet.slice(0, 400));
      return { value: "8 boru, 432.83 m, 63.87 L/s" };
    });
    await test("M.22", "Bacaya kot, çizime işleme, LandXML", async () => {
      await sewer(); await ground();
      await type("Şebeke raporu"); await result(); await close();
      await click(0, 60);
      await set("Zemin kotu", "103,5");
      await type("Şebeke raporu"); await result(); await row(/^B1 103\.50/).waitFor(); await close();
      await answer({ kayitYolu: "C:\\x\\kanal.xml" });
      await type("Boru ağını kaydet (LandXML)"); await said(/8 boru yazıldı/);
      need(readFileSync(env.projectFile("kanal.xml"), "utf8").includes("<PipeNetwork"), "LandXML");
      await type("Altyapıyı çizime işle"); await say("Ne çizilsin", "Plan"); await said(/ATIKSU_… katmanlarına eklendi/);
      await type("Altyapıyı çizime işle"); await say("Ne çizilsin", "Profil"); await h.asked("baca"); await click(0, 60); await h.asked("yer"); await click(0, -60);
      await said(/ATIKSU_… katmanlarına eklendi/);
      return { value: "elle kot, plan, boy kesit, LandXML" };
    });
    await test("M.23", "Yağmur suyu: havza ve yağış", async () => {
      await ground();
      await fill("Altyapı", async () => {
        await tab("Yağmur suyu"); await select("Boru çizgileri", "YAGMUR"); await select("Havza sınırları", "HAVZA");
        await box.getByLabel("Yağış şiddeti").fill("5 120\n10 85\n15 68");
      });
      await type("Şebeke raporu"); await kind("Yağmur suyu"); await result();
      await text("1.2000 ha, ortalama akış katsayısı 0.720").waitFor();
      return { value: "1.2000 ha, 0.720" };
    });
    await test("M.24", "İçme suyu: depo, çekilen debi, pompa", async () => {
      await ground();
      await fill("Altyapı", async () => { await tab("İçme suyu"); await select("Boru çizgileri", "SU"); await select("Düğüm adları", "SU_NO"); await box.getByLabel("Nüfus").fill("4000"); });
      await type("Şebeke raporu"); await kind("İçme suyu"); await said(/Şebekede depo yok/);
      await click(-50, 0); await set("Deponun su kotu", "130");
      await type("Şebeke raporu"); await kind("İçme suyu"); await result();
      // 4000·125·2,25/86400 = 13,02 L/s, depoya düşen payı eksik
      await text(/^10 boru, 840\.00 m; çekilen 12\.63 L\/s/).waitFor(); await close();
      // sağ tık boruyu, altındaki çizgiden önce seçer
      await o.menu(210, 130); await page.keyboard.press("Escape");
      await set("Boru yerine pompa", { label: "Açık" });
      await set("Basma yüksekliği (m)", "15"); await set("Çalışma debisi (L/s)", "2,5");
      await type("Şebeke raporu"); await kind("İçme suyu"); await result();
      await row(/pompa/).waitFor(); await close(); // uçta çeken yok
      await type("Çapları sabitle"); await kind("İçme suyu"); await said(/çap/i);
      return { value: "10 boru, 12.63 L/s" };
    });
  },

  kavsak: async (o, h) => {
    const { type, click, test, page } = o;
    const { fill, box, say, said, result, row, select, close } = h;
    await test("M.31", "Üç kavşak: alan, engel, dönel", async () => {
      await fill("Kavşak ayarları", () => select("Yol eksenleri", "YOL"));
      await type("Kavşak çizelgesi"); await result("Kavşak çizelgesi");
      // elle: 7·60 + 7·26,5 + 2·100(1 − π/4); 7·120 − 49 + 4·100(1 − π/4)
      await row(/^K1 Eş düzey .* 648\.42/).waitFor();
      await row(/^K2 Eş düzey .* 876\.84/).waitFor();
      await row(/^K3 .*kol kısa: köşe yayı için/).waitFor();
      const sheet = await h.csv("kavsak.csv");
      need(/K1;Eş düzey;466100,000;4205000,000;3;648,42;0,00/.test(sheet), sheet);
      await close();
      await type("Kavşakları çizime işle"); await say("katman", "");
      await said(/KAVSAK_… katmanlarına eklendi/);
      return { value: "648.42 ve 876.84 m²; kısa kol söylendi" };
    });
    await test("M.32", "Özellikler'den dönel kavşak ve kaldırılan kavşak", async () => {
      await fill("Kavşak ayarları", () => select("Yol eksenleri", "YOL"));
      const p = props(page);
      await click(400, 0); await p.set("Tür", "none");
      await click(250, 0);
      await p.set("Tür", "round"); await p.field("Bu kavşağın dış yarıçapı (m)").waitFor();
      need(/otomobil|km\/sa/.test(await p.side.innerText()), "dönüş hızı");
      await p.set("Sol kenar (m)", "5", 1); await p.set("Bu kavşağın dış yarıçapı (m)", "20");
      await type("Kavşak çizelgesi"); await result();
      await row(/^K2 Dönel kavşak .* 602\.93/).waitFor(); // π·13² + 4·3·12/2
      await row(/^K3 Düzenleme/).waitFor();
      await close();
      await page.keyboard.press("Control+z"); await type("Kavşak çizelgesi"); await result();
      same(await box.getByRole("row", { name: /602\.93/ }).count(), 0, "geri alma");
      return { value: "602.93 m²; son değer tek adımda geri alındı" };
    });
  },
};
const files = { olcu: ["kadastro/duzenleme.dxf", [465000, 4204000], [300, 0, 5000]], kadastro: ["kadastro/duzenleme.dxf", [465000, 4204000], [100, 60, 1100]], altyapi: ["altyapi/sebeke.dxf", [466000, 4205000], [70, 45, 1600]], kavsak: ["kavsak/yollar.dxf", [466000, 4205000], [250, 0, 1500]] };
for (const [name, f] of Object.entries(sections)) {
  if (only && only !== name && !only.startsWith("M.")) continue;
  const [file, base, view] = files[name];
  await session({ file, base }, async (o) => { await o.see(...view); await f(o, hands(o)); });
}
if (problems.length) console.log("konsol:", problems);
const bad = all.filter((r) => !r.ok).length;
console.log(`\n${all.length - bad} geçti, ${bad} kaldı`);
process.exitCode = problems.length || bad ? 1 : 0;
