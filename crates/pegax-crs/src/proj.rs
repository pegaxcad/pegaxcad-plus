//! Projeksiyonlar (radyan ↔ metre), EPSG Guidance Note 7-2 formülleri. Değişken adları kaynaktaki gibidir.

use crate::library::Def;
use pegax_geom::math::{asin, atan, atan2, atanh, cos, cosh, exp, hypot, ln, pow, sin, sinh, tan, to_radians};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Ellipsoid {
    pub a: f64,
    pub f: f64,
    pub e2: f64,
    pub e: f64,
}

impl Ellipsoid {
    pub fn new(a: f64, rf: f64) -> Self {
        let f = 1.0 / rf;
        let e2 = f * (2.0 - f);
        Ellipsoid { a, f, e2, e: e2.sqrt() }
    }
    /// ((1 − e·sinφ) / (1 + e·sinφ))^(e/2)
    fn g(&self, s: f64) -> f64 {
        pow((1.0 - self.e * s) / (1.0 + self.e * s), self.e / 2.0)
    }
    fn t(&self, phi: f64) -> f64 {
        tan(PI / 4.0 - phi / 2.0) / self.g(sin(phi))
    }
    fn m(&self, phi: f64) -> f64 {
        let s = sin(phi);
        cos(phi) / (1.0 - self.e2 * s * s).sqrt()
    }
    /// `t`'den enlem (yinelemeyle).
    fn phi_from_t(&self, t: f64) -> f64 {
        let mut phi = PI / 2.0 - 2.0 * atan(t);
        for _ in 0..15 {
            let next = PI / 2.0 - 2.0 * atan(t * self.g(sin(phi)));
            if (next - phi).abs() < 1e-14 {
                return next;
            }
            phi = next;
        }
        phi
    }
}

/// Boylam farkını ±π arasına getirir. Anlamsız büyük değerde NaN (hakem orada pratikte sonsuza dek döner).
fn wrap(l: f64) -> f64 {
    if l.is_nan() || l.abs() > 1e3 {
        return f64::NAN;
    }
    let mut x = l;
    while x > PI {
        x -= 2.0 * PI;
    }
    while x < -PI {
        x += 2.0 * PI;
    }
    x
}

#[derive(Clone, Debug)]
pub enum Projection {
    Tm(Tm),
    Lcc(Lcc),
    Stereographic(Stereographic),
    Hotine(Hotine),
    Polar(Polar),
    Cassini(Cassini),
    Mercator(Mercator),
    /// tanınmayan yöntem: sonuç NaN
    Unknown,
}

impl Projection {
    pub fn new(d: &Def) -> Projection {
        let ell = Ellipsoid::new(d.a, d.rf);
        let m = |code| d.param(code).unwrap_or(0.0);
        let k = |code| d.param(code).unwrap_or(1.0);
        let r = |code| to_radians(m(code));
        let origin = [m(8806), m(8807)];
        match &d.method[..] {
            "TM" | "TMSO" => Projection::Tm(Tm::new(ell, r(8801), r(8802), k(8805), origin, d.method == "TMSO")),
            "LCC1" => Projection::Lcc(Lcc::new(ell, r(8801), r(8802), [r(8801); 2], k(8805), origin, true)),
            "LCC2" => Projection::Lcc(Lcc::new(ell, r(8821), r(8822), [r(8823), r(8824)], 1.0, [m(8826), m(8827)], false)),
            "OSTE" => Projection::Stereographic(Stereographic::new(ell, r(8801), r(8802), k(8805), origin)),
            "HOMA" => Projection::Hotine(Hotine::new(ell, [r(8811), r(8812), r(8813), r(8814)], k(8815), origin, false)),
            "HOMB" => Projection::Hotine(Hotine::new(ell, [r(8811), r(8812), r(8813), r(8814)], k(8815), [m(8816), m(8817)], true)),
            "PSA" => Projection::Polar(Polar::new(ell, r(8801) > 0.0, r(8802), k(8805), origin)),
            "PSB" => Projection::Polar(Polar::new(ell, m(8832) >= 0.0, r(8833), Polar::scale(&ell, r(8832)), origin)),
            "CASS" => Projection::Cassini(Cassini::new(ell, r(8801), r(8802), origin)),
            "MERCA" => Projection::Mercator(Mercator { ell, lam0: r(8802), k0: k(8805), origin, sphere: false }),
            "MERCB" => {
                let s = sin(r(8823));
                let k0 = cos(r(8823)) / (1.0 - ell.e2 * (s * s)).sqrt();
                Projection::Mercator(Mercator { ell, lam0: r(8802), k0, origin, sphere: false })
            }
            "MERCPV" => Projection::Mercator(Mercator { ell, lam0: r(8802), k0: 1.0, origin, sphere: true }),
            _ => Projection::Unknown,
        }
    }

