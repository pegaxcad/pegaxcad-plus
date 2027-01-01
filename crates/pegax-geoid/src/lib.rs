//! Geoit modelleri: TG-20 (Türkiye) ve EGM2008 (dünya). Şartname: `kaynak/kotlin/Geoid.kt`.
//!
//! Ortometrik yükseklik H = h − N. Izgaralar 5'×5', değerler cm (i16), enterpolasyon çift doğrusal.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

use std::sync::OnceLock;

static TG20: &[u8] = include_bytes!("../../../kaynak/data/tg20.bin");
static EGM08: &[u8] = include_bytes!("../../../kaynak/data/egm08.bin");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// Türkiye Jeoit Modeli 2020. Harita Genel Müdürlüğü; Yıldız H. ve diğ. (2020), GFZ Data Services,
    /// DOI 10.5880/isg.2020.011, CC BY 4.0.
    Tg20,
    /// NGA EGM2008, 5' seyreltilmiş (kamu malı).
    Egm2008,
}

impl Model {
    pub fn name(self) -> &'static str {
        match self {
            Model::Tg20 => "TG-20",
            Model::Egm2008 => "EGM2008",
        }
    }
}

/// Geoit yüksekliği N (m) ve modeli: Türkiye'de TG-20, dışında EGM2008. Tanımsız konumda `None`.
/// EGM2008 ilk gerektiğinde açılır (~18 MB bellek).
pub fn undulation(lat: f64, lon: f64) -> Option<(f64, Model)> {
    static LOCAL: OnceLock<Option<Grid>> = OnceLock::new();
    static GLOBAL: OnceLock<Option<Grid>> = OnceLock::new();
    if let Some(n) = LOCAL.get_or_init(|| Grid::tg20(TG20)).as_ref()?.local(lat, lon) {
        return Some((n, Model::Tg20));
    }
    let n = GLOBAL.get_or_init(|| Grid::egm08(EGM08)).as_ref()?.global(lat, lon)?;
    Some((n, Model::Egm2008))
}

/// Düzenli enlem–boylam ızgarası; satırlar güneyden kuzeye, sütunlar batıdan doğuya.
pub struct Grid {
    lat0: f64,
    lon0: f64,
    dlat: f64,
    dlon: f64,
    rows: usize,
    cols: usize,
    cm: Vec<i16>,
}

impl Grid {
    /// `"TG20"` + başlık + i16 değerler. Dosya bozuksa `None`.
    pub fn tg20(b: &[u8]) -> Option<Grid> {
        let (mut g, body) = Self::header(b, b"TG20")?;
        g.cm = shorts(body.get(..2 * g.rows * g.cols)?).collect();
        Some(g)
    }
    /// `"EGM8"` + başlık + zlib(satır içi ve satırlar arası farkları alınmış i16). Dosya bozuksa `None`.
    pub fn egm08(b: &[u8]) -> Option<Grid> {
        let (mut g, body) = Self::header(b, b"EGM8")?;
        let size = 2 * g.rows * g.cols;
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body, size).ok().filter(|r| r.len() == size)?;
        let mut column = vec![0i32; g.cols];
        g.cm.reserve_exact(g.rows * g.cols);
        for row in raw.chunks_exact(2 * g.cols) {
            let mut acc = 0i32;
            for (c, d) in column.iter_mut().zip(shorts(row)) {
                *c = c.wrapping_add(d as i32);
                acc = acc.wrapping_add(*c);
                g.cm.push(acc as i16);
            }
        }
        Some(g)
    }
    fn header<'a>(b: &'a [u8], magic: &[u8]) -> Option<(Grid, &'a [u8])> {
        let h = b.strip_prefix(magic)?;
        let (h, body) = h.split_at_checked(40)?;
        let f = |k: usize| f64::from_le_bytes(h[8 * k..8 * k + 8].try_into().unwrap_or_default());
        let n = |k: usize| i32::from_le_bytes(h[32 + 4 * k..36 + 4 * k].try_into().unwrap_or_default());
        let size = |v: i32| usize::try_from(v).ok().filter(|v| (2..=100_000).contains(v));
        Some((Grid { lat0: f(0), lon0: f(1), dlat: f(2), dlon: f(3), rows: size(n(0))?, cols: size(n(1))?, cm: vec![] }, body))
    }

    /// Bölgesel model: kenardan yarım hücreye kadar uzatılır, dışında `None`.
    pub fn local(&self, lat: f64, lon: f64) -> Option<f64> {
        let (y, x) = ((lat - self.lat0) / self.dlat, (lon - self.lon0) / self.dlon);
        let (rows, cols) = (self.rows as f64, self.cols as f64);
        if !((-0.5..=rows - 0.5).contains(&y) && (-0.5..=cols - 0.5).contains(&x)) {
            return None;
        }
        let (y, x) = (y.clamp(0.0, rows - 1.0), x.clamp(0.0, cols - 1.0));
        let (i, j) = ((y as usize).min(self.rows - 2), (x as usize).min(self.cols - 2));
        Some(self.bilinear(i, [j, j + 1], y - i as f64, x - j as f64))
    }
    /// Küresel model: boylam sarmaldır, enlem kutuplarda sınırlanır.
    pub fn global(&self, lat: f64, lon: f64) -> Option<f64> {
        if !lat.is_finite() || !lon.is_finite() {
            return None;
        }
        let cols = self.cols as f64;
        let y = ((lat - self.lat0) / self.dlat).clamp(0.0, (self.rows - 1) as f64);
        let x = ((lon - self.lon0) / self.dlon % cols + cols) % cols;
        let i = (y as usize).min(self.rows - 2);
        let j = x as usize % self.cols;
        Some(self.bilinear(i, [j, (j + 1) % self.cols], y - i as f64, x - x.floor()))
    }
    fn bilinear(&self, i: usize, [j, k]: [usize; 2], ty: f64, tx: f64) -> f64 {
        let v = |r: usize, c: usize| self.cm[r * self.cols + c] as f64 / 100.0;
        (v(i, j) * (1.0 - tx) + v(i, k) * tx) * (1.0 - ty) + (v(i + 1, j) * (1.0 - tx) + v(i + 1, k) * tx) * ty
    }
}

fn shorts(b: &[u8]) -> impl Iterator<Item = i16> + '_ {
    b.chunks_exact(2).map(|p| i16::from_le_bytes([p[0], p[1]]))
}
