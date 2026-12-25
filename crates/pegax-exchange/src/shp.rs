//! ESRI Shapefile (1998 teknik tanımı): `.shp` geometri, `.shx` dizin, `.dbf` öznitelik, `.prj` sistem, `.cpg` kodlama.
//! Kot, Z'li türlerde (11, 13, 15) okunur ve yazılır; ölçü değeri (M) okunmaz. Bir dosyada tek geometri türü olur.

use crate::{open_ring, ring_area, zip, Collection, Error, Feature, Geometry, P3};

/// `.shp`'nin yanındaki dosyalar.
#[derive(Clone, Debug, Default)]
pub struct Parts {
    pub dbf: Option<Vec<u8>>,
    pub prj: Option<String>,
    pub cpg: Option<String>,
    /// katman adı: dosyanın adı
    pub name: String,
}

pub fn is_shp(b: &[u8]) -> bool {
    b.len() >= 100 && b[..4] == [0, 0, 0x27, 0x0A] && b[28..32] == [0xE8, 3, 0, 0]
}

pub fn read_zip(b: &[u8]) -> Result<Collection, Error> {
    let names = zip::names(b)?;
    let mut out = Collection::default();
    for n in names.iter().filter(|n| n.to_lowercase().ends_with(".shp")) {
        let stem = &n[..n.len() - 4];
        let side = |ext: &str| {
            let n = names.iter().find(|x| x.len() == n.len() && x.starts_with(stem) && x.to_lowercase().ends_with(ext))?;
            zip::read(b, n).ok()
        };
        let text = |ext: &str| side(ext).map(|b| String::from_utf8_lossy(&b).into_owned());
        let name = stem.rsplit('/').next().unwrap_or("").to_owned();
        match read(&zip::read(b, n)?, &Parts { dbf: side(".dbf"), prj: text(".prj"), cpg: text(".cpg"), name }) {
            Ok(c) => {
                // farklı sistemli iki katman aynı çizime birlikte girmez: ilkininki geçerli, ötekiler atlanır
                if !out.features.is_empty() && out.epsg != c.epsg {
                    out.skipped += c.features.len();
                    continue;
                }
                out.epsg = c.epsg;
                out.skipped += c.skipped;
                out.features.extend(c.features);
            }
            Err(Error::Empty) => {}
            Err(e) => return Err(e),
        }
    }
    if out.features.is_empty() {
        return Err(Error::Empty);
    }
    Ok(out)
}

pub fn read(b: &[u8], parts: &Parts) -> Result<Collection, Error> {
    if !is_shp(b) {
        return Err(Error::Broken);
    }
    let int = |at: usize| b.get(at..at + 4).map(|v| i32::from_le_bytes([v[0], v[1], v[2], v[3]]));
    let big = |at: usize| b.get(at..at + 4).map(|v| i32::from_be_bytes([v[0], v[1], v[2], v[3]]));
    let real = |at: usize| b.get(at..at + 8).map(|v| f64::from_le_bytes([v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]]));
    let table = parts.dbf.as_deref().and_then(|d| dbf(d, parts.cpg.as_deref()));
    let mut out = Collection { epsg: parts.prj.as_deref().and_then(epsg), ..Default::default() };
    let layer = if parts.name.is_empty() { "SHP" } else { &parts.name };
    let mut at = 100;
    let mut row = 0;
    while at + 12 <= b.len() {
        let len = big(at + 4).filter(|n| *n >= 2).ok_or(Error::Broken)? as usize * 2;
        let (from, end) = (at + 8, at + 8 + len);
        if end > b.len() {
            return Err(Error::Broken);
        }
        let kind = int(from).ok_or(Error::Broken)?;
        // 1, 3, 5, 8: düz; +10: kotlu; +20: ölçülü
        let (base, z) = (kind % 10, kind / 10 == 1);
        let level = |at: usize| if z { real(at).filter(|z| *z > -1e38).unwrap_or(f64::NAN) } else { f64::NAN };
        let mut shapes = vec![];
        match base {
            1 => {
                if let (Some(x), Some(y)) = (real(from + 4), real(from + 12)) {
                    shapes.push(Geometry::Point([x, y, level(from + 20)]));
                }
            }
            8 | 3 | 5 => {
                let many = base == 8;
                let count = |at: usize| int(at).filter(|n| *n >= 0 && (*n as usize) <= len).map(|n| n as usize).ok_or(Error::Broken);
                let (np, n) = if many { (0, count(from + 36)?) } else { (count(from + 36)?, count(from + 40)?) };
                let first = if many { from + 40 } else { from + 44 + 4 * np };
                if first + 16 * n > end {
                    return Err(Error::Broken);
                }
                let zs = first + 16 * n + 16;
                let point = |k: usize| {
                    let q = first + 16 * k;
                    Some([real(q)?, real(q + 8)?, if zs + 8 * k + 8 <= end { level(zs + 8 * k) } else { f64::NAN }])
                };
                if many {
                    shapes.extend((0..n).filter_map(point).map(Geometry::Point));
                } else {
                    let mut starts: Vec<usize> =
                        (0..np).filter_map(|k| int(from + 44 + 4 * k)).map(|v| (v.max(0) as usize).min(n)).collect();
                    starts.push(n);
                    let runs = starts.windows(2).map(|w| (w[0]..w[1].max(w[0])).filter_map(point).collect::<Vec<P3>>());
                    if base == 3 {
                        shapes.extend(runs.filter(|r| r.len() >= 2).map(Geometry::Line));
                    } else {
                        shapes = areas(runs.map(open_ring).filter(|r| r.len() >= 3).collect());
                    }
                }
            }
            _ => {}
        }
        let data = table.as_ref().map_or(vec![], |t| t.row(row));
        if shapes.is_empty() {
            out.skipped += 1;
        }
        let find = |keys: &[&str]| data.iter().position(|(k, v)| !v.is_empty() && keys.contains(&&k.to_uppercase()[..]));
        let (name, own) = (find(&["NAME", "AD", "ADI", "NO"]), find(&["LAYER", "KATMAN"]));
        for geometry in shapes {
            let text = |k: Option<usize>| k.map(|k| data[k].1.clone());
            let mut f = Feature::new(text(own).unwrap_or(layer.to_owned()), text(name).unwrap_or_default(), geometry);
            f.data = data
                .iter()
                .enumerate()
                .filter(|(k, d)| Some(*k) != name && Some(*k) != own && !d.1.is_empty())
                .map(|d| d.1.clone())
                .collect();
            out.features.push(f);
        }
        row += 1;
        at = end;
    }
    if out.features.is_empty() {
        return Err(Error::Empty);
    }
    Ok(out)
}

