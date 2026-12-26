use crate::num;
use pegax_model::text::trim;

/// Yalnız belgeye giden gruplar ([`Sink::extra`]). DXF'te olmayan kodlardır; dosyadan gelse de zararsızdır.
pub mod extra {
    /// Katmanın çizgi kalınlığı: kaydedilir, görüntüyü değiştirmez.
    pub const LAYER_LINEWEIGHT: i32 = 100_370;
    /// TEXT kaydı aslında önceki INSERT'in özniteliğidir: etiketi ve stili.
    pub const TAG: i32 = 100_002;
    pub const STYLE: i32 = 100_007;
    /// Görüntü için türetilmiş nesne; kaydedilmez.
    pub const DERIVED: i32 = 100_060;
    /// Düzlemsel nesnenin dünya kotu. Hakemin DWG okuyucusu bunu (görüntüde gerekmediği için) atar; kayıtta eş yükselti
    /// eğrisinin kotu silinmesin diye korunur. Hakemden bilinçli ayrılık: bkz. CLAUDE.md.
    pub const ELEVATION: i32 = 100_038;
    /// SPLINE'ın derecesi, düğümleri, ağırlıkları, kontrol ve geçiş noktalarının kotları; LWPOLYLINE'ın köşe genişlikleri.
    /// Hakem bunları okumaz.
    pub const DEGREE: i32 = 100_071;
    pub const KNOT: i32 = 100_040;
    pub const WEIGHT: i32 = 100_041;
    pub const CONTROL_Z: i32 = 100_030;
    pub const FIT_Z: i32 = 100_031;
    pub const WIDTH: i32 = 100_043;
    /// Öznitelik bayrakları (1 görünmez).
    pub const ATTRIB_FLAGS: i32 = 100_070;
    /// BLOCK kaydında: dinamik bloktur.
    pub const DYNAMIC: i32 = 100_050;
    /// Kullanıcı alanı, `ad=değer`; nesne başına birden çok olur.
    pub const DATA: i32 = 101_000;
}

/// Kayıt çıkışı: `g(0, tür)` yeni kayıt başlatır. DXF dışındaki okuyucular (DWG, NCZ) metin üretmeden buraya yazar.
pub trait Sink {
    fn g(&mut self, code: i32, v: &str);
    /// Ondalık sayı; sonlu değilse 0.
    fn gd(&mut self, code: i32, v: f64);
    fn gi(&mut self, code: i32, v: i32) {
        self.g(code, &v.to_string());
    }
    /// DXF karşılığı olmayan ya da görüntüyü değiştirmemesi gereken bilgi ([`extra`]); DXF metni yazan çıkışlar yok sayar.
    fn extra(&mut self, _code: i32, _v: &str) {}
    /// Hakemin okumadığı nesne türleri de (yardımcı çizgi) isteniyor mu?
    fn full(&self) -> bool {
        false
    }
}

/// Grup değeri: dosyadan ödünç metin ya da (DXF metninden geçmeyen okuyucularda) doğrudan sayı.
#[derive(Clone, Copy, Debug)]
pub enum Val<'a> {
    Str(&'a str),
    Num(f64),
}

impl<'a> Val<'a> {
    /// Metin; sayı olarak verilmiş değerde boş.
    pub fn str(self) -> &'a str {
        match self {
            Val::Str(s) => s,
            Val::Num(_) => "",
        }
    }
    pub fn real(self) -> Option<f64> {
        match self {
            Val::Str(s) => num::real(s),
            Val::Num(v) => Some(v),
        }
    }
    /// Yalnız tam sayı yazımı.
    pub fn int(self) -> Option<i32> {
        num::int(self.str())
    }
}

/// DXF kaydı: 0 grubundan sonraki kod–değer çiftleri.
#[derive(Default)]
pub struct Rec<'a> {
    pub kind: &'a str,
    pub codes: Vec<i32>,
    pub vals: Vec<Val<'a>>,
}

