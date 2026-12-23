//! DWG bit akışı. Konum bit cinsindendir; ham baytlar bayt sınırına hizalı olmayabilir.

use crate::text::Charset;

/// Çözülemeyen veri. Nesne düzeyinde yalnız o nesne atlanır.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bad(pub &'static str);

pub type Res<T> = Result<T, Bad>;

#[derive(Clone)]
pub struct Bits<'a> {
    buf: &'a [u8],
    pub pos: u64,
}

impl<'a> Bits<'a> {
    pub fn new(buf: &'a [u8], pos: u64) -> Self {
        Bits { buf, pos }
    }

    fn byte_at(&self, i: u64) -> Res<u8> {
        usize::try_from(i).ok().and_then(|i| self.buf.get(i)).copied().ok_or(Bad("veri sonu aşıldı"))
    }

    pub fn bit(&mut self) -> Res<bool> {
        let b = self.byte_at(self.pos >> 3)?;
        let v = b >> (7 - (self.pos & 7)) & 1;
        self.pos += 1;
        Ok(v == 1)
    }

    pub fn bb(&mut self) -> Res<u8> {
        Ok((self.bit()? as u8) << 1 | self.bit()? as u8)
    }

    /// RC: ham bayt.
    pub fn rc(&mut self) -> Res<u8> {
        let (i, sh) = (self.pos >> 3, self.pos & 7);
        let a = self.byte_at(i)?;
        let v = if sh == 0 { a } else { a << sh | self.byte_at(i + 1)? >> (8 - sh) };
        self.pos += 8;
        Ok(v)
    }

    fn raw<const N: usize>(&mut self) -> Res<[u8; N]> {
        let mut out = [0; N];
        for v in &mut out {
            *v = self.rc()?;
        }
        Ok(out)
    }

    pub fn rs(&mut self) -> Res<i32> {
        Ok(i16::from_le_bytes(self.raw()?) as i32)
    }
    pub fn rl(&mut self) -> Res<i32> {
        Ok(i32::from_le_bytes(self.raw()?))
    }
    /// İşaretsiz RL.
    pub fn rlu(&mut self) -> Res<u64> {
        Ok(self.rl()? as u32 as u64)
    }

    pub fn rd(&mut self) -> Res<f64> {
        let (i, sh) = ((self.pos >> 3) as usize, self.pos & 7);
        // dokuz bayt elde: tek okuma
        if let Some(w) = i.checked_add(9).and_then(|e| self.buf.get(i..e)) {
            let hi = u64::from_be_bytes(w[..8].try_into().expect("8 bayt"));
            let v = if sh == 0 { hi } else { hi << sh | (w[8] >> (8 - sh)) as u64 };
            self.pos += 64;
            return Ok(f64::from_bits(v.swap_bytes()));
        }
        Ok(f64::from_le_bytes(self.raw()?))
    }

    pub fn bs(&mut self) -> Res<i32> {
        Ok(match self.bb()? {
            0 => self.rs()?,
            1 => self.rc()? as i32,
            2 => 0,
            _ => 256,
        })
    }
    pub fn bl(&mut self) -> Res<i32> {
        match self.bb()? {
            0 => self.rl(),
            1 => Ok(self.rc()? as i32),
            2 => Ok(0),
            _ => Err(Bad("geçersiz BL")),
        }
    }
    pub fn bd(&mut self) -> Res<f64> {
        match self.bb()? {
            0 => self.rd(),
            1 => Ok(1.0),
            2 => Ok(0.0),
            _ => Err(Bad("geçersiz BD")),
        }
    }

    /// DD: varsayılana göre kısaltılmış double (alt 4 ya da 6 bayt değişir).
    pub fn dd(&mut self, def: f64) -> Res<f64> {
        let mut b = def.to_le_bytes();
        match self.bb()? {
            0 => return Ok(def),
            1 => b[..4].copy_from_slice(&self.raw::<4>()?),
            2 => {
                b[4..6].copy_from_slice(&self.raw::<2>()?);
                b[..4].copy_from_slice(&self.raw::<4>()?);
            }
            _ => return self.rd(),
        }
        Ok(f64::from_le_bytes(b))
    }

    pub fn p3bd(&mut self) -> Res<[f64; 3]> {
        Ok([self.bd()?, self.bd()?, self.bd()?])
    }
    pub fn p2rd(&mut self) -> Res<[f64; 2]> {
        Ok([self.rd()?, self.rd()?])
    }

