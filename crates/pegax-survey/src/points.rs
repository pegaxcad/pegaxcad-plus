//! Nokta listesi: ayraçlı metin (TXT, CSV) okuma ve yazma. Sütunların sırası serbesttir; verilmezse dosyadan tahmin edilir.

use crate::{distance, number, P2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Separator {
    Tab,
    Semicolon,
    Comma,
    /// art arda boşluklar tek ayraçtır
    #[default]
    Space,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Column {
    Skip,
    Name,
    /// sağa değer (Y)
    East,
    /// yukarı değer (X)
    North,
    Z,
    Code,
    /// derece; `39.5`, `39°30'0"` ya da `39-30-0`
    Lat,
    Lon,
    /// elipsoit yüksekliği
    Height,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Format {
    pub separator: Separator,
    pub columns: Vec<Column>,
    /// baştaki atlanacak satır
    pub skip: usize,
    /// yazarken ondalık basamak
    pub decimals: usize,
}
impl Default for Format {
    fn default() -> Self {
        Format {
            separator: Separator::Space,
            columns: vec![Column::Name, Column::East, Column::North, Column::Z, Column::Code],
            skip: 0,
            decimals: 3,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Listed {
    pub name: String,
    /// [sağa, yukarı]; `geographic` ise [enlem, boylam]
    pub at: P2,
    pub z: Option<f64>,
    pub code: String,
    #[serde(skip)]
    pub geographic: bool,
    /// `z` elipsoit yüksekliği
    #[serde(skip)]
    pub ellipsoidal: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub points: Vec<Listed>,
    /// okunamayan satırların numaraları
    pub bad: Vec<usize>,
}

/// Satırın alanları.
pub fn split(line: &str, by: Separator) -> Vec<String> {
    let c = match by {
        Separator::Space => return line.split_whitespace().map(|s| s.trim_matches('"').to_owned()).collect(),
        Separator::Tab => '\t',
        Separator::Semicolon => ';',
        Separator::Comma => ',',
    };
    let (mut out, mut quoted) = (vec![String::new()], false);
    for ch in line.chars() {
        let field_starts = out.last().is_some_and(|f| f.trim().is_empty());
        match ch {
            // tırnak yalnız alanın başında açar: 39°30'12" saniyesi değildir
            '"' if quoted || field_starts => quoted = !quoted,
            ch if ch == c && !quoted => out.push(String::new()),
            ch => {
                if let Some(f) = out.last_mut() {
                    f.push(ch);
                }
            }
        }
    }
    out.iter().map(|f| f.trim().to_owned()).collect()
}

/// Derece: ondalık ya da derece-dakika-saniye; K/G/D/B ve N/S/E/W eki olabilir.
pub fn degrees(s: &str) -> Option<f64> {
    let s = s.trim();
    let mark = |c: char| "NSEWKGDBnsewkgdb".contains(c);
    let turn = s.chars().find(|c| mark(*c)).is_some_and(|c| "SWGBswgb".contains(c));
    let s = s.trim_matches(|c: char| mark(c) || c.is_whitespace());
    let (sign, body) = match s.strip_prefix('-') {
        Some(b) => (-1.0, b),
        None => (1.0, s.strip_prefix('+').unwrap_or(s)),
    };
    let parts: Vec<&str> = body.split(|c: char| "°ºd'′’\"″”-: ".contains(c)).filter(|p| !p.is_empty()).collect();
    let v: Option<Vec<f64>> = parts.iter().map(|p| number(p).filter(|v| *v >= 0.0)).collect();
    let v = match v?[..] {
        [d] => d,
        [d, m] if m < 60.0 => d + m / 60.0,
        [d, m, s] if m < 60.0 && s < 60.0 => d + m / 60.0 + s / 3600.0,
        _ => return None,
    };
    Some(if turn { -sign * v } else { sign * v })
}

fn comment(line: &str) -> bool {
    let l = line.trim();
    l.is_empty() || l.starts_with('#') || l.starts_with("//")
}

pub fn read(text: &str, f: &Format) -> List {
    let mut out = List::default();
    let at = |c: Column| f.columns.iter().position(|x| *x == c);
    let [name, east, north, z, code, lat, lon, height] =
        [Column::Name, Column::East, Column::North, Column::Z, Column::Code, Column::Lat, Column::Lon, Column::Height].map(at);
    let last = f.columns.iter().rposition(|c| *c != Column::Skip).unwrap_or(0);
    for (k, line) in text.lines().enumerate().skip(f.skip).filter(|(_, l)| !comment(l)) {
        let mut v = split(line, f.separator);
        // boşluklu dosyada son sütun kod ise satırın kalanıdır
        if f.separator == Separator::Space && code == Some(last) && v.len() > last + 1 {
            let rest = v.split_off(last).join(" ");
            v.push(rest);
        }
        let get = |i: Option<usize>| i.and_then(|i| v.get(i)).map(String::as_str).filter(|s| !s.is_empty());
        let geographic = lat.is_some() && lon.is_some();
        let (a, b) = if geographic {
            (get(lat).and_then(degrees), get(lon).and_then(degrees))
        } else {
            (get(east).and_then(number), get(north).and_then(number))
        };
        let level = get(height.or(z));
        let value = level.and_then(number);
        let good = !geographic || (a.is_some_and(|a| a.abs() <= 90.0) && b.is_some_and(|b| b.abs() <= 360.0));
        match (a, b) {
            (Some(a), Some(b)) if good && (value.is_some() || level.is_none_or(|s| s == "-")) => out.points.push(Listed {
                name: get(name).unwrap_or("").to_owned(),
                at: [a, b],
                z: value,
                code: get(code).unwrap_or("").to_owned(),
                geographic,
                ellipsoidal: height.is_some(),
            }),
            _ => out.bad.push(k + 1),
        }
    }
    out
}

/// Dosyanın düzenini tahmin eder. Başlık satırı varsa sütun adlarından, yoksa sayıların büyüklüğünden.
pub fn sniff(text: &str) -> Format {
    let lines: Vec<(usize, &str)> = text.lines().enumerate().filter(|(_, l)| !comment(l)).take(200).collect();
    let numeric = |v: &[String]| v.iter().filter(|s| number(s).is_some()).count();
    // en az iki sayısı olan satırı en çok üreten ayraç; eşitlikte önceki
    let score = |by: Separator| {
        let rows: Vec<Vec<String>> = lines.iter().map(|(_, l)| split(l, by)).collect();
        let good = rows
            .iter()
            .filter(|r| r.len() >= 2 && numeric(r) + r.iter().filter(|s| number(s).is_none() && degrees(s).is_some()).count() >= 2)
            .count();
        let wide = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        (good, wide >= 3)
    };
    let mut best = (Separator::Space, (0, false));
    for by in [Separator::Tab, Separator::Semicolon, Separator::Comma, Separator::Space] {
        let s = score(by);
        if s > best.1 {
            best = (by, s);
        }
    }
    let by = best.0;
    let rows: Vec<(usize, Vec<String>)> = lines.iter().map(|(k, l)| (*k, split(l, by))).collect();
    let first = rows.iter().position(|(_, r)| numeric(r) >= 2 || r.iter().filter(|s| degrees(s).is_some()).count() >= 2).unwrap_or(0);
    let skip = rows.get(first).map_or(0, |r| if first == 0 { 0 } else { r.0 });
    let decimals = Format::default().decimals;
    if first > 0 {
        let names: Vec<Column> = rows[first - 1].1.iter().map(|s| title(s)).collect();
        let has = |a, b| names.contains(&a) && names.contains(&b);
        if has(Column::East, Column::North) || has(Column::Lat, Column::Lon) {
            return Format { separator: by, columns: names, skip, decimals };
        }
    }
    let body = &rows[first.min(rows.len())..];
    let width = body.iter().map(|r| r.1.len()).max().unwrap_or(0);
    let column = |i: usize| body.iter().filter_map(move |r| r.1.get(i)).filter(|s| !s.is_empty());
    // sütunun hepsi sayıysa ortancası
    let middle = |i: usize| {
        let mut v = column(i).map(|s| number(s)).collect::<Option<Vec<f64>>>()?;
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied()
    };
    let mid: Vec<Option<f64>> = (0..width).map(middle).collect();
    let mut columns = vec![Column::Skip; width];
    // ad: ilk sütun; yalnız koordinattan oluşan listede yoktur
    let coordinate = |i: usize| column(i).all(|s| s.contains('.') || (by != Separator::Comma && s.contains(',')));
    let start = usize::from(!(width == 3 && (0..3).all(|i| mid[i].is_some() && coordinate(i)) || width == 2));
    if start == 1 && width > 0 {
        columns[0] = Column::Name;
    }
    if width >= start + 2 {
        // yukarı değer (kuzey) sağa değerden büyüktür: 1 000 000'u aşan sütun; ayırt edilemezse Netcad sırası Y X
        let north_first = mid[start].is_some_and(|a| a.abs() > 1e6) && mid[start + 1].is_some_and(|b| b.abs() < 1e6);
        let sexagesimal = (start..start + 2).all(|i| mid[i].is_none() && column(i).all(|s| degrees(s).is_some()));
        // ondalık derece: sınırların içinde ve en az 6 basamak (1e-6° ≈ 0,1 m); metre bu kadar basamakla yazılmaz
        let decimal = |i: usize, most: f64| {
            let fine = |s: &str| s.rsplit_once(['.', ',']).is_some_and(|(_, d)| d.trim().len() >= 6);
            column(i).next().is_some() && column(i).all(|s| fine(s) && number(s).is_some_and(|v| v.abs() <= most))
        };
        let geo = sexagesimal || (decimal(start, 90.0) && decimal(start + 1, 180.0));
        (columns[start], columns[start + 1]) = match (geo, north_first) {
            (true, _) => (Column::Lat, Column::Lon),
            (_, true) => (Column::North, Column::East),
            _ => (Column::East, Column::North),
        };
        let mut rest = start + 2;
        if rest < width && mid[rest].is_some() {
            columns[rest] = if geo { Column::Height } else { Column::Z };
            rest += 1;
        }
        if rest < width {
            columns[rest] = Column::Code;
            if by == Separator::Space {
                // kodun boşlukları sütun değildir
                columns.truncate(rest + 1);
            }
        }
    }
    Format { separator: by, columns, skip, decimals }
}
/// Başlıktaki sütun adı (Türkçe ve İngilizce).
fn title(s: &str) -> Column {
    let s = s.to_lowercase().replace('\u{307}', "");
    let s = s.split(['(', '[']).next().unwrap_or("").trim();
    match s {
        "no" | "nn" | "ad" | "adı" | "nokta" | "nokta no" | "nokta adı" | "name" | "point" | "id" | "point id" | "pt" => Column::Name,
        "y" | "e" | "east" | "easting" | "sağa" | "sağa değer" | "doğu" => Column::East,
        "x" | "n" | "north" | "northing" | "yukarı" | "yukarı değer" | "kuzey" => Column::North,
        "z" | "h" | "kot" | "elevation" | "elev" | "height" | "yükseklik" => Column::Z,
        "kod" | "code" | "açıklama" | "description" | "desc" => Column::Code,
        "enlem" | "lat" | "latitude" => Column::Lat,
        "boylam" | "lon" | "long" | "longitude" => Column::Lon,
        "elipsoit yüksekliği" | "elipsoidal yükseklik" | "ellipsoidal height" | "ell. height" => Column::Height,
        _ => Column::Skip,
    }
}

/// Eksiğin yerine boş alan yazılır; boşluklu dosyada `-`. `earth`: noktanın [enlem, boylam]'ı ve elipsoit yüksekliği.
pub fn write(points: &[Listed], f: &Format, earth: impl Fn(&Listed) -> (P2, Option<f64>)) -> String {
    let (by, blank) = match f.separator {
        Separator::Tab => ("\t", ""),
        Separator::Semicolon => (";", ""),
        Separator::Comma => (",", ""),
        Separator::Space => (" ", "-"),
    };
    let mut out = String::new();
    for p in points {
        for (i, c) in f.columns.iter().enumerate() {
            if i > 0 {
                out.push_str(by);
            }
            let text = |s: &str| match f.separator {
                Separator::Space => s.split_whitespace().collect::<Vec<_>>().join("_"),
                _ if s.contains(by) || s.contains('"') => format!("\"{}\"", s.replace('"', "'")),
                _ => s.replace(['\r', '\n'], " "),
            };
            let cell = match c {
                Column::Skip => String::new(),
                Column::Name => text(&p.name),
                Column::Code => text(&p.code),
                Column::East => format!("{:.*}", f.decimals, p.at[0]),
                Column::North => format!("{:.*}", f.decimals, p.at[1]),
                // 1e-8° yaklaşık 1 mm
                Column::Lat => format!("{:.*}", f.decimals + 6, earth(p).0[0]),
                Column::Lon => format!("{:.*}", f.decimals + 6, earth(p).0[1]),
                Column::Z => p.z.map_or(String::new(), |z| format!("{:.*}", f.decimals, z)),
                Column::Height => earth(p).1.map_or(String::new(), |z| format!("{:.*}", f.decimals, z)),
            };
            let _ = write!(out, "{}", if cell.is_empty() { blank } else { &cell });
        }
        out.push_str("\r\n");
    }
    out
}

/// Birden çok ölçülmüş nokta.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Repeat {
    pub name: String,
    pub count: usize,
    /// ölçüler arasındaki en büyük yatay ve düşey fark, m
    pub spread: f64,
    pub dz: f64,
}
/// Aynı adlı noktalar tek noktada ortalanır; sıra ilk geçiştir. Adsız noktalar ayrı kalır.
pub fn average(points: &[Listed]) -> (Vec<Listed>, Vec<Repeat>) {
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut groups: Vec<Vec<&Listed>> = vec![];
    for p in points {
        if p.name.is_empty() {
            groups.push(vec![p]);
            continue;
        }
        let i = *index.entry(&p.name).or_insert(groups.len());
        if i == groups.len() {
            groups.push(vec![]);
        }
        groups[i].push(p);
    }
    let mut repeats = vec![];
    let mean = |g: &Vec<&Listed>| {
        let n = g.len() as f64;
        let mut p = g[0].clone();
        if g.len() > 1 {
            // büyük koordinatta basamak yitirmemek için ilk noktaya göre
            for k in 0..2 {
                p.at[k] += g.iter().map(|q| q.at[k] - g[0].at[k]).sum::<f64>() / n;
            }
            let z: Vec<f64> = g.iter().filter_map(|q| q.z).collect();
            p.z = z.first().map(|a| a + z.iter().map(|b| b - a).sum::<f64>() / z.len() as f64);
            let pairs = || g.iter().enumerate().flat_map(|(i, a)| g[i + 1..].iter().map(move |b| (a, b)));
            let ends = z.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
            repeats.push(Repeat {
                name: p.name.clone(),
                count: g.len(),
                spread: pairs().take(100_000).map(|(a, b)| distance(a.at, b.at)).fold(0.0, f64::max),
                dz: if z.is_empty() { 0.0 } else { ends.1 - ends.0 },
            });
        }
        p
    };
    let out = groups.iter().map(mean).collect();
    (out, repeats)
}

/// Kot sapması aranırken bakılan komşu sayısı.
const NEAR: usize = 8;

/// Kotu komşularından belirgin ayrılan noktalar: sırası ve komşu ortancasından farkı, m. En yakın 8 noktanın kot ortancası
/// alınır; fark hem `limit`'ten hem de komşuların kendi yayılımının (ortanca mutlak sapma, 1,4826 ile) 5 katından büyükse
/// bildirilir. Yayılım eğimi de içerdiğinden dik arazi sapma sayılmaz. Ölçüt öneridir; karar kullanıcınındır.
pub fn outliers(points: &[Listed], limit: f64) -> Vec<(usize, f64)> {
    let known = points.iter().enumerate().filter_map(|(i, p)| Some((i, p.at, p.z?)));
    let list: Vec<(usize, P2, f64)> = known.filter(|p| p.1.iter().all(|v| v.is_finite())).collect();
    if list.len() <= NEAR / 2 {
        return vec![];
    }
    let low = [0, 1].map(|k| list.iter().fold(f64::INFINITY, |m, p| m.min(p.1[k])));
    let size = [0, 1].map(|k| list.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p.1[k])) - low[k]);
    // hücrede ortalama iki nokta; noktalar tek doğru üzerindeyse uzunluktan
    let n = list.len() as f64;
    let cell = (size[0] * size[1] * 2.0 / n).sqrt().max(size[0].max(size[1]) * 2.0 / n).max(1e-6);
    let key = |p: P2| [0, 1].map(|k| ((p[k] - low[k]) / cell).floor() as i64);
    let mut grid: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    list.iter().enumerate().for_each(|(k, p)| grid.entry(key(p.1)).or_default().push(k));
    let median = |v: &mut [f64]| {
        v.sort_by(f64::total_cmp);
        (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
    };
    let mut out = vec![];
    let mut near: Vec<(f64, f64)> = vec![];
    for (k, (index, at, z)) in list.iter().enumerate() {
        let c = key(*at);
        near.clear();
        // halka halka; altı hücreden uzaktaki küme komşu sayılmaz
        for r in 0..=6i64 {
            for i in -r..=r {
                for j in (-r..=r).filter(|j| i.abs().max(j.abs()) == r) {
                    let here = grid.get(&[c[0] + i, c[1] + j]).into_iter().flatten();
                    near.extend(here.filter(|q| **q != k).map(|q| (distance(*at, list[*q].1), list[*q].2)));
                }
            }
            // sonraki halkada daha yakını olabilir: yeterince nokta bakılan karenin içinde kalmalı
            if near.iter().filter(|q| q.0 <= r as f64 * cell).count() >= NEAR {
                break;
            }
        }
        if near.len() < NEAR / 2 {
            continue;
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut v: Vec<f64> = near.iter().take(NEAR).map(|q| q.1).collect();
        let mid = median(&mut v);
        v.iter_mut().for_each(|q| *q = (*q - mid).abs());
        let spread = 1.4826 * median(&mut v);
        if (z - mid).abs() > limit.max(5.0 * spread) {
            out.push((*index, z - mid));
        }
    }
    out
}
