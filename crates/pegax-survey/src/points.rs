//! Nokta listesi: ayraçlı metin (TXT, CSV) okuma ve yazma. Sütunların sırası serbesttir; verilmezse dosyadan tahmin edilir.

use crate::{distance, number, Encoding, P2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::Range;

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
    /// açıklama
    Note,
    /// ölçüm kaynağı
    Source,
}
/// Ondalık işareti. İki işaret birden geçen sayıda öteki binlik ayracıdır.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decimal {
    #[default]
    Point,
    Comma,
}
impl Decimal {
    pub fn number(self, s: &str) -> Option<f64> {
        let (own, other) = match self {
            Decimal::Point => ('.', ','),
            Decimal::Comma => (',', '.'),
        };
        // tek işaretli sayıda işaretin ne olduğu bellidir, karışık yazılmış dosya da okunur
        if s.contains(other) && (s.contains(own) || s.matches(other).count() > 1) {
            return number(&s.replace(other, ""));
        }
        number(s)
    }
    fn write(self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}");
        match self {
            Decimal::Point => s,
            Decimal::Comma => s.replace('.', ","),
        }
    }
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
    pub decimal: Decimal,
    /// okurken; seçilmezse dosyadan tahmin edilir
    pub encoding: Option<Encoding>,
}
impl Default for Format {
    fn default() -> Self {
        Format {
            separator: Separator::Space,
            columns: vec![Column::Name, Column::East, Column::North, Column::Z, Column::Code],
            skip: 0,
            decimals: 3,
            decimal: Decimal::Point,
            encoding: None,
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
    pub note: String,
    pub source: String,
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
    /// onların nedeni: boş ya da sayı olmayan hücre; en çok [`FAULTS`]
    pub faults: Vec<Fault>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fault {
    pub line: usize,
    pub column: Column,
    /// hücrede yazan; boşsa hücre boştur ya da yoktur
    pub text: String,
}
pub const FAULTS: usize = 200;

/// `0..n` aralığını çekirdeklere böler; sonuçlar sırasıyla döner. Az işte iş parçacığı açılmaz.
pub fn parallel<T: Send>(n: usize, f: impl Fn(Range<usize>) -> T + Sync) -> Vec<T> {
    const LEAST: usize = 20_000;
    let parts = std::thread::available_parallelism().map_or(1, |c| c.get()).min(n / LEAST);
    if parts < 2 {
        return vec![f(0..n)];
    }
    std::thread::scope(|s| {
        let run: Vec<_> = (0..parts).map(|k| n * k / parts..n * (k + 1) / parts).map(|r| s.spawn(|| f(r))).collect();
        run.into_iter().map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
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

/// Büyük dosyada satırlar çekirdeklere bölünür; sonuç tek parça okumanınkidir.
pub fn read(text: &str, f: &Format) -> List {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = List::default();
    for mut part in parallel(lines.len(), |r| read_lines(&lines, r, f)) {
        out.points.append(&mut part.points);
        out.bad.append(&mut part.bad);
        out.faults.append(&mut part.faults);
    }
    out.faults.truncate(FAULTS);
    out
}

fn read_lines(lines: &[&str], range: Range<usize>, f: &Format) -> List {
    let mut out = List::default();
    let at = |c: Column| f.columns.iter().position(|x| *x == c);
    let [name, east, north, z, code, lat, lon, height] =
        [Column::Name, Column::East, Column::North, Column::Z, Column::Code, Column::Lat, Column::Lon, Column::Height].map(at);
    let [note, source] = [Column::Note, Column::Source].map(at);
    let number = |s: &str| f.decimal.number(s);
    let geographic = lat.is_some() && lon.is_some();
    let last = f.columns.iter().rposition(|c| *c != Column::Skip).unwrap_or(0);
    for (k, line) in range.map(|k| (k, lines[k])).filter(|(k, l)| *k >= f.skip && !comment(l)) {
        let mut v = split(line, f.separator);
        // boşluklu dosyada son sütun kod ise satırın kalanıdır
        if f.separator == Separator::Space && last > 0 && (code == Some(last) || note == Some(last)) && v.len() > last + 1 {
            let rest = v.split_off(last).join(" ");
            v.push(rest);
        }
        let get = |i: Option<usize>| i.and_then(|i| v.get(i)).map(String::as_str).filter(|s| !s.is_empty());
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
                note: get(note).unwrap_or("").to_owned(),
                source: get(source).unwrap_or("").to_owned(),
                geographic,
                ellipsoidal: height.is_some(),
            }),
            _ => {
                out.bad.push(k + 1);
                if out.faults.len() < FAULTS {
                    let (i, j) = if geographic { (lat, lon) } else { (east, north) };
                    let in_range = |v: Option<f64>, most: f64| v.is_some_and(|v| !geographic || v.abs() <= most);
                    let wrong = if !in_range(a, 90.0) {
                        i
                    } else if !in_range(b, 360.0) {
                        j
                    } else {
                        height.or(z)
                    };
                    let column = wrong.and_then(|i| f.columns.get(i)).copied().unwrap_or(Column::Skip);
                    out.faults.push(Fault { line: k + 1, column, text: get(wrong).unwrap_or("").to_owned() });
                }
            }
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
    let decimal = decimal_of(rows[first.min(rows.len())..].iter().flat_map(|r| &r.1), by);
    if first > 0 {
        let mut names: Vec<Column> = rows[first - 1].1.iter().map(|s| title(s)).collect();
        // kod sütunu olmayan listede kod "açıklama" başlığının altındadır
        if !names.contains(&Column::Code) {
            names.iter_mut().filter(|c| **c == Column::Note).take(1).for_each(|c| *c = Column::Code);
        }
        let has = |a, b| names.contains(&a) && names.contains(&b);
        if has(Column::East, Column::North) || has(Column::Lat, Column::Lon) {
            return Format { separator: by, columns: names, skip, decimals, decimal, encoding: None };
        }
    }
    let body = &rows[first.min(rows.len())..];
    let width = body.iter().map(|r| r.1.len()).max().unwrap_or(0);
    let column = |i: usize| body.iter().filter_map(move |r| r.1.get(i)).filter(|s| !s.is_empty());
    // sütun sayıysa ortancası; onda birine kadar yanlış yazılmış hücre sütunun türünü değiştirmez
    let middle = |i: usize| {
        let mut v: Vec<f64> = column(i).filter_map(|s| number(s)).collect();
        if v.len() * 10 < column(i).count() * 9 {
            return None;
        }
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
            // koddan sonra açıklama gelir
            if rest + 1 < width && by != Separator::Space {
                columns[rest + 1] = Column::Note;
            }
            if by == Separator::Space {
                // kodun boşlukları sütun değildir
                columns.truncate(rest + 1);
            }
        }
    }
    Format { separator: by, columns, skip, decimals, decimal, encoding: None }
}
/// Ondalık işareti: iki işareti birden taşıyan sayıda sondaki, yoksa virgüllü sayı varsa virgül.
fn decimal_of<'a>(cells: impl Iterator<Item = &'a String>, by: Separator) -> Decimal {
    let mut comma = false;
    for s in cells.filter(|s| number(&s.replace(['.', ','], "")).is_some()) {
        match (s.rfind('.'), s.rfind(',')) {
            (Some(p), Some(c)) => return if c > p { Decimal::Comma } else { Decimal::Point },
            (None, Some(_)) if by != Separator::Comma => comma = true,
            _ => {}
        }
    }
    if comma {
        Decimal::Comma
    } else {
        Decimal::Point
    }
}

/// Sağa ve yukarı değer sütunları yer değiştirmiş görünüyor: 3° ve 6° dilimlerde sağa değer 1 000 000'dan küçük,
/// yukarı değer (ekvatora 1000 km'den uzakta) büyüktür. Enlem 90°'yi aşamaz.
pub fn swapped(points: &[Listed]) -> bool {
    let middle = |k: usize| {
        let mut v: Vec<f64> = points.iter().step_by(points.len().div_ceil(2000).max(1)).map(|p| p.at[k].abs()).collect();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    match points.first() {
        Some(p) if p.geographic => middle(0) > 90.0 && middle(1) <= 90.0,
        Some(_) => middle(0) > 1e6 && (1e5..1e6).contains(&middle(1)),
        None => false,
    }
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
        "kod" | "code" => Column::Code,
        "açıklama" | "description" | "desc" | "not" | "note" => Column::Note,
        "kaynak" | "source" | "ölçüm kaynağı" => Column::Source,
        "enlem" | "lat" | "latitude" => Column::Lat,
        "boylam" | "lon" | "long" | "longitude" => Column::Lon,
        "elipsoit yüksekliği" | "elipsoidal yükseklik" | "ellipsoidal height" | "ell. height" => Column::Height,
        _ => Column::Skip,
    }
}

/// Yazılacak hücre.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64, usize),
    Empty,
}
/// Noktanın sütunları. `earth`: [enlem, boylam] ve elipsoit yüksekliği.
pub fn cells(p: &Listed, f: &Format, earth: &impl Fn(&Listed) -> (P2, Option<f64>)) -> Vec<Cell> {
    let text = |s: &str| if s.is_empty() { Cell::Empty } else { Cell::Text(s.to_owned()) };
    let value = |v: Option<f64>, d| v.filter(|v| v.is_finite()).map_or(Cell::Empty, |v| Cell::Number(v, d));
    let one = |c: &Column| match c {
        Column::Skip => Cell::Empty,
        Column::Name => text(&p.name),
        Column::Code => text(&p.code),
        Column::Note => text(&p.note),
        Column::Source => text(&p.source),
        Column::East => value(Some(p.at[0]), f.decimals),
        Column::North => value(Some(p.at[1]), f.decimals),
        // 1e-8° yaklaşık 1 mm
        Column::Lat => value(Some(earth(p).0[0]), f.decimals + 6),
        Column::Lon => value(Some(earth(p).0[1]), f.decimals + 6),
        Column::Z => value(p.z, f.decimals),
        Column::Height => value(earth(p).1, f.decimals),
    };
    f.columns.iter().map(one).collect()
}

/// Eksiğin yerine boş alan yazılır; boşluklu dosyada `-`.
pub fn write(points: &[Listed], f: &Format, earth: impl Fn(&Listed) -> (P2, Option<f64>)) -> String {
    let (by, blank) = match f.separator {
        Separator::Tab => ("\t", ""),
        Separator::Semicolon => (";", ""),
        Separator::Comma => (",", ""),
        Separator::Space => (" ", "-"),
    };
    // virgülle ayrılan dosyada ondalık virgül olamaz
    let decimal = if f.separator == Separator::Comma { Decimal::Point } else { f.decimal };
    let mut out = String::new();
    for p in points {
        for (i, c) in cells(p, f, &earth).iter().enumerate() {
            if i > 0 {
                out.push_str(by);
            }
            let cell = match c {
                Cell::Empty => blank.to_owned(),
                Cell::Number(v, d) => decimal.write(*v, *d),
                Cell::Text(s) => match f.separator {
                    Separator::Space => s.split_whitespace().collect::<Vec<_>>().join("_"),
                    _ if s.contains(by) || s.contains('"') => format!("\"{}\"", s.replace('"', "'")),
                    _ => s.replace(['\r', '\n'], " "),
                },
            };
            out.push_str(&cell);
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
    let look = |range: Range<usize>| {
        let mut out = vec![];
        let mut near: Vec<(f64, f64)> = vec![];
        for k in range {
            let (index, at, z) = &list[k];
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
    };
    parallel(list.len(), look).concat()
}
