//! AutoCAD yazı yerleşimi. Şartname: `kaynak/kotlin/TextLayout.kt`; ekrandaki karşılığı `app/src/drawing/textLayout.ts` ile birlikte değişir.

use crate::font::Font;
use crate::pdf::{turn, P};
use pegax_model::drawing::TextItem;

/// Yazının kendi eksen takımında satır tabanının başı (x sağa, y yukarı).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    /// yazının kaçıncı karakterinden başlar (UTF-16)
    pub at: u32,
    pub x: f64,
    pub y: f64,
    pub em: f64,
    /// ARGB; 0: yazının rengi
    pub color: i32,
}

/// Satırlar ve yatay ölçek.
pub fn layout(t: &TextItem, f: &Font) -> (Vec<Line>, f64) {
    let mut em = t.height / f.cap;
    let mut sx = t.width_factor;
    if !t.mtext {
        let s = t.text.replace('\n', " ");
        let w = f.width(&s) * em * sx;
        let mut x = match t.h_align {
            1 | 4 => -w / 2.0,
            2 => -w,
            _ => 0.0,
        };
        if t.fit_width > 0.0 && w > 0.0 && matches!(t.h_align, 3 | 5) {
            *(if t.h_align == 3 { &mut em } else { &mut sx }) *= t.fit_width / w;
            x = 0.0;
        }
        let cap = em * f.cap;
        let y = match t.v_align {
            1 => em * 0.21,
            2 => -cap / 2.0,
            3 => -cap,
            _ => 0.0,
        };
        return (vec![Line { text: s, at: 0, x, y, em, color: 0 }], sx);
    }
    // sütunlu yazıda her sütun kendi kutusudur
    let columns = t.columns.filter(|c| c.0 > 1 && t.wrap_width > 0.0);
    let width = match columns {
        Some((n, gap)) => ((t.wrap_width - gap * (n - 1) as f64) / n as f64).max(t.wrap_width * 0.05),
        None => t.wrap_width.max(0.0),
    };
    let h_align = if columns.is_some() { 0 } else { t.h_align };
    struct Row {
        text: String,
        at: u32,
        x: f64,
        align: i32,
        h: f64,
        color: i32,
    }
    let get = |v: &Option<Vec<f64>>, k: usize, d: f64| v.as_ref().and_then(|v| v.get(k)).copied().unwrap_or(d);
    let int = |v: &Option<Vec<i32>>, k: usize, d: i32| v.as_ref().and_then(|v| v.get(k)).copied().unwrap_or(d);
    let mut rows = vec![];
    let mut start = 0;
    for (k, p) in t.text.split('\n').enumerate() {
        let (first, left, hk) = (get(&t.para_first, k, 0.0), get(&t.para_left, k, 0.0), get(&t.para_height, k, 1.0));
        let align = int(&t.para_align, k, -1);
        let room = if width > 0.0 { (width - (left + first).max(left)).max(width * 0.2) / (em * hk * sx) } else { 0.0 };
        for (j, (line, at)) in wrap(p, room, f).into_iter().enumerate() {
            rows.push(Row {
                text: line,
                at: start + at,
                x: if j == 0 { left + first } else { left },
                align: if align >= 0 { align } else { t.h_align },
                h: t.height * hk,
                color: int(&t.para_color, k, 0),
            });
        }
        start += utf16(p) + 1;
    }
    let mut base = vec![0.0];
    let each = columns.map_or(rows.len(), |c| rows.len().div_ceil(c.0 as usize));
    for (k, r) in rows.iter().enumerate().skip(1) {
        base.push(if k % each == 0 { 0.0 } else { base[k - 1] - r.h * 5.0 / 3.0 * t.line_spacing });
    }
    let (top, bottom) = (-rows[0].h, base.iter().copied().fold(0.0, f64::min));
    let shift = match t.v_align {
        3 => top,
        2 => top - (bottom + top) / 2.0,
        _ => -bottom,
    };
    let lines = rows.into_iter().zip(base).enumerate().map(|(k, (r, base))| {
        let em = r.h / f.cap;
        let w = f.width(&r.text) * em * sx;
        let inside = width > 0.0 && h_align == 0;
        let x = match (r.align, inside) {
            (1, true) => (width + r.x - w) / 2.0,
            (1, false) => r.x / 2.0 - w / 2.0,
            (2, true) => width - w,
            (2, false) => -w,
            _ => r.x + [0.0, -width / 2.0, -width].get(h_align as usize).unwrap_or(&0.0),
        };
        let shift_x = columns.map_or(0.0, |c| {
            (k / each) as f64 * (width + c.1) - [0.0, t.wrap_width / 2.0, t.wrap_width].get(t.h_align as usize).unwrap_or(&0.0)
        });
        Line { text: r.text, at: r.at, x: x + shift_x, y: base + shift, em, color: r.color }
    });
    (lines.collect(), sx)
}