    pub fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        match self {
            Projection::Tm(p) => p.forward(phi, lam),
            Projection::Lcc(p) => p.forward(phi, lam),
            Projection::Stereographic(p) => p.forward(phi, lam),
            Projection::Hotine(p) => p.forward(phi, lam),
            Projection::Polar(p) => p.forward(phi, lam),
            Projection::Cassini(p) => p.forward(phi, lam),
            Projection::Mercator(p) => p.forward(phi, lam),
            Projection::Unknown => [f64::NAN; 2],
        }
    }
    /// → [enlem, boylam]
    pub fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        match self {
            Projection::Tm(p) => p.inverse(x, y),
            Projection::Lcc(p) => p.inverse(x, y),
            Projection::Stereographic(p) => p.inverse(x, y),
            Projection::Hotine(p) => p.inverse(x, y),
            Projection::Polar(p) => p.inverse(x, y),
            Projection::Cassini(p) => p.inverse(x, y),
            Projection::Mercator(p) => p.inverse(x, y),
            Projection::Unknown => [f64::NAN; 2],
        }
    }
}

/// Transverse Mercator, Krüger n⁶ serisi (Karney 2011).
#[derive(Clone, Debug)]
pub struct Tm {
    ell: Ellipsoid,
    lam0: f64,
    k0: f64,
    origin: [f64; 2],
    /// güneye yönelik (EPSG 9808): çizim koordinatı batı ve güney değerlerinin eksilisidir
    south: bool,
    radius: f64,
    al: [f64; 6],
    be: [f64; 6],
    xi0: f64,
}

impl Tm {
    #[rustfmt::skip]
    fn new(ell: Ellipsoid, phi0: f64, lam0: f64, k0: f64, origin: [f64; 2], south: bool) -> Tm {
        let n = ell.f / (2.0 - ell.f);
        let p = |k: i32| pow(n, k as f64);
        let al = [
            n / 2.0 - 2.0 / 3.0 * n * n + 5.0 / 16.0 * p(3) + 41.0 / 180.0 * p(4) - 127.0 / 288.0 * p(5) + 7891.0 / 37800.0 * p(6),
            13.0 / 48.0 * n * n - 3.0 / 5.0 * p(3) + 557.0 / 1440.0 * p(4) + 281.0 / 630.0 * p(5) - 1983433.0 / 1935360.0 * p(6),
            61.0 / 240.0 * p(3) - 103.0 / 140.0 * p(4) + 15061.0 / 26880.0 * p(5) + 167603.0 / 181440.0 * p(6),
            49561.0 / 161280.0 * p(4) - 179.0 / 168.0 * p(5) + 6601661.0 / 7257600.0 * p(6),
            34729.0 / 80640.0 * p(5) - 3418889.0 / 1995840.0 * p(6),
            212378941.0 / 319334400.0 * p(6),
        ];
        let be = [
            n / 2.0 - 2.0 / 3.0 * n * n + 37.0 / 96.0 * p(3) - 1.0 / 360.0 * p(4) - 81.0 / 512.0 * p(5) + 96199.0 / 604800.0 * p(6),
            1.0 / 48.0 * n * n + 1.0 / 15.0 * p(3) - 437.0 / 1440.0 * p(4) + 46.0 / 105.0 * p(5) - 1118711.0 / 3870720.0 * p(6),
            17.0 / 480.0 * p(3) - 37.0 / 840.0 * p(4) - 209.0 / 4480.0 * p(5) + 5569.0 / 90720.0 * p(6),
            4397.0 / 161280.0 * p(4) - 11.0 / 504.0 * p(5) - 830251.0 / 7257600.0 * p(6),
            4583.0 / 161280.0 * p(5) - 108847.0 / 3991680.0 * p(6),
            20648693.0 / 638668800.0 * p(6),
        ];
        let c = atan(conformal(&ell, phi0));
        let xi0 = (1..).zip(al).fold(c, |x, (j, a)| x + a * sin((2 * j) as f64 * c));
        let radius = ell.a / (1.0 + n) * (1.0 + n * n / 4.0 + p(4) / 64.0 + p(6) / 256.0);
        Tm { ell, lam0, k0, origin, south, radius, al, be, xi0 }
    }

    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let dl = wrap(lam - self.lam0);
        let t = conformal(&self.ell, phi);
        let (xi1, eta1) = (atan2(t, cos(dl)), atanh(sin(dl) / (1.0 + t * t).sqrt()));
        let (mut xi, mut eta) = (xi1, eta1);
        for (j, a) in (1..).zip(self.al) {
            let m = (2 * j) as f64;
            xi += a * sin(m * xi1) * cosh(m * eta1);
            eta += a * cos(m * xi1) * sinh(m * eta1);
        }
        let (x, y) = (self.k0 * self.radius * eta, self.k0 * self.radius * (xi - self.xi0));
        let [fe, fn_] = self.origin;
        if self.south {
            [x - fe, y - fn_]
        } else {
            [fe + x, fn_ + y]
        }
    }

    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let [fe, fn_] = self.origin;
        let (x, y) = if self.south { (x + fe, y + fn_) } else { (x - fe, y - fn_) };
        let (xi, eta) = (y / (self.k0 * self.radius) + self.xi0, x / (self.k0 * self.radius));
        let (mut xi1, mut eta1) = (xi, eta);
        for (j, b) in (1..).zip(self.be) {
            let m = (2 * j) as f64;
            xi1 -= b * sin(m * xi) * cosh(m * eta);
            eta1 -= b * cos(m * xi) * sinh(m * eta);
        }
        let Ellipsoid { e, e2, .. } = self.ell;
        let target = sin(xi1) / (sinh(eta1) * sinh(eta1) + cos(xi1) * cos(xi1)).sqrt();
        let mut tau = target;
        for _ in 0..8 {
            let s = sinh(e * atanh(e * tau / (1.0 + tau * tau).sqrt()));
            let ti = tau * (1.0 + s * s).sqrt() - s * (1.0 + tau * tau).sqrt();
            tau += (target - ti) / (1.0 + ti * ti).sqrt() * (1.0 + (1.0 - e2) * tau * tau) / ((1.0 - e2) * (1.0 + tau * tau).sqrt());
        }
        [atan(tau), self.lam0 + atan2(sinh(eta1), cos(xi1))]
    }
}

