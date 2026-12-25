//! Dosya düzeni: başlık değişkenleri, sınıflar, nesne haritası ve bölümlerin birleştirilmesi.

use super::bits::{crc, BitWriter};
use super::objects::{ids, Objects, CLASSES, CLASS_OBJECT};
use super::{Error, Stamp};
use std::io::Write;

const START_HEADER: u128 = 0xCF7B1F23FDDE38A95F7C68B84E6D335F;
const END_HEADER: u128 = 0x3084E0DC0221C756A0839747B192CCA0;
const START_CLASSES: u128 = 0x8DA1C4B8C4A9F8C5C0DCF45FE7CFB68A;
const END_CLASSES: u128 = 0x725E3B473B56073A3F230BA018304975;
const START_PREVIEW: u128 = 0x1F256D07D43628289D57CA3F9D44102B;
const END_PREVIEW: u128 = 0xE0DA92F82BC9D7D762A835C062BBEFD4;
const END_FILE_HEADER: u128 = 0x95A04E2899821AE55E41E05F9D3A4D00;

const FILE_HEADER_LEN: usize = 0x61;
/// Kod sayfası sırası: windows-1254.
const CODE_PAGE: u16 = 33;
/// Nesne haritası bölümünün en büyük boyu (boyut alanıyla).
const MAP_CHUNK: usize = 2032;

/// Boyut, DIM… değişkenleri: başlıkta ve Standard ölçü stilinde aynı değerler.
pub fn dimension_defaults(o: &mut BitWriter) {
    o.bds(&[1.0, 0.18, 0.0625, 0.38, 0.18, 0.0, 0.0, 0.0, 0.0]);
    [false, false, true, true, false, false].into_iter().for_each(|v| o.bit(v));
    [0; 3].into_iter().for_each(|v| o.bs(v));
    o.bds(&[0.18, 0.09, 0.0, 25.4, 1.0, 0.0, 1.0, 0.09, 0.0]);
    o.bit(false);
    o.bs(2);
    (0..4).for_each(|_| o.bit(false));
    [0, 0, 0, 0, 4, 4, 2, 2, 0, 0, 2, 46, 0, 0].into_iter().for_each(|v| o.bs(v));
    (0..2).for_each(|_| o.bit(false));
    [1, 0, 0, 0].into_iter().for_each(|v| o.bs(v));
    o.bit(false);
    o.bs(3);
}

