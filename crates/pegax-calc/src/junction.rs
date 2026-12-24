//! Kavşak geometrisi: kolların kenarlarını köşe yaylarıyla birleştiren eş düzey kavşak ve dönel kavşak; üçgen görüş alanı.
//!
//! Kollar bir merkezden çıkan düz eksenlerdir. Kolun solu ve sağı, merkezden dışarı bakana göredir. Yollar kavşak çevresinde
//! saat yönünün tersine sıralanır; `corner[i]`, `i`. kolun solu ile sonraki kolun sağı arasındadır.

use pegax_geom::math::{atan2, cos, pow, sin, tan};
use serde::Serialize;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type P2 = [f64; 2];
/// Köşeler ve sonraki köşeye kadar yayın kabarıklığı (tan(açı/4), + sola döner).
pub type Path = Vec<[f64; 3]>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    /// eksenin yönü, radyan
    pub dir: f64,
    /// eksenden sol ve sağ kenara, m
    pub left: f64,
    pub right: f64,
    /// eksenin düz sürdüğü, kavşağın kullanabileceği uzunluk
    pub length: f64,
}
impl Arm {
    fn u(&self) -> P2 {
        [cos(self.dir), sin(self.dir)]
    }
}

/// Kolun numarası 0'dan.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Problem {
    /// köşe yayı kola sığmıyor: gereken ve olan uzunluk
    Short { arm: usize, need: f64, have: f64 },
    /// dönel kavşakta bu kolun yayı sonraki kolunkiyle çakışıyor
    Overlap { arm: usize },
    /// dönel kavşakta kol, dış daireye göre çok geniş ya da halka sığmıyor
    Size,
    /// ölçü anlamsız
    Invalid,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// köşe başına bir bordür çizgisi: `i`. kolun sol kenarından sonraki kolun sağ kenarına
    pub kerbs: Vec<Path>,
    /// kapalı adalar: ortadaki, varsa üstünden geçilen halkanın içi, sonra ayırıcı adalar
    pub islands: Vec<Path>,
    /// kolların kesildiği yere kadar taşıt yolunun sınırı
    pub outline: Path,
    /// adalar düşülmüş taşıt yolu alanı, m²
    pub area: f64,
    pub island_area: f64,
    /// her kolun kesildiği uzaklık
    pub cuts: Vec<f64>,
}

/// Kapalı yolun alanı (saat yönünün tersi +).
pub fn area(p: &[[f64; 3]]) -> f64 {
    let Some(o) = p.first() else { return 0.0 };
    let mut sum = 0.0;
    for (i, a) in p.iter().enumerate() {
        let b = &p[(i + 1) % p.len()];
        sum += ((a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1])) / 2.0;
        if a[2] != 0.0 {
            // daire kesmesi: r²/2·(θ − sin θ)
            let t = 4.0 * atan2(a[2], 1.0);
            let chord2 = (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2);
            sum += chord2 / (8.0 * sin(t / 2.0).powi(2)) * (t - sin(t));
        }
    }
    sum
}

fn valid(center: P2, arms: &[Arm], more: &[f64]) -> bool {
    let sizes = arms.iter().flat_map(|a| [a.left, a.right]).all(|v| v.is_finite() && v > 0.0);
    arms.len() > 1 && sizes && center.iter().chain(more).all(|v| v.is_finite()) && arms.iter().all(|a| a.dir.is_finite() && a.length >= 0.0)
}
fn gap(a: &Arm, b: &Arm) -> f64 {
    let g = (b.dir - a.dir).rem_euclid(TAU);
    if g < 1e-9 {
        TAU
    } else {
        g
    }
}
/// Merkezden kol boyunca `x`, sola `y`.
fn along(c: P2, a: &Arm, x: f64, y: f64) -> P2 {
    let u = a.u();
    [c[0] + u[0] * x - u[1] * y, c[1] + u[1] * x + u[0] * y]
}

/// Kenarları neredeyse tek doğru olan iki kol arasında köşe aranmaz.
const STRAIGHT: f64 = 0.02;

/// Uzatılan kenarların kesiştiği yer: `i`. kol ve sonraki kol boyunca uzaklık.
fn corner(a: &Arm, b: &Arm) -> [f64; 2] {
    let g = gap(a, b);
    let (s, c) = (sin(g), cos(g));
    if s.abs() < STRAIGHT {
        return [0.0; 2];
    }
    [(b.right + a.left * c) / s, (a.left + b.right * c) / s]
}

