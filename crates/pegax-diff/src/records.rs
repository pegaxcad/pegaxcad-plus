//! DWG okuyucusunun ürettiği kayıtların, hakemin aynı dosyadan ürettiği DXF metniyle grup grup karşılaştırılması.
//! Belgeye girmeyen gruplar (yazı stilleri, açıklamalar) da böylece sınanır; ondalık sayılar bit bit aynı olmalıdır.

use pegax_dxf::Sink;
use std::path::Path;

struct Check<'a> {
    lines: std::str::Split<'a, char>,
    groups: usize,
    ncz: bool,
    kind: String,
    error: Option<String>,
}

impl Check<'_> {
    fn group(&mut self, code: i32, got: &dyn std::fmt::Display, same: impl FnOnce(&str) -> bool) {
        if self.error.is_some() {
            return;
        }
        self.groups += 1;
        let (c, v) = (self.lines.next().unwrap_or("<son>"), self.lines.next().unwrap_or("<son>"));
        if c.parse() != Ok(code) || !same(v) {
            self.error = Some(format!("{}. grup ({} kaydı): hakem {c} {v:?}, Rust {code} {got}", self.groups, self.kind));
        }
    }
}

impl Sink for Check<'_> {
    fn g(&mut self, code: i32, v: &str) {
        if code == 0 {
            self.kind = v.to_owned();
        }
        self.group(code, &v, |r| r == v);
    }
    fn gd(&mut self, code: i32, v: f64) {
        // tanımsız sayıyı hakemin DWG okuyucusu 0, NCZ okuyucusu "NaN" / "Infinity" yazar
        let want = if v.is_finite() || self.ncz { v } else { 0.0 };
        self.group(code, &want, |r| r.parse::<f64>().is_ok_and(|r| r.to_bits() == want.to_bits() || (r.is_nan() && want.is_nan())));
    }
}

/// DWG ya da NCZ'yi kayıtlara çevirir. Dönüş: okunmayan nesne sayısı.
pub fn write_dxf(bytes: &[u8], out: &mut impl Sink) -> Result<usize, String> {
    if pegax_ncz::is_ncz(bytes) {
        pegax_ncz::write_dxf(bytes, out).map_err(|e| e.to_string())
    } else {
        pegax_dwg::write_dxf(bytes, out).map_err(|e| e.to_string())
    }
}

/// Karşılaştırılan grup sayısı.
pub fn compare(source: &Path, reference: &Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(reference).map_err(|e| e.to_string())?;
    let mut c = Check { lines: text.split('\n'), groups: 0, ncz: false, kind: String::new(), error: None };
    pegax_io::with_bytes(source, |b| {
        c.ncz = pegax_ncz::is_ncz(b);
        write_dxf(b, &mut c)
    })
    .map_err(|e| e.to_string())??;
    if let Some(e) = c.error {
        return Err(e);
    }
    match c.lines.next() {
        Some("") if c.lines.next().is_none() => Ok(c.groups),
        rest => Err(format!("hakemde fazladan kayıt: {rest:?}")),
    }
}
