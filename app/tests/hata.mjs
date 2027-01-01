/**
 * Yakalanmamış hata programı kapatmaz: düşen parça yeniden kurulur, çizim, görünüm ve kaydedilmemiş iş durur, günlüğe yazılır.
 * Hata, çalışan arayüzün içine sokulur: programda sınama için ayrı kapı yoktur.
 */
import { all, problems, same, session } from "./oturum.mjs";
import { need } from "./adim1-arac.mjs";

/** `part` sınırının içindekini bir sonraki çizimde (`times` kez) düşürür. */
const bomb = (page, part, times = 1) => page.evaluate(([part, times]) => {
  const root = document.getElementById("root");
  const key = Object.keys(root).find((k) => k.startsWith("__reactContainer"));
  const find = (f) => {
    for (; f; f = f.sibling) {
      if (f.stateNode?.falls && f.memoizedProps?.part === part) return f.stateNode;
      const r = find(f.child);
      if (r) return r;
    }
    return null;
  };
  const guard = find(root[key].stateNode.current);
  if (!guard) throw new Error(`sınır yok: ${part}`);
  const { render } = guard;
  let left = times;
  const Bomb = () => { throw new Error(`deneme "AHMET YILMAZ" ${part}`); };
  guard.render = function () {
    const out = render.call(this);
    if (this.state.broken || left <= 0) return out;
    return { ...out, props: { children: { ...out, key: null, type: Bomb, props: {} } } };
  };
  const caught = guard.componentDidCatch;
  guard.componentDidCatch = function (...a) { left--; caught.apply(this, a); };
  guard.forceUpdate();
}, [part, times]);

await session({ file: "yuzey/vadi.dxf", base: [0, 0], plain: true }, async (o) => {
  const { page } = o;
  await page.evaluate(() => void (window.hataBekleniyor = true));
  const box = page.locator(".faultbox");
  const close = async () => { await box.getByRole("button", { name: "Sürdür" }).click(); await box.waitFor({ state: "detached" }); };
  const faults = () => page.evaluate(() => window.hatalar?.fault_write ?? []);
  const draw = async () => {
    const before = (await o.ids()).length;
    await o.type("L");
    await o.type("500000,4400000");
    await o.type("@30,20");
    await o.calm();
    same((await o.ids()).length, before + 1, "çizilen nesne");
  };
  const test = (id, title, f) => o.test(id, title, async () => (await f(), { value: "tamam" }));
  for (const [part, what] of [["ribbon", ".ribbon"], ["properties", "aside.edit"], ["command", ".command .ask, .command"], ["dialog", "body"], ["canvas", ".canvas canvas"]]) {
    await test(`H-${part}`, `${part} düşünce yalnız o parça yeniden kurulur`, async () => {
      await draw();
      const [ids, view, n] = [await o.ids(), await o.glance(), (await faults()).length];
      await bomb(page, part);
      await box.waitFor();
      await close();
      await page.locator(what).first().waitFor();
      same(await o.ids(), ids, "çizim");
      const now = await o.glance();
      need(Math.abs(now.scale / view.scale - 1) < 1e-6, "görünüm durmalı");
      const list = await faults();
      need(list.length === n + 1 && list.at(-1).kind.includes(part) && list.at(-1).trace, JSON.stringify(list.at(-1)));
      await draw();
    });
  }
  await test("H-app", "bütün pencere düşünce çizim ve kaydedilmemiş iş durur", async () => {
    await draw();
    const ids = await o.ids();
    const tabs = await page.locator(".files .file").count();
    need(tabs, "çizim sekmesi");
    await bomb(page, "app");
    await box.waitFor();
    await close();
    await page.locator(".ribbon").waitFor();
    await page.locator(".canvas canvas").first().waitFor();
    same(await o.ids(), ids, "çizim");
    same(await page.locator(".files .file").count(), tabs, "açık çizim sekmeleri");
    await o.calm();
    await draw();
    await page.keyboard.press("Control+z");
    await page.waitForTimeout(300);
    same(await o.ids(), ids, "geri alma çalışır");
  });
  await test("H-many", "durmadan düşen parça döngüye girmez, düğmeyle kurulur", async () => {
    await bomb(page, "ribbon", 3);
    const again = page.getByRole("button", { name: "Yeniden kur" });
    await again.waitFor();
    await close();
    await draw();
    await page.waitForTimeout(100);
    await again.click();
    await page.locator(".ribbon .items").first().waitFor();
  });
  await test("H-loose", "yakalanmamış hata ve reddedilen söz: pencere, kopya, dosya", async () => {
    await page.evaluate(() => void Promise.reject({ code: "io", detail: "C:\\Müşteri\\Ak Yapı.dwg" }));
    await box.waitFor();
    same((await faults()).at(-1).message, "kod: io", "Rust hatasının yalnız kodu yazılır");
    await close();
    await page.evaluate(() => void setTimeout(() => { throw new Error("düştü"); }));
    await box.waitFor();
    await box.getByRole("button", { name: "Hata dosyasını göster" }).click();
    await box.getByText("Hata dosyası açıldı.").waitFor();
    await box.getByRole("button", { name: "Kurtarma kopyası al" }).click();
    await box.getByText("Kopya alındı").waitFor();
    await page.keyboard.press("Escape");
    await box.waitFor({ state: "detached" });
    same(await page.evaluate(() => window.hatalar.fault_show.length), 1, "dosya");
    await page.getByLabel("Komut satırı", { exact: true }).fill("Hata dosyasını göster");
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => window.hatalar.fault_show.length === 2);
    need((await page.evaluate(() => window.hatalar.fault_command.at(-1).id)) === "faultFile", "komut kimliği günlüğe");
    need((await page.evaluate(() => window.hatalar.fault_screen.length)) >= 1, "ekran kartı");
  });
});
const bad = all.filter((r) => !r.ok);
const other = problems.filter((p) => !/deneme "AHMET|düştü|code: "?io|Object/.test(p));
console.log(`${all.length - bad.length}/${all.length}`, other.slice(0, 5));
process.exit(bad.length || other.length ? 1 : 0);
