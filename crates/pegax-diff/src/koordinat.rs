//! Koordinat ve geoit hakemi (`referans/src/Koordinat.kt`): her satır girdisini de taşır, aynı girdiyle hesaplanır.

use pegax_crs::{library, Crs};
use std::collections::HashMap;
use std::path::Path;

#[derive(Default)]
pub(crate) struct Check {
    pub values: usize,
    pub differences: usize,
    max: HashMap<String, f64>,
}

impl Check {
    pub fn num(&mut self, line: &str, what: &str, hakem: &str, got: f64) {
        let want: f64 = hakem.parse().unwrap_or(f64::NAN);
        self.values += 1;
        if want != got && !(want.is_nan() && got.is_nan()) {
            // tolerans yok: derecede 1e-9 bile 0,1 mm'dir, katsayı hatasını gizler
            let m = self.max.entry(what.to_owned()).or_default();
            *m = m.max((want - got).abs());
            self.fail(line, what, hakem, &got);
        }
    }
    pub fn text(&mut self, line: &str, what: &str, hakem: &str, got: &dyn std::fmt::Display) {
        self.values += 1;
        if hakem != got.to_string() {
            self.fail(line, what, hakem, got);
        }
    }
    pub fn fail(&mut self, line: &str, what: &str, hakem: &str, got: &dyn std::fmt::Display) {
        self.differences += 1;
        if self.differences <= 25 {
            println!("    {what}: hakem {hakem}, Rust {got}   [{line}]");
        }
    }
}

pub fn compare(path: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut c = Check::default();
    let builtin: HashMap<i32, Crs> = pegax_crs::builtin().into_iter().map(|b| (b.epsg, b)).collect();
    let mut systems = 0;
    for l in text.lines() {
        let f: Vec<&str> = l.split('|').collect();
        let x = |k: usize| f[k].parse::<f64>().unwrap_or(f64::NAN);
        let epsg = || f[1].parse::<i32>().unwrap_or(-1);
        match f[0] {
            "sistem" => {
                systems += 1;
                let d = library::by_epsg(epsg()).ok_or_else(|| format!("sistem yok: {l}"))?;
                for (what, want, got) in
                    [("ad", f[2], &d.name[..]), ("yöntem", f[3], &d.method), ("ülke", f[4], d.country()), ("datum", f[5], &d.datum)]
                {
                    c.text(l, what, want, &got);
                }
                c.num(l, "doğruluk", f[6], d.helmert.as_ref().map_or(-2.0, |h| h.accuracy));
            }
            "nokta" => {
                let d = library::by_epsg(epsg()).ok_or_else(|| format!("sistem yok: {l}"))?;
                let (p, g) = (d.forward(x(2), x(3)), d.inverse(x(4), x(5)));
                for (k, (what, got)) in [("ileri", p[0]), ("ileri", p[1]), ("geri", g[0]), ("geri", g[1])].into_iter().enumerate() {
                    c.num(l, &format!("{what} {}", d.method), f[4 + k], got);
                }
                c.text(l, "alan", f[8], &d.contains(x(2), x(3)));
            }
            "yerlesik" => {
                let b = &builtin[&epsg()];
                c.text(l, "ad", f[2], &b.name);
                let (p, g) = (b.forward(x(3), x(4)), b.inverse(x(5), x(6)));
                for (k, (what, got)) in [("ileri", p[0]), ("ileri", p[1]), ("geri", g[0]), ("geri", g[1])].into_iter().enumerate() {
                    c.num(l, &format!("{what} yerleşik"), f[5 + k], got);
                }
            }
            "geoit" => {
                let (n, model) = pegax_geoid::undulation(x(1), x(2)).ok_or_else(|| format!("geoit yok: {l}"))?;
                c.num(l, "geoit", f[3], n);
                c.text(l, "geoit modeli", f[4], &model.name());
            }
            "dilim" => {
                c.text(l, "dilim", f[3], &pegax_crs::utm_epsg(x(1), x(2)));
                c.text(l, "orta meridyen", f[4], &pegax_crs::suggested_meridian(x(2)));
            }
            "semt" => c.num(l, "semt", f[5], pegax_crs::azimuth_grad(x(1), x(2), x(3), x(4))),
            other => return Err(format!("bilinmeyen satır: {other}")),
        }
    }
    let mut max: Vec<_> = c.max.iter().collect();
    max.sort_by(|a, b| b.1.total_cmp(a.1));
    let max: Vec<String> = max.iter().map(|(k, v)| format!("{k} {v:.1e}")).collect();
    println!(
        "{} koordinat ve geoit: {systems} sistem, {} değer bit bit karşılaştırıldı, {} fark; en büyük sapmalar: {}",
        if c.differences == 0 { "✓" } else { "✗" },
        c.values,
        c.differences,
        if max.is_empty() { "yok".into() } else { max.join(", ") }
    );
    Ok(c.differences == 0 && systems > 4000)
}
