//! Alet dosyaları: Leica GSI-8/GSI-16, Sokkia/Nikon SDR2x ve SDR33, Nikon RAW. Alanlar üreticilerin kılavuzlarına göredir
//! (Leica "GSI Online"; Nikon "Nivo Series Instruction Manual", 9. bölüm).

use crate::book::{Angle, Book, Known, Shot, Station};
use crate::points::Listed;
use crate::{number, GON};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const FOOT: f64 = 0.3048;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raw {
    pub book: Book,
    pub angle: Angle,
    /// aletin hesapladığı koordinatlar
    pub points: Vec<Listed>,
}

/// `None`: tanınan bir alet dosyası değil.
pub fn read(text: &str) -> Option<Raw> {
    let first = text.lines().find(|l| !l.trim().is_empty())?.trim_start();
    if first.starts_with("00NMSDR") {
        return Some(sdr(text));
    }
    if text.lines().take(30).any(|l| l.starts_with("CO,Nikon RAW")) {
        return Some(nikon(text));
    }
    let word = first.trim_start_matches('*').split_whitespace().next()?;
    let sign = word.as_bytes().get(6).copied();
    (matches!(sign, Some(b'+' | b'-')) && matches!(word.len(), 15 | 23) && word.as_bytes()[..2].iter().all(u8::is_ascii_digit))
        .then(|| gsi(text))
}

fn listed(name: &str, east: f64, north: f64, z: Option<f64>, code: &str) -> Listed {
    Listed { name: name.to_owned(), at: [east, north], z, code: code.to_owned(), ..Listed::default() }
}

fn gsi(text: &str) -> Raw {
    let mut out = Raw::default();
    let mut degrees = false;
    for (k, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        // satırdaki sözcükler: WI → (bilgi, işaretli veri)
        let words: Vec<(&str, &str)> =
            line.trim_start_matches('*').split_whitespace().filter(|w| w.len() >= 8 && w.is_ascii()).map(|w| w.split_at(6)).collect();
        let get = |wi: &str| words.iter().find(|w| w.0.starts_with(wi));
        let text =
            |wi: &str| get(wi).map(|w| w.1[1..].trim_start_matches('0').to_owned()).map(|s| if s.is_empty() { "0".to_owned() } else { s });
        let raw = |w: &(&str, &str)| w.1.parse::<i64>().ok().map(|v| v as f64);
        let length = |wi: &str| {
            let w = get(wi)?;
            let v = raw(w)?;
            Some(match w.0.as_bytes()[5] {
                b'0' => v / 1e3,
                b'1' => v / 1e3 * FOOT,
                b'6' => v / 1e4,
                b'7' => v / 1e4 * FOOT,
                b'8' => v / 1e5,
                _ => return None,
            })
        };
        let mut angle = |wi: &str| {
            let w = get(wi)?;
            let v = raw(w)?;
            let turn = match w.0.as_bytes()[5] {
                b'2' => v / 1e5 * GON,
                b'3' => (v / 1e5).to_radians(),
                // dddmmsss: saniyenin onda biriyle
                b'4' => {
                    let (s, a) = (v.signum(), v.abs());
                    let (d, m, sec) = ((a / 1e5).floor(), (a / 1e3).floor() % 100.0, a % 1e3 / 10.0);
                    (s * (d + m / 60.0 + sec / 3600.0)).to_radians()
                }
                // 6400 mil, son hane 0,0001
                b'5' => v / 1e4 / 6400.0 * TAU,
                _ => return None,
            };
            degrees |= matches!(w.0.as_bytes()[5], b'3' | b'4');
            Some(turn)
        };
        if line.trim_start_matches('*').starts_with("41") {
            // kod bloğu ölçü taşımaz
            continue;
        }
        let Some(name) = text("11") else {
            out.book.bad.push(k + 1);
            continue;
        };
        let (hz, v) = (angle("21"), angle("22"));
        if let (Some(e), Some(n)) = (length("84"), length("85")) {
            if hz.is_none() {
                if e != 0.0 || n != 0.0 {
                    out.book.known.push(Known { name: name.clone(), at: Some([e, n]), z: length("86") });
                }
                out.book.stations.push(Station { name, instrument: length("88"), shots: vec![] });
                continue;
            }
        } else if hz.is_none() && get("88").is_some() {
            out.book.stations.push(Station { name, instrument: length("88"), shots: vec![] });
            continue;
        }
        let code = text("71").or_else(|| text("41")).filter(|c| c != "0").unwrap_or_default();
        if let (Some(e), Some(n)) = (length("81"), length("82")) {
            out.points.push(listed(&name, e, n, length("83"), &code));
        }
        if hz.is_some() {
            // yatay uzaklık yalnız eğik uzaklık yoksa; o zaman düşey açı kullanılmaz
            let slope = length("31");
            let flat = slope.is_none() && length("32").is_some();
            let shot = Shot {
                to: name,
                hz,
                v: v.filter(|_| !flat),
                dist: slope.or(length("32")).filter(|d| *d > 0.0),
                target: length("87"),
                code,
            };
            match out.book.stations.last_mut() {
                Some(s) => s.shots.push(shot),
                // durulan nokta yazılmamış: adı kullanıcı düzeltir
                None => out.book.stations.push(Station { name: "?".into(), instrument: length("88"), shots: vec![shot] }),
            }
        } else if get("81").is_none() {
            out.book.bad.push(k + 1);
        }
    }
    out.angle = if degrees { Angle::Degree } else { Angle::Gon };
    out
}

