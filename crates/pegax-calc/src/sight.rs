//! Üç boyutlu görüş mesafesi: sürücünün, önündeki yolda belirli yükseklikteki cismi ne kadar uzaktan gördüğü. Görüşü yolun kendisi
//! (tepe kurbu, dever), yarma şevleri ve arazi keser. Şartname `RoadCheck.sight`; aynı yol ve yüzeyle hakemle bit bit aynıdır
//! (`pegax-diff --yol`). Şartname ölçülmüş yola bakar, burada yolun yüzeyi tasarımdan gelir ([`Built`]).

use crate::check::{Issue, Rule, Severity};
use crate::earthwork::{cross_section, read};
use crate::road::Design;
use crate::standard::{self, at};
use pegax_tin::Tin;

/// Sürücü gözünün ve duruşta görülmesi gereken cismin yüksekliği; geçişte ikisi de göz yüksekliğindedir (m).
pub const EYE: f64 = 1.08;
pub const TARGET: f64 = 0.20;
/// Cismin uzaklığı bu adımlarla büyür (m).
const STEP: f64 = 5.0;

/// Görüşün bakıldığı yol.
pub trait Scene {
    fn length(&self) -> f64;
    /// Eksenin yeri ve birim doğrultusu.
    fn at(&self, s: f64) -> ([f64; 2], [f64; 2]);
    /// Yol yüzeyinin kotu; `right` eksenden sağa.
    fn road(&self, s: f64, right: f64) -> f64;
    /// `p`'deki en üst yüzey: yol, şev ya da arazi. `s`, `p`'nin yaklaşık istasyonudur; bilinmiyorsa NaN.
    fn surface(&self, s: f64, p: [f64; 2]) -> f64;
}

/// Şerit ve hız.
#[derive(Clone, Copy, Debug)]
pub struct Driver {
    pub speed: f64,
    /// şerit ortalarının, gidiş yönünde eksenden sağa uzaklığı; en kötüsü alınır
    pub lanes: [f64; 2],
    /// karşı yönün şeridinden geçiş yapılabilen yol
    pub two_way: bool,
}

/// Yol boyunca görüş. İlk değer ileri, ikincisi geri gidişte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight {
    pub s: Vec<f64>,
    pub available: Vec<[f64; 2]>,
    pub needed: Vec<[f64; 2]>,
    /// geçiş görüşü olan yerlerin yüzdesi; bölünmüş yolda NaN
    pub passing: f64,
}

/// `s0`'dan `dir` yönünde, `h[0]` yükseklikteki gözün `h[1]` yükseklikteki cismi gördüğü en büyük uzaklık (5 m'nin katı; en çok
/// `limit`). Yolun ucu görülüyorsa kısıt yoktur.
fn available(g: &impl Scene, s0: f64, dir: f64, off: f64, h: [f64; 2], limit: f64) -> f64 {
    let place = |s: f64| {
        let (p, u) = g.at(s);
        [p[0] + u[1] * dir * off, p[1] + -u[0] * dir * off]
    };
    let e = place(s0);
    let ez = g.road(s0, dir * off) + h[0];
    let (mut d, mut last) = (STEP, 0.0);
    while d <= limit + 1e-6 {
        let s1 = s0 + dir * d;
        if s1 < 0.0 || s1 > g.length() {
            return limit;
        }
        let t = place(s1);
        let tz = g.road(s1, dir * off) + h[1];
        let n = ((d / 2.5) as i32).max(2);
        let blocked = (1..n).any(|k| {
            let f = k as f64 / n as f64;
            let p = [e[0] + (t[0] - e[0]) * f, e[1] + (t[1] - e[1]) * f];
            g.surface(s0 + dir * d * f, p) > ez + (tz - ez) * f
        });
        if blocked {
            return last;
        }
        last = d;
        d += STEP;
    }
    last
}

