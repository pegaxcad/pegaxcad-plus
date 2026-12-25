//! Kaydetme karşılaştırması: Rust'ın yazdığı DWG R2000, hakemin yazdığı `<ad>.r2000.dwg` ile bayt bayt aynı olmalı.
//! Her çalıştırmada değişen zaman ve kimlikler hakemin dosyasından okunup Rust yazıcısına verilir; maskeleme yoktur.

use pegax_dwg::write::{write, Stamp, Summary};
use pegax_dxf::{extra, Builder, Sink};
use pegax_model::Document;
use std::path::Path;

/// `source`: hakemin kaydettiği çizim. Dönüş: özet, dosya boyu.
pub fn compare(source: &Path, reference: &Path) -> Result<(Summary, usize), String> {
    let mut doc = read(source)?;
    doc.reduce();
    // hakem katman kilidini kaydetmez, Rust kaydeder; korunduğu `pegax-project/tests/katman.rs`'te sınanır
    doc.layers.iter_mut().for_each(|l| l.locked = false);
    let r = std::fs::read(reference).map_err(|e| e.to_string())?;
    let stamp = read_stamp(&r).ok_or("hakem dosyasının zaman ve kimlikleri okunamadı")?;
    let mut out = Vec::with_capacity(r.len());
    let s = write(&doc, &stamp, &mut out).map_err(|e| e.to_string())?;
    if out == r {
        return Ok((s, out.len()));
    }
    // incelemek için hakemin dosyasının yanında kalır
    let kept = reference.with_extension("rust.dwg");
    let note = if std::fs::write(&kept, &out).is_ok() { format!("\n    Rust çıktısı: {}", kept.display()) } else { String::new() };
    Err(describe(&out, &r) + &note)
}

/// Hakemin gördüğü belge: DWG okuyucusu düzlemsel nesnelerin kotunu atar, Rust korur ([`extra::ELEVATION`]). Kotun
/// korunduğu `pegax-dwg/tests/kayit.rs`'te sınanır; burada süzülür ki kalan her şey bayt bayt karşılaştırılabilsin. Eğrinin
/// düğümleri ve kotları, köşe köşe genişlik ve yardımcı çizgi de öyledir (`full`).
pub fn read(source: &Path) -> Result<Document, String> {
    let mut b = Known(Builder::default());
    let unread = pegax_io::with_bytes(source, |x| {
        let binary = pegax_dwg::is_dwg(x) || pegax_ncz::is_ncz(x);
        binary.then(|| crate::records::write_dxf(x, &mut b)).transpose()
    });
    let Some(unread) = unread.map_err(|e| e.to_string())?? else {
        return pegax_io::read_file(source).map_err(|e| e.to_string());
    };
    let mut doc = b.0.finish();
    doc.unread = unread;
    Ok(doc)
}

struct Known(Builder);
impl Sink for Known {
    fn g(&mut self, code: i32, v: &str) {
        self.0.g(code, v);
    }
    fn gd(&mut self, code: i32, v: f64) {
        self.0.gd(code, v);
    }
    fn extra(&mut self, code: i32, v: &str) {
        if matches!(code, extra::LAYER_LINEWEIGHT | extra::TAG | extra::STYLE | extra::DERIVED) {
            self.0.extra(code, v);
        }
    }
}

/// Kaydedilen dosya aynı sayıda nesneyle geri okunuyor mu?
pub fn writes(source: &Path) -> Result<(), String> {
    let doc = pegax_io::read_file(source).map_err(|e| e.to_string())?;
    let mut out = vec![];
    let s = write(&doc, &Stamp::now(), &mut out).map_err(|e| e.to_string())?;
    let back = pegax_dwg::read(&out).map_err(|e| e.to_string())?;
    let n = back.entities.len() + back.block_entities.len();
    // öznitelikler yerleşimlerinin içindedir: geri okunan sayı fazla olabilir
    if n < s.written {
        return Err(format!("{} nesne yazıldı, {n} nesne okundu", s.written));
    }
    Ok(())
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Dosya başlığındaki bölüm kaydı: (konum, boy).
fn section(b: &[u8], k: usize) -> Option<(usize, usize)> {
    let at = 25 + 9 * k + 1;
    Some((u32_at(b, at)?, u32_at(b, at + 4)?))
}

fn read_stamp(b: &[u8]) -> Option<Stamp> {
    let time = |at: usize| Some([u32_at(b, at)? as i32, u32_at(b, at + 4)? as i32]);
    let (head, len) = section(b, 0)?;
    let h = b.get(head..head + len)?;
    let bits = |at: usize, n: usize| (at..at + n).try_fold(0u64, |v, k| Some(v << 1 | (*h.get(k / 8)? >> (7 - k % 8) & 1) as u64));
    let find = |from: usize, pat: &[u8]| {
        // kısa metin: "01", 8 bit uzunluk, baytlar
        (from..len * 8).find(|&p| bits(p, 2) == Some(1) && pat.iter().enumerate().all(|(k, c)| bits(p + 2 + 8 * k, 8) == Some(*c as u64)))
    };
    let menu = find(0, b"\x04acad")? + 2 + 40;
    let long = |at: usize| Some((bits(at, 2)? == 0).then_some(bits(at + 2, 32)?)? as u32);
    let guid = |at: usize| (0..38).map(|k| Some(bits(at + 10 + 8 * k, 8)? as u8 as char)).collect::<Option<String>>();
    let g = find(menu, b"\x26{")?;
    Some(Stamp {
        times: [
            [long(menu)?.swap_bytes() as i32, long(menu + 34)?.swap_bytes() as i32],
            time(section(b, 5)?.0 + 63)?,
            time(section(b, 3)?.0 + 8)?,
        ],
        guids: [guid(g)?, guid(g + 10 + 38 * 8)?],
    })
}

/// İlk fark: bölüm ya da nesne ve bit konumu.
fn describe(a: &[u8], r: &[u8]) -> String {
    let at = a.iter().zip(r).position(|(x, y)| x != y).unwrap_or(a.len().min(r.len()));
    let mut s = format!("{} bayt, hakemde {}; ilk fark {at:#x}", a.len(), r.len());
    let objects = |b: &[u8]| -> Option<Vec<(usize, Vec<u8>)>> {
        let (map, _) = section(b, 2)?;
        let (c, n) = section(b, 1)?;
        let (mut p, mut v) = (c + n, vec![]);
        while p < map {
            let mut size = u16::from_le_bytes([b[p], b[p + 1]]) as usize;
            let mut data = p + 2;
            if size & 0x8000 != 0 {
                size = size & 0x7FFF | (u16::from_le_bytes([b[p + 2], b[p + 3]]) as usize) << 15;
                data += 2;
            }
            v.push((p, b[data..data + size].to_vec()));
            p = data + size + 2;
        }
        Some(v)
    };
    if let (Some(x), Some(y)) = (objects(a), objects(r)) {
        let differing: Vec<_> = x.iter().zip(&y).filter(|(p, q)| p.1 != q.1).collect();
        s += &format!("; nesne {} / {}, farklı {}", x.len(), y.len(), differing.len());
        for (p, q) in differing.iter().take(3) {
            let hex = |b: &[u8]| b.iter().take(48).map(|b| format!("{b:02x}")).collect::<String>();
            s += &format!("\n    Rust  {:#x}: {}\n    hakem {:#x}: {}", p.0, hex(&p.1), q.0, hex(&q.1));
        }
    }
    s
}
