//! Kaydedilen çizimin açılış görünümü (EXTMIN/EXTMAX, VPORT): uzakta unutulmuş tek tük nesneler dışarıda kalır.

use super::{Ent, Model, Shape, Space};
use pegax_geom::arc::bulge_arc;
use pegax_geom::clip::in_poly;
use pegax_geom::math::{cos, sin, to_radians};
use pegax_geom::Affine;
use std::collections::HashMap;
use std::rc::Rc;

/// x0, y0, x1, y1; x0 > x1 ise boş.
type Rect = [f64; 4];
const EMPTY: Rect = [f64::MAX, f64::MAX, -f64::MAX, -f64::MAX];
/// Blok başına örnek ve çizim başına örnek bütçesi.
const BLOCK_SAMPLES: usize = 3000;
const BUDGET: f64 = 150_000.0;
/// Kutunun dışında bırakılan uç dilim.
const TAIL: f64 = 0.005;

fn include(b: &mut Rect, x: f64, y: f64) {
    if x < b[0] {
        b[0] = x;
    }
    if y < b[1] {
        b[1] = y;
    }
    if x > b[2] {
        b[2] = x;
    }
    if y > b[3] {
        b[3] = y;
    }
}

/// `java.util.Random`: örnek seçimi hakemle aynı olsun.
struct JavaRandom(u64);

impl JavaRandom {
    fn new(seed: u64) -> Self {
        JavaRandom((seed ^ 0x5DEECE66D) & ((1 << 48) - 1))
    }
    fn next(&mut self, bits: u32) -> u64 {
        self.0 = self.0.wrapping_mul(0x5DEECE66D).wrapping_add(0xB) & ((1 << 48) - 1);
        self.0 >> (48 - bits)
    }
    fn next_double(&mut self) -> f64 {
        ((self.next(26) << 27) + self.next(27)) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}

/// Blok tanımının kutusu, parça sayısı ve parça ortalarından örnekler.
struct BlockInfo {
    rect: Rect,
    count: u64,
    samples: Vec<[f64; 2]>,
}

struct Sampler {
    rnd: JavaRandom,
    seen: u64,
    out: Vec<[f64; 2]>,
}

impl Sampler {
    fn add(&mut self, x: f64, y: f64, weight: u64) {
        for _ in 0..weight {
            self.seen += 1;
            if self.out.len() < BLOCK_SAMPLES {
                self.out.push([x, y]);
            } else if let Some(s) = self.out.get_mut((self.rnd.next_double() * self.seen as f64) as usize) {
                *s = [x, y];
            }
        }
    }
}

struct Boxes<'m, 'a> {
    m: &'m Model<'a>,
    blocks: HashMap<String, Option<Rc<BlockInfo>>>,
}

impl Model<'_> {
    /// Görünüm kutusu. Çizim boşsa birim kare.
    pub fn bounds(&self) -> Rect {
        let mut bx = Boxes { m: self, blocks: HashMap::new() };
        let space = self.space();
        let (mut rects, mut counts) = (vec![], vec![]);
        self.each(&space, |e| {
            rects.push(bx.rect(e));
            counts.push(if self.layers[self.layer(e.layer)].visible { bx.segment_count(e) } else { 0 });
        });
        let mut full = EMPTY;
        for b in rects.iter().filter(|b| b[0] <= b[2]) {
            full = [full[0].min(b[0]), full[1].min(b[1]), full[2].max(b[2]), full[3].max(b[3])];
        }
        if full[0] > full[2] {
            full = [0.0, 0.0, 1.0, 1.0];
        }
        bx.by_segments(&space, &counts, &full).or_else(|| by_objects(&rects, &full)).unwrap_or(full)
    }

    fn each(&self, s: &Space, mut f: impl FnMut(&Ent)) {
        let mut buf = vec![];
        for i in s.start..s.end {
            self.convert(s, i, &mut buf);
            buf.iter().for_each(&mut f);
            buf.clear();
        }
    }
}

