// @name Deneme
// @version 1.2
// @description Örnek eklenti: bir komut, bir panel, bir nesne türü
//
// Eklenti ayrı bir iş parçacığında çalışır: ekrana, diske ve ağa erişemez, yalnız `pegax` ile konuşur. Bütün çağrılar söz (Promise)
// döndürür; bir komutun yaptığı değişiklikler geçmişte tek adımdır. 10 saniyede bitmeyen iş durdurulur, eklenti kapatılır.
//
//   pegax.selection()            seçili nesneler: [{ id, kind, layer, name, text, length, area, points, data }]
//   pegax.query("tür = nokta")   sorgu dilinin bulduğu nesneler
//   pegax.add(şekiller, katman)  çizer, yeni numaraları verir
//   pegax.move(numaralar, [dx, dy]), pegax.change(numaralar, { layer, color, … }), pegax.remove(numaralar), pegax.select(numaralar)
//   pegax.log("yazı")            komut satırının günlüğüne yazar
//
// Şekiller: { kind: "path", closed, points: [[x, y, z, kabarıklık]] }, { kind: "circle", c: [x, y], r },
//           { kind: "text", p: [x, y, z], height, text }, { kind: "point", p: [x, y, z], name }

pegax.command({
  id: "kareler",
  title: "Üç kare çiz",
  async run() {
    const ids = [];
    for (let k = 0; k < 3; k++) {
      const [x, y] = [500000 + 10 * k, 4400080];
      ids.push(...(await pegax.add([{ kind: "path", closed: true, points: [[x, y, 0, 0], [x + 5, y, 0, 0], [x + 5, y + 5, 0, 0], [x, y + 5, 0, 0]] }], "KARE")));
    }
    await pegax.select(ids);
  },
});

pegax.panel({
  id: "alan",
  title: "Alan toplamı",
  fields: [{ name: "kat", title: "Katsayı", value: 2 }],
  buttons: [{ name: "topla", title: "Topla" }],
  async run(button, values) {
    const list = await pegax.query("tür = poligon");
    const sum = list.reduce((s, o) => s + (o.area ?? 0), 0);
    return { rows: [["Sayı", String(list.length)], ["Toplam", (values.kat * sum).toFixed(1)]] };
  },
});

// Nesne türü: çizdiği parçalar bir gruptur, değerleri nesneyle saklanır; seçilince panelde görünür ve yeniden kurulur.
pegax.object({
  id: "agac",
  title: "Ağaç",
  fields: [{ name: "r", title: "Yarıçap", value: 3 }],
  build: (v, [x, y]) => [
    { kind: "circle", c: [x, y], r: v.r },
    { kind: "path", points: [[x - v.r, y, 0, 0], [x + v.r, y, 0, 0]] },
  ],
});
