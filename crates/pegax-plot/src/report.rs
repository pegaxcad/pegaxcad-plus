//! Hesap raporu: A4 dikey; başlık, satırlar, çizelgeler ve küçük çizimler alt alta dizilir, sığmayan sonraki sayfaya geçer.
//! İçerik ve sözcükler arayüzden hazır gelir.

use crate::pdf::{Label, Page, Pdf, P};
use serde::{Deserialize, Deserializer};

const SIZE: P = [210.0, 297.0];
/// Sol, alt, sağ, üst kenar.
const ROOM: [f64; 4] = [20.0, 18.0, 195.0, 280.0];
const TEXT: f64 = 2.2;
const ROW: f64 = 5.4;
const INK: u32 = 0x1A1F26;
const SOFT: u32 = 0x6B7580;
const RULE: u32 = 0xC9D0D8;

/// Çizimdeki çizgi ya da alan; `fill` varsa kapalıdır. Renkler 0xRRGGBB.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    /// `null` olan yerde çizgi kesilir
    #[serde(deserialize_with = "gapped")]
    pub points: Vec<P>,
    pub color: Option<u32>,
    pub fill: Option<u32>,
    /// mm
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub dashed: bool,
}
fn gapped<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<P>, D::Error> {
    let v: Vec<[Option<f64>; 2]> = Deserialize::deserialize(d)?;
    Ok(v.into_iter().map(|p| p.map(|v| v.unwrap_or(f64::NAN))).collect())
}
#[derive(Clone, Debug, Deserialize)]
pub struct Note {
    pub at: P,
    pub text: String,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Block {
    Heading {
        text: String,
    },
    Text {
        text: String,
    },
    /// ad – değer satırları
    Rows {
        rows: Vec<[String; 2]>,
    },
    /// ilk sütun sola, ötekiler sağa dayalı
    Table {
        head: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// `stretch`: düşey ölçek / yatay ölçek. Sayfa enine ve `height` mm'ye sığdırılır.
    Figure {
        height: f64,
        stretch: f64,
        shapes: Vec<Shape>,
        #[serde(default)]
        notes: Vec<Note>,
    },
}
#[derive(Clone, Debug, Deserialize)]
pub struct Report {
    pub title: String,
    pub subtitle: String,
    /// sayfa altı
    pub footer: String,
    pub blocks: Vec<Block>,
}

/// Yazıyı `width` mm'lik satırlara böler.
fn wrap(p: &Page, s: &str, h: f64, width: f64) -> Vec<String> {
    let mut out = vec![];
    for line in s.lines() {
        let mut now = String::new();
        for word in line.split(' ') {
            let next = if now.is_empty() { word.to_owned() } else { format!("{now} {word}") };
            if !now.is_empty() && p.text_width(&next, h) > width {
                out.push(std::mem::replace(&mut now, word.to_owned()));
            } else {
                now = next;
            }
        }
        out.push(now);
    }
    out
}

/// Bölünmeden basılan parça: yüksekliği ve çizimi (üst kenarın kotuyla).
type Piece<'a> = (f64, Box<dyn Fn(&mut Page, f64) + 'a>);

fn row<'a>(cells: &'a [String], n: usize, head: bool) -> Piece<'a> {
    let draw = move |p: &mut Page, top: f64| {
        let w = (ROOM[2] - ROOM[0]) / n.max(1) as f64;
        p.ink(if head { SOFT } else { INK });
        for (i, c) in cells.iter().enumerate().take(n) {
            let (x, ax) = if i == 0 { (ROOM[0], 0.0) } else { (ROOM[0] + w * (i + 1) as f64, 1.0) };
            p.fit([x, top - ROW / 2.0], c, Label::new(if head { TEXT * 0.9 } else { TEXT }).at(ax, 0.5), w - 2.0);
        }
        p.pen(RULE, if head { 0.3 } else { 0.1 });
        p.line(&[[ROOM[0], top - ROW], [ROOM[2], top - ROW]]);
    };
    (ROW, Box::new(draw))
}

fn figure(height: f64, stretch: f64, shapes: &[Shape], notes: &[Note]) -> Option<Piece<'static>> {
    let all = || shapes.iter().flat_map(|s| &s.points).chain(notes.iter().map(|n| &n.at)).filter(|p| p.iter().all(|v| v.is_finite()));
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    all().for_each(|p| b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
    let stretch = if stretch.is_finite() && stretch > 0.0 { stretch } else { 1.0 };
    let (w, h) = (b[2] - b[0], (b[3] - b[1]) * stretch);
    if !(w > 0.0 || h > 0.0) || !w.is_finite() {
        return None;
    }
    let most = height.clamp(20.0, 230.0) - 8.0;
    let k = ((ROOM[2] - ROOM[0] - 8.0) / w.max(1e-9)).min(most / h.max(1e-9));
    let tall = h * k + 8.0;
    let left = (ROOM[0] + ROOM[2] - w * k) / 2.0;
    let (shapes, notes) = (shapes.to_vec(), notes.to_vec());
    let draw = move |p: &mut Page, top: f64| {
        let at = |q: P| [left + (q[0] - b[0]) * k, top - tall + 4.0 + (q[1] - b[1]) * stretch * k];
        for s in &shapes {
            // boşluklu (null) yerde çizgi kesilir
            for part in s.points.split(|p| p.iter().any(|v| !v.is_finite())) {
                let line: Vec<P> = part.iter().map(|q| at(*q)).collect();
                if let Some(f) = s.fill.filter(|_| line.len() > 2) {
                    p.ink(f);
                    p.area(&line);
                }
                if let Some(c) = s.color {
                    p.pen(c, s.width.clamp(0.05, 2.0));
                    p.dash(if s.dashed { &[2.0, 1.2] } else { &[] });
                    p.line(&line);
                }
            }
        }
        p.dash(&[]);
        p.ink(INK);
        for n in &notes {
            p.text(at(n.at), &n.text, Label::new(1.8).at(0.5, 0.5));
        }
    };
    Some((tall, Box::new(draw)))
}

