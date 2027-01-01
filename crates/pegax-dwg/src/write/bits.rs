//! DWG bit akışı yazıcısı (en anlamlı bit önce) ve CRC.

/// Boyut alanı 16 bit olduğundan metin kırpılır.
const MAX_TEXT: usize = 32_000;

#[derive(Default)]
pub struct BitWriter {
    buf: Vec<u8>,
    /// son baytta kullanılan bit (0: bayt sınırı)
    used: u32,
}

impl BitWriter {
    pub fn clear(&mut self) {
        self.buf.clear();
        self.used = 0;
    }
    /// Yazılan bit sayısı.
    pub fn len(&self) -> usize {
        self.buf.len() * 8 - if self.used == 0 { 0 } else { 8 - self.used as usize }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// `v`'nin düşük `n` (1–8) biti.
    fn put(&mut self, v: u8, n: u32) {
        let v = ((v as u16) << (8 - n)) & 0xFF;
        if self.used == 0 {
            self.buf.push(v as u8);
        } else {
            *self.buf.last_mut().expect("yarım bayt var") |= (v >> self.used) as u8;
            if self.used + n > 8 {
                self.buf.push((v << (8 - self.used)) as u8);
            }
        }
        self.used = (self.used + n) % 8;
    }
    pub fn bit(&mut self, v: bool) {
        self.put(v as u8, 1);
    }
    pub fn bb(&mut self, v: u8) {
        self.put(v & 3, 2);
    }
    pub fn rc(&mut self, v: u8) {
        self.put(v, 8);
    }
    pub fn raw(&mut self, b: &[u8]) {
        if self.used == 0 {
            self.buf.extend_from_slice(b);
        } else {
            b.iter().for_each(|b| self.put(*b, 8));
        }
    }
    pub fn rl(&mut self, v: u32) {
        self.raw(&v.to_le_bytes());
    }
    /// Sonlu olmayan sayı 0 yazılır.
    pub fn rd(&mut self, v: f64) {
        self.raw(&finite(v).to_le_bytes());
    }
    pub fn rds(&mut self, v: &[f64]) {
        v.iter().for_each(|v| self.rd(*v));
    }
    pub fn bs(&mut self, v: i32) {
        match v as u16 {
            0 => self.bb(2),
            256 => self.bb(3),
            s @ 1..=255 => {
                self.bb(1);
                self.rc(s as u8);
            }
            s => {
                self.bb(0);
                self.raw(&s.to_le_bytes());
            }
        }
    }
    pub fn bl(&mut self, v: i32) {
        match v {
            0 => self.bb(2),
            1..=255 => {
                self.bb(1);
                self.rc(v as u8);
            }
            _ => {
                self.bb(0);
                self.rl(v as u32);
            }
        }
    }
    pub fn bd(&mut self, v: f64) {
        let v = finite(v);
        if v.to_bits() == 0 {
            self.bb(2);
        } else if v == 1.0 {
            self.bb(1);
        } else {
            self.bb(0);
            self.rd(v);
        }
    }
    pub fn bds(&mut self, v: &[f64]) {
        v.iter().for_each(|v| self.bd(*v));
    }
    /// Varsayılanla aynıysa 2 bit.
    pub fn dd(&mut self, v: f64, def: f64) {
        let v = finite(v);
        if v.to_bits() == def.to_bits() {
            self.bb(0);
        } else {
            self.bb(3);
            self.rd(v);
        }
    }
    /// Dışa doğru normal (0,0,1).
    pub fn be(&mut self) {
        self.bit(true);
    }
    /// Kalınlık 0.
    pub fn bt(&mut self) {
        self.bit(true);
    }
    pub fn tv(&mut self, s: &str) {
        self.bytes_of(&encode_1254(s));
    }
    /// Sekmeleri koruyan yazı (hakem boşluğa çevirir).
    pub fn tabbed(&mut self, s: &str) {
        self.bytes_of(&s.split('\t').map(encode_1254).collect::<Vec<_>>().join(&b'\t'));
    }
    fn bytes_of(&mut self, b: &[u8]) {
        let n = b.len().min(MAX_TEXT);
        self.bs(n as i32);
        self.raw(&b[..n]);
    }
    /// Tanıtıcı başvurusu: kod ve bayt sayısı, sonra büyük sonlu baytlar.
    pub fn h(&mut self, code: u8, v: u64) {
        let n = 8 - v.leading_zeros() / 8;
        self.rc(code << 4 | n as u8);
        self.raw(&v.to_be_bytes()[8 - n as usize..]);
    }
    pub fn append(&mut self, o: &BitWriter) {
        let full = o.len() / 8;
        self.raw(&o.buf[..full]);
        if o.used > 0 {
            self.put(o.buf[full] >> (8 - o.used), o.used);
        }
    }
    /// Daha önce yazılmış RL alanını değiştirir.
    pub fn patch_rl(&mut self, at: usize, v: u32) {
        for (k, b) in v.to_le_bytes().into_iter().enumerate() {
            let (i, o) = (at / 8 + k, at % 8);
            let (mask, w) = (0xFF00u16 >> o, (b as u16) << 8 >> o);
            self.buf[i] = self.buf[i] & !(mask >> 8) as u8 | (w >> 8) as u8;
            if o > 0 {
                self.buf[i + 1] = self.buf[i + 1] & !mask as u8 | w as u8;
            }
        }
    }
}

fn finite(v: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// CP1254; denetim karakteri boşluk, kod sayfasında olmayan karakter `\U+XXXX` (UTF-16 birimi başına) olur.
pub fn encode_1254(s: &str) -> std::borrow::Cow<'_, [u8]> {
    if s.bytes().all(|b| matches!(b, 32..=127)) {
        return s.as_bytes().into();
    }
    let upper = crate::codepages::upper_half("windows-1254").expect("tabloda var");
    let mut out = Vec::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '\0'..='\x1f' => out.push(b' '),
            ' '..='\x7f' => out.push(c as u8),
            _ => match upper.chars().position(|u| u == c).filter(|_| c != '\u{FFFD}') {
                Some(k) => out.push(0x80 + k as u8),
                None => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| out.extend(format!("\\U+{u:04X}").bytes())),
            },
        }
    }
    out.into()
}