/// Saat yönündeki halkalar dış, tersine dönenler onu içeren dışın deliğidir.
fn areas(rings: Vec<Vec<P3>>) -> Vec<Geometry> {
    let (outer, holes): (Vec<_>, Vec<_>) = rings.into_iter().partition(|r| ring_area(r) < 0.0);
    if outer.is_empty() {
        // yönü ters yazılmış dosya: her halka kendi başına alan
        return holes.into_iter().map(|r| Geometry::Area(vec![r])).collect();
    }
    let mut out: Vec<Vec<Vec<P3>>> = outer.into_iter().map(|r| vec![r]).collect();
    for h in holes {
        let size = |r: &[P3]| ring_area(r).abs();
        let home = (0..out.len()).filter(|k| within(h[0], &out[*k][0])).min_by(|a, b| size(&out[*a][0]).total_cmp(&size(&out[*b][0])));
        match home {
            Some(k) => out[k].push(h),
            None => out.push(vec![h]),
        }
    }
    out.into_iter().map(Geometry::Area).collect()
}
fn within(p: P3, r: &[P3]) -> bool {
    let mut inside = false;
    for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

/// `.prj` metnindeki en dıştaki EPSG kodu ya da ESRI'nin yazdığı bilinen TUREF ve WGS84 adları.
fn epsg(wkt: &str) -> Option<i32> {
    if let Some(k) = wkt.rfind("AUTHORITY[\"EPSG\"") {
        let code: String = wkt[k + 16..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        if wkt[k..].matches(']').count() <= 2 {
            return code.parse().ok();
        }
    }
    let name = wkt.split('"').nth(1)?.to_lowercase().replace(['_', ' ', '/'], "");
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<i32>().ok();
    if let Some(k) = name.find("wgs1984utmzone").map(|k| k + 14).or(name.find("wgs84utmzone").map(|k| k + 12)) {
        let zone = digits(&name[k..])?;
        return (1..=60).contains(&zone).then_some(zone + if name.ends_with('s') { 32700 } else { 32600 });
    }
    if name.contains("turef") || name.contains("itrf96") {
        let cm = digits(&name[name.rfind("tm")? + 2..])?;
        return ((27..=45).contains(&cm) && cm % 3 == 0).then_some(5253 + (cm - 27) / 3);
    }
    (wkt.trim_start().starts_with("GEOGCS") && (name.contains("wgs1984") || name.contains("wgs84"))).then_some(crate::GEOGRAPHIC)
}

struct Table<'a> {
    b: &'a [u8],
    fields: Vec<(String, usize, usize)>,
    head: usize,
    size: usize,
    encoding: &'static encoding_rs::Encoding,
}
fn dbf<'a>(b: &'a [u8], cpg: Option<&str>) -> Option<Table<'a>> {
    let short = |at: usize| b.get(at..at + 2).map(|v| u16::from_le_bytes([v[0], v[1]]) as usize);
    let (head, size) = (short(8)?, short(10)?);
    // .cpg yoksa başlıktaki dil sürücüsü; 0xC9 → 1251…, bilinmiyorsa UTF-8 denenir, olmazsa Türkçe Windows
    let label =
        cpg.map(|c| c.trim().to_lowercase()).map(|c| if c.bytes().all(|b| b.is_ascii_digit()) { format!("windows-{c}") } else { c });
    let encoding = label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())).unwrap_or(match b.get(29)? {
        0x03 | 0x57 => encoding_rs::WINDOWS_1252,
        0xC8 => encoding_rs::WINDOWS_1250,
        0xC9 => encoding_rs::WINDOWS_1251,
        0xCA => encoding_rs::WINDOWS_1254,
        _ if std::str::from_utf8(b.get(head..)?).is_ok() => encoding_rs::UTF_8,
        _ => encoding_rs::WINDOWS_1254,
    });
    let (mut fields, mut at, mut offset) = (vec![], 32, 1);
    while at + 32 <= head && *b.get(at)? != 0x0D {
        let d = b.get(at..at + 32)?;
        let name = d[..11].split(|c| *c == 0).next().unwrap_or(&[]);
        fields.push((encoding.decode(name).0.trim().to_owned(), offset, d[16] as usize));
        offset += d[16] as usize;
        at += 32;
    }
    Some(Table { b, fields, head, size, encoding })
}
impl Table<'_> {
    fn row(&self, k: usize) -> Vec<(String, String)> {
        let Some(r) = self.b.get(self.head + k * self.size..self.head + (k + 1) * self.size) else { return vec![] };
        let cell = |(name, at, n): &(String, usize, usize)| {
            let v = r.get(*at..at + n)?;
            let v: Vec<u8> = v.iter().copied().filter(|c| *c != 0).collect();
            Some((name.clone(), self.encoding.decode_without_bom_handling(&v).0.trim().to_owned()))
        };
        self.fields.iter().filter_map(cell).collect()
    }
}

