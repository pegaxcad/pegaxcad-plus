//! Akan JSON karşılaştırıcı: Rust tarafı çıktıyı "yazar" gibi çağırır, her değer hakem dosyasındaki sıradaki değerle
//! karşılaştırılır. Dosya belleğe alınmaz (kanonik çıktı yüz MB'larca olabilir).

use std::io::{BufRead, BufReader, Read};

/// Koordinat toleransı (mutlak).
pub const TOLERANCE: f64 = 1e-9;
const MAX_REPORT: usize = 25;

enum Step {
    Key(&'static str),
    Index(usize),
}

pub struct Compare<R> {
    r: BufReader<R>,
    path: Vec<Step>,
    first: bool,
    /// Yapı bozuldu (eksik/fazla öğe): bundan sonrası hizasız olduğundan karşılaştırma durur.
    fatal: bool,
    buf: Vec<u8>,
    pub report: Vec<String>,
    pub differences: u64,
    pub values: u64,
    pub max_delta: f64,
}

type Key = Option<&'static str>;

impl<R: Read> Compare<R> {
    pub fn new(r: R) -> Self {
        Compare {
            r: BufReader::with_capacity(1 << 20, r),
            path: vec![],
            first: true,
            fatal: false,
            buf: vec![],
            report: vec![],
            differences: 0,
            values: 0,
            max_delta: 0.0,
        }
    }

    fn diff(&mut self, what: std::fmt::Arguments) {
        self.differences += 1;
        if self.report.len() < MAX_REPORT {
            let mut p = String::new();
            for s in &self.path {
                match s {
                    Step::Key(k) => p = p + "." + k,
                    Step::Index(i) => p = format!("{p}[{i}]"),
                }
            }
            self.report.push(format!("{}: {what}", p.trim_start_matches('.')));
        }
    }
    fn broken(&mut self, what: &str) {
        if !self.fatal {
            self.diff(format_args!("{what}"));
            self.fatal = true;
        }
    }

    fn peek(&mut self) -> u8 {
        self.r.fill_buf().ok().and_then(|b| b.first().copied()).unwrap_or(0)
    }
    fn eat(&mut self, c: u8) -> bool {
        let ok = self.peek() == c;
        if ok {
            self.r.consume(1);
        }
        ok
    }

    /// Bir sonraki değere geçer: ayraç ve (nesnede) anahtar.
    fn enter(&mut self, k: Key) -> bool {
        if self.fatal {
            return false;
        }
        match (k, self.path.last_mut()) {
            (Some(k), _) => self.path.push(Step::Key(k)),
            (None, Some(Step::Index(i))) => *i = i.wrapping_add(1),
            _ => {}
        }
        if !std::mem::take(&mut self.first) && !self.eat(b',') {
            self.broken("hakemde yok (Rust çıktısında fazla öğe)");
            return false;
        }
        if self.peek() == b']' || self.peek() == b'}' {
            self.broken("hakemde yok (Rust çıktısında fazla öğe)");
            return false;
        }
        if let Some(k) = k {
            let got = self.read_string();
            if got.as_deref() != Some(k) || !self.eat(b':') {
                self.broken(&format!("alan adı farklı: hakem {got:?}, Rust {k:?}"));
                return false;
            }
        }
        true
    }
    fn leave(&mut self, k: Key) {
        if k.is_some() && !self.fatal {
            self.path.pop();
        }
    }

    /// Sıradaki basit değer (sayı, true/false/null).
    fn token(&mut self) -> &str {
        self.buf.clear();
        loop {
            let Ok(b) = self.r.fill_buf() else { break };
            let n = b.iter().position(|c| matches!(c, b',' | b']' | b'}')).unwrap_or(b.len());
            self.buf.extend_from_slice(&b[..n]);
            let end = n < b.len() || b.is_empty();
            self.r.consume(n);
            if end {
                break;
            }
        }
        std::str::from_utf8(&self.buf).unwrap_or("?")
    }

    fn read_string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out: Vec<u8> = vec![];
        let mut units: Vec<u16> = vec![];
        loop {
            let c = self.peek();
            if c == b'\\' {
                self.r.consume(1);
                let e = self.peek();
                self.r.consume(1);
                if e == b'u' {
                    let mut h = [0; 4];
                    self.r.read_exact(&mut h).ok()?;
                    units.push(u16::from_str_radix(std::str::from_utf8(&h).ok()?, 16).ok()?);
                    continue;
                }
                flush(&mut units, &mut out);
                out.push(e);
                continue;
            }
            flush(&mut units, &mut out);
            if c == 0 {
                return None;
            }
            self.r.consume(1);
            if c == b'"' {
                return String::from_utf8(out).ok();
            }
            out.push(c);
        }
    }

    // ------------------------------------------------------------ "yazma" arayüzü