    /// MC: işaretsiz modüler karakter.
    pub fn mc(&mut self) -> Res<i64> {
        let (mut shift, mut v) = (0, 0i64);
        loop {
            let b = self.rc()?;
            v |= ((b & 0x7F) as i64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
            if shift > 63 {
                return Err(Bad("geçersiz MC"));
            }
        }
    }

    /// İşaretli modüler karakter: son baytın 0x40 biti işarettir.
    pub fn smc(&mut self) -> Res<i64> {
        let (mut shift, mut v) = (0, 0i64);
        loop {
            let b = self.rc()?;
            if b & 0x80 == 0 {
                v |= ((b & 0x3F) as i64) << shift;
                return Ok(if b & 0x40 != 0 { v.wrapping_neg() } else { v });
            }
            v |= ((b & 0x7F) as i64) << shift;
            shift += 7;
            if shift > 63 {
                return Err(Bad("geçersiz MC"));
            }
        }
    }

    /// MS: modüler short (nesne boyutu, bayt).
    pub fn ms(&mut self) -> Res<i32> {
        let (mut shift, mut v) = (0, 0i32);
        loop {
            let [a, b] = self.raw()?;
            v |= (a as i32) << shift;
            v |= ((b & 0x7F) as i32) << (shift + 8);
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 15;
            if shift >= 30 {
                return Err(Bad("geçersiz MS"));
            }
        }
    }

    /// Tutamaç başvurusu; göreli kodlarda (6, 8, A, C) `base`'e göre.
    pub fn handle(&mut self, base: u64) -> Res<u64> {
        let form = self.rc()?;
        let mut raw = || {
            let mut v = 0u64;
            for _ in 0..form & 0xF {
                v = v << 8 | self.rc()? as u64;
            }
            Ok(v)
        };
        Ok(match form >> 4 {
            0..=5 => raw()?,
            6 => base.wrapping_add(1),
            8 => base.wrapping_sub(1),
            0xA => base.wrapping_add(raw()?),
            0xC => base.wrapping_sub(raw()?),
            _ => return Err(Bad("geçersiz tutamaç kodu")),
        })
    }

    pub fn bytes(&mut self, n: usize) -> Res<Vec<u8>> {
        // uzunluk dosyadan gelir: ayırmadan önce verinin var olduğu denetlenir
        if (n as u64).saturating_mul(8) > (self.buf.len() as u64 * 8).saturating_sub(self.pos) {
            return Err(Bad("veri sonu aşıldı"));
        }
        (0..n).map(|_| self.rc()).collect()
    }

    /// TV: kod sayfasıyla metin; sayfada olmayan harfleri AutoCAD `\U+XXXX` yazar.
    pub fn tv(&mut self, cs: &Charset) -> Res<String> {
        let n = self.bs()?;
        if n <= 0 {
            return Ok(String::new());
        }
        let t = cs.decode(&self.bytes(n as usize)?);
        let t = if t.contains('\0') { t.replace('\0', "") } else { t };
        Ok(if t.contains("\\U+") { pegax_model::text::unescape_unicode(&t).into_owned() } else { t })
    }

    /// BLL: 3 bitlik bayt sayısı + küçük uçlu değer.
    pub fn bll(&mut self) -> Res<u64> {
        let n = (self.bit()? as u8) << 2 | self.bb()?;
        (0..n).try_fold(0, |v, k| Ok(v | (self.rc()? as u64) << (8 * k)))
    }

    /// 2007+ metni: karakter sayısı ve UTF-16LE.
    pub fn tv_utf16(&mut self) -> Res<String> {
        let n = self.bs()?;
        if n <= 0 {
            return Ok(String::new());
        }
        Ok(utf16(&self.bytes(2 * n as usize)?).replace('\0', ""))
    }

    /// 2007+ metin akışının başına gider. `flag_pos`'taki bit akışın varlığını, önündeki 16 (gerekirse 32) bit boyunu
    /// söyler; akış boyun hemen önünde biter. Metin yoksa `false`.
    pub fn seek_text(&mut self, flag_pos: u64) -> Res<bool> {
        self.pos = flag_pos;
        if !self.bit()? {
            return Ok(false);
        }
        let back = |p: u64, n: u64| p.checked_sub(n).ok_or(Bad("metin akışı"));
        let mut end = back(flag_pos, 16)?;
        self.pos = end;
        let mut size = u16::from_le_bytes(self.raw()?) as u64;
        if size & 0x8000 != 0 {
            end = back(end, 16)?;
            self.pos = end;
            size = (size & 0x7FFF) + ((u16::from_le_bytes(self.raw()?) as u64) << 15);
        }
        match end.checked_sub(size) {
            Some(start) => self.pos = start,
            None => return Ok(false),
        }
        Ok(true)
    }

    pub fn skip_bytes(&mut self, n: u64) {
        self.pos = self.pos.saturating_add(n.saturating_mul(8));
    }
}

pub fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "0"/"1" dizisini baytlara paketler.
    fn pack(s: &str) -> Vec<u8> {
        let b: Vec<u8> = s.bytes().filter(|c| *c != b' ').map(|c| c - b'0').collect();
        b.chunks(8).map(|c| c.iter().enumerate().fold(0, |v, (i, b)| v | b << (7 - i))).collect()
    }
    fn bin(v: &[u8]) -> String {
        v.iter().map(|b| format!("{b:08b}")).collect()
    }

