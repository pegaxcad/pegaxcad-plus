use crate::num;
use pegax_model::text::trim;

/// DXF kaydı: 0 grubundan sonraki kod–değer çiftleri. Metin dosyadan ödünç alınır.
#[derive(Default)]
pub struct Rec<'a> {
    pub kind: &'a str,
    pub codes: Vec<i32>,
    pub vals: Vec<&'a str>,
}

impl<'a> Rec<'a> {
    pub fn iter(&self) -> impl Iterator<Item = (i32, &'a str)> + '_ {
        self.codes.iter().copied().zip(self.vals.iter().copied())
    }
    /// Kodun ilk değeri.
    pub fn s(&self, code: i32) -> Option<&'a str> {
        self.codes.iter().position(|c| *c == code).map(|k| self.vals[k])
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
        self.s(code).and_then(num::real).unwrap_or(def)
    }
    pub fn d(&self, code: i32) -> f64 {
        self.d_or(code, 0.0)
    }
    pub fn int_or(&self, code: i32, def: i32) -> i32 {
        self.s(code).and_then(|v| num::int(v).or_else(|| num::real(v).map(|d| d as i32))).unwrap_or(def)
    }
    pub fn int(&self, code: i32) -> i32 {
        self.int_or(code, 0)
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
            rec.vals.push(v);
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