/// Konform enlemin tanjantı.
fn conformal(ell: &Ellipsoid, phi: f64) -> f64 {
    sinh(atanh(sin(phi)) - ell.e * atanh(ell.e * sin(phi)))
}

/// Lambert konform konik, bir ya da iki standart paralelli.
#[derive(Clone, Debug)]
pub struct Lcc {
    ell: Ellipsoid,
    lam0: f64,
    k0: f64,
    origin: [f64; 2],
    n: f64,
    f: f64,
    r0: f64,
}

impl Lcc {
    fn new(ell: Ellipsoid, phi0: f64, lam0: f64, [phi1, phi2]: [f64; 2], k0: f64, origin: [f64; 2], one: bool) -> Lcc {
        let (m1, m2, t1, t2) = (ell.m(phi1), ell.m(phi2), ell.t(phi1), ell.t(phi2));
        let n = if one || (phi1 - phi2).abs() < 1e-12 { sin(phi1) } else { (ln(m1) - ln(m2)) / (ln(t1) - ln(t2)) };
        let f = m1 / (n * pow(t1, n));
        Lcc { ell, lam0, k0, origin, n, f, r0: ell.a * f * pow(ell.t(phi0), n) * k0 }
    }
    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let r = self.ell.a * self.f * pow(self.ell.t(phi), self.n) * self.k0;
        let th = self.n * wrap(lam - self.lam0);
        [self.origin[0] + r * sin(th), self.origin[1] + self.r0 - r * cos(th)]
    }
    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let (dx, dy) = (x - self.origin[0], self.r0 - (y - self.origin[1]));
        let sg = if self.n > 0.0 { 1.0 } else { -1.0 };
        let r = sg * (dx * dx + dy * dy).sqrt();
        let t = pow(r / (self.ell.a * self.f * self.k0), 1.0 / self.n);
        [self.ell.phi_from_t(t), atan2(sg * dx, sg * dy) / self.n + self.lam0]
    }
}

/// Eğik stereografik (EPSG 9809).
#[derive(Clone, Debug)]
pub struct Stereographic {
    ell: Ellipsoid,
    lam0: f64,
    k0: f64,
    origin: [f64; 2],
    r: f64,
    n: f64,
    c: f64,
    chi0: f64,
}

