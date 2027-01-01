//! Koordinat sistemleri. Şartname: `kaynak/kotlin/CrsLib.kt`, `Projection.kt`.
//!
//! İki kaynak vardır: yerleşik sistemler (TUREF 3° TM, WGS84 UTM; [`tm::Tm`]) ve EPSG veri tabanından üretilmiş metre
//! birimli ~4000 sistemlik kütüphane (`kaynak/data/crslib.bin`; [`library`], [`proj`]). Coğrafi koordinat WGS84 enlem ve
//! boylamdır (derece), ızgara koordinatı sağa (doğu) ve yukarı (kuzey) değerdir (m).
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod area;
pub mod datum;
pub mod library;
pub mod proj;
pub mod tm;
mod wkt;

pub use library::{library, Def, Helmert};
pub use wkt::GEOGRAPHIC as WGS84_WKT;

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use tm::Tm;

/// Yerleşik ya da kütüphaneden bir koordinat sistemi.
#[derive(Clone, Debug)]
pub struct Crs {
    pub epsg: i32,
    pub name: String,
    kind: Kind,
    /// kütüphanedekinin yerine seçilen datum dönüşümü
    shift: Option<Helmert>,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Builtin(Tm),
    Library(&'static Def),
}

/// ITRF96 TM27…TM45, sonra WGS84 UTM 1N…60N, 1S…60S. Sıra Kotlin'deki `Crs.list` ile aynıdır.
pub fn builtin() -> Vec<Crs> {
    let tm =
        |name: String, epsg: i32, cm: f64, k0: f64, fn_: f64| Crs { epsg, name, kind: Kind::Builtin(Tm::new(cm, k0, fn_)), shift: None };
    let turef = (0..7).map(|k| tm(format!("ITRF96 TM{}", 27 + 3 * k), 5253 + k, (27 + 3 * k) as f64, 1.0, 0.0));
    let utm = |south: bool| {
        (1..=60).map(move |z| {
            let (hemisphere, base, north) = if south { ("S", 32700, 10_000_000.0) } else { ("N", 32600, 0.0) };
            tm(format!("WGS84 UTM {z}{hemisphere}"), base + z, (-183 + 6 * z) as f64, 0.9996, north)
        })
    };
    turef.chain(utm(false)).chain(utm(true)).collect()
}

/// Bütün sistemler: yerleşikler önce, ardından kütüphanenin geri kalanı (EPSG sırasıyla).
pub fn systems() -> &'static [Crs] {
    static ALL: OnceLock<Vec<Crs>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = builtin();
        let have: HashSet<i32> = out.iter().map(|c| c.epsg).collect();
        let of = |d: &'static Def| Crs { epsg: d.epsg, name: d.name.clone(), kind: Kind::Library(d), shift: None };
        out.extend(library().iter().filter(|d| !have.contains(&d.epsg)).map(of));
        out
    })
}

pub fn by_epsg(epsg: i32) -> Option<&'static Crs> {
    static INDEX: OnceLock<HashMap<i32, usize>> = OnceLock::new();
    let all = systems();
    INDEX.get_or_init(|| all.iter().enumerate().map(|(k, c)| (c.epsg, k)).collect()).get(&epsg).map(|k| &all[*k])
}

