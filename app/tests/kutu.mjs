/** Modül işlerinin iletişim kutusu ve sonuç penceresi (`src/ui/jobs.tsx`), testlerin elinden. */
import { need } from "./adim1-arac.mjs";

export const jobs = (page) => {
  const box = page.locator(".jobwin:visible");
  const line = page.getByLabel("Komut satırı", { exact: true });
  /** Komutu adıyla başlatır, penceresi gelene kadar bekler. */
  const open = async (name, id) => {
    await line.fill(name);
    await line.press("Enter");
    await (id ? page.locator(`.jobwin[data-job="${id}"]`) : box).waitFor({ timeout: 10_000 });
    need((await box.count()) === 1, `${name}: ${await box.count()} pencere`);
    return box;
  };
  // Tamam'ın işi (hesap, çizim, dosya) sürerken kutu durur
  const gone = () => box.waitFor({ state: "hidden", timeout: 30_000 });
  const ok = async () => { await box.locator("[data-ok]").click(); await gone(); };
  const cancel = async () => { await box.locator(".acts button").first().click(); await gone(); };
  const close = async () => { await box.locator("header .quit").click(); await gone(); };
  /** Kutuyu açar, doldurur, Tamam'a basar. */
  const fill = async (name, f) => { await open(name); await f(box); await ok(); };
  return { box, open, ok, cancel, close, fill };
};
/** Özellikler paletindeki değer: `Num`, `Choice` ve yalnız gösterilen satır. */
export const props = (page) => {
  const side = page.locator(".properties");
  const field = (label, k = 0) => side.getByLabel(label, { exact: true }).nth(k);
  return {
    side, field,
    row: (label, k = 0) => side.locator("dt").filter({ hasText: new RegExp(`^${label.replace(/[()/?*+.]/g, "\\$&")}$`) }).nth(k).locator("+ dd"),
    set: async (label, value, k = 0) => {
      const f = field(label, k);
      if ((await f.evaluate((e) => e.tagName)) === "SELECT") return void (await f.selectOption(value));
      await f.click();
      const input = (await f.evaluate((e) => e.tagName)) === "INPUT" ? f : side.locator("input:focus");
      await input.fill(value);
      await input.press("Enter");
    },
  };
};