/// Yazılan Shapefile'ın bir geometri türü: dosya adının sonuna eklenen ek ve dosyalar (uzantı, içerik).
pub struct Written {
    pub suffix: &'static str,
    pub files: Vec<(&'static str, Vec<u8>)>,
}

/// Nokta, çizgi ve alan ayrı dosyalara gider. `prj`: sistemin WKT'si.
pub fn write(features: &[Feature], prj: &str) -> Vec<Written> {
    let kind = |f: &Feature| match f.geometry {
        Geometry::Point(_) => 0,
        Geometry::Line(_) => 1,
        Geometry::Area(_) => 2,
    };
    let mut out = vec![];
    for (k, suffix) in ["_nokta", "_cizgi", "_alan"].into_iter().enumerate() {
        let list: Vec<&Feature> = features.iter().filter(|f| kind(f) == k).collect();
        if list.is_empty() {
            continue;
        }
        let (shp, shx) = geometry(&list, k);
        let files =
            vec![("shp", shp), ("shx", shx), ("dbf", attributes(&list)), ("prj", prj.as_bytes().to_vec()), ("cpg", b"UTF-8".to_vec())];
        out.push(Written { suffix, files });
    }
    if let [one] = &mut out[..] {
        one.suffix = "";
    }
    out
}

fn geometry(list: &[&Feature], kind: usize) -> (Vec<u8>, Vec<u8>) {
    let points = || list.iter().flat_map(|f| f.geometry.points());
    let z = points().any(|p| p[2].is_finite());
    let code = [1, 3, 5][kind] + if z { 10 } else { 0 };
    // kotu olmayan köşe -1e38'in altıyla değil 0 ile yazılamaz (veri uydurulur): biçimin "veri yok" değeri
    let level = |p: &P3| if p[2].is_finite() { p[2] } else { -1e39 };
    let range = |v: &mut dyn Iterator<Item = f64>| v.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], x| [a.min(x), b.max(x)]);
    let finite = |r: [f64; 2]| if r[0] <= r[1] { r } else { [0.0; 2] };
    let bounds = |p: &[&P3]| [range(&mut p.iter().map(|p| p[0])), range(&mut p.iter().map(|p| p[1]))];
    let mut records: Vec<Vec<u8>> = vec![];
    for f in list {
        let mut r: Vec<u8> = i32::to_le_bytes(code).to_vec();
        let mut put = |v: f64| r.extend(v.to_le_bytes());
        let runs: Vec<Vec<P3>> = match &f.geometry {
            Geometry::Point(p) => {
                put(p[0]);
                put(p[1]);
                if z {
                    put(level(p));
                    put(-1e39);
                }
                records.push(r);
                continue;
            }
            Geometry::Line(l) => vec![l.clone()],
            Geometry::Area(rings) => rings
                .iter()
                .enumerate()
                .filter(|r| !r.1.is_empty())
                .map(|(k, r)| {
                    let mut r = r.clone();
                    // dış halka saat yönünde
                    if (ring_area(&r) < 0.0) != (k == 0) {
                        r.reverse();
                    }
                    r.push(r[0]);
                    r
                })
                .collect(),
        };
        let all: Vec<&P3> = runs.iter().flatten().collect();
        let [x, y] = bounds(&all);
        [x[0], y[0], x[1], y[1]].into_iter().for_each(&mut put);
        r.extend((runs.len() as i32).to_le_bytes());
        r.extend((all.len() as i32).to_le_bytes());
        let mut n = 0i32;
        for l in &runs {
            r.extend(n.to_le_bytes());
            n += l.len() as i32;
        }
        all.iter().for_each(|p| r.extend(p[..2].iter().flat_map(|v| v.to_le_bytes())));
        if z {
            let zs = finite(range(&mut all.iter().map(|p| p[2]).filter(|z| z.is_finite())));
            r.extend(zs.iter().flat_map(|v| v.to_le_bytes()));
            all.iter().for_each(|p| r.extend(level(p).to_le_bytes()));
        }
        records.push(r);
    }
    let all: Vec<&P3> = points().collect();
    let [x, y] = bounds(&all);
    let zs = finite(range(&mut all.iter().map(|p| p[2]).filter(|z| z.is_finite())));
    let head = |bytes: usize| {
        let mut h = vec![0, 0, 0x27, 0x0A];
        h.resize(24, 0);
        h.extend(((bytes / 2) as i32).to_be_bytes());
        h.extend(1000i32.to_le_bytes());
        h.extend(code.to_le_bytes());
        h.extend([x[0], y[0], x[1], y[1], zs[0], zs[1], 0.0, 0.0].iter().flat_map(|v| v.to_le_bytes()));
        h
    };
    let total = 100 + records.iter().map(|r| 8 + r.len()).sum::<usize>();
    let (mut shp, mut shx) = (head(total), head(100 + 8 * records.len()));
    for (k, r) in records.iter().enumerate() {
        let words = ((r.len() / 2) as i32).to_be_bytes();
        shx.extend(((shp.len() / 2) as i32).to_be_bytes());
        shx.extend(words);
        shp.extend((k as i32 + 1).to_be_bytes());
        shp.extend(words);
        shp.extend(r);
    }
    (shp, shx)
}

