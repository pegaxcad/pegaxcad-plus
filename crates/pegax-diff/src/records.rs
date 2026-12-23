//! DWG okuyucusunun ürettiği kayıtların, hakemin aynı dosyadan ürettiği DXF metniyle grup grup karşılaştırılması.
//! Belgeye girmeyen gruplar (yazı stilleri, açıklamalar) da böylece sınanır; ondalık sayılar bit bit aynı olmalıdır.

use pegax_dxf::Sink;
use std::path::Path;

struct Check<'a> {
    lines: std::str::Split<'a, char>,
    groups: usize,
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
        let v = if v.is_finite() { v } else { 0.0 };
        self.group(code, &v, |r| r.parse::<f64>().is_ok_and(|r| r.to_bits() == v.to_bits()));
    }
}

/// Karşılaştırılan grup sayısı; Rust'ın henüz okumadığı biçimde `None`.
pub fn compare(source: &Path, reference: &Path) -> Result<Option<usize>, String> {
    let text = std::fs::read_to_string(reference).map_err(|e| e.to_string())?;
    let mut c = Check { lines: text.split('\n'), groups: 0, kind: String::new(), error: None };
    match pegax_io::with_bytes(source, |b| pegax_dwg::write_dxf(b, &mut c)).map_err(|e| e.to_string())? {
        Err(pegax_dwg::Error::NotDwg | pegax_dwg::Error::Unsupported(_)) => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(()) => {}
    }
    if let Some(e) = c.error {
        return Err(e);
    }
    match c.lines.next() {
        Some("") if c.lines.next().is_none() => Ok(Some(c.groups)),
        rest => Err(format!("hakemde fazladan kayıt: {rest:?}")),
    }
}
