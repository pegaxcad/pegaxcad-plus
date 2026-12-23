//! TEXT / MTEXT içerik çözümü: biçim kodları, paragraflar. Şartname: `DxfParser.kt` › `parseMtext`, `cleanCommon`.

use crate::color::aci;
use crate::text::unescape_unicode;
use regex::Regex;
use std::sync::LazyLock;

macro_rules! re {
    ($n:ident, $p:literal) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).unwrap());
    };
}
re!(STACK, r"\\S([^;]*?)[\^/#]([^;]*?);");
re!(FORMAT, r"\\[fFHWQTACcp][^;]*;");
re!(TOGGLE, r"\\[LlOoKkNn]");
re!(FONT, r"\\[fF]([^|;]*)");
re!(PARA, r"\\p([^;]*);");
re!(WIDTH, r"\\W([0-9.]+)x?;");
re!(DEGREE, r"(?i)%%d");
re!(DIAMETER, r"(?i)%%c");
re!(PLUSMINUS, r"(?i)%%p");
re!(LINES, r"(?i)%%[uo]");

/// Çözülmüş MTEXT. Paragraf dizileri yalnız ilgili biçim kullanılmışsa doludur; uzunlukları paragraf sayısıdır.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MText {
    /// paragraflar `\n` ile ayrılır
    pub text: String,
    pub width_factor: f64,
    /// ilk satır girintisi
    pub first: Option<Vec<f64>>,
    /// sol girinti
    pub left: Option<Vec<f64>>,
    /// hiza: 0 sol, 1 orta, 2 sağ, −1 bağlantıya göre
    pub align: Option<Vec<i32>>,
    /// yükseklik çarpanı (`\H…x`)
    pub heights: Option<Vec<f64>>,
    /// renk (ARGB; 0 = yazının kendi rengi)
    pub colors: Option<Vec<i32>>,
    pub serif: bool,
}

/// Kotlin `toDoubleOrNull` (yalnız olağan ondalık biçimler).
pub fn parse_f64(s: &str) -> Option<f64> {
    let s = s.trim_matches(|c: char| c <= ' ');
    let s = match s.as_bytes().last() {
        Some(b'd' | b'D' | b'f' | b'F') => &s[..s.len() - 1],
        _ => s,
    };
    if !s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
        return None;
    }
    s.parse().ok()
}

/// TEXT ve MTEXT ortak: `\U+XXXX`, `%%c` Ø, `%%d` °, `%%p` ±; `%%u` / `%%o` silinir.
pub fn clean_common(s: &str) -> String {
    if !s.contains('%') && !s.contains('\\') {
        return s.to_owned();
    }
    let t = unescape_unicode(s);
    let t = DIAMETER.replace_all(&t, "Ø");
    let t = DEGREE.replace_all(&t, "°");
    let t = PLUSMINUS.replace_all(&t, "±");
    // Kotlin önce %%u sonra %%o siler; ikinci geçiş birincinin yan yana getirdiği %%o'yu da yakalar
    let t = LINES.replace_all(&t, |c: &regex::Captures| if c[0].ends_with(['u', 'U']) { String::new() } else { c[0].to_owned() });
    LINES.replace_all(&t, |c: &regex::Captures| if c[0].ends_with(['o', 'O']) { String::new() } else { c[0].to_owned() }).into_owned()
}

/// Biçim kodlarını temizler: `\S` kesir → a/b; yazı tipi/boyut/renk/girinti ve aç/kapa kodları silinir.
fn clean_mtext(prot: &str) -> String {
    let t = unescape_unicode(prot);
    let t = STACK.replace_all(&t, "$1/$2");
    let t = t.replace("\\P", "\n");
    let t = FORMAT.replace_all(&t, "");
    let t = TOGGLE.replace_all(&t, "");
    t.replace("\\~", " ")
        .replace('\t', "  ")
        .replace(['{', '}'], "")
        .replace('\u{1}', "\\")
        .replace('\u{2}', "{")
        .replace('\u{3}', "}")
}

/// Paragraf özellikleri sonraki paragraflara taşınır (AutoCAD gibi).
pub fn parse(src: &str) -> MText {
    let prot = src.replace("\\\\", "\u{1}").replace("\\{", "\u{2}").replace("\\}", "\u{3}");
    let width_factor =
        WIDTH.captures(&prot).and_then(|c| parse_f64(&c[1])).filter(|w| (0.1..=10.0).contains(w)).unwrap_or(1.0);
    let serif = FONT.captures(&prot).is_some_and(|c| {
        let f = c[1].to_lowercase();
        f.contains("times")
            || f.contains("serif") && !f.contains("sans")
            || f.contains("roman") && !f.contains("simplex")
            || f.contains("garamond")
            || f.contains("georgia")
    });
    let paras: Vec<&str> = prot.split("\\P").collect();
    let n = paras.len();
    let st = scan_para_states(&prot, n);
    let (mut first, mut left, mut align) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let (mut cf, mut cl, mut ca, mut any) = (0.0, 0.0, -1, false);
    let mut out = String::with_capacity(src.len());
    for (i, p) in paras.iter().enumerate() {
        for m in PARA.captures_iter(p) {
            any = true;
            for part in m[1].split(',') {
                let q = crate::text::trim(part);
                let side = |c: Option<char>, ca: i32| match c {
                    Some('c') => 1,
                    Some('r') => 2,
                    Some('l') => 0,
                    _ => ca,
                };
                if let Some(r) = q.strip_prefix("xq").or_else(|| q.strip_prefix('q')) {
                    ca = side(r.chars().next(), ca);
                } else if let Some(r) = q.strip_prefix("xi").or_else(|| q.strip_prefix('i')) {
                    cf = parse_f64(r).unwrap_or(cf);
                } else if let Some(r) = q.strip_prefix("xl").or_else(|| q.strip_prefix('l')) {
                    cl = parse_f64(r).unwrap_or(cl);
                }
            }
        }
        first.push(cf);
        left.push(cl);
        align.push(ca);
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&clean_mtext(p));
    }
    MText {
        text: out,
        width_factor,
        first: any.then_some(first),
        left: any.then_some(left),
        align: any.then_some(align),
        heights: st.any_h.then_some(st.h),
        colors: st.any_c.then_some(st.c),
        serif,
    }
}