impl<'a> Rec<'a> {
    pub fn iter(&self) -> impl Iterator<Item = (i32, Val<'a>)> + '_ {
        self.codes.iter().copied().zip(self.vals.iter().copied())
    }
    /// Kodun ilk değeri.
    pub fn v(&self, code: i32) -> Option<Val<'a>> {
        self.codes.iter().position(|c| *c == code).map(|k| self.vals[k])
    }
    pub fn s(&self, code: i32) -> Option<&'a str> {
        self.v(code).map(Val::str)
    }
    pub fn has(&self, code: i32) -> bool {
        self.codes.contains(&code)
    }
    pub fn name(&self, code: i32) -> Option<&'a str> {
        self.s(code).map(trim)
    }
    pub fn upper(&self, code: i32) -> Option<String> {
        self.name(code).map(str::to_uppercase)
    }
    pub fn d_or(&self, code: i32, def: f64) -> f64 {
        self.v(code).and_then(Val::real).unwrap_or(def)
    }
    pub fn d(&self, code: i32) -> f64 {
        self.d_or(code, 0.0)
    }
    pub fn int_or(&self, code: i32, def: i32) -> i32 {
        self.v(code).and_then(|v| v.int().or_else(|| v.real().map(|d| d as i32))).unwrap_or(def)
    }
    pub fn int(&self, code: i32) -> i32 {
        self.int_or(code, 0)
    }
}

/// [`Sink`]'e yazılanları kayıt kayıt okuyucuya verir.
#[derive(Default)]
pub struct Builder {
    reader: crate::reader::Reader,
    open: bool,
    kind: String,
    codes: Vec<i32>,
    /// metinler tek tamponda; değer ya `text` aralığı ya sayıdır
    text: String,
    vals: Vec<Result<std::ops::Range<usize>, f64>>,
}

impl Builder {
    fn flush(&mut self) {
        if std::mem::take(&mut self.open) {
            let val = |v: &Result<std::ops::Range<usize>, f64>| match v {
                Ok(r) => Val::Str(&self.text[r.clone()]),
                Err(d) => Val::Num(*d),
            };
            let rec = Rec { kind: trim(&self.kind), codes: std::mem::take(&mut self.codes), vals: self.vals.iter().map(val).collect() };
            self.reader.feed(&rec);
            self.codes = rec.codes;
        }
        self.codes.clear();
        self.vals.clear();
        self.text.clear();
    }
    pub fn finish(mut self) -> pegax_model::Document {
        self.flush();
        self.reader.finish()
    }
}

impl Sink for Builder {
    fn g(&mut self, code: i32, v: &str) {
        if code == 0 {
            self.flush();
            self.open = true;
            self.kind.clear();
            self.kind.push_str(v);
        } else if self.open {
            let at = self.text.len();
            self.text.push_str(v);
            self.codes.push(code);
            self.vals.push(Ok(at..self.text.len()));
        }
    }
    fn extra(&mut self, code: i32, v: &str) {
        self.g(code, v);
    }
    fn full(&self) -> bool {
        true
    }
    fn gd(&mut self, code: i32, v: f64) {
        if self.open {
            self.codes.push(code);
            self.vals.push(Err(if v.is_finite() { v } else { 0.0 }));
        }
    }
}

/// Kayıtları sırayla bildirir (tek kayıt tamponu yeniden kullanılır); kayıt sayısını döndürür.
/// Kod satırı tam sayı değilse yalnız o satır atlanır.
pub fn for_each<'a>(text: &'a str, mut f: impl FnMut(&Rec<'a>)) -> usize {
    let mut rest = text;
    let mut line = || {
        if rest.is_empty() {
            return None;
        }
        let (l, r) = match memchr::memchr(b'\n', rest.as_bytes()) {
            Some(k) => (&rest[..k], &rest[k + 1..]),
            None => (rest, ""),
        };
        rest = r;
        Some(l.strip_suffix('\r').unwrap_or(l))
    };
    let mut rec = Rec::default();
    let (mut open, mut n) = (false, 0);
    while let Some(c) = line() {
        let Some(code) = num::int(c) else { continue };
        let Some(v) = line() else { break };
        if code == 0 {
            if open {
                f(&rec);
                n += 1;
            }
            open = true;
            rec.kind = trim(v);
            rec.codes.clear();
            rec.vals.clear();
        } else if open {
            rec.codes.push(code);
            rec.vals.push(Val::Str(v));
        }
    }
    if open {
        f(&rec);
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_recovery() {
        let mut v = vec![];
        let n = for_each("999\nyorum\n0\r\nLINE\r\n 10\r\n1.5\r\nbozuk\n20\n2\n0\nEOF", |r| {
            v.push((r.kind.to_owned(), r.codes.clone(), r.d(10), r.d(20)));
        });
        assert_eq!(n, 2);
        assert_eq!(v[0], ("LINE".into(), vec![10, 20], 1.5, 2.0));
        assert_eq!(v[1].0, "EOF");
    }
}
