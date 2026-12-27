//! Yatay güzergâh: some noktaları, her birinde klotoid–daire–klotoid; giriş ve çıkış klotoidinin boyu
//! farklı olabilir. İkinci yarıçap verilirse kurp klotoid–daire–ara klotoid–daire–klotoid olur (yumurta eğrisi; ara klotoid
//! yoksa bileşik kurp).

use pegax_geom::math::{atan2, cos, hypot, sin, tan};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Some noktası. Uç noktalarda yarıçap ve klotoid kullanılmaz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pi {
    pub x: f64,
    pub y: f64,
    /// yarıçap; yoksa tasarım hızının asgarisi, 0: kurp konmaz
    pub r: Option<f64>,
    /// klotoid boyu; yoksa gerekiyorsa asgarisi, 0: klotoid yok
    pub ls: Option<f64>,
    /// çıkış klotoidinin boyu; yoksa girişinki
    pub ls2: Option<f64>,
    /// ikinci dairenin yarıçapı; yoksa kurp tek dairelidir
    pub r2: Option<f64>,
    /// iki daire arasındaki klotoidin boyu; yoksa 0
    pub lm: Option<f64>,
    /// birinci dairenin yay boyu; yoksa klotoidlerden kalan dönüş iki daireye eşit bölünür
    pub la: Option<f64>,
    /// dever, %; yoksa tasarım hızından. 0: normal çatı
    pub e: Option<f64>,
    /// ikinci dairenin deveri
    pub e2: Option<f64>,
}

/// Güzergâhı kurulamaz kılan durum; `at` some noktasının (0'dan) sırası.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Problem {
    /// iki noktadan az ya da sıfır uzunluk
    TooShort,
    /// eksenin altında yüzey yok; kırmızı çizgi önerilemiyor
    NoGround,
    /// ardışık iki some noktası aynı yerde
    SamePoint { at: usize },
    /// güzergâh kendi üstüne dönüyor
    Reversal { at: usize },
    /// klotoidler sapma açısına sığmıyor
    SpiralTooLong { at: usize },
    /// birinci dairenin yayı sapma açısına sığmıyor; en çok `max` m
    ArcTooLong { at: usize, max: f64 },
    /// kurplar `at` ile `at + 1` arasına sığmıyor; `missing` m eksik
    Overlap { at: usize, missing: f64 },
    /// kırmızı çizgide aynı yerde iki nokta
    SameStation { at: usize },
    /// düşey kurplar `at` ile `at + 1` arasına sığmıyor
    VerticalOverlap { at: usize, missing: f64 },
    /// kırmızı çizgi sabitlenen kottan geçirilemiyor (sabit kotun sırası, kalan fark)
    FixedLevel { at: usize, missing: f64 },
}

/// Kurp. İstasyonlar: `ts` klotoid başı, `sc` daire başı, `m1`–`m2` ara klotoid, `cs` daire sonu, `st` klotoid sonu. Tek
/// dairede `r2 = r`, `lm = 0`, `m1 = m2 = cs`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Curve {
    /// some noktasının sırası
    pub at: usize,
    pub r: f64,
    pub r2: f64,
    /// giriş, ara ve çıkış klotoidi
    pub ls: f64,
    pub lm: f64,
    pub ls2: f64,
    /// sapma açısı, radyan (> 0)
    pub delta: f64,
    /// +1 sola, −1 sağa
    pub dir: f64,
    /// teğet boyu: girişte ve çıkışta
    pub t: f64,
    pub t2: f64,
    /// bisektris (some noktasından kurbun en yakın yerine)
    pub external: f64,
    pub ts: f64,
    pub sc: f64,
    pub m1: f64,
    pub m2: f64,
    pub cs: f64,
    pub st: f64,
}

impl Curve {
    /// İstasyonları `d` kaymış kurp.
    pub fn shifted(&self, d: f64) -> Curve {
        let c = *self;
        Curve { ts: c.ts + d, sc: c.sc + d, m1: c.m1 + d, m2: c.m2 + d, cs: c.cs + d, st: c.st + d, ..c }
    }
    /// İki farklı daireli mi.
    pub fn compound(&self) -> bool {
        self.r2 != self.r || self.lm > 0.0
    }
}

/// Güzergâhtaki yer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Station {
    pub p: [f64; 2],
    /// ilerleme doğrultusu (birim)
    pub u: [f64; 2],
    /// eğrilik, 1/m; sola +
    pub k: f64,
}