impl Crs {
    /// Datumu WGS84'e verilen parametrelerle bağlanan aynı sistem. WGS84'ün kendisinde (yerleşik sistemler) etkisizdir.
    pub fn with_shift(&self, h: Helmert) -> Crs {
        Crs { shift: Some(h), ..self.clone() }
    }
    /// Geçerli datum dönüşümü; WGS84 ile aynı sayılan datumda yoktur.
    pub fn shift(&self) -> Option<&Helmert> {
        let own = match self.kind {
            Kind::Library(d) => self.shift.as_ref().or(d.helmert.as_ref()),
            Kind::Builtin(_) => None,
        };
        own.filter(|h| !h.is_null())
    }
    /// Sistemin kendi datumunda enlem ve boylam (derece).
    pub fn own_place(&self, e: f64, n: f64) -> [f64; 2] {
        match &self.kind {
            Kind::Builtin(t) => t.inverse(e, n),
            Kind::Library(d) => d.local(e, n),
        }
    }
    /// Sistemin kendi datumundaki enlem ve boylamdan (doğu, kuzey).
    pub fn own_forward(&self, lat: f64, lon: f64) -> [f64; 2] {
        match &self.kind {
            Kind::Builtin(t) => t.forward(lat, lon),
            Kind::Library(d) => d.forward_by(None, lat, lon),
        }
    }
    pub(crate) fn ellipsoid(&self) -> (f64, f64) {
        match &self.kind {
            Kind::Builtin(_) => library::WGS84,
            Kind::Library(d) => (d.a, d.rf),
        }
    }
    /// EPSG kaydı (alan, datum). WGS84 UTM dilimleri kütüphanede yoktur.
    pub fn def(&self) -> Option<&'static Def> {
        match self.kind {
            Kind::Library(d) => Some(d),
            Kind::Builtin(_) => library::by_epsg(self.epsg),
        }
    }
    /// Konum, sistemin geçerlilik alanında mı (0,05° payla)? UTM'de alan 6° dilimdir (84° K – 80° G).
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        match (self.def(), &self.kind) {
            (Some(d), _) => d.contains(lat, lon),
            (None, Kind::Builtin(t)) => t.zone_contains(lat, lon),
            (None, Kind::Library(_)) => false,
        }
    }
    /// (enlem, boylam) → [doğu, kuzey]
    pub fn forward(&self, lat: f64, lon: f64) -> [f64; 2] {
        match &self.kind {
            Kind::Builtin(t) => t.forward(lat, lon),
            Kind::Library(d) => d.forward_by(self.shift.as_ref().or(d.helmert.as_ref()), lat, lon),
        }
    }
    /// (doğu, kuzey) → [enlem, boylam]
    pub fn inverse(&self, e: f64, n: f64) -> [f64; 2] {
        match &self.kind {
            Kind::Builtin(t) => t.inverse(e, n),
            Kind::Library(d) => d.inverse_by(self.shift.as_ref().or(d.helmert.as_ref()), e, n),
        }
    }
    /// Grid kuzeyinin coğrafi kuzeyden saat yönünde farkı (yakınsama açısı), radyan.
    pub fn convergence(&self, e: f64, n: f64) -> f64 {
        const D: f64 = 1e-3;
        let [lat, lon] = self.inverse(e, n);
        let (a, b) = (self.forward(lat - D, lon), self.forward(lat + D, lon));
        // coğrafi kuzeyin griddeki doğrultusu batıya kaymışsa fark artıdır
        -pegax_geom::math::atan2(b[0] - a[0], b[1] - a[1])
    }
    /// Arazideki uzunluğun ızgaradakine oranı: `a`–`b` doğrusunun, elipsoitten `h` m yukarıda ölçülen boyu / projeksiyondaki boyu
    /// (ölçek katsayısı ve yükseklik indirgemesi birlikte). Oran uçlarda ve ortada, doğrultu boyunca ±500 m'lik kirişten bulunur;
    /// Simpson kuralıyla ortalanır.
    pub fn ground_factor(&self, a: [f64; 2], b: [f64; 2], h: f64) -> Option<f64> {
        const D: f64 = 500.0;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = pegax_geom::math::hypot(dx, dy);
        let u = if l > 0.0 { [dx / l, dy / l] } else { [0.0, 1.0] };
        let place = |p: [f64; 2]| {
            let ([lat, lon], ell) = match &self.kind {
                Kind::Builtin(t) => (t.inverse(p[0], p[1]), library::WGS84),
                Kind::Library(d) => (d.local(p[0], p[1]), (d.a, d.rf)),
            };
            let (la, lo) = (pegax_geom::math::to_radians(lat), pegax_geom::math::to_radians(lon));
            let x = library::to_xyz(lat, lon, ell);
            use pegax_geom::math::{cos, sin};
            [x[0] + h * cos(la) * cos(lo), x[1] + h * cos(la) * sin(lo), x[2] + h * sin(la)]
        };
        let at = |t: f64| {
            let q = |s: f64| [a[0] + dx * t + u[0] * s, a[1] + dy * t + u[1] * s];
            let (p, q) = (place(q(-D)), place(q(D)));
            let c = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            // kirişten yaya
            (c + c * c * c / (24.0 * 6.371e6 * 6.371e6)) / (2.0 * D)
        };
        let k = (at(0.0) + 4.0 * at(0.5) + at(1.0)) / 6.0;
        // sistemin çok dışında projeksiyonun tersi yoktur
        (k.is_finite() && (0.5..2.0).contains(&k)).then_some(k)
    }
    /// Bu sistemdeki noktayı `to` sistemine çevirir (WGS84 üzerinden).
    pub fn transform(&self, to: &Crs, e: f64, n: f64) -> [f64; 2] {
        let g = self.inverse(e, n);
        to.forward(g[0], g[1])
    }
}

