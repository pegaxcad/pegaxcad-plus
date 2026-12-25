//! Çizimin arayüze giden ikili biçimi (JSON yok). Okuyan taraf: `app/src/drawing/wire.ts`.
//!
//! ```text
//! başlık : "PXG1", bölüm sayısı (u32)
//! dizin  : bölüm başına konum, bayt uzunluğu (u32, u32); sıra [`Section`]
//! bölümler: 8 bayta hizalı, küçük-uçlu → tarayıcıda kopyasız TypedArray, doğrudan ekran kartına
//! ```

use crate::drawing::{Drawing, TextItem};
use pegax_geom::math::hypot;

pub const MAGIC: &[u8; 4] = b"PXG1";

#[derive(Clone, Copy, Debug)]
#[repr(usize)]
pub enum Section {
    /// f64: başlangıç x,y; sınır x0,y0,x1,y1; görünüm x0,y0,x1,y1 (dünya)
    Meta,
    /// i32×4: renk ARGB, bayrak (1 görünür, 2 kilitli), nesne sayısı, ad (yazı no)
    Layers,
    /// i32×8: katman, renk, kalınlık, ilk parça, parça sayısı, ilk öbek, öbek sayısı, düzey
    Buckets,
    /// f32×4: x1,y1,x2,y2 (yerel)
    Segments,
    /// i32×2: ilk parça, sayı
    Chunks,
    /// f32×4: öbek kutuları
    ChunkBoxes,
    /// i32×5: katman, renk, ilk üçgen, üçgen sayısı, düzey
    Fills,
    /// f32×6 (yerel)
    Triangles,
    /// f32×2 (yerel)
    Points,
    /// i32
    PointLayers,
    /// i32: noktaların çizim sırası düzeyi; hepsi 0 ise boş
    PointLevels,
    /// f32×10: x, y (yerel), yükseklik, açı°, genişlik çarpanı, eğim°, sarma, satır aralığı, sığdırma genişliği, sütun arası
    TextGeometry,
    /// i32×13: katman, renk, yatay, düşey, bayrak (1 MTEXT, 2 serif), yazı no, ilk paragraf, paragraf sayısı (0: biçimsiz), düzey,
    /// ilk biçim, biçim sayısı, yazı tipi adı (yazı no, −1 yok), sütun sayısı
    TextAttributes,
    /// f64×5: ilk satır girintisi, sol girinti, hiza (−1 bağlantıya göre), yükseklik çarpanı, renk ARGB (0 yazının rengi)
    Paragraphs,
    /// i32×3: yazıdaki yeri (UTF-16), biçim (1 kalın, 2 italik, 4 altı, 8 üstü çizili), renk ARGB (0 yazının rengi)
    Runs,
    /// f64×9: merkez x,y (yerel), u x,y, v x,y, t0, t1, en büyük yarıçap; büyükten küçüğe
    Curves,
    /// i32×4: eğri, kova, ilk parça, sayı; eğriye göre sıralı
    CurveRuns,
    /// u32: n+1 bayt konumu
    StringOffsets,
    /// UTF-8
    StringBytes,
}

const SECTIONS: usize = Section::StringBytes as usize + 1;

#[derive(Default)]
struct Strings {
    at: Vec<u32>,
    bytes: Vec<u8>,
}

impl Strings {
    fn add(&mut self, s: &str) -> i32 {
        self.at.push(self.bytes.len() as u32);
        self.bytes.extend_from_slice(s.as_bytes());
        self.at.len() as i32 - 1
    }
}

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn section<const N: usize>(&mut self, s: Section, values: impl Iterator<Item = [u8; N]>) {
        self.out.resize(self.out.len().next_multiple_of(8), 0);
        let at = self.out.len();
        values.for_each(|v| self.out.extend_from_slice(&v));
        let len = self.out.len() - at;
        let slot = 8 + s as usize * 8;
        let size = |n: usize| u32::try_from(n).expect("çizim tamponu 4 GB sınırını aştı").to_le_bytes();
        self.out[slot..slot + 4].copy_from_slice(&size(at));
        self.out[slot + 4..slot + 8].copy_from_slice(&size(len));
    }
}