impl Station {
    /// Eksenden sağa `d` metre.
    pub fn aside(&self, d: f64) -> [f64; 2] {
        [self.p[0] + self.u[1] * d, self.p[1] - self.u[0] * d]
    }
}

/// Uç uca kurplar arasındaki mm altı eksik, yuvarlanmış koordinattan gelir; engel sayılmaz.
pub(crate) const FIT: f64 = 1e-3;

/// Klotoidin başından `l` uzaklıkta yerel (boyuna, enine) koordinat. `a2 = R·Ls`.
pub fn clothoid(l: f64, a2: f64) -> [f64; 2] {
    let th = l * l / (2.0 * a2);
    // ∫cos, ∫sin (l²/2A²): terim oranlarıyla kuvvet serisi
    let (mut x, mut y, mut term, mut n) = (0.0, 0.0, l, 0u32);
    loop {
        let add = term / (2 * n + 1) as f64;
        let sign = if n % 4 < 2 { add } else { -add };
        if n % 2 == 0 {
            x += sign;
        } else {
            y += sign;
        }
        n += 1;
        term *= th / n as f64;
        if term.abs() <= 1e-18 * l.abs() || n > 200 {
            return [x, y];
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alignment {
    pub pis: Vec<[f64; 2]>,
    pub curves: Vec<Curve>,
    pub length: f64,
    /// aliymanların doğrultusu
    dirs: Vec<[f64; 2]>,
    /// aliyman some noktasına kadar uzatılsaydı oradaki istasyon
    tangent_start: Vec<f64>,
}

fn rotate(v: [f64; 2], a: f64) -> [f64; 2] {
    let (c, s) = (cos(a), sin(a));
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
fn offset(p: [f64; 2], u: [f64; 2], along: f64, left: f64) -> [f64; 2] {
    [p[0] + u[0] * along - u[1] * left, p[1] + u[1] * along + u[0] * left]
}

/// Dairenin kayması ve klotoid ortası: (`p`, `k`).
fn shift(r: f64, ls: f64) -> [f64; 2] {
    if ls <= 0.0 {
        return [0.0, 0.0];
    }
    let ([x, y], th) = (clothoid(ls, r * ls), ls / (2.0 * r));
    [y - r * (1.0 - cos(th)), x - r * sin(th)]
}

/// Eğriliği `k0`'dan başlayıp metrede `rate` değişen eğrinin `l` uzaklıktaki yerel yeri ve dönüşü. Klotoidin iki dairesi
/// arasındaki parçasıdır; yarıçaplar birbirine yakınken serinin farkı basamak yitireceğinden Gauss–Legendre ile toplanır.
pub fn partial_clothoid(k0: f64, rate: f64, l: f64) -> ([f64; 2], f64) {
    const NODES: [[f64; 2]; 4] = [
        [0.183_434_642_495_649_8, 0.362_683_783_378_362],
        [0.525_532_409_916_329, 0.313_706_645_877_887_3],
        [0.796_666_477_413_626_7, 0.222_381_034_453_374_48],
        [0.960_289_856_497_536_3, 0.101_228_536_290_376_26],
    ];
    let th = |s: f64| s * (k0 + rate * s / 2.0);
    let parts = (th(l).abs() * 2.0).ceil().clamp(1.0, 1000.0);
    let h = l / parts;
    let (mut x, mut y) = (0.0, 0.0);
    for i in 0..parts as usize {
        let mid = (i as f64 + 0.5) * h;
        for [n, w] in NODES {
            for s in [mid - n * h / 2.0, mid + n * h / 2.0] {
                x += w * cos(th(s)) * h / 2.0;
                y += w * sin(th(s)) * h / 2.0;
            }
        }
    }
    ([x, y], th(l))
}

/// Teğet noktasından `l` uzakta, önce `ls` boyunda klotoid sonra `r` yarıçaplı daire: yerel yer, dönüş, eğrilik.
fn lead(r: f64, ls: f64, l: f64) -> ([f64; 2], f64, f64) {
    if l < ls {
        let a2 = r * ls;
        return (clothoid(l, a2), l * l / (2.0 * a2), l / a2);
    }
    let th = ls / (2.0 * r) + (l - ls) / r;
    let [p, k] = shift(r, ls);
    ([k + r * sin(th), p + r * (1.0 - cos(th))], th, 1.0 / r)
}

/// Yerel eksende (başlangıç doğrultusu x, dönüş +y) art arda gelen iki parçanın sonu.
fn join(([x, y], th): ([f64; 2], f64), ([x2, y2], th2): ([f64; 2], f64)) -> ([f64; 2], f64) {
    let v = rotate([x2, y2], th);
    ([x + v[0], y + v[1]], th + th2)
}

/// Çözülmüş kurp: daire yayları ve iki yandaki teğet boyu.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub arcs: [f64; 2],
    pub t: [f64; 2],
}

/// Kurbun yaylarını ve teğet boylarını `delta` sapmasından bulur. `r`, `[ls, lm, ls2]`; `la` birinci yayın boyu.
pub fn compound(r: [f64; 2], [ls, lm, ls2]: [f64; 3], la: Option<f64>, delta: f64) -> Result<Shape, Option<f64>> {
    let spirals = ls / (2.0 * r[0]) + lm / 2.0 * (1.0 / r[0] + 1.0 / r[1]) + ls2 / (2.0 * r[1]);
    let rest = delta - spirals;
    if rest < -1e-9 {
        return Err(None);
    }
    let rest = rest.max(0.0);
    let first = la.map_or(rest / 2.0, |l| l / r[0]);
    // dosyadan gelen yayın son basamakları taşabilir
    if first > rest + 1e-6 {
        return Err(Some(rest * r[0]));
    }
    let first = first.min(rest);
    let arcs = [first * r[0], (rest - first) * r[1]];
    let (p, th, _) = lead(r[0], ls, ls + arcs[0]);
    let ([x1, y1], _) = join((p, th), link(r, lm, lm));
    let ([x2, y2], ..) = lead(r[1], ls2, ls2 + arcs[1]);
    // baştan ve sondan gelinen aynı nokta, some noktasına göre
    let along = (y1 - y2 * cos(delta)) / sin(delta);
    Ok(Shape { arcs, t: [x1 - along * cos(delta) + y2 * sin(delta), x2 + along] })
}

/// Ara klotoidin `l` uzaklığındaki yeri.
fn link(r: [f64; 2], lm: f64, l: f64) -> ([f64; 2], f64) {
    if lm <= 0.0 {
        return ([0.0, 0.0], 0.0);
    }
    partial_clothoid(1.0 / r[0], (1.0 / r[1] - 1.0 / r[0]) / lm, l)
}

impl Alignment {
    /// `auto_r`, `auto_ls(R)`: some noktasında verilmeyen yarıçap ve klotoid boyu.
    pub fn new(pis: &[Pi], auto_r: impl Fn() -> f64, auto_ls: impl Fn(f64) -> f64) -> Result<Alignment, Vec<Problem>> {
        let n = pis.len();
        if n < 2 {
            return Err(vec![Problem::TooShort]);
        }
        let mut problems = vec![];
        let (mut dirs, mut lens) = (vec![], vec![]);
        for (at, w) in pis.windows(2).enumerate() {
            let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
            let l = hypot(dx, dy);
            if l.is_nan() || l < 1e-3 {
                problems.push(Problem::SamePoint { at });
            }
            dirs.push([dx / l, dy / l]);
            lens.push(l);
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut curves: Vec<Curve> = vec![];
        // some noktasının gelen ve giden yanındaki teğet boyları
        let mut t = vec![[0.0; 2]; n];
        for at in 1..n - 1 {
            let (a, b) = (dirs[at - 1], dirs[at]);
            let turn = atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
            let (delta, dir) = (turn.abs(), if turn >= 0.0 { 1.0 } else { -1.0 });
            let r = pis[at].r.unwrap_or_else(&auto_r);
            if delta < 1e-6 || r.is_nan() || r <= 0.0 {
                continue;
            }
            if delta > PI * 175.0 / 180.0 {
                problems.push(Problem::Reversal { at });
                continue;
            }
            let ls = pis[at].ls.unwrap_or_else(|| auto_ls(r)).max(0.0);
            let ls2 = pis[at].ls2.map_or(ls, |l| l.max(0.0));
            if let Some(r2) = pis[at].r2.filter(|r2| *r2 > 0.0) {
                let lm = pis[at].lm.unwrap_or(0.0).max(0.0);
                match compound([r, r2], [ls, lm, ls2], pis[at].la.map(|l| l.max(0.0)), delta) {
                    Err(None) => problems.push(Problem::SpiralTooLong { at }),
                    Err(Some(max)) => problems.push(Problem::ArcTooLong { at, max }),
                    Ok(q) => {
                        t[at] = q.t;
                        // istasyonlar aşağıda kaydırılır
                        let sc = ls;
                        let m1 = sc + q.arcs[0];
                        let m2 = m1 + lm;
                        let cs = m2 + q.arcs[1];
                        let (t, t2, st) = (q.t[0], q.t[1], cs + ls2);
                        curves.push(Curve { at, r, r2, ls, lm, ls2, delta, dir, t, t2, external: 0.0, ts: 0.0, sc, m1, m2, cs, st });
                    }
                }
                continue;
            }
            if (ls + ls2) / (2.0 * r) > delta + 1e-9 {
                problems.push(Problem::SpiralTooLong { at });
                continue;
            }
            let ([p, k], [p2, k2]) = (shift(r, ls), shift(r, ls2));
            // merkez gelen aliymandan R + p, gidenden R + p2 uzakta
            let skew = if p == p2 { 0.0 } else { (p2 - p) / sin(delta) };
            t[at] = [(r + p) * tan(delta / 2.0) + k + skew, (r + p2) * tan(delta / 2.0) + k2 - skew];
            let external = hypot(r + p, t[at][0] - k) - r;
            let cs = ls + (r * delta - (ls + ls2) / 2.0).max(0.0);
            let (t, t2, st) = (t[at][0], t[at][1], cs + ls2);
            curves.push(Curve { at, r, r2: r, ls, lm: 0.0, ls2, delta, dir, t, t2, external, ts: 0.0, sc: ls, m1: cs, m2: cs, cs, st });
        }
        for at in 0..n - 1 {
            let missing = t[at][1] + t[at + 1][0] - lens[at];
            if missing > FIT {
                problems.push(Problem::Overlap { at, missing });
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let (mut s, mut tangent_start) = (0.0, vec![]);
        let mut c = curves.iter_mut().peekable();
        for at in 0..n - 1 {
            tangent_start.push(s - t[at][1]);
            s += (lens[at] - t[at][1] - t[at + 1][0]).max(0.0);
            if let Some(c) = c.next_if(|c| c.at == at + 1) {
                for v in [&mut c.ts, &mut c.sc, &mut c.m1, &mut c.m2, &mut c.cs, &mut c.st] {
                    *v += s;
                }
                s = c.st;
            }
        }
        let mut a = Alignment { pis: pis.iter().map(|p| [p.x, p.y]).collect(), curves, length: s, dirs, tangent_start };
        for i in 0..a.curves.len() {
            if a.curves[i].compound() {
                a.curves[i].external = a.nearest(&a.curves[i]);
            }
        }
        Ok(a)
    }

    /// İstasyondaki yer; uçların dışında aliyman uzatılır.
    pub fn at(&self, s: f64) -> Station {
        let next = self.curves.partition_point(|c| c.ts <= s);
        if let Some(c) = next.checked_sub(1).map(|i| &self.curves[i]).filter(|c| s < c.st) {
            return self.on(c, s);
        }
        // kurp dışında: kurpsuz kırılmalar da olabilir, son başlayan aliyman
        let first = next.checked_sub(1).map_or(0, |i| self.curves[i].at);
        let last = self.curves.get(next).map_or(self.dirs.len(), |c| c.at);
        let i = (first..last).rev().find(|i| self.tangent_start[*i] <= s).unwrap_or(first);
        let u = self.dirs[i];
        Station { p: offset(self.pis[i], u, s - self.tangent_start[i], 0.0), u, k: 0.0 }
    }

    /// Some noktasından kurba en kısa uzaklık; kurp dışbükey olduğundan üçe bölerek aranır.
    fn nearest(&self, c: &Curve) -> f64 {
        let q = self.pis[c.at];
        let d = |s: f64| {
            let p = self.on(c, s).p;
            hypot(p[0] - q[0], p[1] - q[1])
        };
        let (mut a, mut b) = (c.ts, c.st);
        for _ in 0..80 {
            let (l, r) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if d(l) < d(r) {
                b = r;
            } else {
                a = l;
            }
        }
        d((a + b) / 2.0)
    }

    /// Kurbun üzerindeki yer; uçlarında komşu aliymanın değil kurbun doğrultusu.
    pub fn on(&self, c: &Curve, s: f64) -> Station {
        let (a, b, pi) = (self.dirs[c.at - 1], self.dirs[c.at], self.pis[c.at]);
        if s > c.m2 {
            // çıkış yanı sondan geriye
            let ([x, y], th, k) = lead(c.r2, c.ls2, c.st - s);
            let p = offset(offset(pi, b, c.t2, 0.0), b, -x, c.dir * y);
            return Station { p, u: rotate(b, -c.dir * th), k: c.dir * k };
        }
        let l = s - c.ts;
        let ([x, y], th, k) = if s <= c.m1 {
            lead(c.r, c.ls, l)
        } else {
            let (p, th, k) = lead(c.r, c.ls, c.m1 - c.ts);
            let (q, end) = join((p, th), link([c.r, c.r2], c.lm, s - c.m1));
            (q, end, k + (1.0 / c.r2 - 1.0 / c.r) * (s - c.m1) / c.lm)
        };
        Station { p: offset(offset(pi, a, -c.t, 0.0), a, x, c.dir * y), u: rotate(a, c.dir * th), k: c.dir * k }
    }

    /// Ana noktalar: baş, son, kurp ve klotoid uçları, kırılmalar; sıralı.
    pub fn main_points(&self) -> Vec<f64> {
        let mut v = vec![0.0, self.length];
        v.extend(self.curves.iter().flat_map(|c| [c.ts, c.sc, c.m1, c.m2, c.cs, c.st]));
        let curved = |i: usize| self.curves.iter().any(|c| c.at == i);
        v.extend((1..self.dirs.len()).filter(|i| !curved(*i)).map(|i| self.tangent_start[i]));
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| *a - *b < 1e-6);
        v
    }

    /// Noktanın eksendeki dik ayağı: istasyon ve sağa uzaklık. Eksenin dışına düşende en yakın uç.
    pub fn project(&self, q: [f64; 2]) -> (f64, f64) {
        let far = |s: f64| {
            let p = self.at(s).p;
            hypot(p[0] - q[0], p[1] - q[1])
        };
        let list = self.stations(0.5);
        let mut best = (f64::INFINITY, 0.0);
        for w in list.windows(2) {
            let (a, b) = (self.at(w[0]).p, self.at(w[1]).p);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0] * d[0] + d[1] * d[1];
            let t = if l > 0.0 { (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
            let s = w[0] + (w[1] - w[0]) * t;
            let v = far(s);
            if v < best.0 {
                best = (v, s);
            }
        }
        // doğrultuya izdüşüm kadar ilerleyerek (Newton) dik ayağa
        let mut s = best.1;
        for _ in 0..40 {
            let c = self.at(s);
            let along = (q[0] - c.p[0]) * c.u[0] + (q[1] - c.p[1]) * c.u[1];
            let left = (q[1] - c.p[1]) * c.u[0] - (q[0] - c.p[0]) * c.u[1];
            let k = 1.0 - c.k * left;
            let next = (s + along / if k > 0.1 { k } else { 1.0 }).clamp(0.0, self.length);
            let done = (next - s).abs() < 1e-12 * (1.0 + s);
            s = next;
            if done {
                break;
            }
        }
        if far(s) > best.0 {
            s = best.1;
        }
        let c = self.at(s);
        (s, (q[0] - c.p[0]) * c.u[1] - (q[1] - c.p[1]) * c.u[0])
    }

    /// Çizim noktaları: kirişin yaydan sapması en çok `tol`.
    pub fn stations(&self, tol: f64) -> Vec<f64> {
        let main = self.main_points();
        let mut out = vec![main[0]];
        for w in main.windows(2) {
            let r = self.curves.iter().find(|c| w[0] >= c.ts - 1e-6 && w[1] <= c.st + 1e-6).map(|c| c.r.min(c.r2));
            let parts = r.map_or(1.0, |r| ((w[1] - w[0]) / (8.0 * r * tol).sqrt()).ceil().clamp(1.0, 10_000.0));
            out.extend((1..=parts as usize).map(|i| w[0] + (w[1] - w[0]) * i as f64 / parts));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(p: &[(f64, f64, f64, f64)]) -> Result<Alignment, Vec<Problem>> {
        let pis: Vec<Pi> = p.iter().map(|p| Pi { x: p.0, y: p.1, r: Some(p.2), ls: Some(p.3), ls2: None, ..Default::default() }).collect();
        new(&pis)
    }
    fn new(pis: &[Pi]) -> Result<Alignment, Vec<Problem>> {
        Alignment::new(pis, || unreachable!(), |_| unreachable!())
    }

    /// Yayımlanmış Fresnel değerleri: C(1) = 0,7798934004, S(1) = 0,4382591474; C(2) = 0,4882534061, S(2) = 0,3434156784.
    #[test]
    fn clothoid_is_the_fresnel_integral() {
        for (l, c, s) in [(1.0, 0.779_893_400_376_822_8, 0.438_259_147_390_354_8), (2.0, 0.488_253_406_075_340_8, 0.343_415_678_363_698_2)]
        {
            let [x, y] = clothoid(l, 1.0 / PI);
            assert!((x - c).abs() < 1e-13 && (y - s).abs() < 1e-13, "{x} {y}");
        }
    }

    /// Elle: Δ = 90°, R = 100 → T = 100, yay 157,08, bisektris 41,42.
    #[test]
    fn simple_curve_by_hand() {
        let a = build(&[(0.0, 0.0, 0.0, 0.0), (300.0, 0.0, 100.0, 0.0), (300.0, 300.0, 0.0, 0.0)]).unwrap();
        let c = a.curves[0];
        assert!(
            (c.t - 100.0).abs() < 1e-9 && (c.st - c.ts - 50.0 * PI).abs() < 1e-9 && (c.external - 100.0 * (2f64.sqrt() - 1.0)).abs() < 1e-9
        );
        assert!((a.length - (400.0 + 50.0 * PI)).abs() < 1e-9 && c.dir == 1.0);
        let mid = a.at((c.ts + c.st) / 2.0);
        let q = 100.0 * (1.0 - 0.5f64.sqrt());
        assert!((mid.p[0] - 300.0 + q).abs() < 1e-9 && (mid.p[1] - q).abs() < 1e-9);
        // bisektris yönünde: some noktasının dışında, eksenlere eşit uzaklıkta
        let out = mid.aside(100.0);
        assert!((out[0] - 200.0 - 100.0 * 2f64.sqrt()).abs() < 1e-9 && (out[1] - 100.0 + 100.0 * 2f64.sqrt()).abs() < 1e-9);
    }

    /// Eğriliğin sayısal integrali konumu ve doğrultuyu verir (kapalı formüllerden bağımsız); klotoidli, ters ve kırık güzergâh.
    #[test]
    fn position_is_the_integral_of_curvature() {
        let a = build(&[
            (1000.0, 2000.0, 0.0, 0.0),
            (1400.0, 2100.0, 250.0, 60.0),
            (1700.0, 1800.0, 180.0, 45.0),
            (2100.0, 1900.0, 0.0, 0.0),
            (2400.0, 1850.0, 400.0, 0.0),
            (2700.0, 2050.0, 0.0, 0.0),
        ])
        .unwrap();
        assert_eq!(a.curves.len(), 3);
        integral(&a);
        let end = a.at(a.length);
        assert!(hypot(end.p[0] - 2700.0, end.p[1] - 2050.0) < 1e-9);
    }

    /// Giriş ve çıkış klotoidi farklı, tek yanlı; bileşik (aynı yöne iki yarıçap) kurp.
    #[test]
    fn unequal_spirals_and_compound_curves() {
        let pi = |x: f64, y: f64, r: f64, ls: f64, ls2: f64| Pi { x, y, r: Some(r), ls: Some(ls), ls2: Some(ls2), ..Default::default() };
        let a = new(&[
            pi(1000.0, 2000.0, 0.0, 0.0, 0.0),
            pi(1400.0, 2100.0, 250.0, 90.0, 35.0),
            pi(1750.0, 1800.0, 180.0, 0.0, 60.0),
            pi(2200.0, 1900.0, 150.0, 70.0, 0.0),
            pi(2300.0, 2300.0, 0.0, 0.0, 0.0),
        ])
        .unwrap();
        integral(&a);
        let c = a.curves[0];
        assert!((c.sc - c.ts - 90.0).abs() < 1e-9 && (c.st - c.cs - 35.0).abs() < 1e-9 && c.t > c.t2);
        // bisektris: some noktasından daireye en kısa uzaklık
        let near = (0..=20_000).map(|i| a.at(c.sc + (c.cs - c.sc) * i as f64 / 20_000.0).p);
        let near = near.map(|p| hypot(p[0] - 1400.0, p[1] - 2100.0)).fold(f64::MAX, f64::min);
        assert!((near - c.external).abs() < 1e-6);

        // aynı daire iki some noktasıyla: teğet boyları some uzaklığını tam doldurur
        let half = 100.0 * tan(PI / 8.0);
        let two = new(&[
            pi(0.0, 0.0, 0.0, 0.0, 0.0),
            pi(200.0 + half, 0.0, 100.0, 0.0, 0.0),
            pi(200.0 + 100.0, 100.0 - half, 100.0, 0.0, 0.0),
            pi(300.0, 300.0, 0.0, 0.0, 0.0),
        ])
        .unwrap();
        let one = build(&[(0.0, 0.0, 0.0, 0.0), (300.0, 0.0, 100.0, 0.0), (300.0, 300.0, 0.0, 0.0)]).unwrap();
        assert!((two.length - one.length).abs() < 1e-9);
        for i in 0..=100 {
            let s = one.length * i as f64 / 100.0;
            let (p, q) = (one.at(s).p, two.at(s).p);
            assert!(hypot(p[0] - q[0], p[1] - q[1]) < 1e-9);
        }
    }

    /// Klotoidin iki dairesi arasındaki parçası, bütün klotoidin iki yerinin farkıdır (Fresnel serisi).
    #[test]
    fn partial_clothoid_is_a_piece_of_the_whole() {
        for (r1, r2, l) in [(300.0, 80.0, 60.0), (80.0, 300.0, 60.0), (45.0, 20.0, 40.0)] {
            let (k1, k2): (f64, f64) = (1.0 / r1, 1.0 / r2);
            let rate = (k2 - k1) / l;
            let a2 = 1.0 / rate.abs();
            // eğriliği sıfır olan yerden uzaklıklar; azalan eğrilikte parça sondan başa gezilir
            let [u, v] = [k1 * a2, k2 * a2].map(|u| if rate > 0.0 { u } else { -u });
            let [p, q] = [u, v].map(|u| clothoid(u, a2));
            let side = rate.signum();
            let turn = -u * u / (2.0 * a2);
            let want = rotate([q[0] - p[0], q[1] - p[1]], turn);
            let (got, th) = partial_clothoid(k1, rate, l);
            assert!((got[0] - want[0]).abs() < 1e-11 && (got[1] - side * want[1]).abs() < 1e-11, "{got:?} {want:?}");
            assert!((th - l * (k1 + k2) / 2.0).abs() < 1e-12);
        }
    }

    /// Yumurta eğrisi ve bileşik kurp: eğriliğin integrali yolu verir, eğrilik ara klotoidde süreklidir, boylar ayardakilerdir.
    #[test]
    fn two_radius_curves() {
        let pi = |x: f64, y: f64| Pi { x, y, r: Some(0.0), ..Default::default() };
        for (r, r2, ls, lm, ls2, la) in [
            (200.0, 80.0, 40.0, 35.0, 30.0, Some(60.0)),
            (80.0, 200.0, 0.0, 30.0, 50.0, None),
            (150.0, 100.0, 0.0, 0.0, 0.0, Some(70.0)),
            (100.0, 100.000001, 20.0, 30.0, 20.0, Some(0.0)),
        ] {
            for side in [1.0, -1.0] {
                let mid = Pi { r: Some(r), ls: Some(ls), ls2: Some(ls2), r2: Some(r2), lm: Some(lm), la, ..pi(400.0, 0.0) };
                let a = new(&[pi(0.0, 0.0), mid, pi(300.0, 500.0 * side)]).unwrap();
                let c = a.curves[0];
                assert_eq!(c.dir, side);
                integral(&a);
                assert!((c.sc - c.ts - ls).abs() < 1e-9 && (c.m2 - c.m1 - lm).abs() < 1e-9 && (c.st - c.cs - ls2).abs() < 1e-9);
                match la {
                    Some(la) => assert!((c.m1 - c.sc - la).abs() < 1e-9),
                    None => assert!(((c.m1 - c.sc) / r - (c.cs - c.m2) / r2).abs() < 1e-12),
                }
                let end = a.at(a.length).p;
                assert!(hypot(end[0] - 300.0, end[1] - 500.0 * side) < 1e-9);
                if lm > 0.0 {
                    for s in [c.m1, c.m2] {
                        assert!((a.at(s - 1e-7).k - a.at(s + 1e-7).k).abs() < 1e-9);
                    }
                }
                let near = (0..=20_000).map(|i| a.at(c.ts + (c.st - c.ts) * i as f64 / 20_000.0).p);
                let near = near.map(|p| hypot(p[0] - 400.0, p[1])).fold(f64::MAX, f64::min);
                assert!((near - c.external).abs() < 1e-5);
            }
        }
        // iki yarıçap eşitse tek daireli kurptur
        let one = Pi { r: Some(120.0), ls: Some(40.0), ls2: Some(25.0), ..pi(400.0, 0.0) };
        let [a, b] = [one, Pi { r2: Some(120.0), ..one }].map(|p| new(&[pi(0.0, 0.0), p, pi(300.0, 500.0)]).unwrap());
        assert!((a.curves[0].t - b.curves[0].t).abs() < 1e-9 && (a.curves[0].t2 - b.curves[0].t2).abs() < 1e-9);
        for i in 0..=100 {
            let (p, q) = (a.at(a.length * i as f64 / 100.0).p, b.at(a.length * i as f64 / 100.0).p);
            assert!(hypot(p[0] - q[0], p[1] - q[1]) < 1e-9);
        }
        // sapma 90°: klotoidsiz ilk yay en çok R·π/2
        let bad = |la, ls| {
            let mid = Pi { r: Some(50.0), ls: Some(ls), r2: Some(80.0), la: Some(la), ..pi(400.0, 0.0) };
            new(&[pi(0.0, 0.0), mid, pi(400.0, 400.0)]).unwrap_err()[0]
        };
        assert!(matches!(bad(90.0, 0.0), Problem::ArcTooLong { at: 1, max } if (max - 25.0 * PI).abs() < 1e-9));
        assert_eq!(bad(10.0, 120.0), Problem::SpiralTooLong { at: 1 });
    }

    fn integral(a: &Alignment) {
        for w in a.main_points().windows(2) {
            let n = 2000;
            let h = (w[1] - w[0]) / n as f64;
            let start = a.at(w[0] + 1e-9);
            let mut p = start.p;
            let mut th = atan2(start.u[1], start.u[0]);
            // orta nokta kuralı
            for i in 0..n {
                let s = w[0] + (i as f64 + 0.5) * h;
                let k = a.at(s).k;
                let mid = th + k * h / 2.0;
                p = [p[0] + h * cos(mid), p[1] + h * sin(mid)];
                th += k * h;
            }
            let end = a.at(w[1] - 1e-9);
            assert!(hypot(p[0] - end.p[0], p[1] - end.p[1]) < 1e-5, "{w:?}: {p:?} {end:?}");
            assert!((cos(th) - end.u[0]).abs() < 1e-7 && (sin(th) - end.u[1]).abs() < 1e-7);
        }
        // konum süreklidir; doğrultu yalnız kırılmada değişir
        for s in a.main_points() {
            let (l, r) = (a.at(s - 1e-7), a.at(s + 1e-7));
            assert!(hypot(l.p[0] - r.p[0], l.p[1] - r.p[1]) < 1e-6);
        }
    }

    #[test]
    fn impossible_alignments_say_why() {
        let p = |r: f64, ls: f64| build(&[(0.0, 0.0, 0.0, 0.0), (100.0, 0.0, r, ls), (100.0, 100.0, 0.0, 0.0)]).unwrap_err();
        assert!(matches!(p(150.0, 0.0)[0], Problem::Overlap { at: 0, missing } if (missing - 50.0).abs() < 1e-9));
        assert_eq!(p(20.0, 40.0), [Problem::SpiralTooLong { at: 1 }]);
        assert_eq!(build(&[(0.0, 0.0, 0.0, 0.0)]).unwrap_err(), [Problem::TooShort]);
        assert_eq!(build(&[(0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0)]).unwrap_err(), [Problem::SamePoint { at: 0 }]);
        assert_eq!(
            build(&[(0.0, 0.0, 0.0, 0.0), (100.0, 0.0, 10.0, 0.0), (0.0, 1.0, 0.0, 0.0)]).unwrap_err(),
            [Problem::Reversal { at: 1 }]
        );
    }
}
