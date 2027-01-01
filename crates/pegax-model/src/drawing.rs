//! Ekrana giden veri. Şartname: `DxfParser.kt` › `DxfDrawing`, `Finisher`.

use pegax_tin::TinModel;

#[derive(Clone, Debug, PartialEq)]
pub struct DrawLayer {
    pub name: String,
    pub color: i32,
    pub visible: bool,
    pub lineweight: i32,
    /// çizilen nesne sayısı (blok içleri dahil)
    pub count: u32,
    pub locked: bool,
}

/// Yay, çember ya da elips parçası (dünya): `c + u·cos t + v·sin t`, `t0 ≤ t ≤ t1`. Yakın bakışta kirişler yerine çizilir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub c: [f64; 2],
    pub u: [f64; 2],
    pub v: [f64; 2],
    pub t0: f64,
    pub t1: f64,
}

/// Parça → değer eşlemesi, ardışık aynı değerler tek kayıt. i. koşu `start[i]..start[i+1]` parçalarını kapsar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runs {
    pub start: Vec<u32>,
    /// −1 = yok
    pub value: Vec<i32>,
    pub len: u32,
}

impl Runs {
    pub fn single(v: i32, len: u32) -> Runs {
        Runs { start: vec![0], value: vec![v], len }
    }
    pub(crate) fn push(&mut self, v: i32) {
        if self.value.last() != Some(&v) {
            self.start.push(self.len);
            self.value.push(v);
        }
        self.len += 1;
    }
    pub fn get(&self, j: u32) -> i32 {
        match self.start.partition_point(|s| *s <= j) {
            0 => -1,
            k => self.value[k - 1],
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = i32> + '_ {
        (0..self.start.len()).flat_map(|i| {
            let end = self.start.get(i + 1).copied().unwrap_or(self.len);
            std::iter::repeat_n(self.value[i], (end - self.start[i]) as usize)
        })
    }
}

/// Kovanın mekânsal parçası: ardışık çizgiler ve yerel sınır kutusu (x0,y0,x1,y1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chunk {
    pub start: u32,
    pub count: u32,
    pub bbox: [f32; 4],
}

/// Aynı katman + renk + kalınlıktaki çizgiler.
#[derive(Clone, Debug, PartialEq)]
pub struct Bucket {
    pub layer: u32,
    pub color: i32,
    /// 1/100 mm, 0 = ince
    pub lineweight: i32,
    /// çizimdeki ilk genel parça numarası
    pub first: u32,
    /// yerel koordinatta x1,y1,x2,y2
    pub segs: Vec<[f32; 4]>,
    /// bit0 başlangıç, bit1 bitiş gerçek köşe (yay ara noktası değil)
    pub flags: Vec<u8>,
    /// blok yerleşimi ([`Drawing::block_refs`]) ve kaynak nesne ([`crate::EntRef::source`])
    pub group: Runs,
    pub source: Runs,
    /// parçanın ait olduğu eğri ([`Drawing::curves`])
    pub curve: Runs,
    /// çizim sırası düzeyi ([`crate::EntityTable::set_order`])
    pub level: i32,
    pub chunks: Vec<Chunk>,
}

/// Dolgu üçgenleri (yerel koordinat).
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub layer: u32,
    pub color: i32,
    pub solid: bool,
    /// "Alan taramaları" kapalıyken de çizilir (SOLID: tablo hücreleri, dolu oklar)
    pub keep: bool,
    pub tris: Vec<[f32; 6]>,
    pub source: Runs,
    pub level: i32,
}

