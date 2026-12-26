//! Ölçü defteri: elle yazılabilen metin. Aletten okunan dosyalar da bu metne çevrilir.
//!
//! ```text
//! # açıklama
//! K P1 465000.000 4204000.000 102.35   bilinen nokta: ad, sağa Y, yukarı X, kot
//! D P1 1.550                            durulan nokta ve alet yüksekliği
//! P2 0.0000 99.8765 152.345 1.500 kod   bakılan nokta, yatay açı, düşey açı (başucu), eğik uzaklık, işaret yüksekliği
//! N P1 P2 1.234 0.450                   nivelman: yükseklik farkı (m), yol uzunluğu (km)
//! ```
//! Ölçülmeyen değer `-`'dir. Düşey açı yoksa uzaklık yataydır.

use crate::{number, points::degrees, GON, P2};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Angle {
    #[default]
    Gon,
    /// ondalık ya da `45-30-12`
    Degree,
}
impl Angle {
    pub fn unit(self) -> f64 {
        match self {
            Angle::Gon => GON,
            Angle::Degree => std::f64::consts::PI / 180.0,
        }
    }
    fn read(self, s: &str) -> Option<f64> {
        let v = if self == Angle::Degree { degrees(s) } else { number(s) };
        v.filter(|v| v.abs() <= 800.0).map(|v| v * self.unit())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub name: String,
    /// yalnız kotu bilinen noktada yok
    pub at: Option<P2>,
    pub z: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shot {
    pub to: String,
    pub hz: Option<f64>,
    pub v: Option<f64>,
    pub dist: Option<f64>,
    pub target: Option<f64>,
    pub code: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Station {
    pub name: String,
    pub instrument: Option<f64>,
    pub shots: Vec<Shot>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub from: String,
    pub to: String,
    pub dh: f64,
    pub km: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub known: Vec<Known>,
    pub stations: Vec<Station>,
    pub levels: Vec<Level>,
    /// anlaşılmayan satırların numaraları
    pub bad: Vec<usize>,
}

/// Alan: yoksa ya da `-` ise `Some(None)`, okunamazsa `None`.
fn field<T>(s: Option<&&str>, read: impl Fn(&str) -> Option<T>) -> Option<Option<T>> {
    match s {
        None => Some(None),
        Some(&"-") => Some(None),
        Some(s) => read(s).map(Some),
    }
}

pub fn parse(text: &str, angle: Angle) -> Book {
    let mut b = Book::default();
    for (k, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("");
        let f: Vec<&str> = line.split_whitespace().collect();
        if !f.is_empty() && entry(&mut b, &f, angle).is_none() {
            b.bad.push(k + 1);
        }
    }
    b
}
fn entry(b: &mut Book, f: &[&str], angle: Angle) -> Option<()> {
    let name = |i: usize| f.get(i).map(|s| s.to_string());
    match (f[0], f.len()) {
        ("K" | "k", 4..=5) => {
            let at = match (field(f.get(2), number)?, field(f.get(3), number)?) {
                (Some(y), Some(x)) => Some([y, x]),
                (None, None) => None,
                _ => return None,
            };
            b.known.push(Known { name: name(1)?, at, z: field(f.get(4), number)? });
        }
        ("D" | "d", 2..=3) => b.stations.push(Station { name: name(1)?, instrument: field(f.get(2), number)?, shots: vec![] }),
        ("N" | "n", 5) => {
            let km = number(f[4]).filter(|v| *v > 0.0)?;
            b.levels.push(Level { from: name(1)?, to: name(2)?, dh: number(f[3])?, km });
        }
        _ => {
            let shot = Shot {
                to: name(0)?,
                hz: field(f.get(1), |s| angle.read(s))?,
                v: field(f.get(2), |s| angle.read(s))?,
                dist: field(f.get(3), number)?.filter(|d| *d != 0.0),
                target: field(f.get(4), number)?,
                code: f.get(5..).map(|c| c.join(" ")).unwrap_or_default(),
            };
            let s = b.stations.last_mut()?;
            if f.len() < 2 || shot.to == s.name || shot.dist.is_some_and(|d| d < 0.0) {
                return None;
            }
            s.shots.push(shot);
        }
    }
    Some(())
}

/// Defter metni; [`parse`]'ın tersi.
pub fn write(b: &Book, angle: Angle) -> String {
    let mut out = String::new();
    let word = |s: &str| {
        let s = s.replace('#', "_").split_whitespace().collect::<Vec<_>>().join("_");
        if s.is_empty() {
            "?".to_owned()
        } else {
            s
        }
    };
    let num = |v: Option<f64>, d: usize| v.map_or("-".to_owned(), |v| format!("{v:.d$}"));
    let turn = |v: Option<f64>| num(v.map(|v| v / angle.unit()), 5);
    for k in &b.known {
        let _ = writeln!(out, "K {} {} {} {}", word(&k.name), num(k.at.map(|p| p[0]), 4), num(k.at.map(|p| p[1]), 4), num(k.z, 4));
    }
    for s in &b.stations {
        let _ = writeln!(out, "D {} {}", word(&s.name), num(s.instrument, 3));
        for t in &s.shots {
            // satır başındaki K, D, N ile karışmasın
            let to = word(&t.to);
            let to = if matches!(&to[..], "K" | "k" | "D" | "d" | "N" | "n") { format!("_{to}") } else { to };
            let line = format!("{to} {} {} {} {} {}", turn(t.hz), turn(t.v), num(t.dist, 4), num(t.target, 3), t.code.replace('#', "_"));
            let _ = writeln!(out, "{}", line.trim_end());
        }
    }
    for l in &b.levels {
        let _ = writeln!(out, "N {} {} {:.5} {:.3}", word(&l.from), word(&l.to), l.dh, l.km);
    }
    out
}
