//! ZIP: KMZ, XLSX ve sıkıştırılmış Shapefile için gereken kadarı (düz ve deflate girdiler; ZIP64 yok).

use crate::Error;

/// Açılmış girdinin sınırı: küçük bir dosyanın belleği doldurması önlenir.
const LIMIT: usize = 1 << 30;

pub fn is_zip(b: &[u8]) -> bool {
    b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06")
}

struct Entry {
    name: String,
    method: u16,
    packed: usize,
    size: usize,
    at: usize,
}

fn u16_at(b: &[u8], at: usize) -> Result<usize, Error> {
    b.get(at..at + 2).map(|v| u16::from_le_bytes([v[0], v[1]]) as usize).ok_or(Error::Archive)
}
fn u32_at(b: &[u8], at: usize) -> Result<usize, Error> {
    b.get(at..at + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize).ok_or(Error::Archive)
}

fn entries(b: &[u8]) -> Result<Vec<Entry>, Error> {
    // dizin sondadır; açıklama en çok 64 KB
    let from = b.len().saturating_sub(65_557);
    let end = (from..b.len().saturating_sub(21)).rev().find(|k| b[*k..].starts_with(b"PK\x05\x06")).ok_or(Error::Archive)?;
    let (n, mut at) = (u16_at(b, end + 10)?, u32_at(b, end + 16)?);
    let mut out = vec![];
    for _ in 0..n {
        if !b.get(at..).is_some_and(|x| x.starts_with(b"PK\x01\x02")) {
            return Err(Error::Archive);
        }
        let [name, extra, comment] = [28, 30, 32].map(|k| u16_at(b, at + k));
        let (name, skip) = (name?, extra? + comment?);
        let raw = b.get(at + 46..at + 46 + name).ok_or(Error::Archive)?;
        out.push(Entry {
            name: String::from_utf8_lossy(raw).into_owned(),
            method: u16_at(b, at + 10)? as u16,
            packed: u32_at(b, at + 20)?,
            size: u32_at(b, at + 24)?,
            at: u32_at(b, at + 42)?,
        });
        at += 46 + name + skip;
    }
    Ok(out)
}

pub fn names(b: &[u8]) -> Result<Vec<String>, Error> {
    Ok(entries(b)?.into_iter().map(|e| e.name).filter(|n| !n.ends_with('/')).collect())
}

/// Adı `name` olan girdi.
pub fn read(b: &[u8], name: &str) -> Result<Vec<u8>, Error> {
    let e = entries(b)?.into_iter().find(|e| e.name == name).ok_or(Error::Archive)?;
    if !b.get(e.at..).is_some_and(|x| x.starts_with(b"PK\x03\x04")) || e.size > LIMIT {
        return Err(Error::Archive);
    }
    let from = e.at + 30 + u16_at(b, e.at + 26)? + u16_at(b, e.at + 28)?;
    let raw = b.get(from..from + e.packed).ok_or(Error::Archive)?;
    match e.method {
        0 => Ok(raw.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, e.size).map_err(|_| Error::Archive),
        _ => Err(Error::Archive),
    }
}

/// Girdileri sıkıştırıp yazar; zaman damgası 1.1.1980'dir (aynı içerik aynı dosyayı versin).
pub fn write(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut dir) = (vec![], vec![]);
    for (name, data) in files {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 6);
        let at = out.len() as u32;
        // sürüm 2.0, UTF-8 ad, deflate, saat 0, 1.1.1980
        let mut head = vec![20, 0, 0, 8, 8, 0, 0, 0, 0x21, 0];
        head.extend(crc32(data).to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.bytes());
        out.extend(packed);
        dir.extend(b"PK\x01\x02\x14\0");
        dir.extend(&head);
        dir.extend([0; 10]);
        dir.extend(at.to_le_bytes());
        dir.extend(name.bytes());
    }
    let (at, n) = (out.len() as u32, files.len() as u16);
    out.extend(&dir);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend((dir.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

const TABLE: [u32; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let (mut c, mut k) = (i as u32, 0);
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};
fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(!0, |c, b| TABLE[((c ^ *b as u32) & 255) as usize] ^ (c >> 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let long = "ağaç ".repeat(10_000);
        let z = write(&[("doc.kml", b"<kml/>"), ("klasör/ş.txt", long.as_bytes())]);
        assert!(is_zip(&z));
        assert_eq!(names(&z).unwrap(), ["doc.kml", "klasör/ş.txt"]);
        assert_eq!(read(&z, "doc.kml").unwrap(), b"<kml/>");
        assert_eq!(read(&z, "klasör/ş.txt").unwrap(), long.as_bytes());
        assert_eq!(read(&z, "yok"), Err(Error::Archive));
        for n in 0..z.len() {
            let _ = names(&z[..n]).map(|v| v.iter().for_each(|n| drop(read(&z, n))));
        }
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