/// Yazı (dünya koordinatı). Yatay: 0 sol, 1 orta, 2 sağ, 3 hizalı, 5 sığdır. Düşey: 0 taban, 1 alt, 2 orta, 3 üst.
#[derive(Clone, Debug, PartialEq)]
pub struct TextItem {
    pub x: f64,
    pub y: f64,
    /// büyük harf yüksekliği
    pub height: f64,
    pub rot_deg: f64,
    pub text: String,
    pub color: i32,
    pub layer: u32,
    pub h_align: i32,
    pub v_align: i32,
    pub width_factor: f64,
    pub oblique_deg: f64,
    pub mtext: bool,
    /// > 0 ise sözcük sözcük sarılır
    pub wrap_width: f64,
    pub line_spacing: f64,
    /// hizalı/sığdır: iki nokta arası genişlik
    pub fit_width: f64,
    pub para_first: Option<Vec<f64>>,
    pub para_left: Option<Vec<f64>>,
    pub para_align: Option<Vec<i32>>,
    pub para_height: Option<Vec<f64>>,
    pub para_color: Option<Vec<i32>>,
    pub serif: bool,
    /// satır içi biçimler; yoksa düz
    pub runs: Option<Vec<Run>>,
    /// stilin ya da MTEXT'in yazı tipi adı
    pub font: Option<std::sync::Arc<str>>,
    /// sütun sayısı (en az 2) ve arası
    pub columns: Option<(u32, f64)>,
    pub source: i32,
    pub level: i32,
}

/// Buradan sonraki biçime kadar geçerli satır içi biçim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// yazıdaki yeri, UTF-16 birimi (arayüz öyle sayar)
    pub at: u32,
    /// [`BOLD`] | [`ITALIC`] | [`UNDERLINE`] | [`STRIKE`]
    pub style: u8,
    /// ARGB; 0 yazının rengi
    pub color: i32,
}
pub const BOLD: u8 = 1;
pub const ITALIC: u8 = 2;
pub const UNDERLINE: u8 = 4;
pub const STRIKE: u8 = 8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Points {
    pub xy: Vec<[f64; 2]>,
    pub layer: Vec<u32>,
    /// kot; yoksa (ya da 0) NaN
    pub z: Vec<f32>,
    pub name: Vec<Option<String>>,
    pub code: Vec<Option<String>>,
    pub source: Vec<i32>,
    /// boşsa hepsi 0
    pub level: Vec<i32>,
}

/// Model alanındaki blok yerleşimi: tek nesne olarak seçilir. Kutu çizilen (kırpılmış) parçaların sınırıdır.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockRef {
    pub name: String,
    pub layer: u32,
    pub x: f64,
    pub y: f64,
    pub rot_deg: f64,
    pub sx: f64,
    pub sy: f64,
    pub clipped: bool,
    pub bbox: Bounds,
    pub segs: u32,
}

/// Sınır kutusu; boşken min = +∞, max = −∞.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds { min: [f64::INFINITY; 2], max: [f64::NEG_INFINITY; 2] }
    }
}

