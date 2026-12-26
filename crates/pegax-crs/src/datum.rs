//! Datum dönüşümünün seçilebilen parametreleri: EPSG'deki 3 ve 7 parametreli WGS84 dönüşümleri (`donusum.txt`; üreteç
//! `referans/proj_ornek.py parametre`). Seçilmezse kütüphanenin kendi seçimi ([`crate::Def::helmert`]) geçerlidir.

use crate::{Crs, Helmert};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct Set {
    /// EPSG işlem kodu
    pub code: i32,
    pub name: &'static str,
    pub datum: &'static str,
    pub area: &'static str,
    /// güney, kuzey, batı, doğu
    pub bounds: [f64; 4],
    pub shift: Helmert,
}

/// `datum|kod|ad|tür|tx,ty,tz,rx,ry,rz,ds|doğruluk|güney,kuzey,batı,doğu|alan`
fn parse(line: &'static str) -> Option<Set> {
    let f: Vec<&'static str> = line.split('|').collect();
    let list = |s: &str| s.split(',').map(|v| v.parse::<f64>().ok()).collect::<Option<Vec<f64>>>();
    let [datum, code, name, kind, values, accuracy, bounds, area] = f[..] else { return None };
    let v: [f64; 7] = list(values)?.try_into().ok()?;
    let shift = Helmert { frame: kind == "CF", t: [v[0], v[1], v[2]], r: [v[3], v[4], v[5]], ds: v[6], accuracy: accuracy.parse().ok()? };
    Some(Set { code: code.parse().ok()?, name, datum, area, bounds: list(bounds)?.try_into().ok()?, shift })
}

pub fn sets() -> &'static [Set] {
    static ALL: OnceLock<Vec<Set>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("donusum.txt").lines().filter_map(parse).collect())
}
pub fn by_code(code: i32) -> Option<&'static Set> {
    sets().iter().find(|s| s.code == code)
}

impl Crs {
    /// Sistemin datumu için yayımlanmış parametreler; doğruluğu iyi olan önce.
    pub fn shifts(&self) -> Vec<&'static Set> {
        let Some(d) = self.def() else { return vec![] };
        let mut out: Vec<&Set> = sets().iter().filter(|s| s.datum == d.datum).collect();
        out.sort_by(|a, b| a.shift.accuracy.total_cmp(&b.shift.accuracy));
        out
    }
}