/// Eş düzey kavşak. `radii[i]`: `i`. kol ile sonraki arasındaki köşenin yarıçapı; `reach`: bordürün kollarda sürdüğü uzunluk.
pub fn plain(center: P2, arms: &[Arm], radii: &[f64], reach: f64) -> Result<Plan, Problem> {
    let n = arms.len();
    if !valid(center, arms, radii) || radii.len() != n || radii.iter().any(|r| *r < 0.0) {
        return Err(Problem::Invalid);
    }
    // köşe başına: iki teğet noktası ve dönüş
    let corners: Vec<([f64; 2], f64)> = (0..n)
        .map(|i| {
            let (a, b) = (&arms[i], &arms[(i + 1) % n]);
            let turn = gap(a, b) - PI;
            let p = corner(a, b);
            if sin(turn).abs() < STRAIGHT || radii[i] == 0.0 {
                return (p, 0.0);
            }
            let t = radii[i] * tan(turn / 2.0).abs();
            (p.map(|p| p + t), tan(turn / 4.0))
        })
        .collect();
    let need = |i: usize| corners[i].0[0].max(corners[(i + n - 1) % n].0[1]).max(0.0);
    let mut plan = Plan::default();
    for (i, a) in arms.iter().enumerate() {
        if need(i) > a.length + 1e-9 {
            return Err(Problem::Short { arm: i, need: need(i), have: a.length });
        }
        plan.cuts.push(need(i).max(reach.min(a.length)));
    }
    for i in 0..n {
        let (a, b, j) = (&arms[i], &arms[(i + 1) % n], (i + 1) % n);
        let ([p, q], bulge) = corners[i];
        let [p, q] = [along(center, a, p, a.left), along(center, b, q, -b.right)];
        let [from, to] = [along(center, a, plan.cuts[i], a.left), along(center, b, plan.cuts[j], -b.right)];
        plan.kerbs.push(clean(vec![[from[0], from[1], 0.0], [p[0], p[1], bulge], [q[0], q[1], 0.0], [to[0], to[1], 0.0]]));
    }
    finish(&mut plan);
    Ok(plan)
}

/// Üst üste düşen köşeleri birleştirir.
fn clean(p: Path) -> Path {
    let mut out: Path = vec![];
    for v in p {
        match out.last_mut().filter(|l| (l[0] - v[0]).abs() + (l[1] - v[1]).abs() < 1e-9) {
            Some(l) => *l = v,
            None => out.push(v),
        }
    }
    out
}
fn finish(plan: &mut Plan) {
    // bordürlerin arası, kolun kesildiği yerde düz
    plan.outline = clean(plan.kerbs.concat());
    plan.island_area = plan.islands.iter().fold(0.0, |sum, p| sum + area(p));
    plan.area = area(&plan.outline) - plan.island_area;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// dış dairenin yarıçapı
    pub outer: f64,
    /// dönüş yolunun genişliği
    pub ring: f64,
    /// orta adanın çevresinde kamyonların çıkabildiği halka
    pub apron: f64,
    /// girişte ve çıkışta bordür yarıçapı
    pub entry: f64,
    pub exit: f64,
    /// ayırıcı adanın dış dairedeki genişliği ve boyu; 0 ise ada yok
    pub splitter: [f64; 2],
    /// trafik soldan: dönüş saat yönünde
    pub left_hand: bool,
}

/// Ayırıcı ada ile dönüş yolu arasındaki açıklık.
const SETBACK: f64 = 1.0;

fn circle(c: P2, r: f64) -> Path {
    vec![[c[0] + r, c[1], 1.0], [c[0] - r, c[1], 1.0]]
}