const CRC_TABLE: [u16; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let (mut c, mut k) = (i as u16, 0);
        while k < 8 {
            c = if c & 1 != 0 { c >> 1 ^ 0xA001 } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

/// Nesne ve bölüm CRC'si (tohum 0xC0C1).
pub fn crc(b: &[u8]) -> u16 {
    b.iter().fold(0xC0C1, |c, b| c >> 8 ^ CRC_TABLE[(c as u8 ^ b) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(f: impl Fn(&mut BitWriter)) -> String {
        let mut w = BitWriter::default();
        f(&mut w);
        let s: String = w.bytes().iter().map(|b| format!("{b:08b}")).collect();
        assert!(s[w.len()..].bytes().all(|b| b == b'0'));
        s[..w.len()].to_owned()
    }

    #[test]
    fn compact_numbers() {
        assert_eq!(bits(|w| w.bs(0)), "10");
        assert_eq!(bits(|w| w.bs(256)), "11");
        assert_eq!(bits(|w| w.bs(255)), "0111111111");
        assert_eq!(bits(|w| w.bs(-2)), "001111111011111111");
        assert_eq!(bits(|w| w.bl(7)), "0100000111");
        assert_eq!(bits(|w| w.bl(-1)).len(), 34);
        assert_eq!(bits(|w| w.bds(&[0.0, 1.0, f64::NAN, f64::INFINITY])), "10011010");
        assert_eq!(bits(|w| w.bd(-0.0)).len(), 66); // işaret korunur
        assert_eq!(bits(|w| w.dd(2.5, 2.5)), "00");
        assert_eq!(bits(|w| w.dd(0.0, -0.0)).len(), 66);
    }

    #[test]
    fn handles_text_and_patch() {
        assert_eq!(bits(|w| w.h(5, 0)), "01010000");
        assert_eq!(bits(|w| w.h(3, 0x1FF)), "001100100000000111111111");
        assert_eq!(encode_1254("ÇİĞ ış\t\u{7f}"), &b"\xC7\xDD\xD0 \xFD\xFE \x7f"[..]);
        assert_eq!(encode_1254("Ω😀"), &b"\\U+03A9\\U+D83D\\U+DE00"[..]);
        for off in 0..9 {
            let make = |v: u32| {
                bits(|w| {
                    (0..off).for_each(|_| w.bit(true));
                    w.rl(if v == 0 { 0x5A5A_FF00 } else { v });
                    w.bb(3);
                    if v == 0 {
                        w.patch_rl(off, 0x1234_5678);
                    }
                })
            };
            assert_eq!(make(0), make(0x1234_5678), "{off}");
        }
        let mut a = BitWriter::default();
        a.bb(1);
        let mut b = BitWriter::default();
        b.rc(0xA5);
        b.bb(2);
        a.append(&b);
        assert_eq!((a.len(), a.bytes()), (12, &[0b0110_1001, 0b0110_0000][..]));
    }

    /// CRC-16/ARC'ın bilinen değeri ("123456789" → 0xBB3D, tohum 0); DWG yalnız tohumda ayrılır.
    #[test]
    fn crc_table_is_crc16_arc() {
        let arc = b"123456789".iter().fold(0u16, |c, b| c >> 8 ^ CRC_TABLE[(c as u8 ^ b) as usize]);
        assert_eq!(arc, 0xBB3D);
    }
}
