//! Yazılar: NCZ yazısı tek satırdır ve sol alt köşesinden bağlıdır; hizalı ve çok satırlı yazılar buna çevrilir.

use super::shapes::{placed, turn, Rect};
use pegax_geom::math::{cos, sin, to_radians};
use pegax_model::export::Text;
use pegax_model::mtext;

/// Arial harf genişlikleri (1/1000 em, U+0020–U+007E). Netcad'in ARIAL yazı tipinde yükseklik büyük harfinkidir (0,716 em).
#[rustfmt::skip]
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Yazının yüksekliğe oranlı genişliği.
pub fn width(s: &str) -> f64 {
    let one = |c: char| {
        let c = match c {
            'ı' => return 278,
            'Ç' => 'C',
            'Ğ' => 'G',
            'İ' => 'I',
            'Ö' => 'O',
            'Ş' => 'S',
            'Ü' => 'U',
            'ş' => 's',
            'ç' => 'c',
            c => c,
        };
        WIDTHS.get((c as usize).wrapping_sub(0x20)).copied().unwrap_or(556)
    };
    s.chars().map(|c| one(c) as f64).sum::<f64>() / 716.0
}

/// CP1254, en çok `max` bayt; karşılığı olmayan karakter `?`, denetim karakteri boşluk.
pub fn encode(s: &str, max: usize) -> Vec<u8> {
    let mut buf = [0; 4];
    let one = |c: char| {
        if c < ' ' {
            return b' ';
        }
        let (b, _, bad) = encoding_rs::WINDOWS_1254.encode(c.encode_utf8(&mut buf));
        if bad || ('\u{80}'..='\u{9f}').contains(&c) {
            b'?'
        } else {
            b[0]
        }
    };
    s.chars().map(one).take(max).collect()
}

pub struct Line {
    /// sol alt köşe
    pub at: [f64; 2],
    pub text: Vec<u8>,
    pub height: f64,
    /// radyan, [0, 2π)
    pub rot: f64,
    pub width_factor: f64,
    width: f64,
}

impl Line {
    pub fn extent(&self) -> Rect {
        placed([0.0, 0.0, self.width, self.height], [self.at[0], self.at[1], 0.0], 1.0, 1.0, self.rot)
    }
}

/// `p`: yazının hizalama noktası.
pub fn lines(t: &Text, p: [f64; 3]) -> Vec<Line> {
    let h = t.height;
    let mut wf = if t.width_factor > 0.0 { t.width_factor } else { 1.0 };
    let (mut rows, mut origin) = (vec![], [p[0], p[1]]);
    // satırların sola kayma payı, ilk satırın taban kotu, satır aralığı
    let (left, top, step);
    if let Some(m) = &t.mtext {
        let parsed = mtext::parse(m.raw);
        wf = parsed.width_factor;
        let text = mtext::clean_common(&parsed.text);
        for row in text.trim_end().split('\n') {
            wrap(row, m.width / (h * wf), &mut rows);
        }
        step = h * 5.0 / 3.0 * m.line_spacing.clamp(0.25, 4.0);
        let attach = m.attach.clamp(1, 9) - 1;
        left = (attach % 3) as f64 / 2.0;
        // yerleşimin üstte / ortada / altta olması
        top = (attach / 3) as f64 / 2.0 * (h + step * (rows.len() - 1) as f64) - h;
    } else {
        rows.push(mtext::clean_common(&t.text));
        step = 0.0;
        left = match t.h_align {
            1 | 4 => 0.5,
            2 => 1.0,
            _ => 0.0,
        };
        top = match (t.h_align, t.v_align) {
            (4, _) | (_, 2) => -h / 2.0,
            (_, 3) => -h,
            _ => 0.0,
        };
        if let (3 | 5, Some(q)) = (t.h_align, t.first) {
            origin = [q[0], q[1]]; // iki nokta arasına sığdırılan yazı ilk noktadan başlar
        }
    }
    let rot = to_radians(turn(t.rot, 360.0));
    let (c, s) = (cos(rot), sin(rot));
    let mut out = vec![];
    for (k, row) in rows.iter().enumerate() {
        let (mut x, y) = (-left * width(row) * h * wf, top - step * k as f64);
        // uzunluk tek bayttır: daha uzun satır taban çizgisi üzerinde bölünür
        let chars: Vec<char> = row.trim_end().chars().collect();
        for part in chars.chunks(255) {
            let part: String = part.iter().collect();
            let w = width(&part) * h * wf;
            let at = [origin[0] + c * x - s * y, origin[1] + s * x + c * y];
            out.push(Line { at, text: encode(&part, 255), height: h, rot, width_factor: wf, width: w });
            x += w;
        }
    }
    out
}