fn header(ext: &[f64; 4], scale: f64, next: u64, stamp: &Stamp) -> BitWriter {
    let mut w = BitWriter::default();
    let o = &mut w;
    let bits = |o: &mut BitWriter, v: &str| v.bytes().for_each(|b| o.bit(b == b'1'));
    let shorts = |o: &mut BitWriter, v: &[i32]| v.iter().for_each(|v| o.bs(*v));
    let hard = |o: &mut BitWriter, v: &[u64]| v.iter().for_each(|v| o.h(5, *v));
    o.bds(&[412148564080.0, 1.0, 1.0, 1.0]);
    ["m", "", "", ""].iter().for_each(|s| o.tv(s));
    o.bl(24);
    o.bl(0);
    hard(o, &[0]);
    // DIMASO, DIMSHO | PLINEGEN … LIMCHECK | USRTIMER … SPLFRAME | MIRRTEXT, WORLDVIEW | TILEMODE, PLIMCHECK, VISRETAIN | DISPSILH, PELLIPSE
    bits(o, "11 0011010 1000 01 101 00".replace(' ', "").as_str());
    shorts(o, &[1, 3020]); // PROXYGRAPHICS, TREEDEPTH
    shorts(o, &[2, 3, 0, 0]); // LUNITS, LUPREC, AUNITS, AUPREC
    shorts(o, &[1, 0]); // ATTMODE, PDMODE
    shorts(o, &[0; 5]); // USERI1–5
    shorts(o, &[8, 6, 6, 6, 6, 6, 6, 3, 70, 0, 64, 4, 0, 50]);
    o.bds(&[scale, 2.5, 0.05, 0.1]); // LTSCALE, TEXTSIZE, TRACEWID, SKETCHINC
    o.bds(&[0.0; 14]);
    o.bds(&[0.5, 1.0, 1.0]);
    o.tv("acad");
    let [day, ms] = stamp.times[0];
    [day, ms, day, ms, 0, 0, 0, 0].into_iter().for_each(|v| o.bl(v)); // TDUCREATE, TDUUPDATE, TDINDWG, TDUSRTIMER
    o.bs(256); // CECOLOR
    o.h(0, next); // HANDSEED
    hard(o, &[ids::LAYER0, ids::STANDARD, ids::LT_BYLAYER, ids::DIM_STANDARD, ids::MLINE_STYLE]);
    o.bd(0.0); // PSVPSCALE
    for paper in [true, false] {
        // INSBASE, EXTMIN, EXTMAX, LIMMIN, LIMMAX, ELEVATION, UCS
        o.bds(&[0.0; 3]);
        if paper {
            o.bds(&[1e20, 1e20, 1e20, -1e20, -1e20, -1e20]);
            o.rds(&[0.0, 0.0, 420.0, 297.0]);
        } else {
            o.bds(&[ext[0], ext[1], 0.0, ext[2], ext[3], 0.0]);
            o.rds(ext);
        }
        o.bd(0.0);
        o.bds(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        hard(o, &[0, 0]);
        o.bs(0);
        hard(o, &[0]);
        o.bds(&[0.0; 18]);
    }
    o.tv(""); // DIMPOST
    o.tv(""); // DIMAPOST
    dimension_defaults(o);
    hard(o, &[ids::STANDARD, 0, 0, 0, 0]);
    shorts(o, &[-2, -2]);
    use ids::*;
    [BLOCK_CTL, LAYER_CTL, STYLE_CTL, LTYPE_CTL, VIEW_CTL, UCS_CTL, VPORT_CTL].iter().for_each(|h| o.h(3, *h));
    o.h(5, APPID_CTL);
    [DIMSTYLE_CTL, VX_CTL].iter().for_each(|h| o.h(3, *h));
    hard(o, &[GROUPS, MLINE_DICT, ROOT]);
    shorts(o, &[1, 70]);
    o.tv("");
    o.tv("");
    hard(o, &[LAYOUTS, PLOT_SETTINGS, PLOT_STYLES]);
    o.bl(10781); // FLAGS
    shorts(o, &[6, 0]); // INSUNITS (metre), CEPSNTYPE
    stamp.guids.iter().for_each(|g| o.tv(g));
    hard(o, &[PAPER, MODEL, LT_BYLAYER, LT_BYBLOCK, LT_CONTINUOUS]);
    shorts(o, &[-1; 4]);
    w
}

fn classes() -> BitWriter {
    let mut o = BitWriter::default();
    for (num, dxf, cpp) in CLASSES {
        o.bs(num);
        o.bs(0);
        ["ObjectDBX Classes", cpp, dxf].iter().for_each(|s| o.tv(s));
        o.bit(false);
        o.bs(CLASS_OBJECT);
    }
    o
}

/// Başlangıç işareti + boyut + veri + CRC + bitiş işareti.
fn section(start: u128, data: &BitWriter, end: u128) -> Vec<u8> {
    let d = data.bytes();
    let mut out = start.to_be_bytes().to_vec();
    out.extend((d.len() as u32).to_le_bytes());
    out.extend(d);
    let c = crc(&out[16..]);
    out.extend(c.to_le_bytes());
    out.extend(end.to_be_bytes());
    out
}

fn aux_header(next: u64, stamp: &Stamp) -> Vec<u8> {
    let mut o = vec![0xFF, 0x77, 0x01];
    let s = |o: &mut Vec<u8>, v: &[u16]| v.iter().for_each(|v| o.extend(v.to_le_bytes()));
    let l = |o: &mut Vec<u8>, v: &[i32]| v.iter().for_each(|v| o.extend(v.to_le_bytes()));
    s(&mut o, &[23, 0]);
    l(&mut o, &[1, -1]);
    s(&mut o, &[1, 0]);
    l(&mut o, &[0]);
    s(&mut o, &[23, 0, 23, 0, 5, 0x893, 5, 0x893, 0, 1]);
    l(&mut o, &[0; 5]);
    let [day, ms] = stamp.times[1];
    l(&mut o, &[day, ms, day, ms, i32::try_from(next).unwrap_or(-1), 0]);
    s(&mut o, &[0, 1]);
    l(&mut o, &[0, 0, 0, 1, 0, 0, 0, 0]);
    o
}

/// Nesne haritası: tanıtıcı sırasıyla (tanıtıcı farkı, konum farkı) çiftleri; her bölümde farklar baştan başlar.
struct HandleMap {
    out: Vec<u8>,
    chunk: Vec<u8>,
    last: (u64, i64),
}

impl HandleMap {
    fn add(&mut self, h: u64, at: i64) {
        let mut pair = modular(h - self.last.0, at - self.last.1);
        if self.chunk.len() + 2 + pair.len() > MAP_CHUNK {
            self.flush();
            pair = modular(h, at);
        }
        self.chunk.extend(pair);
        self.last = (h, at);
    }
    fn flush(&mut self) {
        let from = self.out.len();
        self.out.extend((self.chunk.len() as u16 + 2).to_be_bytes());
        self.out.append(&mut self.chunk);
        let c = crc(&self.out[from..]);
        self.out.extend(c.to_be_bytes());
        self.last = (0, 0);
    }
}

/// 7 bitlik parçalar, küçük sonlu; ikinci sayı işaretli (son parçada 0x40).
fn modular(mut a: u64, b: i64) -> Vec<u8> {
    let mut out = vec![];
    while a >= 0x80 {
        out.push(a as u8 | 0x80);
        a >>= 7;
    }
    out.push(a as u8);
    let mut v = b.unsigned_abs();
    while v >= 0x40 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8 | if b < 0 { 0x40 } else { 0 });
    out
}

