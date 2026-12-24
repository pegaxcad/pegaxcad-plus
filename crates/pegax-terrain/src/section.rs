//! Boy ve en kesit: yüzey ile karşılaştırılan yüzeyin (ya da sabit kotun) hat boyunca kotları.

use pegax_tin::analysis::{self, Profile};
use pegax_tin::Tin;
use serde::{Deserialize, Serialize};

/// Kesit hattı ve en kesitin yeri.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    /// (x, y) köşeleri; ikiden azsa kesit yok
    pub path: Vec<[f64; 2]>,
    /// en kesitin hat başından uzaklığı, m
    pub station: Option<f64>,
    /// en kesitin hattın her yanına uzunluğu, m
    pub half: f64,
}

/// En çok bu kadar yarı genişlik (örnek sayısı sınırı), m.
pub const MAX_HALF: f64 = 10_000.0;
/// Boy kesitin yaklaşık örnek sayısı ([`analysis::profile`]).
const SAMPLES: f64 = 4000.0;

/// Kesit: yatay uzaklığa karşı kotlar. En kesitte uzaklık eksenden, sol eksi.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub d: Vec<f64>,
    /// zemin; yüzey dışında NaN
    pub z: Vec<f64>,
    /// karşılaştırılan yüzey; yoksa boş
    pub reference: Vec<f64>,
    /// hat köşelerinin uzaklıkları
    pub breaks: Vec<f64>,
}

/// En kesitte kazı ve dolgu alanı, m².
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct CrossArea {
    pub cut: f64,
    pub fill: f64,
}

/// Karşılaştırılan yüzey.
pub(crate) enum Design<'a> {
    None,
    Level(f64),
    Surface(&'a Tin),
}

fn chart(p: Profile, design: &Design) -> Chart {
    let reference = match design {
        Design::None => vec![],
        Design::Level(z) => vec![*z; p.d.len()],
        Design::Surface(t) => p.xy.iter().map(|q| t.z_at(q[0], q[1])).collect(),
    };
    Chart { d: p.d, z: p.z, reference, breaks: p.breaks }
}

pub(crate) fn along(t: &Tin, path: &[[f64; 2]], design: &Design) -> Option<Chart> {
    let length = valid_length(path)?;
    // şartnamedeki en büyük adım 5 m'dir; dev hatta örnek sayısı sınırsız büyümesin
    let step = if length / SAMPLES > 5.0 { length / SAMPLES } else { 0.0 };
    Some(chart(analysis::profile(t, path, step), design))
}

pub(crate) fn across(t: &Tin, s: &Section, design: &Design) -> Option<Chart> {
    let length = valid_length(&s.path)?;
    let station = s.station.filter(|d| d.is_finite())?.clamp(0.0, length);
    let half = Some(s.half).filter(|h| *h > 0.0)?.min(MAX_HALF);
    Some(chart(analysis::cross_section(t, &s.path, station, half), design))
}

fn valid_length(path: &[[f64; 2]]) -> Option<f64> {
    Some(analysis::path_length(path)).filter(|l| *l > 0.0 && l.is_finite())
}

/// İki kot çizgisi arasındaki alan (yamuk kuralı; kesişen aralık kesişim noktasında bölünür). Eksik kotlu aralık sayılmaz.
pub fn area(c: &Chart) -> Option<CrossArea> {
    let mut out = CrossArea::default();
    let mut used = false;
    for i in 1..c.reference.len() {
        let (a, b, w) = (c.z[i - 1] - c.reference[i - 1], c.z[i] - c.reference[i], c.d[i] - c.d[i - 1]);
        if (a + b).is_nan() {
            continue;
        }
        used = true;
        let mut add = |a: f64, b: f64, w: f64| *(if a + b > 0.0 { &mut out.cut } else { &mut out.fill }) += (a + b).abs() / 2.0 * w;
        if a * b < 0.0 {
            let f = a / (a - b);
            add(a, 0.0, w * f);
            add(0.0, b, w * (1.0 - f));
        } else {
            add(a, b, w);
        }
    }
    used.then_some(out)
}

/// Arayüze giden ikili biçim, küçük-uçlu f64: örnek sayısı, karşılaştırma var mı (0/1), köşe sayısı; d, z, (karşılaştırma),
/// köşe uzaklıkları. Boy ve en kesit art arda; olmayan kesitin sayıları 0. Okuyan: `app/src/ui/api.ts` › `terrainSections`.
pub fn encode(charts: [Option<&Chart>; 2]) -> Vec<u8> {
    let empty = Chart::default();
    let mut out = vec![];
    for c in charts.map(|c| c.unwrap_or(&empty)) {
        let head = [c.d.len() as f64, !c.reference.is_empty() as u8 as f64, c.breaks.len() as f64];
        out.extend([&head[..], &c.d, &c.z, &c.reference, &c.breaks].into_iter().flatten().flat_map(|v| v.to_le_bytes()));
    }
    out
}
