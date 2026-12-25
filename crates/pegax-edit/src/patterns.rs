//! Tarama desenleri: aile başına açı, taban, aile boyunca kayma ve aralık, kesikler. Ölçüler kâğıtta mm'dir; ölçek 1 iken
//! çizimde m sayılır. ANSI ve ISO desenlerinin sayıları standart çizgi aralıklarındandır; harita desenleri programındır.

use crate::prims::P2;
use pegax_geom::math::{cos, sin, to_radians};
use pegax_model::hatch::Hatch;
use serde::{Deserialize, Serialize};

type Family = (f64, P2, P2, &'static [f64]);

/// Ad ve çizgi aileleri. Düz dolgu `SOLID`'dir.
pub const PATTERNS: [(&str, &[Family]); 17] = [
    ("ANSI31", &[(45.0, [0.0; 2], [0.0, 3.175], &[])]),
    ("ANSI32", &[(45.0, [0.0; 2], [0.0, 9.525], &[]), (45.0, [4.490128, 0.0], [0.0, 9.525], &[])]),
    ("ANSI37", &[(45.0, [0.0; 2], [0.0, 3.175], &[]), (135.0, [0.0; 2], [0.0, 3.175], &[])]),
    ("LINE", &[(0.0, [0.0; 2], [0.0, 3.175], &[])]),
    ("NET", &[(0.0, [0.0; 2], [0.0, 3.175], &[]), (90.0, [0.0; 2], [0.0, 3.175], &[])]),
    ("DOTS", &[(0.0, [0.0; 2], [0.79375, 1.5875], &[0.0, -1.5875])]),
    ("ISO02W100", &[(0.0, [0.0; 2], [0.0, 5.0], &[12.0, -3.0])]),
    ("ISO03W100", &[(0.0, [0.0; 2], [0.0, 5.0], &[12.0, -18.0])]),
    ("ISO04W100", &[(0.0, [0.0; 2], [0.0, 5.0], &[24.0, -3.0, 0.5, -3.0])]),
    ("ISO07W100", &[(0.0, [0.0; 2], [0.0, 5.0], &[0.5, -3.0])]),
    ("ISO10W100", &[(0.0, [0.0; 2], [0.0, 5.0], &[12.0, -3.0, 0.5, -3.0])]),
    // çayır: kısa ot demetleri
    (
        "CAYIR",
        &[
            (90.0, [0.0; 2], [10.392304845413264, 6.0], &[1.6, -19.184609690826528]),
            (60.0, [0.4, 0.0], [6.0, 10.392304845413264], &[1.3, -10.7]),
            (120.0, [-0.4, 0.0], [6.0, 10.392304845413264], &[1.3, -10.7]),
        ],
    ),
    // orman: üçgen ağaç işareti
    (
        "ORMAN",
        &[
            (0.0, [-1.5, 0.0], [5.0, 8.660254037844386], &[3.0, -7.0]),
            (60.0, [-1.5, 0.0], [5.0, 8.660254037844386], &[3.0, -7.0]),
            (120.0, [1.5, 0.0], [5.0, 8.660254037844386], &[3.0, -7.0]),
        ],
    ),
    // bataklık: yatay çizgi ve ot
    ("BATAKLIK", &[(0.0, [0.0; 2], [4.0, 4.0], &[5.0, -3.0]), (90.0, [2.5, 0.0], [4.0, 4.0], &[1.5, -6.5])]),
    // su: aralığı değişen yatay çizgiler
    ("SU", &[(0.0, [0.0; 2], [0.0, 4.0], &[]), (0.0, [0.0, 1.0], [6.0, 4.0], &[8.0, -4.0])]),
    // kum: seyrek nokta
    ("KUM", &[(0.0, [0.0; 2], [1.7, 2.3], &[0.0, -3.1]), (0.0, [1.1, 0.9], [2.3, 3.7], &[0.0, -4.3])]),
    // yapı: iki yönde kesik tuğla
    ("YAPI", &[(0.0, [0.0; 2], [0.0, 3.0], &[]), (90.0, [0.0; 2], [3.0, 4.0], &[3.0, -3.0])]),
];

/// Taramanın görünümü.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fill {
    pub name: String,
    /// derece
    pub angle: f64,
    pub scale: f64,
    /// desenin başlangıcı
    pub origin: P2,
    /// yüzde
    pub transparency: f64,
}
impl Default for Fill {
    fn default() -> Self {
        Fill { name: "SOLID".into(), angle: 0.0, scale: 1.0, origin: [0.0; 2], transparency: 0.0 }
    }
}

