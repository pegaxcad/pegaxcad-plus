/**
 * Üç boyutlu görünümün testi. Zemin düzlem olduğundan (z = 100 − 0,02x − 0,005y, `testdata/altyapi/sebeke.dxf`) imlecin altında
 * okunan yer ve kot birbirini doğrular. EKRAN=<klasör> verilirse ekran görüntüleri, engebeli örnekten de, oraya yazılır.
 */
import assert from "node:assert/strict";
import { join } from "node:path";
import { menu, start } from "./ortam.mjs";

const shots = process.env.EKRAN;
const [X, Y] = [466000, 4205000];
const ground = (x, y) => 100 - 0.02 * (x - X) - 0.005 * (y - Y);
const pi = (x, y, more) => ({ x, y, ...more });

async function open(file, port, terrain, modules) {
  // ince borular 1× çözünürlükte bir pikselden dardır, rengi zemine karışır
  const env = await start({ file, port, viewport: { width: 1440, height: 900 }, scale: 2 });
  const { page, ask, projectFile } = env;
  const path = "C:\\x\\uc.pegax";
  terrain.ground = (await ask({ cmd: "choices" })).find(terrain.ground).source;
  await ask({ cmd: "projectSave", path: projectFile(path), work: { crs: 5254, visible: [], terrainOpen: true, terrain, modules } });
  await page.evaluate((path) => (window.sonraki = path), path);
  await page.keyboard.press("Control+o");
  await page.locator(".explorer").getByText("TIN", { exact: true }).first().waitFor();
  await menu(page)("3B görünüm");
  const canvas = page.getByLabel("3B görünüm: arazi, yol ve borular");
  await page.locator('.solid canvas[data-ready="hazır"]').waitFor();
  const frame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const read = async () => (await frame(), (await page.locator("footer .coord output").allInnerTexts()).map((v) => Number(v.replace(/\s/g, ""))));
  /** Tuvalin renkleri: verilen renge (temadan) yakın piksel sayısı. */
  const near = async (name) => {
    await frame();
    const png = (await canvas.screenshot()).toString("base64");
    return page.evaluate(async ([b64, name]) => {
      const bmp = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
      const c = new OffscreenCanvas(bmp.width, bmp.height).getContext("2d");
      c.drawImage(bmp, 0, 0);
      const p = c.getImageData(0, 0, bmp.width, bmp.height).data;
      const n = parseInt(getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim().slice(1), 16);
      const want = [n >> 16, (n >> 8) & 255, n & 255];
      const l = Math.hypot(...want);
      let k = 0;
      // ışık yalnız parlaklığı değiştirir: renk doğrultusu karşılaştırılır
      for (let i = 0; i < p.length; i += 4) {
        const q = Math.hypot(p[i], p[i + 1], p[i + 2]);
        if (q > 60 && (p[i] * want[0] + p[i + 1] * want[1] + p[i + 2] * want[2]) / (q * l) > 0.9985) k++;
      }
      return k;
    }, [png, name]);
  };
  const shot = (n) => shots && page.screenshot({ path: join(shots, `uc-${n}.png`) });
  return { ...env, canvas, frame, read, near, shot, panel: page.getByRole("complementary", { name: "3B görünüm" }) };
}