/// Dosyayı sırayla yazar. Konumlar 32 bittir: 2 GB'ı aşan çizim R2000 olarak kaydedilemez.
pub fn assemble(objects: &Objects, ext: &[f64; 4], scale: f64, stamp: &Stamp, out: &mut impl Write) -> Result<(), Error> {
    let aux = aux_header(objects.next, stamp);
    let mut preview = START_PREVIEW.to_be_bytes().to_vec();
    preview.extend([1, 0, 0, 0, 0]);
    preview.extend(END_PREVIEW.to_be_bytes());
    let head = section(START_HEADER, &header(ext, scale, objects.next, stamp), END_HEADER);
    let class = section(START_CLASSES, &classes(), END_CLASSES);

    let mut at = (FILE_HEADER_LEN + aux.len() + preview.len() + head.len() + class.len()) as i64;
    let mut map = HandleMap { out: vec![], chunk: vec![], last: (0, 0) };
    let mut count = 0;
    for (h, data) in objects.iter() {
        map.add(h, at);
        at += data.len() as i64;
        count += 1;
    }
    map.flush();
    map.flush(); // boş bitiş bölümü

    let mut free = vec![];
    let [day, ms] = stamp.times[2];
    [0, count, day, ms, 0].iter().for_each(|v: &i32| free.extend(v.to_le_bytes()));
    free.push(4);
    [0x32, 0, 0x64, 0, 0x200, 0, -1, 0].iter().for_each(|v: &i32| free.extend(v.to_le_bytes()));
    let template = [0u8, 0, 1, 0];

    let aux_at = FILE_HEADER_LEN as i64;
    let preview_at = aux_at + aux.len() as i64;
    let head_at = preview_at + preview.len() as i64;
    let class_at = head_at + head.len() as i64;
    let map_at = at;
    let free_at = map_at + map.out.len() as i64;
    let template_at = free_at + free.len() as i64;
    if i32::try_from(template_at + template.len() as i64).is_err() {
        return Err(Error::TooLarge);
    }

    let mut fh = b"AC1015\0\0\0\0\0\x0f\x01".to_vec();
    fh.extend((preview_at as i32).to_le_bytes());
    fh.extend([0x1B, 0x19]);
    fh.extend(CODE_PAGE.to_le_bytes());
    let records = [
        (head_at, head.len()),
        (class_at, class.len()),
        (map_at, map.out.len()),
        (free_at, free.len()),
        (template_at, 4),
        (aux_at, aux.len()),
    ];
    fh.extend((records.len() as u32).to_le_bytes());
    for (k, (at, len)) in records.into_iter().enumerate() {
        fh.push(k as u8);
        fh.extend((at as i32).to_le_bytes());
        fh.extend((len as i32).to_le_bytes());
    }
    let c = crc(&fh);
    fh.extend(c.to_le_bytes());
    fh.extend(END_FILE_HEADER.to_be_bytes());
    debug_assert_eq!(fh.len(), FILE_HEADER_LEN);

    for part in [&fh, &aux, &preview, &head, &class] {
        out.write_all(part)?;
    }
    for (_, data) in objects.iter() {
        out.write_all(data)?;
    }
    out.write_all(&map.out)?;
    out.write_all(&free)?;
    out.write_all(&template)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modular_numbers() {
        assert_eq!(modular(0x7F, 0x3F), [0x7F, 0x3F]);
        assert_eq!(modular(0x80, -0x3F), [0x80, 1, 0x7F]);
        assert_eq!(modular(1, 0x40), [1, 0xC0, 0]);
        assert_eq!(modular(1, -300), [1, 0xAC, 0x42]);
    }

    #[test]
    fn map_restarts_in_every_chunk() {
        let mut m = HandleMap { out: vec![], chunk: vec![], last: (0, 0) };
        (1..=2000).for_each(|h| m.add(h, h as i64 * 100));
        m.flush();
        let n = u16::from_be_bytes([m.out[0], m.out[1]]) as usize;
        assert!(n <= MAP_CHUNK && n > MAP_CHUNK - 4);
        assert_eq!(crc(&m.out[..n]).to_be_bytes(), m.out[n..n + 2]);
        // ikinci bölümün ilk tanıtıcısı farkla değil, kendisiyle yazılır: 1 baytlık fark değil 2 bayt
        let h = (m.out[n + 4] & 0x7F) as u64 | (m.out[n + 5] as u64) << 7;
        assert_eq!(h, 1 + (n as u64 - 2) / 3);
    }
}
