/** Nokta işlemleri, etiketler ve imleç, ekrandan: `tasarim/v3/referans/nokta`. Hesap `pegax-project/tests/noktalar.rs`'dedir. */
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { need } from "./adim1-arac.mjs";
import { all, near, problems, session } from "./oturum.mjs";

const from = (n) => new URL(`../../tasarim/v3/referans/nokta/${n}`, import.meta.url);
const csv = (n) => readFileSync(from(n), "utf8").trim().split(/\r?\n/).slice(1).map((l) => l.split(","));
const [raw, want] = [csv("ham.csv"), csv("beklenen.csv")];
const MANY = 100_000;

await session({ file: "kadastro/duzenleme.dxf", viewport: { width: 1680, height: 1000 }, plain: true }, async ({ page, test, type, env, calm, screen }) => {
  const panel = page.locator(".jobwin .points");
  const table = page.locator(".pointtable");
  const list = async () => (await env.ask({ cmd: "task", task: { module: "points", job: { do: "list", visible: Array(40).fill(true) } } }));
  const until = async (f, what) => { let v; for (let k = 0; k < 100; k++) { if ((v = await f().catch(() => null))) return v; await page.waitForTimeout(80); } throw new Error(what); };
  const bring = async (name, file) => {
    if (file) copyFileSync(file, env.projectFile(`C:\\x\\${name}`));
    await page.evaluate((p) => (window.cizimYeri = p), `C:\\x\\${name}`);
    await type("Nokta / GNSS içe aktar");
    await page.getByRole("button", { name: "Dosya seç…" }).click();
    await page.getByRole("heading", { name: "Kontrol", exact: true }).waitFor({ timeout: 30000 });
  };
  const put = async (name) => {
    await page.getByRole("button", { name: /noktayı içe aktar$/ }).last().click();
    await until(async () => (await list()).length >= name, "alınmadı");
    await calm();
  };
  const step = async (name, fields = {}) => {
    await panel.getByRole("button", { name: "+ İşlem ekle" }).click();
    await panel.getByRole("group", { name: "İşlem ekle" }).getByRole("button", { name, exact: true }).click();
    const card = panel.locator(".steps > *, .cards > *").last();
    for (const [k, v] of Object.entries(fields)) {
      const box = card.getByLabel(k, { exact: k !== "Sıra" });
      if ((await box.evaluate((e) => e.tagName)) === "SELECT") await box.selectOption({ label: v });
      else await box.fill(v), await box.press("Tab");
    }
  };

  await test("N.01", "Ters sütunda tek tıkla takas", async () => {
    await bring("ham.csv", from("ham.csv"));
    await page.locator(".warning").getByRole("button", { name: "Takas et" }).click();
    await until(async () => !(await page.getByText("Doğu ile kuzey yer değiştirmiş olabilir").count()), "uyarı kalktı mı");
    await page.getByRole("button", { name: "Vazgeç" }).first().click();
    return { value: "uyarı kalktı" };
  });

  await test("N.02", "Toplu işlem: beklenen.csv, 1 mm", async () => {
    await bring("ham.csv");
    await put(raw.length);
    await type("Nokta tablosu");
    await table.waitFor();
    // ara vermeden: tablonun seçimi, plandan geç dönen yankıyla eskiye dönmez
    await page.evaluate(async (names) => {
      const row = (n) => [...document.querySelectorAll("tr[data-id]")].find((r) => r.querySelector("td span, td").textContent.trim() === n);
      for (const [i, n] of names.entries()) row(n).dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: i > 0 })), await new Promise((r) => requestAnimationFrame(r));
    }, want.map((w) => w[0]));
    await type("Toplu nokta işlemi");
    await step("Y ile X'i değiştir");
    await step("Noktaları ötele", { "ΔY, doğuya (m)": "0.120", "ΔX, kuzeye (m)": "-0.085" });
    await step("Ekle, çıkar", { "Fark (m)": "1.250" });
    await step("Yeniden numarala", { "Önek": "P.", "Başlangıç": "101", "Sıra": "listedeki" });
    await page.waitForTimeout(500);
    await screen("23-nokta-islemleri");
    await screen("25-nokta-gorunum-menuleri", { menus: true });
    await panel.getByText("56 noktaya uygula").waitFor();
    await page.locator(".jobwin [data-ok]").click();
    const now = await until(async () => { const l = await list(); return l.some((r) => r[1] === "P.101") && l; }, "uygulanmadı");
    for (const w of want) {
      const r = now.find((h) => h[1] === w[1]);
      need(r, `${w[1]} yok`);
      near(r.slice(2, 5), w.slice(2, 5).map(Number), 0.0017, w[1]);
    }
    await calm();
    await page.keyboard.press("Control+z");
    await until(async () => (await list()).some((r) => r[1] === raw[0][0]), "tek adımda geri alınmadı");
    return { value: `${want.length} nokta, tek geri alma` };
  });

  await test("N.03", "Çakışan ad uygulanmaz, listelenir", async () => {
    await bring("ham.csv");
    await put(raw.length);
    await type("Nokta tablosu");
    await table.locator("tbody tr[data-id]").first().click();
    await type("Toplu nokta işlemi");
        await step("Yeniden numarala", { "Önek": "", "Başlangıç": "7", "Sıra": "listedeki" });
    const said = await panel.getByRole("alert").innerText();
    need(/7/.test(said), said);
    // Tamam uygulamaz: kutu açık, adlar yerinde kalır
    const names = JSON.stringify((await list()).map((r) => r[1]));
    await page.locator(".jobwin [data-ok]").click();
    await page.waitForTimeout(300);
    need(await panel.isVisible() && JSON.stringify((await list()).map((r) => r[1])) === names, "çakışan ad uygulandı");
    return { value: said };
  });

  await test("N.04", "Hücre yerinde değişir, sıralanır", async () => {
    await bring("ham.csv");
    await put(raw.length);
    await type("Nokta tablosu");
    const head = table.getByRole("button", { name: /^Kot/ });
    await head.click();
    const first = async () => Number((await table.locator("tbody tr[data-id]").first().locator("td").nth(3).innerText()).replace(/\s/g, ""));
    const low = Math.min(...raw.map((r) => Number(r[3])).filter((v) => v));
    await until(async () => Math.abs((await first()) - low) < 0.001, "artan sıra");
    await table.locator("tbody tr[data-id]").first().locator("td").nth(3).dblclick();
    await table.locator("td input").fill("99.5");
    await table.locator("td input").press("Enter");
    await until(async () => (await list()).some((r) => r[4] === 99.5), "yazılmadı");
    return { value: `${low} → 99.5` };
  });

  await test("N.05", `${MANY} satırlık tablo akıcı`, async () => {
    let s = "ad,Y,X,kot,kod\n";
    for (let i = 0; i < MANY; i++) s += `N${i},${486000 + (i % 400) * 5},${4205000 + Math.floor(i / 400) * 5},${(100 + (i % 97) / 10).toFixed(3)},ZM\n`;
    writeFileSync(env.projectFile("C:\\x\\cok.csv"), s);
    await bring("cok.csv");
    await put(MANY);
    await type("Nokta tablosu");
    await until(async () => (await table.locator(".panehead output").innerText()).replace(/\s/g, "") === String(MANY), "satır sayısı");
    const v = await table.locator(".box").evaluate(async (box) => {
      const frame = () => new Promise((f) => requestAnimationFrame(f));
      const times = [];
      let was = await frame();
      for (let k = 0; k < 60; k++) {
        box.scrollTop = ((k * 7919) % 100) / 100 * box.scrollHeight;
        const now = await frame();
        times.push(now - was);
        was = now;
      }
      return { times: times.sort((a, b) => a - b), rows: box.querySelectorAll("tr[data-id]").length };
    });
    need(v.rows > 5 && v.rows < 120, `${v.rows} satır çizildi`);
    need(v.times[30] < 50, `ortanca kare ${v.times[30]} ms`);
    return { value: `ortanca kare ${v.times[30].toFixed(0)} ms, ${v.rows} satır çizili` };
  });
});
console.log(`\n${all.filter((r) => r.ok).length} geçti, ${all.filter((r) => !r.ok).length} kaldı`);
for (const p of problems) console.log("sayfa hatası:", p);
process.exitCode = problems.length || all.some((r) => !r.ok) ? 1 : 0;