/// Dönel kavşak: her kolun kenarı, dış daireye dıştan teğet yayla bağlanır.
pub fn roundabout(center: P2, arms: &[Arm], g: &Round, reach: f64) -> Result<Plan, Problem> {
    let n = arms.len();
    let sizes = [g.outer, g.ring, g.entry, g.exit];
    let soft = [g.apron, g.splitter[0], g.splitter[1]];
    if !valid(center, arms, &sizes) || sizes.iter().any(|v| *v <= 0.0) || soft.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(Problem::Invalid);
    }
    let island = g.outer - g.ring;
    if island <= g.apron || arms.iter().any(|a| a.left.max(a.right) >= g.outer) {
        return Err(Problem::Size);
    }
    // merkeze gelen, sağdan akan trafikte dışarı bakana göre soldadır
    let radius = |left: bool| if left != g.left_hand { g.entry } else { g.exit };
    // yayın kol boyunca teğet noktası ve daireye değdiği açı
    let flare = |half: f64, r: f64| {
        let (h, d) = (half + r, g.outer + r);
        let x = (d * d - h * h).sqrt();
        (x, atan2(h, x))
    };
    let mut plan = Plan { islands: vec![circle(center, island - g.apron)], ..Default::default() };
    for (i, a) in arms.iter().enumerate() {
        let need = flare(a.left, radius(true)).0.max(flare(a.right, radius(false)).0);
        if need > a.length + 1e-9 {
            return Err(Problem::Short { arm: i, need, have: a.length });
        }
        plan.cuts.push(need.max(reach.min(a.length)));
        let [w, l] = g.splitter;
        if w > 0.0 && l > 0.0 {
            let [p, q, tip] = [(0.0, w / 2.0), (0.0, -w / 2.0), (l, 0.0)].map(|(x, y)| along(center, a, g.outer + SETBACK + x, y));
            plan.islands.push([q, tip, p].map(|p| [p[0], p[1], 0.0]).to_vec());
        }
    }
    for i in 0..n {
        let (a, b, j) = (&arms[i], &arms[(i + 1) % n], (i + 1) % n);
        let ((x0, f0), (x1, f1)) = (flare(a.left, radius(true)), flare(b.right, radius(false)));
        let sweep = gap(a, b) - f0 - f1;
        if sweep < 0.0 {
            return Err(Problem::Overlap { arm: i });
        }
        let on = |angle: f64| [center[0] + g.outer * cos(angle), center[1] + g.outer * sin(angle)];
        let points = [
            (along(center, a, plan.cuts[i], a.left), 0.0),
            (along(center, a, x0, a.left), tan((f0 - FRAC_PI_2) / 4.0)),
            (on(a.dir + f0), tan(sweep / 4.0)),
            (on(b.dir - f1), tan((f1 - FRAC_PI_2) / 4.0)),
            (along(center, b, x1, -b.right), 0.0),
            (along(center, b, plan.cuts[j], -b.right), 0.0),
        ];
        plan.kerbs.push(clean(points.map(|(p, k)| [p[0], p[1], k]).to_vec()));
    }
    finish(&mut plan);
    Ok(plan)
}

/// Orta adanın 1,5 m dışından dönen otomobilin hızı, km/sa: V = 8,6164·R^0,3673 (NCHRP 672, dışa %2 eğim, metrik).
pub fn circulating_speed(g: &Round) -> f64 {
    8.6164 * pow(g.outer - g.ring + 1.5, 0.3673)
}

/// Yol veren sürücünün gözü ana yolun kenarından bu kadar geridedir, m (AASHTO).
pub const SETBACK_EYE: f64 = 4.4;

/// Kavşakta görüş mesafesi: ana yolun hızı (km/sa) ve gereken boşluk (sn).
pub fn sight_distance(v: f64, seconds: f64) -> f64 {
    v / 3.6 * seconds
}