    pub fn obj(&mut self, k: Key, f: impl FnOnce(&mut Self)) {
        self.nested(k, b'{', b'}', f);
    }
    pub fn arr(&mut self, k: Key, f: impl FnOnce(&mut Self)) {
        self.nested(k, b'[', b']', |s| {
            s.path.push(Step::Index(usize::MAX));
            f(s);
            if !s.fatal {
                s.path.pop();
            }
        });
    }
    fn nested(&mut self, k: Key, open: u8, close: u8, f: impl FnOnce(&mut Self)) {
        if !self.enter(k) {
            return;
        }
        if !self.eat(open) {
            return self.broken("değer türü farklı");
        }
        self.first = true;
        f(self);
        if !self.fatal && !self.eat(close) {
            let c = self.peek() as char;
            self.broken(&format!("Rust çıktısında eksik öğe var (hakemde devamı: {c:?}…)"));
        }
        self.first = false;
        self.leave(k);
    }

    pub fn num(&mut self, k: Key, v: f64) {
        if !self.enter(k) {
            return;
        }
        self.values += 1;
        let t = self.token();
        let r = if t == "null" { None } else { Some(t.parse::<f64>().unwrap_or(f64::NAN)) };
        let own = Some(v).filter(|v| v.is_finite());
        match (r, own) {
            (None, None) => {}
            (Some(a), Some(b)) if (a - b).abs() <= TOLERANCE => self.max_delta = self.max_delta.max((a - b).abs()),
            _ => self.diff(format_args!("hakem {r:?}, Rust {own:?}")),
        }
        self.leave(k);
    }
    fn exact(&mut self, k: Key, v: &str) {
        if !self.enter(k) {
            return;
        }
        self.values += 1;
        if self.token() != v {
            let r = String::from_utf8_lossy(&self.buf).into_owned();
            self.diff(format_args!("hakem {r}, Rust {v}"));
        }
        self.leave(k);
    }
    pub fn int(&mut self, k: Key, v: impl Into<i64>) {
        self.exact(k, &v.into().to_string());
    }
    pub fn bool(&mut self, k: Key, v: bool) {
        self.exact(k, if v { "true" } else { "false" });
    }
    pub fn null(&mut self, k: Key) {
        self.exact(k, "null");
    }
    pub fn str(&mut self, k: Key, v: Option<&str>) {
        let Some(v) = v else { return self.null(k) };
        if !self.enter(k) {
            return;
        }
        self.values += 1;
        match self.read_string() {
            Some(r) if r == v => {}
            Some(r) => self.diff(format_args!("hakem {r:?}, Rust {v:?}")),
            None => return self.broken(&format!("hakemde yazı yok, Rust {v:?}")),
        }
        self.leave(k);
    }
    pub fn nums(&mut self, k: Key, v: impl IntoIterator<Item = f64>) {
        self.arr(k, |s| v.into_iter().for_each(|x| s.num(None, x)));
    }
    pub fn ints<I: Into<i64>>(&mut self, k: Key, v: impl IntoIterator<Item = I>) {
        self.arr(k, |s| v.into_iter().for_each(|x| s.int(None, x)));
    }
}

fn flush(units: &mut Vec<u16>, out: &mut Vec<u8>) {
    if !units.is_empty() {
        out.extend(String::from_utf16_lossy(units).bytes());
        units.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(json: &str, f: impl FnOnce(&mut Compare<&[u8]>)) -> Vec<String> {
        let mut c = Compare::new(json.as_bytes());
        f(&mut c);
        c.report
    }
    const J: &str = r#"{"ad":"\u0130 \"x\"","n":[1.0,2.5,null],"b":true}"#;

    fn same(c: &mut Compare<&[u8]>, ad: &str, n: &[f64], b: bool) {
        c.obj(None, |c| {
            c.str(Some("ad"), Some(ad));
            c.nums(Some("n"), n.iter().copied());
            c.bool(Some("b"), b);
        });
    }

    #[test]
    fn equal_within_tolerance() {
        assert!(run(J, |c| same(c, "İ \"x\"", &[1.0 + 9e-10, 2.5, f64::NAN], true)).is_empty());
    }

    /// Hakem gerçekten fark yakalamalı: değer, yazı, eksik ve fazla öğe.
    #[test]
    fn every_kind_of_difference_is_caught() {
        let ad = "İ \"x\"";
        let r = run(J, |c| same(c, ad, &[1.0 + 2e-9, 2.5, f64::NAN], true));
        assert_eq!(r, ["n[0]: hakem Some(1.0), Rust Some(1.000000002)"]);
        assert_eq!(run(J, |c| same(c, "I", &[1.0, 2.5, f64::NAN], false)).len(), 2);
        assert!(run(J, |c| same(c, ad, &[1.0, 2.5], true))[0].contains("eksik"));
        assert!(run(J, |c| same(c, ad, &[1.0, 2.5, f64::NAN, 3.0], true))[0].contains("n[3]"));
        assert_eq!(run(J, |c| same(c, ad, &[1.0, 2.5, 3.0], true)).len(), 1);
        assert!(run(J, |c| c.obj(None, |c| c.null(Some("baska"))))[0].contains("alan adı"));
        assert!(!run("", |c| same(c, ad, &[], true)).is_empty());
    }
}