impl Stereographic {
    fn new(ell: Ellipsoid, phi0: f64, lam0: f64, k0: f64, origin: [f64; 2]) -> Self {
        let Ellipsoid { a, e2, e, .. } = ell;
        let s0 = sin(phi0);
        let rho0 = a * (1.0 - e2) / pow(1.0 - e2 * s0 * s0, 1.5);
        let nu0 = a / (1.0 - e2 * s0 * s0).sqrt();
        let n = (1.0 + e2 * pow(cos(phi0), 4.0) / (1.0 - e2)).sqrt();
        let (s1, s2) = ((1.0 + s0) / (1.0 - s0), (1.0 - e * s0) / (1.0 + e * s0));
        let w1 = pow(s1 * pow(s2, e), n);
        let sin_chi = (w1 - 1.0) / (w1 + 1.0);
        let c = (n + s0) * (1.0 - sin_chi) / ((n - s0) * (1.0 + sin_chi));
        let w2 = c * w1;
        Stereographic { ell, lam0, k0, origin, r: (rho0 * nu0).sqrt(), n, c, chi0: asin((w2 - 1.0) / (w2 + 1.0)) }
    }
    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let Self { lam0, k0, r, n, c, chi0, .. } = *self;
        let e = self.ell.e;
        let l = n * wrap(lam - lam0) + lam0;
        let s = sin(phi);
        let (sa, sb) = ((1.0 + s) / (1.0 - s), (1.0 - e * s) / (1.0 + e * s));
        let w = c * pow(sa * pow(sb, e), n);
        let chi = asin((w - 1.0) / (w + 1.0));
        let b = 1.0 + sin(chi) * sin(chi0) + cos(chi) * cos(chi0) * cos(l - lam0);
        [
            self.origin[0] + 2.0 * r * k0 * cos(chi) * sin(l - lam0) / b,
            self.origin[1] + 2.0 * r * k0 * (sin(chi) * cos(chi0) - cos(chi) * sin(chi0) * cos(l - lam0)) / b,
        ]
    }
    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let Self { lam0, k0, r, n, c, chi0, .. } = *self;
        let e2 = self.ell.e2;
        let (dx, dy) = (x - self.origin[0], y - self.origin[1]);
        let g = 2.0 * r * k0 * tan(PI / 4.0 - chi0 / 2.0);
        let h = 4.0 * r * k0 * tan(chi0) + g;
        let i = atan(dx / (h + dy));
        let j = atan(dx / (g - dy)) - i;
        let chi = chi0 + 2.0 * atan((dy - dx * tan(j / 2.0)) / (2.0 * r * k0));
        let l = j + 2.0 * i + lam0;
        let lam = (l - lam0) / n + lam0;
        let psi = 0.5 * ln((1.0 + sin(chi)) / (c * (1.0 - sin(chi)))) / n;
        let mut phi = 2.0 * atan(exp(psi)) - PI / 2.0;
        for _ in 0..15 {
            let s = sin(phi);
            let psi_i = ln(tan(phi / 2.0 + PI / 4.0) * self.ell.g(s));
            phi -= (psi_i - psi) * cos(phi) * (1.0 - e2 * s * s) / (1.0 - e2);
        }
        [phi, lam]
    }
}

/// Hotine eğik Mercator, A (9812) ve B (9815).
#[derive(Clone, Debug)]
pub struct Hotine {
    ell: Ellipsoid,
    /// yamuk ızgaradan düzeltilmişe dönüklük
    gc: f64,
    origin: [f64; 2],
    a: f64,
    b: f64,
    h: f64,
    g0: f64,
    lam0: f64,
    /// B türünde `u`'nun merkezdeki değeri; A türünde 0
    uc: f64,
}