/// Satırı, yüksekliğe oranlı `max` genişliğe göre sözcüklerden böler (0: bölünmez).
fn wrap(row: &str, max: f64, out: &mut Vec<String>) {
    let mut line = String::new();
    for word in row.split(' ') {
        if max > 0.0 && !line.is_empty() && width(&line) + width(" ") + width(word) > max {
            out.push(std::mem::take(&mut line));
        } else if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push(line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pegax_model::export::MText;
    use pegax_model::NameId;

    fn text(s: &str, h_align: i32, v_align: i32, rot: f64) -> Text<'_> {
        Text {
            text: s.into(),
            height: 2.0,
            rot,
            style: NameId::NONE,
            h_align,
            v_align,
            first: None,
            width_factor: 1.0,
            oblique: 0.0,
            mtext: None,
            flags: 0,
            define: None,
        }
    }

    #[test]
    fn encodes_turkish() {
        assert_eq!(encode("ŞİĞ ışğ°\tΩ", 99), b"\xDE\xDD\xD0 \xFD\xFE\xF0\xB0 ?");
        assert_eq!(encode("abc", 2), b"ab");
    }

    #[test]
    fn anchors_move_to_the_lower_left() {
        let w = width("0000") * 2.0;
        assert!((w - 4.0 * 0.556 / 0.716 * 2.0).abs() < 1e-12);
        let at = |h, v, rot| lines(&text("0000", h, v, rot), [10.0, 20.0, 0.0])[0].at;
        assert_eq!(at(0, 0, 0.0), [10.0, 20.0]);
        assert_eq!(at(1, 2, 0.0), [10.0 - w / 2.0, 19.0]);
        assert_eq!(at(2, 3, 0.0), [10.0 - w, 18.0]);
        // 90° dönük: sola kayma aşağı, aşağı kayma sağa olur
        let q = at(2, 3, 90.0);
        assert!((q[0] - 12.0).abs() < 1e-12 && (q[1] - (20.0 - w)).abs() < 1e-12);
    }

    #[test]
    fn mtext_becomes_lines() {
        let mut t = text("", 0, 0, 0.0);
        t.mtext = Some(MText { raw: "{\\fArial;bir} iki\\Püç", attach: 5, width: 0.0, line_spacing: 1.0 });
        let l = lines(&t, [0.0; 3]);
        assert_eq!((l.len(), &l[0].text[..], &l[1].text[..]), (2, &b"bir iki"[..], &b"\xFC\xE7"[..]));
        // ortadan bağlı: iki satırın ortası y = 0
        let step = 2.0 * 5.0 / 3.0;
        assert!((l[0].at[1] - (step / 2.0 - 1.0)).abs() < 1e-12 && (l[1].at[1] - (-step / 2.0 - 1.0)).abs() < 1e-12);
        t.mtext = Some(MText { raw: "aaaa bbbb cccc", attach: 1, width: width("aaaa bbbb") * 2.0 + 0.01, line_spacing: 1.0 });
        assert_eq!(lines(&t, [0.0; 3]).len(), 2);
        let long = "x".repeat(300);
        assert_eq!(lines(&text(&long, 0, 0, 0.0), [0.0; 3]).iter().map(|l| l.text.len()).collect::<Vec<_>>(), [255, 45]);
    }
}