    #[test]
    fn compressed_numbers() {
        let s = format!("00{} 01{} 10 11 | 01{} 10", bin(&(-2i16).to_le_bytes()), bin(&[200]), bin(&[7])).replace('|', "");
        let b = pack(&s);
        let mut r = Bits::new(&b, 0);
        assert_eq!([r.bs(), r.bs(), r.bs(), r.bs()], [Ok(-2), Ok(200), Ok(0), Ok(256)]);
        assert_eq!((r.bl(), r.bl()), (Ok(7), Ok(0)));
        assert!(Bits::new(&[0xFF], 0).bl().is_err() && Bits::new(&[0xFF], 0).bd().is_err());
    }

    #[test]
    fn doubles_at_any_bit_offset() {
        for off in 0..8 {
            for tail in [0, 2] {
                let b = pack(&("1".repeat(off) + &bin(&1234.5678f64.to_le_bytes()) + &"0".repeat(tail * 8)));
                let mut r = Bits::new(&b, off as u64);
                assert_eq!((r.rd(), r.pos), (Ok(1234.5678), off as u64 + 64));
            }
        }
    }

    #[test]
    fn default_double_patches_low_bytes() {
        let (def, v4) = (434077.25f64, f64::from_bits(434077.25f64.to_bits() & !0xFFFF_FFFF | 0x1234_5678));
        let v6 = f64::from_bits(def.to_bits() & !0xFFFF_FFFF_FFFF | 0xABCD_1234_5678);
        let (l4, l6) = (v4.to_le_bytes(), v6.to_le_bytes());
        let b = pack(&format!("00 01{} 10{}{} 11{}", bin(&l4[..4]), bin(&l6[4..6]), bin(&l6[..4]), bin(&2.5f64.to_le_bytes())));
        let mut r = Bits::new(&b, 0);
        assert_eq!([r.dd(def), r.dd(def), r.dd(def), r.dd(def)], [Ok(def), Ok(v4), Ok(v6), Ok(2.5)]);
    }

    #[test]
    fn modular_values_and_handles() {
        assert_eq!(Bits::new(&[0x82, 0x01], 0).mc(), Ok(130));
        assert_eq!(Bits::new(&[0x85, 0x4B], 0).smc(), Ok(-(5 + (0x0B << 7))));
        assert_eq!(Bits::new(&[0x31, 0xF4, 0x8D, 0x00], 0).ms(), Ok(0x7431 | 0x8D << 15));
        let h = |b: &[u8]| Bits::new(b, 0).handle(0x100);
        assert_eq!(
            [h(&[0x52, 1, 2]), h(&[0x60]), h(&[0x80]), h(&[0xA1, 5]), h(&[0xC1, 5])],
            [Ok(0x102), Ok(0x101), Ok(0xFF), Ok(0x105), Ok(0xFB)]
        );
        assert!(h(&[0x70]).is_err() && h(&[0x52, 1]).is_err());
    }

    #[test]
    fn text_uses_code_page_and_escapes() {
        let b = pack(&format!("01{}{}", bin(&[13]), bin(b"\xDEehir\0\\U+0131")));
        assert_eq!(Bits::new(&b, 0).tv(&Charset::new(33)).as_deref(), Ok("Şehirı"));
        assert!(Bits::new(&[0b0111_1111, 0xFF], 0).tv(&Charset::new(33)).is_err());
    }
}
