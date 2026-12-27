/** Kazı modülü, ekrandan: `tasarim/v3/referans/kazi` sayıları panelde, cetvelde ve kesitte. Hesap `crates/pegax-project/tests/kazi.rs`'dedir. */
import { readFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { menu } from "./ortam.mjs";
import { all, near, problems, same, session } from "./oturum.mjs";

const want = JSON.parse(readFileSync(new URL("../../tasarim/v3/referans/kazi/beklenen.json", import.meta.url), "utf8"));
const num = (s) => Number(s.replace("−", "-").replace(/[^\d.-]/g, ""));

await session({ file: "kazi/bloklar.dxf" }, async ({ page, test, click, type, see, env, right, screen }) => {
  const panel = page.locator("aside.dig");
  const settled = async () => {
    await page.waitForTimeout(250);
    await page.locator('.dig .panelpage[aria-busy="false"]').waitFor({ timeout: 30000 });
    await page.waitForTimeout(50);
  };
  const row = async (name) => (await panel.locator(".digareas tr", { hasText: name }).locator("td").allInnerTexts());
  const amounts = async () => Object.fromEntries((await panel.locator(".stagesum > div").allInnerTexts()).map((s) => [s.split("\n")[0].trim(), num(s.split("\n").at(-1).replace("m³", ""))]));
  const field = async (label, value) => {
    const f = panel.getByLabel(label, { exact: true });
    await f.fill(value);
    await f.press("Enter");
    await f.blur();
  };
  await menu(page)("Arazi");
  await page.locator(".explorer").getByText("TIN", { exact: true }).waitFor();

  await test("K.01", "Topluca al: iki yazı, eksik yazı, yinelenen yazı", async () => {
    await type("Çizimden topluca al");
    await panel.locator('[data-page="collect"] tr[data-state]').nth(5).waitFor();
    const states = await panel.locator("tr[data-state]").evaluateAll((l) => l.map((r) => `${r.cells[0].innerText} ${r.dataset.state}`));
    same(states.sort(), ["Blok A ok", "Blok B ok", "Blok C ok", "Blok D none", "Blok E two", "Blok F ok"], "durumlar");
    await screen("21-kazi-topluca-al");
    need((await panel.innerText()).includes("1 yinelenen yazı bir kez sayıldı"), "yinelenen yazı söylenmedi");
    need(await panel.getByRole("button", { name: "Hazır 4 temeli al" }).isEnabled(), "dört temel hazır olmalı");
    await panel.locator(".callbox").getByRole("button", { name: "96.00" }).click();
    const cell = panel.getByLabel("Blok D Taban kotu");
    await cell.fill("100.1");
    await cell.press("Enter");
    await panel.getByRole("button", { name: "Hazır 6 temeli al" }).click();
    await settled();
    const alone = want.dogal_zeminden_tek_tek.motor;
    for (const [i, n] of [..."ABCDEF"].entries()) near([num((await row(`Blok ${n}`))[3])], [alone[i]], 2, `Blok ${n}`);
    return { value: "altısı da doğal zeminden referansla aynı" };
  });

  await test("K.02", "Terasman, temel, geri dolgu", async () => {
    await see(75, 45, 900);
    for (const [name, at, z] of [["Üst", [14, 45], "103.5"], ["Alt", [116, 60], "99.5"]]) {
      await type("Platform");
      await click(...at);
      await panel.locator('[data-page="area"]').waitFor();
      same(await panel.getByLabel("Ad", { exact: true }).inputValue(), `${name} platform`, "platformun adı");
      await field("Kot", z);
      await field("Şev (yatay : 1)", "1");
      await field("Dolgu şevi (yatay : 1)", "1.5");
    }
    await type("Parsel sınırını göster");
    await click(7, 7);
    await type("Kazı");
    await settled();
    const v = await amounts();
    for (const [k, w] of [["1. Terasman kazısı", want.terasman_kazi], ["1. Terasman dolgusu", want.terasman_dolgu], ["2. Temeller kazısı", want.temel_birlesik], ["3. Geri dolgu", want.geri_dolgu]]) near([v[k]], [w], w * 0.002 + 0.5, k);
    near([v["Sahadan çıkacak"]], [want.terasman_kazi - want.terasman_dolgu + want.temel_birlesik - want.geri_dolgu], 40, "çıkacak");
    await panel.getByRole("tab", { name: "2. Temeller" }).click();
    for (const n of "ABCDEF") near([num((await row(`Blok ${n}`))[3])], [want.temel_tek_tek[n]], want.temel_tek_tek[n] * 0.002, `Blok ${n}`);
    near([num((await panel.locator('[data-row="common"]').innerText()).split("sayılır")[1])], [-want.ortak_yer], 2, "ortak yer");
    return { value: Object.entries(v).map(([k, x]) => `${k} ${x}`).join(", ") };
  });

  await test("K.03", "Blok F parseli aşar; iksalı kenar tek tıkla", async () => {
    await type("Kazı");
    await settled();
    const box = panel.locator(".callbox.bad");
    await box.waitFor();
    const text = await box.innerText();
    need(text.includes("Blok F") && text.includes("doğu") && /0\.5[0-9] m/.test(text), text);
    await page.waitForFunction(() => /azalır/.test(document.querySelector(".callbox.bad")?.textContent ?? ""));
    await screen("20-kazi");
    await screen("22-kazi-menuleri", { menus: true });
    await box.getByRole("button", { name: "Bu kenarı iksalı yap" }).click();
    await settled();
    const v = await amounts();
    near([v["2. Temeller kazısı"]], [want.F_dogu_kenari_iksali_temel], 31, "iksalı temel");
    same(await panel.locator(".callbox.bad").count(), 0, "uyarı kalkmadı");
    return { value: `${text.match(/0\.\d+ m/)[0]}, sonra ${v["2. Temeller kazısı"]} m³` };
  });

  await test("K.04", "Taban kotu cetveli ve kesiti yeniler; topluca yükseltme", async () => {
    await type("Kazı");
    await settled();
    const [before, path] = [num((await row("Blok A"))[3]), await page.locator(".digchart .designline.pit").getAttribute("d")];
    await type("Yükselt, alçalt");
    await panel.getByRole("checkbox", { name: "Blok A" }).check();
    await panel.getByRole("checkbox", { name: "Blok C" }).check();
    await field("Değer (m)", "-1");
    await panel.getByRole("button", { name: "Bu kadar yükselt" }).click();
    await type("Kazı");
    await settled();
    const r = await row("Blok A");
    near([num(r[2])], [4.6], 0.02, "derinlik");
    need(num(r[3]) > before + 500, `hacim: ${before} → ${r[3]}`);
    need((await page.locator(".digchart .designline.pit").getAttribute("d")) !== path, "kesit yenilenmedi");
    await type("Yükselt, alçalt");
    await field("Değer (m)", "1");
    await panel.getByRole("button", { name: "Bu kadar yükselt" }).click();
    await type("Kazı");
    await settled();
    near([num((await row("Blok A"))[3])], [before], 1, "geri gelince");
    return { value: `Blok A ${before} → ${r[3]} m³` };
  });

  await test("K.05", "Kenara göre şev, rampa, kural takımı", async () => {
    await type("Kazı");
    await settled();
    const cut = async () => (await settled(), (await amounts())["2. Temeller kazısı"]);
    const first = await cut();
    await panel.locator(".digareas tr", { hasText: "Blok B" }).click();
    await type("Kenar düzenle");
    await panel.locator(".grid tbody tr").first().click();
    await panel.locator(".digedge select").selectOption("own");
    await panel.locator(".digedge").getByLabel("Şev (yatay : 1)").fill("1.5");
    await type("Kazı");
    const second = await cut();
    need(second > first + 50, `kenar şevi: ${first} → ${second}`);
    await type("Rampa");
    await panel.locator(".grid tbody tr").nth(2).click();
    await panel.getByRole("button", { name: "Bu kenardan rampa indir" }).click();
    await type("Kazı");
    const third = await cut();
    need(third > second + 50, `rampa: ${second} → ${third}`);
    await type("Kenar düzenle");
    await panel.getByRole("button", { name: "Rampayı kaldır" }).click();
    await panel.locator(".grid tbody tr").first().click();
    await panel.locator(".digedge select").selectOption("same");
    await type("Kazı");
    near([await cut()], [first], 1, "eski haline dönünce");
    await panel.locator(".digareas tr", { hasText: "Blok B" }).click();
    await panel.getByRole("button", { name: "Alanı düzenle" }).click();
    await field("Palye yüksekliği (m)", "1.5");
    await field("Palye eni (m)", "1");
    await type("Kazı");
    const bench = await cut();
    need(bench > first + 100, `palye: ${first} → ${bench}`);
    await panel.locator(".digareas tr", { hasText: "Blok B" }).click();
    await panel.getByRole("button", { name: "Alanı düzenle" }).click();
    await field("Palye yüksekliği (m)", "0");
    await type("Kazı");
    near([await cut()], [first], 1, "palyesiz");
    return { value: `kenar ${second}, rampa ${third}, palye ${bench}` };
  });

  await test("K.06", "Cetvel, çizime işleme, aplikasyon ve sade model", async () => {
    await type("Kazı");
    await settled();
    await type("Kübaj");
    await settled();
    const table = await panel.locator(".grid tbody tr").allInnerTexts();
    need(table.length >= 14 && table.some((r) => r.startsWith("Ortak yer")) && table.some((r) => r.startsWith("Yapı")), table.join("\n"));
    const names = async () => (await env.ask({ cmd: "layerList" }).catch(() => null)) ?? [];
    await panel.getByRole("button", { name: "Çizime işle" }).click();
    await page.locator(".message", { hasText: "KAZI" }).waitFor();
    await type("Aplikasyon");
    await panel.getByRole("button", { name: "Çizime ekle" }).first().click();
    await page.locator(".message", { hasText: "KAZI_APLIKASYON" }).waitFor({ timeout: 20000 });
    await panel.getByRole("button", { name: "Çizime ekle" }).nth(1).click();
    await page.locator(".message", { hasText: "üçgenden" }).waitFor({ timeout: 30000 });
    void names;
    return { value: `${table.length} satır; ${(await page.locator(".message").innerText()).split("\n").at(-1)}` };
  });

  await test("K.08", "Sağ tık: alan ve kenar menüsü", async () => {
    await type("Kazı");
    await settled();
    let m = await right(20, 60);
    same(await m.getAttribute("aria-label"), "Kazı alanı", "alan");
    need(/^Yinele/.test(await m.locator("button").first().innerText()), "ilk satır");
    await page.keyboard.press("Escape");
    m = await right(27, 48);
    same(await m.getAttribute("aria-label"), "Kazı kenarı", "kenar");
    await m.getByRole("menuitem", { name: "İksalı dik kenar" }).click();
    await panel.locator('[data-page="edges"]').waitFor();
    need(/Blok A/.test(await panel.innerText()), "Blok A seçilmedi");
    return { value: "Blok A ve güney kenarı" };
  });

  await test("K.07", "Taşıma ekranı platformlarla açılır", async () => {
    await type("Kazı");
    await settled();
    await type("Taşıma");
    await page.locator(".pad").nth(1).waitFor();
    same(await page.locator(".padname input").evaluateAll((l) => l.map((i) => i.value)), ["Üst platform", "Alt platform"], "platformlar");
    await page.locator(".workspace, .space").first().waitFor().catch(() => {});
    return { value: "Üst ve Alt" };
  });
});
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