const road = (pis, more) => ({ pis, class: "4", topo: "flat", ...more });
const plane = async (port) => {
  const terrain = {
    ground: (c) => c.layer === "ZEMIN",
    road: road([pi(X, Y + 50), pi(X + 200, Y + 50)], { start: 1000, pvis: [{ s: 1000, z: ground(X, Y + 50) + 3, l: 0 }, { s: 1200, z: ground(X + 200, Y + 50) + 3, l: 0 }] }),
  };
  const utility = { sewer: { layer: "KANAL", population: 2000, perHead: 100 } };
  const e = await open("altyapi/sebeke.dxf", port, terrain, { utility });
  const { page, problems, canvas, read, near, shot, panel, stop } = e;
  try {
    const b = await canvas.boundingBox();
    const at = (fx, fy) => [b.x + b.width * fx, b.y + b.height * fy];
    await panel.getByLabel("Zemin rengi").selectOption("plain");
    await panel.getByLabel("Eşyükselti çizgileri").uncheck();
    // imleç küpün üstüne gelmesin diye denenen yerler ortadadır
    // zeminde okunan kot düzlemin kotudur, abartma ve bakış ne olursa olsun
    const onGround = async (fx, fy) => {
      await page.mouse.move(...at(fx, fy));
      const [x, y, z] = await read();
      assert.ok(Math.abs(z - ground(x, y)) < 0.02, `${x} ${y} ${z} ${ground(x, y)}`);
      return [x, y];
    };
    const spots = [[0.35, 0.5], [0.6, 0.35], [0.45, 0.6]];
    for (const s of spots) await onGround(...s);
    await panel.getByLabel("Düşey abartma").fill("5");
    const spot = [0.45, 0.6];
    const before = await onGround(...spot);
    // tekerlek imlecin altındaki yeri korur
    for (let k = 0; k < 5; k++) await page.mouse.wheel(0, -200);
    const after = await onGround(...spot);
    assert.ok(Math.hypot(after[0] - before[0], after[1] - before[1]) < 1, `${before} ${after}`);
    // çift tık orayı ortaya getirir
    await page.mouse.dblclick(...at(...spot));
    const middle = await onGround(0.5, 0.5);
    assert.ok(Math.hypot(middle[0] - after[0], middle[1] - after[1]) < 1.5, `${after} ${middle}`);
    // sürükleyince döner: ortadaki yer aynı kalır, kenardaki değişir
    const edge = await onGround(0.6, 0.5);
    await page.mouse.move(...at(0.5, 0.5));
    await page.mouse.down();
    await page.mouse.move(...at(0.6, 0.55), { steps: 3 });
    await page.mouse.up();
    const turned = await onGround(0.5, 0.5);
    assert.ok(Math.hypot(turned[0] - middle[0], turned[1] - middle[1]) < 1.5);
    const other = await onGround(0.6, 0.5);
    assert.ok(Math.hypot(other[0] - edge[0], other[1] - edge[1]) > 2);
    // sağ tuşla kayar: imlecin altındaki yer imleçle gider
    await page.mouse.move(...at(0.5, 0.5));
    await page.mouse.down({ button: "right" });
    await page.mouse.move(...at(0.55, 0.5), { steps: 3 });
    await page.mouse.up({ button: "right" });
    const moved = await onGround(0.55, 0.5);
    assert.ok(Math.hypot(moved[0] - turned[0], moved[1] - turned[1]) < 3, `${moved} ${turned}`);

    await page.keyboard.press("Home");
    await panel.getByLabel("Düşey abartma").fill("1");
    // dolgu yolu: şevi ve platformu görünür, kazı yoktur; platformda okunan kot yolunkidir
    assert.ok((await near("solid-fill")) > 200);
    assert.ok(await panel.getByText("Dolgu şevi").isVisible());
    assert.equal(await panel.getByText("Kazı şevi").count(), 0);
    await page.keyboard.press("Home");
    let top = 0;
    for (let k = 0; k <= 60; k++) {
      await page.mouse.move(...at(0.5, 0.3 + 0.006 * k));
      const [x, y, z] = await read();
      if (Math.abs(y - Y - 50) < 2) top = Math.max(top, z - ground(x, y));
    }
    assert.ok(Math.abs(top - 3) < 0.1, `${top}`);
    // zemin saydam olunca altındaki borular görünür
    const hidden = await near("solid-sewer");
    await panel.getByLabel("Zemini saydam yap").check();
    await shot("borular");
    const seen = await near("solid-sewer");
    assert.ok(seen > hidden + 100, `${hidden} ${seen}`);
    await panel.getByLabel("Zemini saydam yap").uncheck();
    // yol boyunca: istasyon yazılır, sürüş sona varınca durur, çıkınca eski bakışa dönülür
    await panel.getByLabel("Yoldaki yer").fill("100");
    await page.locator(".drive").getByText("1+100").waitFor();
    await shot("surus");
    await panel.getByLabel("Hız (km/sa)").selectOption("110");
    await panel.getByLabel("Yoldaki yer").fill("180");
    await panel.getByRole("button", { name: "Sür", exact: true }).click();
    await page.locator(".drive").getByText("1+200").waitFor();
    await panel.getByRole("button", { name: "Sür", exact: true }).waitFor();
    await panel.getByRole("button", { name: "Yoldan çık" }).click();
    assert.equal(await page.locator(".drive").count(), 0);
    // dinamik: karşılaştırma kotu değişince görünüm kendiliğinden yenilenir
    assert.ok(await panel.getByLabel("Karşılaştırma yüzeyi").isDisabled());
    const land = page.getByRole("complementary", { name: "Arazi" });
    await land.getByRole("tab", { name: "Yüzey" }).click();
    await land.getByLabel("Karşılaştırma").selectOption("level");
    await land.getByLabel("Kot (m)").fill("99");
    await page.waitForFunction(() => ![...document.querySelectorAll(".solidpanel .check")].find((l) => l.textContent === "Karşılaştırma yüzeyi").querySelector("input").disabled);
    await panel.getByLabel("Karşılaştırma yüzeyi").check();
    assert.ok(await panel.locator(".legend").getByText("Karşılaştırma yüzeyi").isVisible());
    // Model sekmesi plana döner
    await page.getByRole("button", { name: "Model", exact: true }).click();
    assert.equal(await page.locator(".solid").count(), 0);
    assert.deepEqual(problems, []);
  } catch (err) {
    await shot("hata");
    throw err;
  } finally {
    await stop();
  }
};

/** Engebeli arazi: yalnız görüntü ve hatasız çalışma. */
const hills = async (port) => {
  const terrain = {
    ground: (c) => c.source.kind === "triangles",
    road: road([pi(465040, 4204330), pi(465300, 4204400, { r: 150 }), pi(465560, 4204290)], { class: "5", topo: "rolling" }),
  };
  const { page, problems, near, shot, panel, stop } = await open("sentetik.xml", port, terrain, {});
  try {
    await panel.getByLabel("Düşey abartma").fill("3");
    await shot("yukseklik");
    assert.ok((await near("solid-cut")) + (await near("solid-fill")) > 200);
    await panel.getByLabel("Zemin rengi").selectOption("slope");
    await shot("egim");
    await panel.getByLabel("Yoldaki yer").fill("200");
    await shot("surus-engebe");
    assert.deepEqual(problems, []);
  } catch (err) {
    await shot("hata-engebe");
    throw err;
  } finally {
    await stop();
  }
};

const port = Number(process.env.PORT) || 4190;
await Promise.all([plane(port), hills(port + 1)]);
console.log("✓ üç boyutlu görünüm: yer ve kot okuma, döndürme, kaydırma, yaklaşma, yol, borular, sürüş, dinamik yenileme");