impl Hotine {
    fn new(ell: Ellipsoid, [phic, lamc, alc, gc]: [f64; 4], kc: f64, origin: [f64; 2], variant_b: bool) -> Self {
        let Ellipsoid { e2, .. } = ell;
        let s = sin(phic);
        let sign = if phic == 0.0 { 0.0 } else { phic.signum() };
        let b = (1.0 + e2 * pow(cos(phic), 4.0) / (1.0 - e2)).sqrt();
        let a = ell.a * b * kc * (1.0 - e2).sqrt() / (1.0 - e2 * s * s);
        let d = (b * (1.0 - e2).sqrt() / (cos(phic) * (1.0 - e2 * s * s).sqrt())).max(1.0);
        let f = d + if phic < 0.0 { -1.0 } else { 1.0 } * (d * d - 1.0).sqrt();
        let g = (f - 1.0 / f) / 2.0;
        let g0 = asin((sin(alc) / d).clamp(-1.0, 1.0));
        let lam0 = lamc - asin((g * tan(g0)).clamp(-1.0, 1.0)) / b;
        let uc = if (alc - PI / 2.0).abs() < 1e-12 { a * (lamc - lam0) } else { (a / b) * atan((d * d - 1.0).sqrt() / cos(alc)) * sign };
        Hotine { ell, gc, origin, a, b, h: f * pow(ell.t(phic), b), g0, lam0, uc: if variant_b { uc.abs() * sign } else { 0.0 } }
    }
    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let Self { gc, a, b, h, g0, .. } = *self;
        let q = h / pow(self.ell.t(phi), b);
        let (s, t) = ((q - 1.0 / q) / 2.0, (q + 1.0 / q) / 2.0);
        let dl = wrap(lam - self.lam0);
        let v1 = sin(b * dl);
        let u1 = (-v1 * cos(g0) + s * sin(g0)) / t;
        let v = a * ln((1.0 - u1) / (1.0 + u1)) / (2.0 * b);
        let u = a * atan2(s * cos(g0) + v1 * sin(g0), cos(b * dl)) / b - self.uc;
        [v * cos(gc) + u * sin(gc) + self.origin[0], u * cos(gc) - v * sin(gc) + self.origin[1]]
    }
    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let Self { gc, a, b, h, g0, .. } = *self;
        let (dx, dy) = (x - self.origin[0], y - self.origin[1]);
        let v = dx * cos(gc) - dy * sin(gc);
        let u = dy * cos(gc) + dx * sin(gc) + self.uc;
        let q = exp(-b * v / a);
        let (s, t) = ((q - 1.0 / q) / 2.0, (q + 1.0 / q) / 2.0);
        let v1 = sin(b * u / a);
        let u1 = ((v1 * cos(g0) + s * sin(g0)) / t).clamp(-1.0 + 1e-15, 1.0 - 1e-15);
        let t1 = pow(h / ((1.0 + u1) / (1.0 - u1)).sqrt(), 1.0 / b);
        [self.ell.phi_from_t(t1), self.lam0 - atan2(s * cos(g0) - v1 * sin(g0), cos(b * u / a)) / b]
    }
}

/// Kutup stereografik, A (9810) ve B (9829).
#[derive(Clone, Debug)]
pub struct Polar {
    ell: Ellipsoid,
    north: bool,
    lam0: f64,
    k0: f64,
    origin: [f64; 2],
    c: f64,
}

impl Polar {
    fn new(ell: Ellipsoid, north: bool, lam0: f64, k0: f64, origin: [f64; 2]) -> Self {
        Polar { ell, north, lam0, k0, origin, c: Self::constant(&ell) }
    }
    fn constant(ell: &Ellipsoid) -> f64 {
        (pow(1.0 + ell.e, 1.0 + ell.e) * pow(1.0 - ell.e, 1.0 - ell.e)).sqrt()
    }
    /// B türünde standart paralelden kutuptaki ölçek.
    fn scale(ell: &Ellipsoid, phic: f64) -> f64 {
        let p = phic.abs();
        if (p - PI / 2.0).abs() < 1e-12 {
            1.0
        } else {
            ell.m(p) * Self::constant(ell) / (2.0 * ell.t(p))
        }
    }
    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let t = self.ell.t(if self.north { phi } else { -phi });
        let rho = 2.0 * self.ell.a * self.k0 * t / self.c;
        let dl = lam - self.lam0;
        let y = rho * cos(dl);
        [self.origin[0] + rho * sin(dl), if self.north { self.origin[1] - y } else { self.origin[1] + y }]
    }
    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let (dx, dy) = (x - self.origin[0], y - self.origin[1]);
        let t = hypot(dx, dy) * self.c / (2.0 * self.ell.a * self.k0);
        let p = self.ell.phi_from_t(t);
        if self.north {
            [p, self.lam0 + atan2(dx, -dy)]
        } else {
            [-p, self.lam0 + atan2(dx, dy)]
        }
    }
}

/// Cassini-Soldner (9806).
#[derive(Clone, Debug)]
pub struct Cassini {
    ell: Ellipsoid,
    lam0: f64,
    origin: [f64; 2],
    m0: f64,
}