struct ParaStates {
    h: Vec<f64>,
    c: Vec<i32>,
    any_h: bool,
    any_c: bool,
}

/// Her paragrafın ilk görünür karakterindeki yükseklik çarpanı ve rengi. `{ }` grupları AutoCAD'deki gibi kapsam açar:
/// grup içinde değişen `\H` / `\C` grup kapanınca eski değerine döner.
fn scan_para_states(t: &str, n: usize) -> ParaStates {
    let mut r = ParaStates { h: vec![1.0; n], c: vec![0; n], any_h: false, any_c: false };
    let (mut h, mut c) = (1.0, 0);
    let mut stack: Vec<(f64, i32)> = Vec::new();
    let (mut para, mut seen) = (0usize, false);
    macro_rules! record {
        () => {
            if !seen && para < n {
                r.h[para] = h;
                r.c[para] = c;
                seen = true;
            }
        };
    }
    // `;` sonrası konum (yoksa metnin sonu)
    let after_semi = |s: &'_ str| s.find(';').map_or(s.len(), |k| k + 1);
    let mut rest = t;
    while let Some(ch) = rest.chars().next() {
        let next = &rest[ch.len_utf8()..];
        match ch {
            '{' => {
                stack.push((h, c));
                rest = next;
            }
            '}' => {
                if let Some(p) = stack.pop() {
                    (h, c) = p;
                }
                rest = next;
            }
            '\\' if !next.is_empty() => {
                let k = next.chars().next().unwrap();
                let body = &next[k.len_utf8()..];
                match k {
                    'P' => {
                        if !seen && para < n {
                            r.h[para] = h;
                            r.c[para] = c;
                        }
                        para += 1;
                        seen = false;
                        rest = body;
                    }
                    'H' | 'C' => {
                        let e = body.find(';').unwrap_or(body.len());
                        let v = &body[..e];
                        if k == 'H' {
                            if let Some(x) = v.strip_suffix('x').and_then(parse_f64).filter(|x| (0.05..=20.0).contains(x)) {
                                h = x;
                                r.any_h = true;
                            }
                        } else if let Ok(nn) = v.parse::<i32>() {
                            c = if (1..=255).contains(&nn) { aci(nn) } else { 0 };
                            r.any_c = true;
                        }
                        rest = &body[(e + 1).min(body.len())..];
                    }
                    'f' | 'F' | 'p' | 'Q' | 'T' | 'A' | 'W' | 'c' => rest = &body[after_semi(body)..],
                    'L' | 'l' | 'O' | 'o' | 'K' | 'k' | 'N' | '~' => rest = body,
                    'S' => {
                        record!();
                        rest = &body[after_semi(body)..];
                    }
                    _ => {
                        record!();
                        rest = body;
                    }
                }
            }
            _ => {
                if !crate::text::is_space(ch) {
                    record!();
                }
                rest = next;
            }
        }
    }
    if !seen && para < n {
        r.h[para] = h;
        r.c[para] = c;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_codes_are_removed() {
        let m = parse(r"{\fArial|b1;\H1.5x;Ada \C1;123}\PKot: \S1/2; \{a\\b\}\~c");
        assert_eq!(m.text, "Ada 123\nKot: 1/2 {a\\b} c");
        assert_eq!(m.heights, Some(vec![1.5, 1.0]));
        assert_eq!(m.colors, Some(vec![0, 0]));
        assert!(!m.serif);
        assert_eq!(m.first, None);
    }

    #[test]
    fn paragraph_properties_carry_over() {
        let m = parse(r"\pi1.5,l2,qc;A\PB\P\pxqr,i0;C");
        assert_eq!(m.text, "A\nB\nC");
        assert_eq!(m.first, Some(vec![1.5, 1.5, 0.0]));
        assert_eq!(m.left, Some(vec![2.0, 2.0, 2.0]));
        assert_eq!(m.align, Some(vec![1, 1, 2]));
    }

    #[test]
    fn common_symbols() {
        assert_eq!(clean_common("%%C20 %%d %%p1 %%uAlt%%U \\U+0130"), "Ø20 ° ±1 Alt İ");
        assert_eq!(clean_common("a%%%%uob"), "ab"); // önce %%u, sonra ortaya çıkan %%o silinir
    }
}