/// Sabit genişlikli kayıt: SDR2x'te nokta 4, sayı 10, açıklama 16; SDR33'te hepsi 16 hane.
fn sdr(text: &str) -> Raw {
    let mut out = Raw::default();
    let (mut wide, mut turn, mut unit, mut east_first, mut horizon) = (false, PI / 180.0, 1.0, false, false);
    let mut target = None;
    let mut faces = false;
    for l in text.lines() {
        faces |= matches!(l.get(..4), Some("09F1" | "09F2" | "13F1" | "13F2"));
    }
    for (k, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let c: Vec<char> = line.chars().collect();
        let cut =
            |from: usize, len: usize| c.get(from..(from + len).min(c.len())).map(|s| s.iter().collect::<String>()).unwrap_or_default();
        let head = cut(0, 4);
        // alanlar: 'p' nokta, 'n' sayı, 'd' açıklama
        let fields = |kinds: &str| -> Vec<String> {
            let mut at = 4;
            kinds
                .chars()
                .map(|t| {
                    let w = if wide || t == 'd' {
                        16
                    } else if t == 'p' {
                        4
                    } else {
                        10
                    };
                    at += w;
                    cut(at - w, w).trim().to_owned()
                })
                .collect()
        };
        let name = |s: &str| {
            let t = s.trim_start_matches('0');
            if t.is_empty() && !s.is_empty() {
                "0".to_owned()
            } else {
                t.to_owned()
            }
        };
        let place = |a: &str, b: &str| {
            let (a, b) = (number(a)? * unit, number(b)? * unit);
            Some(if east_first { [a, b] } else { [b, a] })
        };
        let length = |s: &str| number(s).map(|v| v * unit);
        match &head[..] {
            "00NM" => {
                wide = cut(4, 5) == "SDR33";
                turn = match c.get(40) {
                    Some('2') => GON,
                    Some('4') => TAU / 6400.0,
                    _ => PI / 180.0,
                };
                out.angle = if c.get(40) == Some(&'2') { Angle::Gon } else { Angle::Degree };
                unit = if c.get(41) == Some(&'2') { FOOT } else { 1.0 };
                east_first = c.get(44) == Some(&'2');
            }
            "01KI" => horizon = c.get(50) == Some(&'2'),
            // düşey açının başlangıcını kimi dosya yalnız notta söyler
            "13NM" if line.contains("Zero VA:") => horizon = line.contains("Horizon"),
            "03NM" => target = length(&fields("n")[0]),
            h if h.starts_with("02") => {
                let f = fields("pnnnnd");
                let at = place(&f[1], &f[2]);
                let z = length(&f[3]);
                if at.is_some() {
                    out.book.known.push(Known { name: name(&f[0]), at, z });
                }
                out.book.stations.push(Station { name: name(&f[0]), instrument: length(&f[4]), shots: vec![] });
            }
            h if h.starts_with("08") => {
                let f = fields("pnnnd");
                match place(&f[1], &f[2]) {
                    Some(p) => out.points.push(listed(&name(&f[0]), p[0], p[1], length(&f[3]), &f[4])),
                    None => out.book.bad.push(k + 1),
                }
            }
            h if h.starts_with("09") || matches!(h, "13F1" | "13F2") => {
                // indirgenmiş kayıt (MC), yarım silsileler yazılmışsa onların yinelemesidir
                if faces && !h.contains('F') {
                    continue;
                }
                let f = fields("ppnnnd");
                let read = |s: &str| number(s).map(|v| v * turn);
                let v = read(&f[3]).map(|v| if horizon { (FRAC_PI_2 - v).rem_euclid(TAU) } else { v });
                let dist = length(&f[2]).filter(|d| *d > 0.0);
                let shot = Shot { to: name(&f[1]), hz: read(&f[4]), v, dist, target, code: f[5].clone() };
                let from = name(&f[0]);
                if out.book.stations.last().is_none_or(|s| s.name != from) {
                    out.book.stations.push(Station { name: from, instrument: None, shots: vec![] });
                }
                if let (Some(s), true) = (out.book.stations.last_mut(), shot.hz.is_some()) {
                    s.shots.push(shot);
                } else {
                    out.book.bad.push(k + 1);
                }
            }
            _ => {}
        }
    }
    out
}