impl Fill {
    pub fn is_valid(&self) -> bool {
        let known = self.name == "SOLID" || PATTERNS.iter().any(|p| p.0 == self.name);
        known
            && self.scale > 0.0
            && [self.scale, self.angle, self.origin[0], self.origin[1]].iter().all(|v| v.is_finite() && v.abs() < 1e12)
            && (0.0..=90.0).contains(&self.transparency)
    }
    /// Deseni taramaya işler; sınırı kalır. Dosyadan gelen, tabloda olmayan desenin yalnız saydamlığı değişir.
    pub fn apply(&self, h: &mut Hatch) {
        h.transparency = self.transparency;
        h.grad_color = None;
        h.solid = self.name == "SOLID";
        (h.name, h.angle, h.scale, h.kind) = (self.name.clone(), self.angle, self.scale, 1);
        let (c, s) = (cos(to_radians(self.angle)) * self.scale, sin(to_radians(self.angle)) * self.scale);
        let turn = |p: P2| [c * p[0] - s * p[1], s * p[0] + c * p[1]];
        let families = PATTERNS.iter().find(|p| p.0 == self.name).map_or(&[][..], |p| p.1);
        h.lines = families
            .iter()
            .map(|(a, base, step, dashes)| {
                let (fc, fs) = (cos(to_radians(*a)), sin(to_radians(*a)));
                let b = turn(*base);
                // kayma aileye göre yazılıdır: boyuna, dik
                let o = turn([fc * step[0] - fs * step[1], fs * step[0] + fc * step[1]]);
                let mut l = vec![a + self.angle, b[0] + self.origin[0], b[1] + self.origin[1], o[0], o[1]];
                l.extend(dashes.iter().map(|d| d * self.scale));
                l
            })
            .collect();
    }
    /// Taramadan geri okunan görünüm.
    pub fn of(h: &Hatch) -> Fill {
        let name = if h.solid { "SOLID".into() } else { h.name.to_uppercase() };
        let base = PATTERNS.iter().find(|p| p.0 == name).map_or([0.0; 2], |p| p.1[0].1);
        let (c, s) = (cos(to_radians(h.angle)) * h.scale, sin(to_radians(h.angle)) * h.scale);
        let origin = h.lines.first().map_or([0.0; 2], |l| [l[1] - c * base[0] + s * base[1], l[2] - s * base[0] - c * base[1]]);
        Fill { name, angle: h.angle, scale: if h.scale > 0.0 { h.scale } else { 1.0 }, origin, transparency: h.transparency }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// İşaretleri birkaç ailenin çizdiği desenlerde bütün aileler aynı ağda yinelenmeli; yoksa işaretler dağılır.
    #[test]
    fn families_meet() {
        for (name, a, b) in [
            ("ORMAN", [10.0, 0.0], [5.0, 75f64.sqrt()]),
            ("CAYIR", [12.0, 0.0], [6.0, 108f64.sqrt()]),
            ("BATAKLIK", [8.0, 0.0], [4.0, 4.0]),
        ] {
            let mut h = Hatch::default();
            Fill { name: name.into(), ..Default::default() }.apply(&mut h);
            let cell: f64 = a[0] * b[1] - a[1] * b[0];
            for l in &h.lines {
                let period: f64 = l[5..].iter().map(|d| d.abs()).sum();
                let (s, c) = l[0].to_radians().sin_cos();
                let along = [period * c, period * s];
                // yineleme vektörleri ağın düğümüdür ve aynı büyüklükte göz kurar
                for v in [[l[3], l[4]], along] {
                    let k = [(v[0] * b[1] - v[1] * b[0]) / cell, (a[0] * v[1] - a[1] * v[0]) / cell];
                    assert!(k.iter().all(|k| (k - k.round()).abs() < 1e-9), "{name} {l:?} {k:?}");
                }
                assert!(((along[0] * l[4] - along[1] * l[3]).abs() - cell).abs() < 1e-9, "{name} {l:?}");
            }
        }
    }

    /// Desenin alanı taraması: 45° çizgiler 3,175 aralıkla; kare içindeki toplam boy = alan / aralık.
    #[test]
    fn spacing_and_round_trip() {
        let mut h = Hatch { loops: vec![vec![0.0, 0.0, 400.0, 0.0, 400.0, 400.0, 0.0, 400.0]], ..Default::default() };
        let f = Fill { name: "ANSI31".into(), angle: 30.0, scale: 2.0, origin: [7.0, -3.0], transparency: 40.0 };
        f.apply(&mut h);
        let mut length = 0.0;
        h.pattern(|a, b, c, d| length += (c - a).hypot(d - b));
        assert!((length * 6.35 / 160_000.0 - 1.0).abs() < 1e-3, "{length}");
        let g = Fill::of(&h);
        assert!((g.origin[0] - 7.0).abs() < 1e-12 && (g.origin[1] + 3.0).abs() < 1e-12);
        assert_eq!(Fill { origin: f.origin, ..g }, f);
    }
}