fn paragraphs(t: &TextItem) -> Vec<[f64; 5]> {
    let len = |v: &Option<Vec<f64>>| v.as_ref().map_or(0, Vec::len);
    let n = len(&t.para_first).max(len(&t.para_height)).max(t.para_color.as_ref().map_or(0, Vec::len));
    let f = |v: &Option<Vec<f64>>, i: usize, def| v.as_ref().map_or(def, |v| v[i]);
    let k = |v: &Option<Vec<i32>>, i: usize, def| v.as_ref().map_or(def, |v| v[i]) as f64;
    (0..n)
        .map(|i| {
            [f(&t.para_first, i, 0.0), f(&t.para_left, i, 0.0), k(&t.para_align, i, -1), f(&t.para_height, i, 1.0), k(&t.para_color, i, 0)]
        })
        .collect()
}

/// Ekranda kirişleri kalan eğriler, büyükten küçüğe, ve parçaları.
fn curves(d: &Drawing) -> (Vec<[f64; 9]>, Vec<i32>) {
    // (eğri, kova, ilk parça, sayı)
    let mut runs: Vec<[i32; 4]> = vec![];
    for (k, b) in d.buckets.iter().enumerate() {
        for (i, s) in b.curve.start.iter().enumerate().filter(|(i, _)| b.curve.value[*i] >= 0) {
            let end = b.curve.start.get(i + 1).copied().unwrap_or(b.curve.len);
            runs.push([b.curve.value[i], k as i32, (b.first + s) as i32, (end - s) as i32]);
        }
    }
    let size = |i: i32| {
        let c = &d.curves[i as usize];
        hypot(c.u[0], c.u[1]).max(hypot(c.v[0], c.v[1]))
    };
    let mut used: Vec<i32> = runs.iter().map(|r| r[0]).collect();
    used.sort_unstable();
    used.dedup();
    let mut used: Vec<(f64, i32)> = used.into_iter().map(|i| (size(i), i)).collect();
    used.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut place = vec![0; d.curves.len()];
    used.iter().enumerate().for_each(|(k, (_, i))| place[*i as usize] = k as i32);
    runs.iter_mut().for_each(|r| r[0] = place[r[0] as usize]);
    runs.sort_unstable();
    let of = |(r, i): &(f64, i32)| {
        let c = &d.curves[*i as usize];
        [c.c[0] - d.origin[0], c.c[1] - d.origin[1], c.u[0], c.u[1], c.v[0], c.v[1], c.t0, c.t1, *r]
    };
    (used.iter().map(of).collect(), runs.into_flattened())
}