/// `minor` kolunda bekleyen sürücünün `major` kolundan yaklaşanı göreceği üçgen: göz, çatışma noktası, yaklaşan araç. Üçgenin içi açık
/// tutulur. Kollar neredeyse koşutsa yoktur.
pub fn sight_triangle(center: P2, arms: &[Arm], minor: usize, major: usize, distance: f64, left_hand: bool) -> Option<[P2; 3]> {
    let n = arms.len();
    let (a, b) = (&arms[minor], &arms[major]);
    // kavşağa gelen şeridin ortası
    let lane = |a: &Arm| if left_hand { -a.right / 2.0 } else { a.left / 2.0 };
    let edge = corner(a, &arms[(minor + 1) % n])[0].max(corner(&arms[(minor + n - 1) % n], a)[1]).max(0.0);
    let g = b.dir - a.dir;
    let s = sin(g);
    if s.abs() < 0.17 {
        return None;
    }
    // iki şeridin ortası kesişir: a boyunca x
    let x = (lane(a) * cos(g) - lane(b)) / s;
    let eye = along(center, a, edge + SETBACK_EYE, lane(a));
    let meet = along(center, a, x, lane(a));
    let u = b.u();
    Some([eye, meet, [meet[0] + u[0] * distance, meet[1] + u[1] * distance]])
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: P2 = [466_000.0, 4_205_000.0];
    fn arm(degrees: f64, half: f64) -> Arm {
        Arm { dir: degrees.to_radians(), left: half, right: half, length: 200.0 }
    }
    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} {b}");
    }
    /// Kırık çizgiye çevrilmiş kapalı yol.
    fn flat(p: &[[f64; 3]]) -> Vec<P2> {
        let mut out = vec![];
        for (i, a) in p.iter().enumerate() {
            let b = p[(i + 1) % p.len()];
            let t = 4.0 * a[2].atan();
            let n = if t == 0.0 { 1 } else { 2000 };
            let chord = (b[0] - a[0]).hypot(b[1] - a[1]);
            let start = (b[1] - a[1]).atan2(b[0] - a[0]) - t / 2.0;
            for k in 0..n {
                let s = t * k as f64 / n as f64;
                let r = if t == 0.0 { 0.0 } else { chord / (2.0 * (t / 2.0).sin()) };
                out.push([a[0] + r * ((start + s).sin() - start.sin()), a[1] - r * ((start + s).cos() - start.cos())]);
            }
        }
        out
    }
    fn inside(ring: &[P2], p: P2) -> bool {
        let mut odd = false;
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                odd = !odd;
            }
        }
        odd
    }

    /// Dik dört kol: kare artı dört köşe; köşede yayın dışında kalan R²(1 − π/4).
    #[test]
    fn square_crossing_by_hand() {
        let arms = [0.0, 90.0, 180.0, 270.0].map(|d| arm(d, 3.5));
        let p = plain(C, &arms, &[10.0; 4], 30.0).unwrap();
        assert!(p.cuts.iter().all(|c| (c - 30.0).abs() < 1e-9));
        near(p.area, 7.0 * 60.0 * 2.0 - 49.0 + 4.0 * 100.0 * (1.0 - PI / 4.0), 1e-6);
        // kısa kol: yayın bittiği yerde kesilir; sığmayan yay söylenir
        let p = plain(C, &arms, &[10.0; 4], 0.0).unwrap();
        near(p.cuts[0], 13.5, 1e-9);
        let short = arms.map(|a| Arm { length: 13.0, ..a });
        assert!(
            matches!(plain(C, &short, &[10.0; 4], 0.0), Err(Problem::Short { arm: 0, need, have }) if (need - 13.5).abs() < 1e-9 && have == 13.0)
        );
        // yarıçapsız: keskin köşe
        near(plain(C, &arms, &[0.0; 4], 30.0).unwrap().area, 7.0 * 60.0 * 2.0 - 49.0, 1e-6);
    }

    /// T kavşak: karşı kenar düz geçer. Eğik kolda köşeler yarıçap·tan(sapma/2) kadar açılır.
    #[test]
    fn tee_and_skew() {
        let arms = [arm(0.0, 4.0), arm(90.0, 3.0), arm(180.0, 4.0)];
        let p = plain(C, &arms, &[8.0, 6.0, 99.0], 20.0).unwrap();
        near(p.area, 8.0 * 40.0 + 6.0 * 16.0 + (64.0 + 36.0) * (1.0 - PI / 4.0), 1e-6);
        assert!(p.kerbs[2].iter().all(|q| (q[1] - C[1] + 4.0).abs() < 1e-9 && q[2] == 0.0), "{:?}", p.kerbs[2]);
        let arms = [arm(0.0, 4.0), arm(60.0, 3.0), arm(180.0, 4.0)];
        let p = plain(C, &arms, &[10.0, 10.0, 0.0], 0.0).unwrap();
        // ana yolda köşe: (3 + 4·cos60)/sin60; teğet 10·tan60
        let sixty = 60f64.to_radians();
        near(p.cuts[0], 5.0 / sixty.sin() + 10.0 * sixty.tan(), 1e-9);
        // yay iki kenara da teğet ve yarıçapı 10
        let k = &p.kerbs[0];
        let i = k.iter().position(|q| q[2] != 0.0).unwrap();
        let chord = (k[i + 1][0] - k[i][0]).hypot(k[i + 1][1] - k[i][1]);
        near(chord, 2.0 * 10.0 * sixty.sin(), 1e-9);
        near(k[i][2], -(120f64.to_radians() / 4.0).tan(), 1e-9);
        near(k[i][1] - C[1], 4.0, 1e-9);
    }

    /// Dönel kavşak, tanımından sayılır: daire, kol şeritleri ve ikisinin arasında bordür yayının dışında kalan yer.
    #[test]
    fn roundabout_by_counting() {
        let g = Round { outer: 18.0, ring: 7.0, apron: 2.0, entry: 20.0, exit: 25.0, splitter: [3.0, 12.0], left_hand: false };
        let arms = [arm(10.0, 4.0), Arm { left: 5.0, ..arm(100.0, 3.5) }, arm(215.0, 4.0)];
        let p = roundabout(C, &arms, &g, 40.0).unwrap();
        near(p.island_area, PI * 81.0 + 3.0 * 18.0, 1e-6);
        let ring = flat(&p.outline);
        // yaylar sürekli ve dış daireyle kenarlara teğet: kaba sayım yerine tanımla karşılaştırma
        let is_road = |q: P2| {
            let d = [q[0] - C[0], q[1] - C[1]];
            let r = d[0].hypot(d[1]);
            r < g.outer
                || arms.iter().any(|a| {
                    let (u, half) = ([a.dir.cos(), a.dir.sin()], |y: f64| if y > 0.0 { a.left } else { a.right });
                    let (x, y) = (d[0] * u[0] + d[1] * u[1], u[0] * d[1] - u[1] * d[0]);
                    let e = if y > 0.0 { g.entry } else { g.exit };
                    let h = half(y) + e;
                    let cx = ((g.outer + e).powi(2) - h * h).sqrt();
                    let flare = x < cx && y.abs() < h && (x - cx).hypot(y.abs() - h) > e && y.abs() * cx < h * x;
                    x > 0.0 && x < 40.0 && (y.abs() < half(y) || flare)
                })
        };
        let (mut count, step) = (0, 0.3);
        for i in -140..140 {
            for j in -140..140 {
                let q = [C[0] + (i as f64 + 0.5) * step, C[1] + (j as f64 + 0.5) * step];
                assert_eq!(inside(&ring, q), is_road(q), "{:?}", [q[0] - C[0], q[1] - C[1]]);
                count += is_road(q) as usize;
            }
        }
        near(p.area + p.island_area, count as f64 * step * step, 5.0);
        // NCHRP 672'nin ayak ve mil bağıntısı: V = 3,4614·R^0,3673
        near(circulating_speed(&g), 3.4614 * 1.609_344 * (12.5f64 / 0.3048).powf(0.3673), 0.02);
    }

    #[test]
    fn roundabout_problems() {
        let g = Round { outer: 15.0, ring: 7.0, apron: 0.0, entry: 20.0, exit: 20.0, splitter: [0.0; 2], left_hand: false };
        let of = |a: &[Arm], g: &Round| roundabout(C, a, g, 0.0).unwrap_err();
        assert_eq!(of(&[arm(0.0, 4.0), arm(60.0, 4.0), arm(200.0, 4.0)], &g), Problem::Overlap { arm: 0 });
        assert_eq!(of(&[arm(0.0, 15.0), arm(180.0, 4.0)], &g), Problem::Size);
        assert_eq!(of(&[arm(0.0, 4.0), arm(180.0, 4.0)], &Round { ring: 15.0, ..g }), Problem::Size);
        assert_eq!(of(&[arm(0.0, 4.0), arm(180.0, f64::NAN)], &g), Problem::Invalid);
        // sol trafikte giriş öteki yandadır: aynalanmış kavşak
        let arms = [arm(0.0, 4.0), arm(120.0, 4.0), arm(240.0, 4.0)];
        let g = Round { entry: 12.0, exit: 25.0, ..g };
        let [a, b] = [false, true].map(|left_hand| roundabout([0.0; 2], &arms, &Round { left_hand, ..g }, 30.0).unwrap());
        near(a.area, b.area, 1e-9);
        let end = |p: &Plan| p.kerbs[0][1];
        assert!(end(&a)[0] < end(&b)[0], "{:?} {:?}", end(&a), end(&b));
    }

    /// Dik T kavşak, sağdan trafik. Göz ana yolun kenarından 4,4 m geride; 60 km/sa ve 7,5 sn → 125 m.
    #[test]
    fn sight_triangle_by_hand() {
        let arms = [arm(0.0, 3.5), arm(90.0, 3.0), arm(180.0, 3.5)];
        let d = sight_distance(60.0, 7.5);
        near(d, 125.0, 1e-9);
        let want = |major: usize, left: bool, w: [[f64; 2]; 3]| {
            let t = sight_triangle([0.0; 2], &arms, 1, major, d, left).unwrap();
            for (a, b) in t.iter().flatten().zip(w.iter().flatten()) {
                near(*a, *b, 1e-9);
            }
        };
        // güneye giden sürücü batıdaki şeridinde (x = −1,5); doğudan gelen kuzey şeritte (y = +1,75), batıdan gelen güneyde
        want(0, false, [[-1.5, 7.9], [-1.5, 1.75], [123.5, 1.75]]);
        want(2, false, [[-1.5, 7.9], [-1.5, -1.75], [-126.5, -1.75]]);
        want(0, true, [[1.5, 7.9], [1.5, -1.75], [126.5, -1.75]]);
        assert!(sight_triangle([0.0; 2], &arms, 0, 2, d, false).is_none());
    }
}