fn area(b: &Rect) -> f64 {
    (b[2] - b[0]).max(1e-9) * (b[3] - b[1]).max(1e-9)
}

/// Sıralı dizinin %0,5 ve %99,5 değerleri.
fn tails(mut v: Vec<f64>) -> (f64, f64) {
    v.sort_unstable_by(f64::total_cmp);
    let lo = (v.len() as f64 * TAIL) as usize;
    (v[lo], v[v.len() - 1 - lo])
}

/// Nesne merkezlerinin dilimine göre; tüm kutunun dörtte birinden büyükse gerek yok.
fn by_objects(rects: &[Rect], full: &Rect) -> Option<Rect> {
    let list = || rects.iter().filter(|b| b[0] <= b[2]);
    if list().count() < 20 {
        return None;
    }
    let (x0, x1) = tails(list().map(|b| (b[0] + b[2]) / 2.0).collect());
    let (y0, y1) = tails(list().map(|b| (b[1] + b[3]) / 2.0).collect());
    let (w, h) = (x1 - x0, y1 - y0);
    let e = [x0 - w * 0.25 - 1.0, y0 - h * 0.25 - 1.0, x1 + w * 0.25 + 1.0, y1 + h * 0.25 + 1.0];
    let mut r = EMPTY;
    for b in list() {
        let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        if cx < e[0] || cx > e[2] || cy < e[1] || cy > e[3] {
            continue;
        }
        r = [r[0].min(b[0].max(e[0])), r[1].min(b[1].max(e[1])), r[2].max(b[2].min(e[2])), r[3].max(b[3].min(e[3]))];
    }
    (r[0] <= r[2] && area(&r) <= area(full) * 0.25).then_some(r)
}

impl Boxes<'_, '_> {
    fn info(&mut self, name: &str) -> Option<Rc<BlockInfo>> {
        let key = name.to_uppercase();
        if let Some(b) = self.blocks.get(&key) {
            return b.clone();
        }
        self.blocks.insert(key.clone(), None); // kendini içeren blok
        let space = self.m.block(&key)?;
        let mut s = Sampler { rnd: JavaRandom::new(7), seen: 0, out: vec![] };
        let (mut rect, mut count) = (EMPTY, 0u64);
        let m = self.m;
        m.each(&space, |e| {
            let b = self.rect(e);
            if b[0] <= b[2] {
                rect = [rect[0].min(b[0]), rect[1].min(b[1]), rect[2].max(b[2]), rect[3].max(b[3])];
            }
            match &e.shape {
                Shape::Insert { name, .. } => {
                    let Some(c) = self.info(name) else { return };
                    count = count.saturating_add(c.count);
                    let t = insert_tf(e);
                    let weight = (c.count / c.samples.len().max(1) as u64).clamp(1, 64);
                    c.samples.iter().for_each(|p| s.add(t.x(p[0], p[1]), t.y(p[0], p[1]), weight));
                }
                Shape::Text(_) => {}
                Shape::Point => {
                    count += 1;
                    s.add(e.x(0), e.y(0), 1);
                }
                _ => segments(e, |a, b, c, d| {
                    count += 1;
                    s.add((a + c) / 2.0, (b + d) / 2.0, 1);
                }),
            }
        });
        let b = Rc::new(BlockInfo { rect, count, samples: s.out });
        self.blocks.insert(key, Some(b.clone()));
        Some(b)
    }