pub fn encode(d: &Drawing) -> Vec<u8> {
    let mut st = Strings::default();
    let layers: Vec<i32> =
        d.layers.iter().flat_map(|l| [l.color, l.visible as i32 | (l.locked as i32) << 1, l.count as i32, st.add(&l.name)]).collect();
    let mut paras: Vec<[f64; 5]> = vec![];
    let mut runs: Vec<i32> = vec![];
    let mut fonts: std::collections::HashMap<&str, i32> = Default::default();
    let text_attrs: Vec<i32> = d
        .texts
        .iter()
        .flat_map(|t| {
            let first = paras.len();
            paras.extend(paragraphs(t));
            let flags = t.mtext as i32 | (t.serif as i32) << 1;
            let run = runs.len() as i32 / 3;
            runs.extend(t.runs.iter().flatten().flat_map(|r| [r.at as i32, r.style as i32, r.color]));
            let font = t.font.as_deref().map_or(-1, |f| *fonts.entry(f).or_insert_with(|| st.add(f)));
            #[rustfmt::skip]
            let row = [
                t.layer as i32, t.color, t.h_align, t.v_align, flags, st.add(&t.text), first as i32, (paras.len() - first) as i32, t.level,
                run, runs.len() as i32 / 3 - run, font, t.columns.map_or(1, |c| c.0 as i32),
            ];
            row
        })
        .collect();
    st.at.push(st.bytes.len() as u32);

    let v = d.view_box();
    let b = d.bounds;
    let meta = [d.origin[0], d.origin[1], b.min[0], b.min[1], b.max[0], b.max[1], v.min[0], v.min[1], v.max[0], v.max[1]];
    let mut w = Writer { out: Vec::with_capacity(64 + SECTIONS * 8 + d.segment_count() * 16 + st.bytes.len()) };
    w.out.extend_from_slice(MAGIC);
    w.out.extend_from_slice(&(SECTIONS as u32).to_le_bytes());
    w.out.resize(8 + SECTIONS * 8, 0);

    let i = |v: Vec<i32>| v.into_iter().map(i32::to_le_bytes);
    let (mut seg, mut chunk) = (0i32, 0i32);
    let buckets = d.buckets.iter().flat_map(|b| {
        let r = [b.layer as i32, b.color, b.lineweight, seg, b.segs.len() as i32, chunk, b.chunks.len() as i32, b.level];
        seg += b.segs.len() as i32;
        chunk += b.chunks.len() as i32;
        r
    });
    let buckets = i(buckets.collect());
    let mut tri = 0i32;
    let fills = d.fills.iter().flat_map(|f| {
        let r = [f.layer as i32, f.color, tri, f.tris.len() as i32, f.level];
        tri += f.tris.len() as i32;
        r
    });
    let fills = i(fills.collect());
    let local = |x: f64, y: f64| [(x - d.origin[0]) as f32, (y - d.origin[1]) as f32];

    w.section(Section::Meta, meta.iter().map(|v| v.to_le_bytes()));
    w.section(Section::Layers, i(layers));
    w.section(Section::Buckets, buckets);
    w.section(Section::Segments, d.buckets.iter().flat_map(|b| b.segs.iter().flatten()).map(|v| v.to_le_bytes()));
    w.section(
        Section::Chunks,
        d.buckets.iter().flat_map(|b| b.chunks.iter().flat_map(|c| [b.first + c.start, c.count])).map(u32::to_le_bytes),
    );
    w.section(Section::ChunkBoxes, d.buckets.iter().flat_map(|b| b.chunks.iter().flat_map(|c| c.bbox)).map(f32::to_le_bytes));
    w.section(Section::Fills, fills);
    w.section(Section::Triangles, d.fills.iter().flat_map(|f| f.tris.iter().flatten()).map(|v| v.to_le_bytes()));
    w.section(Section::Points, d.points.xy.iter().flat_map(|p| local(p[0], p[1])).map(f32::to_le_bytes));
    w.section(Section::PointLayers, d.points.layer.iter().map(|v| v.to_le_bytes()));
    let levels = if d.points.level.is_empty() { 0 } else { d.points.xy.len() };
    w.section(Section::PointLevels, (0..levels).map(|i| d.points.level.get(i).copied().unwrap_or(0).to_le_bytes()));
    w.section(
        Section::TextGeometry,
        d.texts
            .iter()
            .flat_map(|t| {
                let [x, y] = local(t.x, t.y);
                let r = [
                    t.height,
                    t.rot_deg,
                    t.width_factor,
                    t.oblique_deg,
                    t.wrap_width,
                    t.line_spacing,
                    t.fit_width,
                    t.columns.map_or(0.0, |c| c.1),
                ];
                let mut o = [x, y, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
                o[2..].iter_mut().zip(r).for_each(|(o, v)| *o = v as f32);
                o
            })
            .map(f32::to_le_bytes),
    );
    w.section(Section::TextAttributes, i(text_attrs));
    w.section(Section::Paragraphs, paras.iter().flatten().map(|v| v.to_le_bytes()));
    w.section(Section::Runs, i(runs));
    let (curves, runs) = curves(d);
    w.section(Section::Curves, curves.iter().flatten().map(|v| v.to_le_bytes()));
    w.section(Section::CurveRuns, i(runs));
    w.section(Section::StringOffsets, st.at.iter().map(|v| v.to_le_bytes()));
    w.section(Section::StringBytes, st.bytes.iter().map(|b| [*b]));
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Common, Document, Kind, NameId};

    /// Çemberin kirişleri eğriye bağlıdır ve eğri tam çemberin kendisidir; kabarıklıklı parçanın yayı uçlarından geçer.
    #[test]
    fn curves_carry_the_exact_arc() {
        let mut doc = Document::default();
        let e = |kind, f: Vec<f64>, i| crate::Entity::new(kind, f, i);
        doc.push(&e(Kind::Circle, vec![500.0, 400.0, 0.0, 1000.0], vec![]));
        // düz, yay (kabarıklık −0,5), düz
        doc.push(&e(Kind::LwPolyline, vec![0.0, 0.0, 0.0, 0.0, 10.0, 0.0, -0.5, 20.0, 0.0, 0.0, 30.0, 5.0, 0.0], vec![0]));
        let d = crate::tessellate(&doc, Default::default());
        assert_eq!(d.curves.len(), 2);
        let (c, runs) = curves(&d);
        assert_eq!((c[0][8], c[1][8] < 20.0), (1000.0, true));
        let count = |k| runs.chunks(4).filter(|r| r[0] == k).map(|r| r[3]).sum::<i32>();
        let steps = (4.0 * 0.5f64.atan() / (2.0 * std::f64::consts::PI) * 72.0).ceil() as i32;
        assert_eq!((count(0), count(1)), (72, steps));
        let q = &d.curves[1];
        let at = |t: f64| [0, 1].map(|k| q.c[k] + q.u[k] * t.cos() + q.v[k] * t.sin());
        // saat yönünde yay: (10,0) → (20,0), ortası üstte; ok yüksekliği = kabarıklık × kiriş / 2
        for (t, p) in [(q.t0, [10.0, 0.0]), ((q.t0 + q.t1) / 2.0, [15.0, 2.5]), (q.t1, [20.0, 0.0])] {
            assert!((at(t)[0] - p[0]).hypot(at(t)[1] - p[1]) < 1e-12, "{:?}", at(t));
        }
        // her kirişin iki ucu eğrinin üstündedir
        for r in runs.chunks(4) {
            let b = &d.buckets[r[1] as usize];
            let k = &c[r[0] as usize];
            for s in &b.segs[(r[2] as u32 - b.first) as usize..][..r[3] as usize] {
                for p in [[s[0], s[1]], [s[2], s[3]]] {
                    assert!(((p[0] as f64 - k[0]).hypot(p[1] as f64 - k[1]) - k[8]).abs() < 0.05);
                }
            }
        }
    }

    #[test]
    fn encoded_sections_are_aligned_and_readable() {
        let mut doc = Document::default();
        doc.ensure_layer0();
        let layer = doc.intern("ÇİZGİ");
        let c = Common {
            layer,
            color: 1,
            true_color: None,
            lineweight: None,
            linetype: NameId::NONE,
            linetype_scale: 1.0,
            flags: 0,
            normal: [0.0, 0.0, 1.0],
            elevation: 0.0,
        };
        doc.entities.push_fs(&[500000.5, 4000000.25, 0.0, 500010.5, 4000020.25, 0.0]);
        doc.entities.finish(Kind::Line, &c, 0);
        let b = encode(&crate::tessellate(&doc, Default::default()));
        assert_eq!(&b[..4], MAGIC);
        let sec = |s: Section| {
            let k = 8 + s as usize * 8;
            let r = |o: usize| u32::from_le_bytes(b[k + o..k + o + 4].try_into().unwrap()) as usize;
            assert_eq!(r(0) % 8, 0);
            &b[r(0)..r(0) + r(4)]
        };
        let f32s: Vec<f32> = sec(Section::Segments).chunks(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        assert_eq!(f32s, [0.5, 0.25, 10.5, 20.25]);
        assert_eq!(f64::from_le_bytes(sec(Section::Meta)[..8].try_into().unwrap()), 500000.0);
        assert_eq!(std::str::from_utf8(sec(Section::StringBytes)).unwrap(), "0ÇİZGİ");
        assert_eq!(sec(Section::Layers).len(), 32);
    }
}
