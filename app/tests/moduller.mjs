/** Modül panellerinin testi; `app.test.mjs` çağırır. Açık çizim: çizim testinin kaydettiği `yeni.pegax`. */
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";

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
}