    fn rect(&mut self, e: &Ent) -> Rect {
        let mut b = EMPTY;
        match &e.shape {
            Shape::Point => include(&mut b, e.x(0), e.y(0)),
            Shape::Text(t) => {
                let (x, y, a) = (e.x(0), e.y(0), to_radians(t.rot));
                let w = t.text.encode_utf16().count() as f64 * t.height * 0.6;
                include(&mut b, x, y);
                include(&mut b, x + w * cos(a), y + w * sin(a));
                include(&mut b, x - t.height * sin(a), y + t.height * cos(a));
            }
            Shape::Insert { name, clip, .. } => {
                if let Some(i) = self.info(name).filter(|i| i.rect[0] <= i.rect[2]) {
                    let mut q = i.rect;
                    if let Some(c) = clip {
                        // blok kutusu ile kırpma sınırının kutusunun kesişimi
                        let mut r = EMPTY;
                        c.chunks_exact(2).for_each(|p| r = [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])]);
                        q = [q[0].max(r[0]), q[1].max(r[1]), q[2].min(r[2]), q[3].min(r[3])];
                    }
                    if q[0] <= q[2] && q[1] <= q[3] {
                        let t = insert_tf(e);
                        for (x, y) in [(q[0], q[1]), (q[2], q[1]), (q[2], q[3]), (q[0], q[3])] {
                            include(&mut b, t.x(x, y), t.y(x, y));
                        }
                    }
                }
            }
            _ => segments(e, |x1, y1, x2, y2| {
                include(&mut b, x1, y1);
                include(&mut b, x2, y2);
            }),
        }
        if b[0] > b[2] && e.n() > 0 {
            include(&mut b, e.x(0), e.y(0));
        }
        b
    }

    fn segment_count(&mut self, e: &Ent) -> u64 {
        match &e.shape {
            Shape::Insert { name, .. } => self.info(name).map_or(0, |i| i.count),
            Shape::Text(_) => 0,
            Shape::Point => 1,
            _ => {
                let mut n = 0;
                segments(e, |_, _, _, _| n += 1);
                n
            }
        }
    }

    /// Parça ortalarının dilimine göre: az sayıda nesnenin büyük bloklar içerdiği çizimler.
    fn by_segments(&mut self, space: &Space, counts: &[u64], full: &Rect) -> Option<Rect> {
        let total = counts.iter().fold(0u64, |s, c| s.saturating_add(*c));
        if total < 50 {
            return None;
        }
        let stride = ((total as f64 / BUDGET) as u64).max(1);
        let (mut xs, mut ys) = (vec![], vec![]);
        let mut k = 0u64;
        let mut at = counts.iter();
        let m = self.m;
        m.each(space, |e| {
            let Some(&count) = at.next().filter(|c| **c != 0) else { return };
            let mut put = |x: f64, y: f64| {
                xs.push(x);
                ys.push(y);
            };
            let mut every = || {
                k += 1;
                (k - 1) % stride == 0
            };
            match &e.shape {
                Shape::Insert { name, clip, .. } => {
                    let Some(b) = self.info(name) else { return };
                    let t = insert_tf(e);
                    let want = ((count as f64 * BUDGET / total as f64) as usize + 1).min(b.samples.len()).max(1);
                    for p in b.samples.iter().step_by((b.samples.len() / want).max(1)) {
                        if clip.as_ref().is_none_or(|c| in_poly(c, p[0], p[1])) {
                            put(t.x(p[0], p[1]), t.y(p[0], p[1]));
                        }
                    }
                }
                Shape::Point => {
                    if every() {
                        put(e.x(0), e.y(0));
                    }
                }
                _ => segments(e, |a, b, c, d| {
                    if every() {
                        put((a + c) / 2.0, (b + d) / 2.0);
                    }
                }),
            }
        });
        if xs.len() < 20 {
            return None;
        }
        let ((x0, x1), (y0, y1)) = (tails(xs), tails(ys));
        let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        let b = [x0 - w * 0.05, y0 - h * 0.05, x1 + w * 0.05, y1 + h * 0.05];
        ((b[2] - b[0]) * (b[3] - b[1]) <= area(full) * 0.25).then_some(b)
    }
}

fn insert_tf(e: &Ent) -> Affine {
    let Shape::Insert { sx, sy, rot, .. } = e.shape else { return Affine::IDENTITY };
    Affine::translate(e.x(0), e.y(0)).then(&Affine::rotate(rot)).then(&Affine::scaling(sx, sy))
}