pub fn write(r: &Report) -> Vec<u8> {
    let mut pdf = Pdf::default();
    // ölçü için boş bir sayfa: yazı genişlikleri
    let mut lines: Vec<Vec<String>> = vec![];
    Pdf::default().page(SIZE, |p| {
        lines =
            r.blocks.iter().map(|b| if let Block::Text { text } = b { wrap(p, text, TEXT, ROOM[2] - ROOM[0]) } else { vec![] }).collect();
    });
    let gap = |h: f64| -> Piece { (h, Box::new(|_, _| {})) };
    // `true`: kendinden sonrakinden ayrılmaz
    let mut pieces: Vec<(Piece, bool)> = vec![];
    for (b, text) in r.blocks.iter().zip(&lines) {
        match b {
            Block::Heading { text } => {
                pieces.push((gap(4.0), true));
                let draw = move |p: &mut Page, top: f64| {
                    p.ink(INK);
                    p.fit([ROOM[0], top - 5.0], text, Label::new(2.8), ROOM[2] - ROOM[0]);
                };
                pieces.push(((7.5, Box::new(draw)), true));
            }
            Block::Text { .. } => {
                for l in text {
                    let draw = move |p: &mut Page, top: f64| {
                        p.ink(SOFT);
                        p.text([ROOM[0], top - 3.5], l, Label::new(TEXT));
                    };
                    pieces.push(((4.6, Box::new(draw)), false));
                }
            }
            Block::Rows { rows } => pieces.extend(rows.iter().map(|r| (row(r, 2, false), false))),
            Block::Table { head, rows } => {
                pieces.push((row(head, head.len(), true), true));
                pieces.extend(rows.iter().map(|r| (row(r, head.len(), false), false)));
            }
            Block::Figure { height, stretch, shapes, notes } => {
                pieces.extend(figure(*height, *stretch, shapes, notes).map(|f| (f, false)));
            }
        }
    }
    let first = ROOM[3] - 18.0;
    let mut pages: Vec<Vec<(f64, usize)>> = vec![vec![]];
    let mut top = first;
    let mut i = 0;
    while i < pieces.len() {
        let mut end = i + 1;
        while end < pieces.len() && pieces[end - 1].1 {
            end += 1;
        }
        let need: f64 = pieces[i..end].iter().map(|p| p.0 .0).sum();
        if top - need < ROOM[1] && !pages[pages.len() - 1].is_empty() {
            pages.push(vec![]);
            top = ROOM[3];
        }
        for (k, p) in pieces.iter().enumerate().take(end).skip(i) {
            pages.last_mut().expect("sayfa").push((top, k));
            top -= p.0 .0;
        }
        i = end;
    }
    for (n, page) in pages.iter().enumerate() {
        pdf.page(SIZE, |p| {
            if n == 0 {
                p.ink(INK);
                p.fit([ROOM[0], ROOM[3] - 5.0], &r.title, Label::new(4.2), ROOM[2] - ROOM[0]);
                p.ink(SOFT);
                p.fit([ROOM[0], ROOM[3] - 11.0], &r.subtitle, Label::new(TEXT), ROOM[2] - ROOM[0]);
                p.pen(INK, 0.4);
                p.line(&[[ROOM[0], ROOM[3] - 14.0], [ROOM[2], ROOM[3] - 14.0]]);
            }
            page.iter().for_each(|(top, k)| pieces[*k].0 .1(p, *top));
            p.ink(SOFT);
            p.fit([ROOM[0], 10.0], &r.footer, Label::new(1.8), 150.0);
            p.text([ROOM[2], 10.0], &format!("{} / {}", n + 1, pages.len()), Label::new(1.8).at(1.0, 0.0));
        });
    }
    pdf.finish(&r.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_reports_break_into_pages() {
        let rows: Vec<Vec<String>> = (0..120).map(|i| vec![format!("satır {i}"), i.to_string()]).collect();
        let r = Report {
            title: "Kübaj".into(),
            subtitle: "ığüşöç".into(),
            footer: "PegaXCad+".into(),
            blocks: vec![
                Block::Text { text: "uzun yazı ".repeat(60) },
                Block::Heading { text: "Çizelge".into() },
                Block::Table { head: vec!["ad".into(), "değer".into()], rows },
                Block::Figure {
                    height: 60.0,
                    stretch: 2.0,
                    shapes: vec![
                        serde_json::from_str(r#"{"points":[[0,0],[10,null],[10,5],[20,1]],"color":0,"width":0.2,"dashed":true}"#).unwrap()
                    ],
                    notes: vec![],
                },
            ],
        };
        let b = write(&r);
        let text = String::from_utf8_lossy(&b);
        // 120 satır + başlık ≈ 650 mm: üç sayfa
        assert!(b.starts_with(b"%PDF-1.7") && text.contains("/Count 3"), "{}", text.matches("/Type /Page ").count());
    }
}