/// dBASE III tablosu: LAYER, NAME ve kullanıcı alanları. Alan adı en çok 10, değer 254 bayttır (UTF-8).
fn attributes(list: &[&Feature]) -> Vec<u8> {
    let cut = |s: &str, n: usize| {
        let mut n = n.min(s.len());
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s[..n].to_owned()
    };
    let mut fields: Vec<(String, String)> = vec![("LAYER".into(), String::new()), ("NAME".into(), String::new())];
    for (k, _) in list.iter().flat_map(|f| &f.data) {
        if fields.len() >= 250 || fields[2..].iter().any(|f| f.1 == *k) {
            continue;
        }
        let mut short = cut(k, 10);
        let mut n = 1;
        while short.is_empty() || fields.iter().any(|f| f.0.eq_ignore_ascii_case(&short)) {
            let tail = format!("_{n}");
            short = cut(k, 10 - tail.len()) + &tail;
            n += 1;
        }
        fields.push((short, k.clone()));
    }
    let value = |f: &Feature, k: usize| match k {
        0 => cut(&f.layer, 254),
        1 => cut(&f.name, 254),
        _ => f.data.iter().find(|d| d.0 == fields[k].1).map_or(String::new(), |d| cut(&d.1, 254)),
    };
    let width: Vec<usize> = (0..fields.len()).map(|k| list.iter().map(|f| value(f, k).len()).max().unwrap_or(0).max(1)).collect();
    let size = 1 + width.iter().sum::<usize>();
    let mut b = vec![3, 80, 1, 1];
    b.extend((list.len() as u32).to_le_bytes());
    b.extend(((33 + 32 * fields.len()) as u16).to_le_bytes());
    b.extend((size as u16).to_le_bytes());
    b.resize(32, 0);
    for ((name, _), w) in fields.iter().zip(&width) {
        let at = b.len();
        b.extend(name.bytes());
        b.resize(at + 11, 0);
        b.push(b'C');
        b.resize(at + 16, 0);
        b.push(*w as u8);
        b.resize(at + 32, 0);
    }
    b.push(0x0D);
    for f in list {
        b.push(b' ');
        for (k, w) in width.iter().enumerate() {
            let (v, at) = (value(f, k), b.len());
            b.extend(v.bytes());
            b.resize(at + w, b' ');
        }
    }
    b.push(0x1A);
    b
}