impl Bounds {
    pub fn grow(&mut self, x: f64, y: f64) {
        for (k, v) in [x, y].into_iter().enumerate() {
            if v < self.min[k] {
                self.min[k] = v;
            }
            if v > self.max[k] {
                self.max[k] = v;
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.min[0] > self.max[0]
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// yerel koordinatın başlangıcı (dünya)
    pub origin: [f64; 2],
    pub bounds: Bounds,
    pub layers: Vec<DrawLayer>,
    pub buckets: Vec<Bucket>,
    pub fills: Vec<Fill>,
    pub texts: Vec<TextItem>,
    pub points: Points,
    /// çember/yay/elips merkezleri (yakalama)
    pub centers: Vec<[f64; 2]>,
    pub center_layers: Vec<u32>,
    pub block_refs: Vec<BlockRef>,
    pub curves: Vec<Curve>,
    pub tin: Option<TinModel>,
    pub entity_count: u32,
}

impl Drawing {
    /// Hesaplanan çizgilerden (eşyükselti, üçgen kenarı…) bindirme. `lines`: katman ve yerel parçalar; renk katmanınkidir.
    pub fn from_lines(origin: [f64; 2], layers: Vec<DrawLayer>, lines: Vec<(u32, Vec<[f32; 4]>)>) -> Drawing {
        let mut bounds = Bounds::default();
        let raw = lines.into_iter().map(|(layer, segs)| {
            let mut b = RawBucket::new(layer, layers[layer as usize].color, layers[layer as usize].lineweight, 0);
            for s in segs {
                bounds.grow(s[0] as f64 + origin[0], s[1] as f64 + origin[1]);
                bounds.grow(s[2] as f64 + origin[0], s[3] as f64 + origin[1]);
                b.add(s, 3, -1, -1, -1);
            }
            b
        });
        let raw = raw.collect();
        Drawing { origin, bounds, buckets: finish_buckets(raw, &bounds, origin), layers, ..Default::default() }
    }

    pub fn segment_count(&self) -> usize {
        self.buckets.iter().map(|b| b.segs.len()).sum()
    }

    /// Görünüm kutusu: çizimin asıl bölümü. Çok uzakta tek tük duran nesneler (ör. 0,0'da unutulmuş bir nokta) "tümünü
    /// göster"i anlamsız küçültmesin diye, koordinatların %0,5–%99,5 dilimine göre bulunan kutunun dışındakiler hesaba
    /// katılmaz; bu kutu tüm kutunun dörtte birinden büyükse tüm kutu kullanılır.
    pub fn view_box(&self) -> Bounds {
        let full = self.bounds;
        if full.is_empty() {
            return full;
        }
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        let step = (self.segment_count() / 150_000).max(1);
        for b in &self.buckets {
            for s in b.segs.iter().step_by(step) {
                xs.push(s[0] as f64 + self.origin[0]);
                ys.push(s[1] as f64 + self.origin[1]);
            }
        }
        for p in self.points.xy.iter().step_by((self.points.xy.len() * 2 / 40_000).max(1)) {
            xs.push(p[0]);
            ys.push(p[1]);
        }
        for t in &self.texts {
            xs.push(t.x);
            ys.push(t.y);
        }
        let n = xs.len();
        if n < 20 {
            return full;
        }
        let range = |v: &[f64]| {
            let mut s = v.to_vec();
            s.sort_unstable_by(f64::total_cmp);
            let lo = (n as f64 * 0.005) as usize;
            let hi = n - 1 - lo;
            let w = s[hi] - s[lo];
            (s[lo] - w * 0.25 - 1.0, s[hi] + w * 0.25 + 1.0)
        };
        let ((ex0, ex1), (ey0, ey1)) = (range(&xs), range(&ys));
        let mut b = Bounds::default();
        for (&x, &y) in xs.iter().zip(&ys) {
            if !(x < ex0 || x > ex1 || y < ey0 || y > ey1) {
                b.grow(x, y);
            }
        }
        if b.is_empty() {
            return full;
        }
        let area = |b: &Bounds| (b.max[0] - b.min[0]).max(1e-9) * (b.max[1] - b.min[1]).max(1e-9);
        if area(&b) > area(&full) * 0.25 {
            full
        } else {
            b
        }
    }
}

/// Okuma sırasında dolan kova.
pub(crate) struct RawBucket {
    layer: u32,
    color: i32,
    lineweight: i32,
    segs: Vec<[f32; 4]>,
    flags: Vec<u8>,
    group: Runs,
    source: Runs,
    curve: Runs,
    level: i32,
    /// orta noktaların kutusu (hücre ızgarası için)
    mid: [f32; 4],
}

impl RawBucket {
    pub(crate) fn new(layer: u32, color: i32, lineweight: i32, level: i32) -> Self {
        RawBucket {
            layer,
            color,
            lineweight,
            segs: vec![],
            flags: vec![],
            group: Runs::default(),
            source: Runs::default(),
            curve: Runs::default(),
            level,
            mid: [f32::MAX, f32::MAX, -f32::MAX, -f32::MAX],
        }
    }
    #[inline]
    pub(crate) fn add(&mut self, s: [f32; 4], flag: u8, group: i32, source: i32, curve: i32) {
        self.group.push(group);
        self.source.push(source);
        self.curve.push(curve);
        self.segs.push(s);
        self.flags.push(flag);
        let (mx, my) = ((s[0] + s[2]) * 0.5, (s[1] + s[3]) * 0.5);
        let m = &mut self.mid;
        if mx < m[0] {
            m[0] = mx;
        }
        if mx > m[2] {
            m[2] = mx;
        }
        if my < m[1] {
            m[1] = my;
        }
        if my > m[3] {
            m[3] = my;
        }
    }
}

/// Izgara hücresi: orta nokta, `x0,y0` köşeli `w×h` kutunun g×g ızgarasında.
fn cell_of(s: &[f32; 4], x0: f64, y0: f64, w: f64, h: f64, g: usize) -> usize {
    if g <= 1 {
        return 0;
    }
    let mx = (s[0] + s[2]) as f64 * 0.5 - x0;
    let my = (s[1] + s[3]) as f64 * 0.5 - y0;
    let c = |v: f64| (v as i32).clamp(0, g as i32 - 1) as usize;
    c(my / h * g as f64) * g + c(mx / w * g as f64)
}

/// Kovaları son biçimine getirir: hücrelere göre sıralı diziler + hücre kutuları (görüş ayıklama ve yakalama için).
/// Çok büyük kovalar önce mekânsal parçalara bölünür.
pub(crate) fn finish_buckets(raw: Vec<RawBucket>, bounds: &Bounds, origin: [f64; 2]) -> Vec<Bucket> {
    let (mut x0, mut y0, mut w, mut h) = (0.0, 0.0, 1.0, 1.0);
    if !bounds.is_empty() {
        x0 = bounds.min[0] - origin[0];
        y0 = bounds.min[1] - origin[1];
        w = (bounds.max[0] - bounds.min[0]).max(1e-6);
        h = (bounds.max[1] - bounds.min[1]).max(1e-6);
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut first = 0;
    for b in raw {
        let n = b.segs.len();
        let part_max = (n / 12).max(1_000_000);
        if n <= part_max {
            finish_one(b, &mut first, &mut out);
            continue;
        }
        const G: usize = 32;
        let mut counts = vec![0usize; G * G];
        for s in &b.segs {
            counts[cell_of(s, x0, y0, w, h, G)] += 1;
        }
        let (mut np, mut acc) = (0, 0);
        let part_of: Vec<usize> = counts
            .iter()
            .map(|c| {
                if acc > 0 && acc + c > part_max {
                    np += 1;
                    acc = 0;
                }
                acc += c;
                np
            })
            .collect();
        // tek hücre bile çok doluysa (yoğun tarama) sınırda yeni kova açılır
        let new = || RawBucket::new(b.layer, b.color, b.lineweight, b.level);
        let mut parts: Vec<Vec<RawBucket>> = (0..=np).map(|_| vec![new()]).collect();
        for ((((s, f), g), e), c) in b.segs.iter().zip(&b.flags).zip(b.group.iter()).zip(b.source.iter()).zip(b.curve.iter()) {
            let pl = &mut parts[part_of[cell_of(s, x0, y0, w, h, G)]];
            if pl.last().expect("her bölümde bir kova var").segs.len() >= part_max {
                pl.push(new());
            }
            pl.last_mut().expect("her bölümde bir kova var").add(*s, *f, g, e, c);
        }
        drop(b.segs);
        for p in parts.into_iter().flatten() {
            finish_one(p, &mut first, &mut out);
        }
    }
    out
}

fn finish_one(b: RawBucket, first: &mut u32, out: &mut Vec<Bucket>) {
    let n = b.segs.len();
    if n == 0 {
        return;
    }
    // hücre başına ~250 parça (en çok 64×64)
    let g = ((n as f64 / 250.0).sqrt() as usize).clamp(1, 64);
    let gw = ((b.mid[2] - b.mid[0]) as f64).max(1e-6);
    let gh = ((b.mid[3] - b.mid[1]) as f64).max(1e-6);
    let mut at = vec![0u32; g * g + 1];
    let cell: Vec<u16> = b
        .segs
        .iter()
        .map(|s| {
            let c = cell_of(s, b.mid[0] as f64, b.mid[1] as f64, gw, gh, g);
            at[c + 1] += 1;
            c as u16
        })
        .collect();
    for k in 1..at.len() {
        at[k] += at[k - 1];
    }
    let mut boxes = vec![[f32::MAX, f32::MAX, -f32::MAX, -f32::MAX]; g * g];
    // sayarak sıralama: `order[t]` = t. yerdeki parçanın eski sırası
    let mut pos = at.clone();
    let mut order = vec![0u32; n];
    for (j, c) in cell.iter().enumerate() {
        let c = *c as usize;
        order[pos[c] as usize] = j as u32;
        pos[c] += 1;
        let (s, q) = (&b.segs[j], &mut boxes[c]);
        for (x, y) in [(s[0], s[1]), (s[2], s[3])] {
            if x < q[0] {
                q[0] = x;
            }
            if x > q[2] {
                q[2] = x;
            }
            if y < q[1] {
                q[1] = y;
            }
            if y > q[3] {
                q[3] = y;
            }
        }
    }
    let reorder = |r: &Runs| {
        if r.start.len() <= 1 {
            return r.clone();
        }
        let flat: Vec<i32> = r.iter().collect();
        let mut o = Runs::default();
        order.iter().for_each(|j| o.push(flat[*j as usize]));
        o
    };
    out.push(Bucket {
        layer: b.layer,
        color: b.color,
        lineweight: b.lineweight,
        first: *first,
        group: reorder(&b.group),
        source: reorder(&b.source),
        curve: reorder(&b.curve),
        level: b.level,
        segs: order.iter().map(|j| b.segs[*j as usize]).collect(),
        flags: order.iter().map(|j| b.flags[*j as usize]).collect(),
        chunks: (0..g * g)
            .filter(|c| at[c + 1] > at[*c])
            .map(|c| Chunk { start: at[c], count: at[c + 1] - at[c], bbox: boxes[c] })
            .collect(),
    });
    *first += n as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_keep_every_segment_and_boxes_cover_them() {
        let mut b = RawBucket::new(0, -1, 0, 0);
        for i in 0..5000 {
            let (x, y) = ((i * 37 % 1000) as f32, (i * 91 % 700) as f32);
            b.add([x, y, x + 1.0, y + 2.0], 3, i / 100, i, -1);
        }
        let mut bounds = Bounds::default();
        bounds.grow(0.0, 0.0);
        bounds.grow(1001.0, 702.0);
        let r = finish_buckets(vec![b], &bounds, [0.0; 2]);
        let b = &r[0];
        assert!(b.chunks.len() > 1);
        assert_eq!(b.chunks.iter().map(|c| c.count).sum::<u32>(), 5000);
        for c in &b.chunks {
            for j in c.start..c.start + c.count {
                let s = b.segs[j as usize];
                assert!(s[0] >= c.bbox[0] && s[2] <= c.bbox[2] && s[1] >= c.bbox[1] && s[3] <= c.bbox[3]);
                // kaynak eşlemesi parçayla birlikte taşınmış olmalı
                let e = b.source.get(j);
                assert_eq!(s[0], (e * 37 % 1000) as f32);
                assert_eq!(b.group.get(j), e / 100);
            }
        }
    }

    #[test]
    fn view_box_ignores_far_outliers() {
        let mut d = Drawing { origin: [0.0; 2], ..Default::default() };
        for i in 0..1000 {
            let p = [4000.0 + (i % 40) as f64, 5000.0 + (i / 40) as f64];
            d.points.xy.push(p);
            d.bounds.grow(p[0], p[1]);
        }
        d.points.xy.push([0.0, 0.0]);
        d.bounds.grow(0.0, 0.0);
        assert_eq!(d.view_box(), Bounds { min: [4000.0, 5000.0], max: [4039.0, 5024.0] });
    }
}