impl Cassini {
    fn new(ell: Ellipsoid, phi0: f64, lam0: f64, origin: [f64; 2]) -> Self {
        Cassini { ell, lam0, origin, m0: Self::meridian(&ell, phi0) }
    }
    /// Meridyen yayı uzunluğu.
    fn meridian(ell: &Ellipsoid, p: f64) -> f64 {
        let e2 = ell.e2;
        let e6 = pow(e2, 3.0);
        ell.a
            * ((1.0 - e2 / 4.0 - 3.0 * e2 * e2 / 64.0 - 5.0 * e6 / 256.0) * p
                - (3.0 * e2 / 8.0 + 3.0 * e2 * e2 / 32.0 + 45.0 * e6 / 1024.0) * sin(2.0 * p)
                + (15.0 * e2 * e2 / 256.0 + 45.0 * e6 / 1024.0) * sin(4.0 * p)
                - (35.0 * e6 / 3072.0) * sin(6.0 * p))
    }
    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let Ellipsoid { a, e2, .. } = self.ell;
        let al = wrap(lam - self.lam0) * cos(phi);
        let t = pow(tan(phi), 2.0);
        let c = e2 * pow(cos(phi), 2.0) / (1.0 - e2);
        let nu = a / (1.0 - e2 * pow(sin(phi), 2.0)).sqrt();
        [
            self.origin[0] + nu * (al - t * pow(al, 3.0) / 6.0 - (8.0 - t + 8.0 * c) * t * pow(al, 5.0) / 120.0),
            self.origin[1] + Self::meridian(&self.ell, phi) - self.m0
                + nu * tan(phi) * (al * al / 2.0 + (5.0 - t + 6.0 * c) * pow(al, 4.0) / 24.0),
        ]
    }
    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let Ellipsoid { a, e2, .. } = self.ell;
        let m1 = self.m0 + (y - self.origin[1]);
        let mu = m1 / (a * (1.0 - e2 / 4.0 - 3.0 * e2 * e2 / 64.0 - 5.0 * pow(e2, 3.0) / 256.0));
        let e1 = (1.0 - (1.0 - e2).sqrt()) / (1.0 + (1.0 - e2).sqrt());
        let p1 = mu
            + (3.0 * e1 / 2.0 - 27.0 * pow(e1, 3.0) / 32.0) * sin(2.0 * mu)
            + (21.0 * e1 * e1 / 16.0 - 55.0 * pow(e1, 4.0) / 32.0) * sin(4.0 * mu)
            + (151.0 * pow(e1, 3.0) / 96.0) * sin(6.0 * mu)
            + (1097.0 * pow(e1, 4.0) / 512.0) * sin(8.0 * mu);
        let t1 = pow(tan(p1), 2.0);
        let w = 1.0 - e2 * pow(sin(p1), 2.0);
        let (nu1, rho1) = (a / w.sqrt(), a * (1.0 - e2) / pow(w, 1.5));
        let d = (x - self.origin[0]) / nu1;
        [
            p1 - (nu1 * tan(p1) / rho1) * (d * d / 2.0 - (1.0 + 3.0 * t1) * pow(d, 4.0) / 24.0),
            self.lam0 + (d - t1 * pow(d, 3.0) / 3.0 + (1.0 + 3.0 * t1) * t1 * pow(d, 5.0) / 15.0) / cos(p1),
        ]
    }
}

/// Mercator A / B ve küresel Pseudo-Mercator.
#[derive(Clone, Debug)]
pub struct Mercator {
    ell: Ellipsoid,
    lam0: f64,
    k0: f64,
    origin: [f64; 2],
    sphere: bool,
}

impl Mercator {
    fn forward(&self, phi: f64, lam: f64) -> [f64; 2] {
        let a = self.ell.a;
        let t = tan(PI / 4.0 + phi / 2.0);
        let y = if self.sphere { a * ln(t) } else { a * self.k0 * ln(t * self.ell.g(sin(phi))) };
        [self.origin[0] + a * self.k0 * wrap(lam - self.lam0), self.origin[1] + y]
    }
    fn inverse(&self, x: f64, y: f64) -> [f64; 2] {
        let s = self.ell.a * self.k0;
        let t = exp((self.origin[1] - y) / s);
        [if self.sphere { PI / 2.0 - 2.0 * atan(t) } else { self.ell.phi_from_t(t) }, (x - self.origin[0]) / s + self.lam0]
    }
}