/// Nesnenin parçaları (yaylar bölünmüş). Yazı, nokta ve blokta yoktur.
fn segments(e: &Ent, mut f: impl FnMut(f64, f64, f64, f64)) {
    let n = e.n();
    match &e.shape {
        Shape::Line => f(e.x(0), e.y(0), e.x(1), e.y(1)),
        Shape::Path { .. } | Shape::Face => {
            let (closed, bulge) = match &e.shape {
                Shape::Path { closed, bulge, .. } => (*closed, bulge.as_slice()),
                _ => (true, &[][..]),
            };
            if n < 2 {
                return;
            }
            let mut mid = vec![];
            for i in 0..if closed { n } else { n - 1 } {
                let j = (i + 1) % n;
                let b = bulge.get(i).copied().unwrap_or(0.0);
                let (mut x, mut y) = (e.x(i), e.y(i));
                if b.abs() >= 1e-9 {
                    mid.clear();
                    bulge_arc(x, y, e.x(j), e.y(j), b, &mut mid);
                    for q in mid.chunks_exact(2) {
                        f(x, y, q[0], q[1]);
                        (x, y) = (q[0], q[1]);
                    }
                }
                f(x, y, e.x(j), e.y(j));
            }
        }
        Shape::Curve { curve, .. } => {
            curve.flatten(0.1).windows(2).for_each(|w| f(w[0].1[0], w[0].1[1], w[1].1[0], w[1].1[1]));
        }
        Shape::Ellipse { axis, ratio, t } => {
            let (_, p) = super::ellipse(&[e.x(0), e.y(0), 0.0, axis[0], axis[1], 0.0, *ratio, t[0], t[1]]);
            p.windows(6).step_by(3).for_each(|w| f(w[0], w[1], w[3], w[4]));
        }
        Shape::Circle { r } | Shape::Arc { r, .. } => {
            let (s, mut end) = if let Shape::Arc { start, end, .. } = e.shape { (start, end) } else { (0.0, 360.0) };
            if end <= s {
                end += 360.0;
            }
            let k = ((end - s) / 360.0 * 72.0).ceil().clamp(8.0, super::MAX_STEPS) as usize;
            let at = |deg: f64| (e.x(0) + r * cos(to_radians(deg)), e.y(0) + r * sin(to_radians(deg)));
            let mut p = at(s);
            for q in 1..=k {
                let c = at(s + (end - s) * q as f64 / k as f64);
                f(p.0, p.1, c.0, c.1);
                p = c;
            }
        }
        Shape::Hatch { outline, .. } => {
            for w in outline.windows(4).step_by(2).filter(|w| !w[0].is_nan() && !w[2].is_nan()) {
                f(w[0], w[1], w[2], w[3]);
            }
        }
        Shape::Point | Shape::Text(_) | Shape::Insert { .. } | Shape::Ray { .. } => {}
    }
}

/// Hakemin `HashMap<String, …>` dolaşma sırası (yazı stillerinin tanıtıcı sırası buna bağlıdır).
pub fn java_order<'s>(keys: impl Iterator<Item = &'s str>) -> Vec<&'s str> {
    let mut v: Vec<&str> = keys.collect();
    let mut cap = 16;
    while v.len() > cap / 4 * 3 {
        cap *= 2;
    }
    v.sort_by_cached_key(|s| {
        let h = s.encode_utf16().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32));
        (h ^ h >> 16) as usize & (cap - 1)
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JDK: `new Random(7)` ilk iki `nextDouble`.
    #[test]
    fn java_random() {
        let mut r = JavaRandom::new(7);
        assert_eq!([r.next_double(), r.next_double()], [0.7306990420600421, 0.7491696031336331]);
    }

    /// JDK 21 `HashMap` dolaşma sırası.
    #[test]
    fn java_hash_order() {
        let k = "AGAC IC DIS DÖNGÜ OLCU *D12 *D13 ŞEV KAPI A B C D E";
        assert_eq!(java_order(k.split(' ')).join(" "), "A B C D E *D13 OLCU ŞEV KAPI DIS *D12 DÖNGÜ AGAC IC");
    }
}