pub fn sight(g: &(impl Scene + Sync), c: &Driver) -> Sight {
    let (v, l) = (c.speed, g.length());
    let step = match l {
        l if l < 3000.0 => 10.0,
        l if l < 10_000.0 => 20.0,
        _ => 40.0,
    };
    let n = (l / step) as usize + 1;
    let s: Vec<f64> = (0..n).map(|i| (i as f64 * step).min(l)).collect();
    let limit = (standard::dgm(v, -0.08) * 1.25).max(60.0);
    let ggm = at(&standard::GGM, v);
    let passing = c.two_way && !ggm.is_nan();
    let z = |s: f64| g.road(s, 0.0);
    let lanes = if c.lanes[0] == c.lanes[1] { &c.lanes[..1] } else { &c.lanes[..] };
    let one = |s: f64| {
        let worst = |dir: f64| lanes.iter().map(|off| available(g, s, dir, *off, [EYE, TARGET], limit)).fold(f64::INFINITY, f64::min);
        // önündeki yolun eğimine göre: iniş uzatır
        let ahead = (z((s + 100.0).min(l)) - z(s)) / 100f64.min(l - s).max(1.0);
        let behind = (z((s - 100.0).max(0.0)) - z(s)) / 100f64.min(s).max(1.0);
        let pass = (passing && s + ggm <= l).then(|| available(g, s, 1.0, 0.0, [EYE, EYE], ggm) >= ggm - 5.0);
        ([worst(1.0), worst(-1.0)], [standard::dgm(v, ahead), standard::dgm(v, behind)], pass)
    };
    // istasyonlar bağımsızdır; sıra korunur
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let one = &one;
    let all: Vec<_> = std::thread::scope(|scope| {
        let parts: Vec<_> =
            s.chunks(n.div_ceil(threads)).map(|part| scope.spawn(move || part.iter().map(|s| one(*s)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().expect("görüş hesabı")).collect()
    });
    let (total, ok) = all.iter().filter_map(|a| a.2).fold((0.0, 0.0), |(n, k), p| (n + 1.0, k + p as u8 as f64));
    Sight {
        s,
        available: all.iter().map(|a| a.0).collect(),
        needed: all.iter().map(|a| a.1).collect(),
        passing: if total > 0.0 { 100.0 * ok / total } else { f64::NAN },
    }
}

/// Duruş görüşünün yetmediği kesimler: önce ileri, sonra geri gidiş. Yolun ucuna gereken mesafeden yakın yerler sayılmaz.
pub fn issues(q: &Sight, length: f64) -> Vec<Issue> {
    let mut out = vec![];
    for (dir, rule) in [(0, Rule::SightAhead), (1, Rule::SightBack)] {
        let short = |i: usize| {
            let (s, need) = (q.s[i], q.needed[i][dir]);
            let at_end = if dir == 0 { s + need > length } else { s - need < 0.0 };
            !at_end && q.available[i][dir] < need - 2.5
        };
        let mut i = 0;
        while i < q.s.len() {
            if !short(i) {
                i += 1;
                continue;
            }
            let (mut j, mut worst) = (i, i);
            while j + 1 < q.s.len() && short(j + 1) {
                j += 1;
                if q.available[j][dir] < q.available[worst][dir] {
                    worst = j;
                }
            }
            let values = vec![q.available[worst][dir], q.needed[worst][dir]];
            let reference = "Tablo 3-1, Denklem 3-1, Bölüm 3.2.2.4";
            out.push(Issue { s0: q.s[i], s1: q.s[j], severity: Severity::Error, rule, values, reference });
            i = j + 1;
        }
    }
    out
}

/// Bir kesitteki yüzey.
struct Slice {
    /// sol ve sağ platform: yarı genişlik ve eğim
    sides: [[f64; 3]; 2],
    /// şevler dahil kesit çizgisi
    line: Vec<[f64; 2]>,
}

/// Tasarlanan yol: platform, şevler ve dışında arazi.
pub struct Built<'a> {
    d: &'a Design,
    t: &'a Tin,
    step: f64,
    slices: Vec<Slice>,
}

/// Yüzeyin okunduğu kesitlerin aralığı, m.
const SLICE: f64 = 5.0;

impl<'a> Built<'a> {
    pub fn new(d: &'a Design, t: &'a Tin) -> Built<'a> {
        let l = d.alignment.length;
        let n = (l / SLICE).ceil().clamp(1.0, 20_000.0) as usize;
        let step = l / n as f64;
        let slice = |i: usize| {
            let s = i as f64 * step;
            Slice { sides: d.sides(s).map(|q| [d.half_width(&q), q.slope, q.median]), line: cross_section(d, t, s).design }
        };
        Built { d, t, step, slices: (0..=n).map(slice).collect() }
    }
    fn between(&self, s: f64) -> (&Slice, &Slice, f64) {
        let x = (s / self.step).clamp(0.0, (self.slices.len() - 1) as f64);
        let i = (x as usize).min(self.slices.len() - 2);
        (&self.slices[i], &self.slices[i + 1], x - i as f64)
    }
    pub fn driver(&self) -> Driver {
        let (u, divided) = (&self.d.used, self.d.class.divided);
        let lane = u.lanes / if divided { 2.0 } else { 1.0 };
        Driver { speed: u.speed, lanes: [u.median + lane / 2.0, u.median + u.lanes - lane / 2.0], two_way: !divided }
    }
}

impl Scene for Built<'_> {
    fn length(&self) -> f64 {
        self.d.alignment.length
    }
    fn at(&self, s: f64) -> ([f64; 2], [f64; 2]) {
        let a = self.d.alignment.at(s);
        (a.p, a.u)
    }
    fn road(&self, s: f64, right: f64) -> f64 {
        let (a, b, f) = self.between(s);
        let k = (right >= 0.0) as usize;
        let slope = a.sides[k][1] + (b.sides[k][1] - a.sides[k][1]) * f;
        self.d.profile.z(s) + slope * (right.abs() - (a.sides[k][2] + (b.sides[k][2] - a.sides[k][2]) * f)).max(0.0)
    }
    fn surface(&self, s: f64, p: [f64; 2]) -> f64 {
        let (c, u) = Scene::at(self, s);
        let right = (p[0] - c[0]) * u[1] - (p[1] - c[1]) * u[0];
        let (a, b, f) = self.between(s);
        let k = (right >= 0.0) as usize;
        if right.abs() <= a.sides[k][0] + (b.sides[k][0] - a.sides[k][0]) * f {
            return self.road(s, right);
        }
        // iki kesitin arasında doğrusal; kesitin dışı arazidir
        let mut ground = None;
        let mut z = |q: &Slice| match read(&q.line, right, right) {
            z if z.is_nan() => *ground.get_or_insert_with(|| self.t.z_at(p[0], p[1])),
            z => z,
        };
        let (za, zb) = (z(a), z(b));
        za + (zb - za) * f
    }
}
