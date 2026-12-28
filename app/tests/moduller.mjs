/** Modül panellerinin testi; `app.test.mjs` çağırır. Açık çizim: çizim testinin kaydettiği `yeni.pegax`. */
import assert from "node:assert/strict";
import { menu } from "./ortam.mjs";
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";

export async function modules({ page, file, projectFile, readProject, writeProject, shot }) {
  const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
  const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
  const dismiss = () => page.getByRole("button", { name: "Kapat", exact: true }).click();
  const choose = menu(page);
  const button = (n) => choose(n === "Aç" ? "Aç…" : n);
  const title = (n) => page.waitForFunction((n) => document.querySelector(".files .file")?.innerText.replace(/^•\s*/, "") === n, n);
  await answer({ cevap: "Kaydetmeden devam et" });

  // pafta: önizleme, sığdırma, bölme, antet, PDF, projeye kayıt
  {
    const panel = page.getByRole("complementary", { name: "Pafta" });
    const status = panel.getByRole("status");
    await button("Pafta");
    await panel.waitFor();
    await status.getByText("1 sayfa").waitFor();
    await panel.getByRole("button", { name: "Kâğıda sığdır" }).click();
    const scale = panel.getByLabel("Ölçek 1:");
    await page.waitForFunction(() => document.querySelector(".plot [list]").value !== "1000");
    await page.waitForTimeout(300);
    assert.ok(await mark.isVisible());
    await shot("pafta");
    // geçersiz sayı dışarı çıkmaz, alandan çıkınca geri döner
    const fit = await scale.inputValue();
    await scale.fill("-5");
    assert.equal(await scale.getAttribute("aria-invalid"), "true");
    await panel.getByLabel("Proje", { exact: true }).fill("Deneme yolu");
    assert.equal(await scale.inputValue(), fit);
    // çok küçük kâğıtta çok pafta
    await panel.getByLabel("Paftalara bölme").selectOption("grid");
    await scale.fill("10");
    await panel.getByLabel("Kâğıt").selectOption("A4");
    await status.getByText(/^([2-9]|\d\d+) sayfa/).waitFor();
    await shot("pafta-bolme");
    await panel.getByLabel("Paftalara bölme").selectOption("strip");
    await status.getByText(/önce arazi panelinde yol tasarlayın/).waitFor();
    assert.ok(await panel.getByRole("button", { name: "PDF yaz…" }).isDisabled());
    await panel.getByLabel("Paftalara bölme").selectOption("one");
    await scale.fill(fit);
    await answer({ kayitYolu: "C:\\x\\plan.pdf" });
    await panel.getByRole("button", { name: "PDF yaz…" }).click();
    await page.getByRole("status").getByText(/^1 sayfa yazıldı/).waitFor();
    assert.deepEqual(await page.evaluate(() => [window.onerilen, window.gosterilen]), ["C:\\x\\yeni-plan.pdf", "C:\\x\\plan.pdf"]);
    const pdf = readFileSync(projectFile("plan.pdf"), "latin1");
    assert.ok(pdf.startsWith("%PDF-1.") && pdf.trimEnd().endsWith("%%EOF"));
    await dismiss();
    await panel.getByRole("button", { name: "En kesit" }).click();
    await status.getByText(/Basılacak görünür nesne ya da kesit yok/).waitFor();
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await button("Aç");
    await title("yeni.pegax");
    await panel.getByLabel("Proje", { exact: true }).waitFor();
    assert.equal(await panel.getByLabel("Proje", { exact: true }).inputValue(), "Deneme yolu");
    assert.equal(await mark.count(), 0);
    if (file === "sentetik.xml") {
      // yolun boy ve en kesiti
      await answer({ sonraki: `C:\\Projeler\\${file}`, kayitYolu: "C:\\x\\yol.pegax" });
      await button("Aç");
      await title(`${file} (içe aktarıldı)`);
      await button("Projeyi kaydet");
      await title("yol.pegax");
      const saved = await readProject("C:\\x\\yol.pegax");
      const pi = (x, y, r = null) => ({ x, y, r, ls: null });
      const road = { pis: [pi(465040, 4204060), pi(465162, 4204077, 150), pi(465300, 4204200)], class: "4", topo: "mountain", start: 1200 };
      saved.terrain = { layers: { 1: "Arazi & _halihazır_" }, settings: { ground: { kind: "triangles", layer: 1 }, road } };
      saved.terrainOpen = true;
      writeProject("C:\\x\\yol.pegax", saved);
      await answer({ sonraki: "C:\\x\\yol.pegax", kayitYolu: "C:\\x\\boy.pdf" });
      await button("Aç");
      await page.waitForTimeout(500);
      if (await page.getByRole("button", { name: "Kapat", exact: true }).count()) await dismiss();
      // her sekmenin kendi paneli vardır
      if (!(await panel.isVisible())) await button("Pafta");
      await panel.getByRole("button", { name: "Boy kesit" }).click();
      await status.getByText(/^1 sayfa/).waitFor();
      await panel.getByRole("button", { name: "En kesit" }).click();
      await status.getByText(/^\d+ sayfa/).waitFor();
      await panel.getByRole("button", { name: "Plan", exact: true }).click();
      await panel.getByLabel("Paftalara bölme").selectOption("strip");
      await panel.getByLabel("Ölçek 1:").fill("500");
      await status.getByText(/^[2-9] sayfa/).waitFor();
      await shot("pafta-yol");
      await answer({ sonraki: "C:\\x\\yeni.pegax" });
      await button("Aç");
      await title("yeni.pegax");
    }
    await button("Pafta");
    await panel.waitFor({ state: "hidden" });
  }

  // ölçü: liste alma ve verme, defter, dengeleme, poligon, dönüşüm
  {
    const sample = (n) => copyFileSync(new URL(`../../testdata/olcu/${n}`, import.meta.url), projectFile(n));
    ["noktalar.csv", "poligon.gsi"].forEach(sample);
    const panel = page.getByRole("complementary", { name: "Ölçü" });
    const press = (n) => panel.getByRole("button", { name: n, exact: true }).click();
    const said = (re) => page.locator(".message").getByText(re).waitFor();
    await button("Ölçü");
    await answer({ cizimYeri: "C:\\x\\noktalar.csv" });
    await press("Liste aç…");
    await panel.getByText(/4 nokta okundu.*1 satır okunamadı: 5/).waitFor();
    assert.deepEqual(await panel.locator("th select").evaluateAll((l) => l.map((x) => x.value)), ["name", "north", "east", "z", "code"]);
    await panel.getByText(/N1: yatay 2\.8 cm, düşey 4\.0 cm/).waitFor();
    await shot("olcu-liste");
    // sütun değişince okuma yenilenir: kot kaldırılır, geri konur
    await panel.getByLabel("3. sütun").selectOption("north");
    await panel.getByText(/^0 nokta okundu/).waitFor();
    assert.ok(await panel.getByRole("button", { name: "Çizime ekle" }).isDisabled());
    await panel.getByLabel("2. sütun").selectOption("north");
    await panel.getByLabel("3. sütun").selectOption("east");
    await panel.getByText(/^4 nokta okundu/).waitFor();
    await press("Çizime ekle");
    await said(/^3 nokta OLCU_NOKTA katmanına eklendi/);
    await page.getByRole("checkbox", { name: /OLCU_NOKTA/ }).waitFor();
    assert.ok(await mark.isVisible());
    await answer({ kayitYolu: "C:\\x\\liste.csv" });
    await press("Noktaları yaz…");
    await said(/nokta yazıldı/);
    assert.equal(await page.evaluate(() => window.onerilen), "C:\\x\\yeni-noktalar.txt");
    // okunan listenin biçiminde: ondalığı virgül
    assert.match(readFileSync(projectFile("liste.csv"), "utf8"), /N1;4204100,260;465200,090;101,220;ağaç\r\n/);

    // alet dosyası deftere; bilinen noktalar elle ve çizimden
    await answer({ cizimYeri: "C:\\x\\noktalar.csv" });
    await panel.getByRole("button", { name: "Dengeleme", exact: true }).click();
    await press("Alet dosyası aç…");
    await said(/tanınan bir alet dosyası değil/);
    await answer({ cizimYeri: "C:\\x\\poligon.gsi" });
    await press("Alet dosyası aç…");
    const book = panel.getByLabel("Ölçü defteri");
    await page.waitForFunction(() => document.querySelector(".survey textarea").value.includes("AGAC"));
    await book.fill(`K B 465310,5 4204120,25 112,5\nK E 465905 4204220 130\n${await book.inputValue()}`);
    await panel.getByText(/Uyuşumsuz ölçü yok/).waitFor();
    await panel.locator("td", { hasText: /^d1$/ }).waitFor();
    await press("Çizime ekle");
    await said(/^8 nokta OLCU_NOKTA/);
    await page.waitForTimeout(400);
    await shot("olcu-dengeleme");
    // yeniden ekleme yineleme yapmaz
    await press("Çizime ekle");
    await said(/^4 nokta .* 4 eski nokta değiştirildi/);
    await answer({ kayitYolu: "C:\\x\\rapor.csv" });
    await press("Rapor yaz…");
    await said(/çizelge programında/);
    assert.match(readFileSync(projectFile("rapor.csv"), "utf8"), /P1;Dengelenmiş;465140,\d{4};4203810,\d{4};/);
    // bir uzaklığa kaba hata: uyuşumsuz ölçü bulunur
    const good = await book.inputValue();
    await book.fill(good.replace(/^(D P1[^]*?\nP2 \S+ \S+) (\d+)/m, (_, a, b) => `${a} ${Number(b) + 3}`));
    await panel.getByText(/uyuşumsuz ölçü var/).waitFor();
    await book.fill("D A\nyok");
    await panel.getByText(/koordinatı bilinen nokta yok/).waitFor();
    await book.fill(good);

    await panel.getByRole("button", { name: "Poligon", exact: true }).click();
    await panel.getByLabel("Başta bakılan bilinen nokta").fill("B");
    await panel.getByLabel("Geçki noktaları (baştan sona)").fill("A P1 P3 C");
    await panel.getByText(/P1 noktasında önceki ve sonraki noktaya birlikte bakan duruş yok/).waitFor();
    await panel.getByLabel("Geçki noktaları (baştan sona)").fill("A P1 P2 P3 C");
    await panel.getByLabel("Sonda bakılan bilinen nokta").fill("E");
    await panel.getByText(/yönetmelik sınırları içinde/).waitFor();
    await panel.getByText("335.4 cc").waitFor();
    await shot("olcu-poligon");

    await panel.getByRole("button", { name: "Dönüşüm", exact: true }).click();
    await panel.getByLabel(/^Ortak noktalar/).fill("a 465000 4204000 465010 4204020\nb 465500 4204000 465510 4204020");
    await panel.getByText("1.00000000").waitFor();
    await press("Çizime uygula");
    await said(/nesne dönüştürüldü/);
    await page.keyboard.press("Escape");
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await answer({ sonraki: "C:\\x\\yeni.pegax" });
    await button("Aç");
    await title("yeni.pegax");
    await panel.getByRole("button", { name: "Dengeleme", exact: true }).click();
    assert.equal(await book.inputValue(), good);
    assert.equal(await mark.count(), 0);
    await button("Ölçü");
    await panel.waitFor({ state: "hidden" });
  }

  /** Örnek DXF'in nesnelerini açık çizime ekler. */
  const add = async (file) => {
    const g = readFileSync(new URL(`../../testdata/${file}`, import.meta.url), "ascii").trim().split("\n");
    const layers = {};
    let e = null;
    for (let i = 0; i < g.length; i += 2) {
      const [c, v] = [g[i], g[i + 1]];
      if (c === "0") e = { type: v, p: [] };
      if (c === "8") (layers[v] ??= []).push(e);
      if (c === "10" || c === "11") e.p.push([Number(v), 0, 0, 0]);
      if (c === "20" || c === "21") e.p.at(-1)[1] = Number(v);
      if (c === "70") e.closed = v === "1";
      if (c === "30") e.p.at(-1)[2] = Number(v);
      if (c === "42") e.p.at(-1)[3] = Number(v);
      if (c === "1") e.text = v;
    }
    for (const [layer, list] of Object.entries(layers)) {
      const shapes = list.map((e) => (e.type === "POINT" ? { kind: "point", p: e.p[0].slice(0, 3), name: "", code: "" } : e.type === "TEXT" ? { kind: "text", p: e.p[0].slice(0, 3), height: 3, rot: 0, text: e.text } : { kind: "path", points: e.p, closed: !!e.closed }));
      await page.evaluate((request) => window.arazi({ cmd: "edit", request }), { cmd: "add", layer, color: null, shapes });
    }
  };

  // kadastro
  {
    await add("kadastro/duzenleme.dxf");
    await button("Projeyi kaydet");
    await button("Aç");
    await page.getByRole("checkbox", { name: /^PARSEL_NO/ }).waitFor();
    const panel = page.getByRole("complementary", { name: "Kadastro" });
    const press = (n) => panel.getByRole("button", { name: n, exact: true }).click();
    // etiketin metni seçenekleri de içerir
    const pick = (n) => panel.locator("label", { hasText: new RegExp(`^${n}`) }).locator("select");
    const said = (re) => page.locator(".message").getByText(re).waitFor();
    const row = (re) => panel.getByRole("row", { name: re });
    const middle = async () => {
      const b = await page.locator(".stage").boundingBox();
      await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
    };
    await button("Kadastro");
    await pick("Parsel katmanı").selectOption("PARSEL");
    await pick("Parsel numaraları").selectOption("PARSEL_NO");
    await panel.getByText("5 parsel, toplam 23 957.08 m²").waitFor();
    await panel.getByLabel("Tapu yüzölçümleri").fill("101/1 4810,50\n101/2 7300\n9/9 1");
    await panel.getByText("1 parselde fark yanılma sınırını aşıyor.").waitFor();
    await panel.getByText("Çizimde bulunmayan parsel: 9/9").waitFor();
    await row(/^101\/3/).click();
    await shot("kadastro-liste");
    await panel.getByLabel("Tapu yüzölçümleri").fill("");

    await press("İfraz–tevhit");
    await middle();
    await row(/^101\/3-B 3\s360\.00/).waitFor();
    await pick("Ölçüt").selectOption("areas");
    await panel.getByLabel("Değerler").fill("1000 99999");
    await panel.getByText("İstenen toplam parselden büyük; parselde 6720.00 var.").waitFor();
    await panel.getByLabel("Değerler").fill("1000 2000,5");
    await row(/^101\/3-C 3\s719\.50/).waitFor();
    await shot("kadastro-ifraz");
    await press("Parseli böl");
    await said(/^101\/3 3 parçaya bölündü/);
    await pick("İşlem").selectOption("merge");
    await press("Parseller");
    await row(/^101\/3-A/).click();
    await press("İfraz–tevhit");
    await middle();
    await row(/^101\/3-A/).waitFor();
    assert.ok(await panel.getByRole("button", { name: "Birleştir" }).isDisabled());
    await press("Parseller");
    await row(/^101\/3-B/).click();
    await press("İfraz–tevhit");
    await row(/^101\/3-A/).waitFor();
    await middle();
    await row(/^101\/3-B/).waitFor();
    await press("Birleştir");
    await said(/^2 parsel birleştirildi/);

    await press("Kamulaştırma");
    await panel.getByText(/önce arazi panelinde yol tasarlayın/).waitFor();
    await pick("Kamulaştırma alanı").selectOption("KAMU");
    await panel.getByText("3 parselden toplam 1 980.00 m²").waitFor();
    await row(/^101\/2/).click();
    await shot("kadastro-kamulastirma");
    await press("Çizime ekle");
    await said(/^KAMULASTIRMA katmanına eklendi/);

    await press("18. madde");
    await pick("İmar parselleri").selectOption("IMAR");
    await pick("İmar parsel numaraları").selectOption("IMAR_NO");
    await pick("Düzenleme sınırı").selectOption("SINIR");
    await panel.getByLabel("UMUMI", { exact: true }).check();
    await panel.getByText("0.1810345").waitFor();
    await panel.getByLabel("En büyük kesinti (%)").fill("10");
    await panel.getByText(/Gereken oran 0\.1810345: sınırı aşan 1\s880\.00 m²/).waitFor();
    await panel.getByLabel("En büyük kesinti (%)").fill("45");
    await panel.getByText(/Gereken oran/).waitFor({ state: "detached" });
    await answer({ kayitYolu: "C:\\x\\dagitim.csv" });
    await press("Çizelge yaz…");
    await said(/dagitim.csv kaydedildi/);
    assert.match(readFileSync(projectFile("dagitim.csv"), "utf8"), /DOP oranı;0,1810345\r\n[^]*1\/1;2612,50;101\/1;2612,50;1\/1/);
    await press("Çizime ekle");
    await said(/^DAGITIM katmanına eklendi/);
    await panel.getByRole("row", { name: /^101\/1/ }).first().click();
    await shot("kadastro-18");
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await button("Aç");
    await title("yeni.pegax");
    await panel.getByText(/^[67] parsel, toplam/).waitFor();
    await press("18. madde");
    assert.equal(await pick("Düzenleme sınırı").inputValue(), "SINIR");
    await button("Kadastro");
    await panel.waitFor({ state: "hidden" });
  }

  // altyapı: boş çizimde örnek şebeke
  {
    await button("Yeni");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await add("altyapi/sebeke.dxf");
    await answer({ kayitYolu: "C:\\x\\sebeke.pegax", sonraki: "C:\\x\\sebeke.pegax" });
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await button("Aç");
    await title("sebeke.pegax");
    const panel = page.getByRole("complementary", { name: "Altyapı" });
    const press = (n) => panel.getByRole("button", { name: n, exact: true }).click();
    const pick = (n) => panel.locator("label", { hasText: new RegExp(`^${n}`) }).locator("select");
    const said = (re) => page.locator(".message").getByText(re).waitFor();
    const row = (re) => panel.getByRole("row", { name: re });
    await button("Altyapı");
    await pick("Boru çizgileri").selectOption("KANAL");
    await panel.getByText(/^9 bacanın zemin kotu yok/).waitFor();
    await button("Arazi");
    const terrain = page.getByRole("complementary", { name: "Arazi" });
    await terrain.locator("select").first().selectOption({ label: await terrain.locator("select").first().locator("option", { hasText: "ZEMIN" }).first().innerText() });
    await panel.getByText(/^8 boru, 432\.83 m; çıkışta 0\.00 L\/s/).waitFor();
    await button("Arazi");
    await pick("Baca adları").selectOption("KANAL_NO");
    await panel.getByLabel("Nüfus").fill("20000");
    await panel.getByLabel("Toplama alanı (ha)").fill("3");
    // 20000·100/86400·19,905/20000^0,2 + 0,3
    await panel.getByText(/çıkışta 63\.87 L\/s/).waitFor();
    await row(/^B1 9/).click();
    await page.getByRole("region", { name: /^Boy kesit: B1 – MEVCUT/ }).waitFor();
    await choose("Tümünü göster");
    await shot("altyapi-atiksu");
    await panel.getByLabel("Zemin kotu").fill("103,5");
    await row(/^B1 103\.50/).waitFor();
    await panel.getByLabel("Zemin kotu").fill("");
    await row(/^B1 99\.70/).waitFor();
    await answer({ kayitYolu: "C:\\x\\kanal.csv" });
    await press("Çizelge yaz…");
    await said(/kanal.csv kaydedildi/);
    assert.match(readFileSync(projectFile("kanal.csv"), "utf8"), /Boru;Boy \(m\);Ø;[^]*MEVCUT/);
    await answer({ kayitYolu: "C:\\x\\kanal.xml" });
    await press("LandXML yaz…");
    await said(/8 boru yazıldı/);
    await press("Planı çizime ekle");
    await said(/ATIKSU_… katmanlarına eklendi/);
    await press("Kesiti çizime ekle");
    await said(/ATIKSU_KESIT_… katmanlarına eklendi/);
    await shot("altyapi-kesit");

    await press("Yağmur suyu");
    await pick("Boru çizgileri").selectOption("YAGMUR");
    await panel.getByText(/^Yağış satırı okunamadı/).waitFor();
    await panel.getByLabel("Yağış şiddeti").fill("5 120\n10 85\n15 68");
    await pick("Havza sınırları").selectOption("HAVZA");
    await panel.getByText("1.2000 ha, ortalama akış katsayısı 0.720").waitFor();
    await shot("altyapi-yagmur");

    await press("İçme suyu");
    await pick("Boru çizgileri").selectOption("SU");
    await pick("Düğüm adları").selectOption("SU_NO");
    await panel.getByLabel("Nüfus").fill("4000");
    await panel.getByText(/^Şebekede depo yok/).waitFor();
    // 20 m'lik boru düğümlerinden ayrı tıklanabilsin
    const size = page.viewportSize();
    await page.setViewportSize({ width: 1900, height: 1000 });
    await choose("Tümünü göster");
    // çizimdeki yer, imlecin iki yerde okunan koordinatından bulunur: tuvalin boyu yazı tipine göre değişir
    const at = async (e, n) => {
      const b = await page.locator(".stage").boundingBox();
      const read = async (x, y) => {
        await page.mouse.move(b.x + x, b.y + y);
        await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
        return (await page.locator("footer output").allInnerTexts()).slice(0, 2).map((v) => Number(v.replace(/\s/g, "")));
      };
      const [w, h] = [b.width * 0.8, b.height * 0.8];
      const [p, q] = [await read(b.width - w, b.height - h), await read(w, h)];
      const along = (v, i, a, c) => a + ((v - p[i]) / (q[i] - p[i])) * (c - a);
      await page.mouse.click(b.x + along(466000 + e, 0, b.width - w, w), b.y + along(4205000 + n, 1, b.height - h, h));
    };
    await shot("altyapi-depo");
    await at(-50, 0);
    await panel.getByLabel("Depo su kotu").fill("130");
    // 4000·125·2,25/86400 = 13,02 L/s, depoya düşen payı eksik
    await panel.getByText(/^10 boru, 840\.00 m; çekilen 12\.63 L\/s/).waitFor();
    await at(210, 130);
    await panel.getByLabel("Boru yerine pompa").check();
    await row(/ pompa /).waitFor();
    await panel.getByLabel("Basma yüksekliği (m)").fill("15");
    await panel.getByLabel("Çalışma debisi (L/s)").fill("2,5");
    await row(/ pompa 0\.00 +-20\.00/).waitFor(); // uçta çeken yok: kapalı vana yükü 4/3·15
    await press("Çapları sabitle");
    await shot("altyapi-su");
    await page.setViewportSize(size);
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await button("Altyapı");
    await panel.waitFor({ state: "hidden" });
  }

  // kavşak
  {
    await button("Yeni");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await add("kavsak/yollar.dxf");
    await answer({ kayitYolu: "C:\\x\\kavsak.pegax", sonraki: "C:\\x\\kavsak.pegax" });
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    await button("Aç");
    await title("kavsak.pegax");
    const panel = page.getByRole("complementary", { name: "Kavşak" });
    const row = (re) => panel.getByRole("row", { name: re });
    // kavşak tablosu komutun seçeneğidir
    await button("Kavşak");
    await page.getByLabel("Komut satırı", { exact: true }).fill("Tablo");
    await page.keyboard.press("Enter");
    await panel.locator("label", { hasText: /^Yol eksenleri/ }).locator("select").selectOption("YOL");
    // elle: 7·60 + 7·26,5 + 2·100(1 − π/4); 7·120 − 49 + 4·100(1 − π/4)
    await row(/^K1 Eş düzey 3 648\.42/).waitFor();
    await row(/^K2 Eş düzey 4 876\.84/).waitFor();
    await row(/^K3 /).click();
    await panel.getByText(/^1\. kol kısa: köşe yayı için/).waitFor();
    await panel.getByLabel("Tür").selectOption("none");
    await row(/^K3 Düzenleme/).waitFor();
    await row(/^K1 /).click();
    await panel.getByText(/104\.2 m görülmeli/).waitFor({ state: "attached" });
    await shot("kavsak-uc");
    await row(/^K2 /).click();
    await panel.getByLabel("Tür").selectOption("round");
    await panel.getByText(/^Dönen otomobilin hızı yaklaşık 22 km\/sa/).waitFor();
    await panel.getByRole("group", { name: /^2\. kol/ }).getByLabel("Sol kenar (m)").fill("5");
    await panel.getByLabel("Bu kavşağın dış yarıçapı (m)").fill("20");
    await row(/^K2 Dönel kavşak 4 .* 602\.93/).waitFor(); // π·13² + 4·3·12/2
    await shot("kavsak-donel");
    await answer({ kayitYolu: "C:\\x\\kavsak.csv" });
    await panel.getByRole("button", { name: "Çizelge yaz…" }).click();
    await page.locator(".message").getByText(/kavsak.csv kaydedildi/).waitFor();
    assert.match(readFileSync(projectFile("kavsak.csv"), "utf8"), /K1;Eş düzey;466100,000;4205000,000;648,42;0,00/);
    await panel.getByRole("button", { name: "Çizime ekle" }).click();
    await page.locator(".message").getByText(/KAVSAK_… katmanlarına eklendi/).waitFor();
    await button("Projeyi kaydet");
    await page.waitForFunction(() => !document.querySelector(".dirty"));
    // ayarlar projeden geri gelir
    await button("Aç");
    await panel.getByText(/^Kavşağa tıklayınca türü/).waitFor(); // panel baştan kuruldu, seçim yok
    await row(/^K2 Dönel kavşak 4 .* 602\.93/).waitFor();
    await panel.getByRole("button", { name: "Kavşak panelini kapat" }).click();
    await panel.waitFor({ state: "hidden" });
  }
}