/// Satırların dünyadaki kutuları; köşeler sırayla.
pub fn boxes(t: &TextItem, f: &Font) -> Vec<[P; 4]> {
    let (lines, sx) = layout(t, f);
    let ((sin, cos), lean) = (turn(t.rot_deg), turn(t.oblique_deg));
    let lean = lean.0 / lean.1;
    let one = |q: Line| {
        let (w, low, high) = (f.width(&q.text) * q.em * sx, q.y - 0.21 * q.em, q.y + f.cap * q.em);
        let at = |x: f64, y: f64| {
            let x = q.x + x + (y - q.y) * lean;
            [t.x + x * cos - y * sin, t.y + x * sin + y * cos]
        };
        [at(0.0, low), at(w, low), at(w, high), at(0.0, high)]
    };
    lines.into_iter().map(one).collect()
}

fn utf16(s: &str) -> u32 {
    s.chars().map(|c| c.len_utf16() as u32).sum()
}

/// Satırın aynı biçimdeki parçaları: parça, satır başından genişliği (em = 1), biçim, renk (0 yazının rengi).
pub fn pieces<'a>(t: &TextItem, line: &'a Line, f: &Font) -> Vec<(&'a str, f64, u8, i32)> {
    let Some(runs) = &t.runs else { return vec![(&line.text, 0.0, 0, 0)] };
    let (mut out, mut at, mut first) = (vec![], line.at, 0);
    let of = |at: u32| runs.partition_point(|r| r.at <= at).checked_sub(1).map_or((0, 0), |k| (runs[k].style, runs[k].color));
    let mut now = of(at);
    for (i, c) in line.text.char_indices() {
        let next = of(at);
        if next != now {
            out.push((first, i, now));
            (first, now) = (i, next);
        }
        at += c.len_utf16() as u32;
    }
    out.push((first, line.text.len(), now));
    out.into_iter().filter(|p| p.1 > p.0).map(|(a, b, s)| (&line.text[a..b], f.width(&line.text[..a]), s.0, s.1)).collect()
}

/// Boşluklar korunur; sığmayan tek sözcük tek başına kalır.
fn wrap(p: &str, max: f64, f: &Font) -> Vec<(String, u32)> {
    if max <= 0.0 || f.width(p) <= max * 1.001 {
        return vec![(p.trim_end().into(), 0)];
    }
    let (mut out, mut line) = (vec![], String::new());
    let mut rest = p;
    let mut at = 0;
    while !rest.is_empty() {
        // sözcük ve ardındaki boşluk (baştaki boşluk tek başına)
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let end = word + rest[word..].find(|c: char| !c.is_whitespace()).unwrap_or(rest.len() - word);
        let (token, after) = rest.split_at(end);
        rest = after;
        if !line.is_empty() && f.width(&(line.clone() + token.trim_end())) > max {
            out.push((std::mem::take(&mut line).trim_end().to_string(), at));
            at = utf16(&p[..p.len() - rest.len() - if token.trim().is_empty() { 0 } else { token.len() }]);
            if token.trim().is_empty() {
                continue;
            }
        }
        line += token;
    }
    if !line.is_empty() || out.is_empty() {
        out.push((line.trim_end().into(), at));
    }
    out
}