fn nikon(text: &str) -> Raw {
    let mut out = Raw { angle: Angle::Degree, ..Raw::default() };
    let (mut unit, mut horizon, mut east_first) = (1.0, false, false);
    // DDD.MMSS
    let packed = |s: &str| {
        let v = number(s)?;
        let t = (v.abs() * 1e4 * 100.0).round() / 100.0;
        let (d, m, sec) = ((t / 1e4).floor(), (t / 100.0).floor() % 100.0, t % 100.0);
        (m < 60.0 && sec < 60.0).then(|| (v.signum() * (d + m / 60.0 + sec / 3600.0)).to_radians())
    };
    for (k, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        let get = |i: usize| f.get(i).copied().unwrap_or("");
        let length = |i: usize| number(get(i)).map(|v| v * unit);
        let angle = |i: usize, a: Angle| if a == Angle::Gon { number(get(i)).map(|v| v * GON) } else { packed(get(i)) };
        // kontrol noktasında ve aplikasyonda ad iki alandır
        let mut shot = |at: usize, code: usize| {
            let (hz, v) = (angle(at + 2, out.angle), angle(at + 3, out.angle));
            let v = v.map(|v| if horizon { (FRAC_PI_2 - v).rem_euclid(TAU) } else { v });
            let s = Shot {
                to: get(1).to_owned(),
                hz,
                v,
                dist: length(at + 1).filter(|d| *d > 0.0),
                target: length(at),
                code: get(code).to_owned(),
            };
            match out.book.stations.last_mut() {
                Some(t) if hz.is_some() && !s.to.is_empty() => t.shots.push(s),
                _ => out.book.bad.push(k + 1),
            }
        };
        match f[0] {
            "CO" => {
                let l = line.to_ascii_lowercase();
                if let Some(v) = l.strip_prefix("co,dist units:") {
                    unit = if v.contains("f") { FOOT } else { 1.0 };
                } else if let Some(v) = l.strip_prefix("co,angle units:") {
                    out.angle = if v.contains("gon") { Angle::Gon } else { Angle::Degree };
                } else if let Some(v) = l.strip_prefix("co,zero va:") {
                    horizon = v.contains("horizon");
                } else if let Some(v) = l.strip_prefix("co,coord order:") {
                    east_first = v.trim().starts_with("enz");
                }
            }
            "UP" | "MP" | "CC" | "RE" => match (length(3), length(4)) {
                (Some(a), Some(b)) => {
                    let (e, n) = if east_first { (a, b) } else { (b, a) };
                    out.points.push(listed(get(1), e, n, length(5), get(6)));
                }
                _ => out.book.bad.push(k + 1),
            },
            "ST" => {
                let name = get(1).to_owned();
                // koordinatı daha önce yazılmıştır
                if let Some(p) = out.points.iter().rev().find(|p| p.name == name) {
                    if out.book.known.iter().all(|k| k.name != name) {
                        out.book.known.push(Known { name: name.clone(), at: Some(p.at), z: p.z });
                    }
                }
                out.book.stations.push(Station { name, instrument: length(5), shots: vec![] });
            }
            "SS" => shot(2, 7),
            // geriye bakışın noktası boş olabilir
            "F1" | "F2" if get(1).is_empty() => {}
            "F1" | "F2" => shot(2, usize::MAX),
            "CP" => shot(3, 8),
            _ => {}
        }
    }
    out
}
