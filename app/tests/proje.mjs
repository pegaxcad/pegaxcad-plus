/** Üzerinde komutların deneneceği proje: yüzey, yol, kazı, şebeke, kavşak. */
/** `short`: komutun kısa adı; verilmezse varsayılanlar. */
export async function built(o, short = () => null) {
  const { click, page } = o;
  const ID = { UCGEN: "surfaceNew", YOLCIZ: "roadDraw", REC: "editRect", KAZI: "dig", BORU: "utilityDraw" };
  const type = (s) => o.type((ID[s] && short(ID[s])) || s);
  const wait = (ms = 500) => page.waitForTimeout(ms);
  await type("UCGEN"); await type("K"); await click(371.35, 108.83); await type("T"); await type(""); await wait(1000);
  await type("YOLCIZ"); for (const p of [[40, 60], [200, 40], [350, 100]]) await click(...p); await type(""); await wait(900);
  await type("REC"); await click(250, 100); await click(280, 120); await wait(200);
  await type("KAZI"); await click(250, 110); await type(""); await type("100"); await type("1"); await wait(900);
  await type("BORU"); await type(""); for (const p of [[60, 140], [100, 130], [150, 125]]) await click(...p); await type(""); await wait(900);
  await o.calm();
}