/// Noktaları (x,y…) topluca çevirir: enlem, boylam → doğu, kuzey; `inverse` ise tersi. Sistem bilinmiyorsa boş.
pub fn points(epsg: i32, inverse: bool, p: &[f64]) -> Vec<f64> {
    let Some(c) = by_epsg(epsg) else { return vec![] };
    p.chunks_exact(2).flat_map(|p| if inverse { c.inverse(p[0], p[1]) } else { c.forward(p[0], p[1]) }).collect()
}

/// Konumun UTM sistemi (EPSG).
pub fn utm_epsg(lat: f64, lon: f64) -> i32 {
    let zone = (((lon + 180.0) / 6.0) as i32 + 1).clamp(1, 60);
    zone + if lat < 0.0 { 32700 } else { 32600 }
}

/// Boylama en yakın 3° dilimin orta meridyeni.
pub fn suggested_meridian(lon: f64) -> i32 {
    ((lon / 3.0 + 0.5).floor() * 3.0) as i32
}

/// Açıklık açısı (semt): kuzeyden saat yönünde, grad, 0–400.
pub fn azimuth_grad(e1: f64, n1: f64, e2: f64, n2: f64) -> f64 {
    let g = pegax_geom::math::atan2(e2 - e1, n2 - n1) * 200.0 / std::f64::consts::PI;
    if g < 0.0 {
        g + 400.0
    } else {
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systems_are_unique_and_complete() {
        assert_eq!((library().len(), builtin().len()), (4047, 127));
        let epsg: HashSet<i32> = systems().iter().map(|c| c.epsg).collect();
        assert_eq!(epsg.len(), systems().len());
        assert!(library().iter().all(|d| epsg.contains(&d.epsg)));
        assert_eq!((&by_epsg(5254).unwrap().name[..], &by_epsg(2320).unwrap().name[..]), ("ITRF96 TM30", "ED50 / TM30"));
        assert!(by_epsg(1).is_none());
        // WGS84 UTM yalnız yerleşiktir; TUREF ikisinde de vardır
        assert!(builtin().iter().all(|c| c.def().is_some() == (c.epsg < 6000)));
    }

    #[test]
    fn area_of_use() {
        let inside = |epsg, lat, lon| by_epsg(epsg).unwrap().contains(lat, lon);
        assert!(inside(5254, 40.0, 30.0) && !inside(5254, 40.0, 33.0));
        assert!(inside(32635, 40.0, 24.0) && !inside(32635, 40.0, 23.9) && !inside(32635, -1.0, 27.0) && !inside(32635, 85.0, 27.0));
        assert!(inside(32735, -40.0, 27.0) && !inside(32735, 1.0, 27.0) && !inside(32735, f64::NAN, 27.0));
    }

    /// Yerleşik (n³, GRS80) ile kütüphane (n⁶) dilim içinde aynı sonucu verir (0,1 mm).
    #[test]
    fn builtin_and_library_agree() {
        for c in &builtin()[..7] {
            let d = c.def().unwrap();
            let [south, north, west, east] = d.bounds;
            for k in 0..=10 {
                let (lat, lon) = (south + (north - south) * k as f64 / 10.0, west + (east - west) * ((k * 7) % 11) as f64 / 10.0);
                let (p, q) = (c.forward(lat, lon), d.forward(lat, lon));
                let off = (p[0] - q[0]).hypot(p[1] - q[1]);
                assert!(off < 1e-4, "{}: {off}", c.name);
            }
        }
    }

    /// ED50 → TUREF: Türkiye'de yaklaşık 100 m batıya, 180 m güneye; geri dönüş 1 mm içinde.
    #[test]
    fn datum_transformation() {
        let (ed50, turef) = (by_epsg(2320).unwrap(), by_epsg(5254).unwrap());
        let p = ed50.transform(turef, 500_000.0, 4_400_000.0);
        let (de, dn) = (p[0] - 500_000.0, p[1] - 4_400_000.0);
        assert!((-60.0..-20.0).contains(&de) && (-200.0..-170.0).contains(&dn), "{de} {dn}");
        let q = turef.transform(ed50, p[0], p[1]);
        assert!((q[0] - 500_000.0).hypot(q[1] - 4_400_000.0) < 1e-3, "{q:?}");
    }

    #[test]
    fn zones_and_azimuth() {
        assert_eq!((utm_epsg(41.0, 29.0), utm_epsg(-33.9, 151.2), utm_epsg(0.0, 180.0)), (32635, 32756, 32660));
        assert_eq!((suggested_meridian(28.4), suggested_meridian(28.5), suggested_meridian(-1.6)), (27, 30, -3));
        assert_eq!(
            [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)].map(|(e, n)| azimuth_grad(0.0, 0.0, e, n)),
            [0.0, 100.0, 200.0, 300.0]
        );
    }

    /// Yakınsama açısı kapalı formülle (Bomford): γ = l·sinφ·(1 + l²cos²φ/3·(1 + 3η² + 2η⁴) + …), l dilim ortasına uzaklık.
    #[test]
    fn convergence_formula() {
        let c = by_epsg(5254).unwrap(); // orta meridyen 30°
        let e2 = 0.006_694_380_022_9;
        for (lat, lon) in [(37.78f64, 30.0f64), (39.0, 31.4), (41.2, 28.6), (36.1, 31.5)] {
            let [e, n] = c.forward(lat, lon);
            let (f, l) = (lat.to_radians(), (lon - 30.0).to_radians());
            let h = e2 / (1.0 - e2) * f.cos().powi(2);
            let g = l * f.sin() * (1.0 + (l * f.cos()).powi(2) / 3.0 * (1.0 + 3.0 * h + 2.0 * h * h));
            assert!((c.convergence(e, n) - g).abs() < 1e-8, "{lat} {lon}: {} {g}", c.convergence(e, n));
        }
    }

    #[test]
    fn damaged_library() {
        assert!(library::parse(b"CRS2").is_none() && library::parse(b"CRS1").is_none() && library::parse(b"CRS1\x78\x9c\x01").is_none());
    }

    #[test]
    fn hopeless_input_does_not_hang() {
        for c in systems() {
            for v in [f64::NAN, f64::INFINITY, -1e300, 1e12] {
                let _ = (c.forward(v, v), c.inverse(v, v), c.forward(90.0, 0.0), c.forward(-90.0, 180.0));
            }
        }
    }
}
