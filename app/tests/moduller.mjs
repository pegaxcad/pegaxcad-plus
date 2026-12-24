/** Modül panellerinin testi; `app.test.mjs` çağırır. Açık çizim: çizim testinin kaydettiği `yeni.pegax`. */
import assert from "node:assert/strict";
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";

export async function modules({ page, file, projectFile, shot }) {
  const answer = (v) => page.evaluate((v) => Object.assign(window, v), v);
  const mark = page.getByRole("img", { name: "Kaydedilmemiş değişiklik var" });
  const dismiss = () => page.getByRole("button", { name: "Kapat", exact: true }).click();
  const button = (n) => page.getByRole("button", { name: n, exact: true }).click();
  const title = (n) => page.waitForFunction((n) => document.querySelector("header .file").innerText.replace("• ", "") === n, n);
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
      await title(file);
      await button("Projeyi kaydet");
      await title(`yol.pegax — ${file}`);
      const saved = JSON.parse(readFileSync(projectFile("yol.pegax"), "utf8"));
      const pi = (x, y, r = null) => ({ x, y, r, ls: null });
      const road = { pis: [pi(465040, 4204060), pi(465162, 4204077, 150), pi(465300, 4204200)], class: "4", topo: "mountain", start: 1200 };
      saved.terrain = { layers: { 1: "Arazi & _halihazır_" }, settings: { ground: { kind: "triangles", layer: 1 }, road } };
      saved.terrainOpen = true;
      writeFileSync(projectFile("yol.pegax"), JSON.stringify(saved));
      await answer({ sonraki: "C:\\x\\yol.pegax", kayitYolu: "C:\\x\\boy.pdf" });
      await button("Aç");
      await page.waitForTimeout(500);
      if (await page.getByRole("button", { name: "Kapat", exact: true }).count()) await dismiss();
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
    await panel.getByText(/N1: yatay 2,8 cm, düşey 4,0 cm/).waitFor();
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
    assert.match(readFileSync(projectFile("liste.csv"), "utf8"), /N1;4204100\.260;465200\.090;101\.220;ağaç\r\n/);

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
    await panel.getByText("335,4 cc").waitFor();
    await shot("olcu-poligon");

    await panel.getByRole("button", { name: "Dönüşüm", exact: true }).click();
    await panel.getByLabel(/^Ortak noktalar/).fill("a 465000 4204000 465010 4204020\nb 465500 4204000 465510 4204020");
    await panel.getByText("1,00000000").waitFor();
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

  // kadastro: örnek çizimin nesneleri açık çizime eklenir
  {
    const g = readFileSync(new URL("../../testdata/kadastro/duzenleme.dxf", import.meta.url), "ascii").trim().split("\n");
    const layers = {};
    let e = null;
    for (let i = 0; i < g.length; i += 2) {
      const [c, v] = [g[i], g[i + 1]];
      if (c === "0") e = { type: v, p: [] };
      if (c === "8") (layers[v] ??= []).push(e);
      if (c === "10" || c === "11") e.p.push([Number(v), 0, 0, 0]);
      if (c === "20" || c === "21") e.p.at(-1)[1] = Number(v);
      if (c === "42") e.p.at(-1)[3] = Number(v);
      if (c === "1") e.text = v;
    }
    for (const [layer, list] of Object.entries(layers)) {
      const shapes = list.map((e) => (e.type === "TEXT" ? { kind: "text", p: e.p[0].slice(0, 3), height: 3, rot: 0, text: e.text } : { kind: "path", points: e.p, closed: e.type === "LWPOLYLINE" }));
      await page.evaluate((request) => window.arazi({ cmd: "edit", request }), { cmd: "add", layer, color: null, shapes });
    }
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
    await panel.getByText("5 parsel, toplam 23.957,08 m²").waitFor();
    await panel.getByLabel("Tapu yüzölçümleri").fill("101/1 4810,50\n101/2 7300\n9/9 1");
    await panel.getByText("1 parselde fark yanılma sınırını aşıyor.").waitFor();
    await panel.getByText("Çizimde bulunmayan parsel: 9/9").waitFor();
    await row(/^101\/3/).click();
    await shot("kadastro-liste");
    await panel.getByLabel("Tapu yüzölçümleri").fill("");

    await press("İfraz–tevhit");
    await middle();
    await row(/^101\/3-B 3\.360,00/).waitFor();
    await pick("Ölçüt").selectOption("areas");
    await panel.getByLabel("Değerler").fill("1000 99999");
    await panel.getByText("İstenen toplam parselden büyük; parselde 6720.00 var.").waitFor();
    await panel.getByLabel("Değerler").fill("1000 2000,5");
    await row(/^101\/3-C 3\.719,50/).waitFor();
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
    await panel.getByText("3 parselden toplam 1.980,00 m²").waitFor();
    await row(/^101\/2/).click();
    await shot("kadastro-kamulastirma");
    await press("Çizime ekle");
    await said(/^KAMULASTIRMA katmanına eklendi/);

    await press("18. madde");
    await pick("İmar parselleri").selectOption("IMAR");
    await pick("İmar parsel numaraları").selectOption("IMAR_NO");
    await pick("Düzenleme sınırı").selectOption("SINIR");
    await panel.getByLabel("UMUMI", { exact: true }).check();
    await panel.getByText("0,1810345").waitFor();
    await panel.getByLabel("En büyük kesinti (%)").fill("10");
    await panel.getByText(/Gereken oran 0,1810345: sınırı aşan 1\.880,00 m²/).waitFor();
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
}
