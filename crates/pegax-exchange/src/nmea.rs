//! GNSS alıcısının NMEA 0183 kaydı. Şartname: `kaynak/kotlin/Nmea.kt` (GGA, GST ve Spectra/Ashtech PASHR,POS; sağlaması
//! tutmayan cümle atılır). Elipsoit yüksekliği = GGA yüksekliği + geoit ayrımı.

use crate::{Collection, Error, Feature, Geometry, GEOGRAPHIC};

#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub utc: String,
    pub lat: f64,
    pub lon: f64,
    /// alıcının yazdığı ortalama deniz seviyesi yüksekliği
    pub alt: f64,
    pub geoid: f64,
    /// GGA kalitesi: 1 tekil, 2 DGPS, 4 sabit, 5 kayan…
    pub quality: u32,
    pub sats: u32,
    /// yatay ve düşey standart sapma (GST), m; yoksa NaN
    pub sigma: [f64; 2],
}
impl Fix {
    pub fn ellipsoidal(&self) -> f64 {
        if self.geoid.is_nan() {
            self.alt
        } else {
            self.alt + self.geoid
        }
    }
    pub fn solution(&self) -> &'static str {
        match self.quality {
            1 => "TEKIL",
            2 => "DGPS",
            3 => "PPS",
            4 => "FIX",
            5 => "FLOAT",
            6 => "TAHMIN",
            7 => "ELLE",
            8 => "SIMULASYON",
            9 => "SBAS",
            _ => "?",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Log {
    pub fixes: Vec<Fix>,
    /// sağlaması tutmayan cümle
    pub bad: usize,
    /// konumu olmayan (çözümsüz) epok
    pub unsolved: usize,
}

/// `$`…`*` arasının sağlaması.
fn checked(line: &str) -> Option<Result<&str, ()>> {
    let s = &line[line.find('$')?..].trim_end();
    let Some(star) = s.rfind('*').filter(|k| k + 3 <= s.len()) else { return Some(Ok(&s[1..])) };
    let sum = s.bytes().take(star).skip(1).fold(0, |a, b| a ^ b);
    let given = s.get(star + 1..star + 3).and_then(|h| u8::from_str_radix(h, 16).ok());
    Some(if given == Some(sum) { Ok(&s[1..star]) } else { Err(()) })
}

pub fn is_nmea(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(4096)]);
    let sentence = |l: &str| {
        matches!(checked(l), Some(Ok(s)) if l.contains('*') && (s.starts_with("PASHR,POS")
            || s.get(2..6).is_some_and(|t| ["GGA,", "RMC,", "GSA,", "GSV,", "GST,", "ZDA,", "GLL,", "VTG,"].contains(&t))))
    };
    head.lines().any(sentence)
}

pub fn read(bytes: &[u8]) -> Log {
    let mut out = Log::default();
    let text = String::from_utf8_lossy(bytes);
    let num = |s: Option<&&str>| s.and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(f64::NAN);
    // GST aynı epoğun GGA'sından önce de sonra da gelebilir
    let mut sigma: Option<(String, [f64; 2])> = None;
    for line in text.lines() {
        let body = match checked(line) {
            Some(Ok(b)) => b,
            Some(Err(())) => {
                out.bad += 1;
                continue;
            }
            None => continue,
        };
        let f: Vec<&str> = body.split(',').collect();
        let fix = if f[0] == "PASHR" && f.get(1) == Some(&"POS") && f.len() >= 16 {
            let quality = match f[2].trim() {
                "0" => 1,
                "1" => 2,
                "2" => 5,
                "3" => 4,
                "9" => 9,
                "" => 0,
                _ => 1,
            };
            // yüksekliği elipsoitten verilir
            let sats = f[3].trim().parse().unwrap_or(0);
            Fix {
                utc: f[4].into(),
                lat: angle(f[5], f[6], 2),
                lon: angle(f[7], f[8], 3),
                alt: num(f.get(9)),
                geoid: f64::NAN,
                quality,
                sats,
                sigma: [f64::NAN; 2],
            }
        } else if f[0].len() >= 5 && f[0].ends_with("GGA") && f.len() >= 10 {
            Fix {
                utc: f[1].into(),
                lat: angle(f[2], f[3], 2),
                lon: angle(f[4], f[5], 3),
                alt: num(f.get(9)),
                geoid: num(f.get(11)),
                quality: f[6].parse().unwrap_or(0),
                sats: f[7].parse().unwrap_or(0),
                sigma: [f64::NAN; 2],
            }
        } else {
            if f[0].len() >= 5 && f[0].ends_with("GST") && f.len() >= 9 {
                let s = [6, 7, 8].map(|k| num(f.get(k)));
                let s = [(s[0] * s[0] + s[1] * s[1]).sqrt(), s[2]];
                match out.fixes.last_mut().filter(|x| x.utc == f[1]) {
                    Some(x) => x.sigma = s,
                    None => sigma = Some((f[1].to_owned(), s)),
                }
            }
            continue;
        };
        if fix.lat.is_nan() || fix.lon.is_nan() || fix.quality == 0 {
            out.unsolved += 1;
            continue;
        }
        let own = sigma.take().filter(|s| s.0 == fix.utc).map_or([f64::NAN; 2], |s| s.1);
        out.fixes.push(Fix { sigma: own, ..fix });
    }
    out
}

/// `ddmm.mmmm` ve yarı küre.
fn angle(v: &str, side: &str, digits: usize) -> f64 {
    let parts = v.get(..digits).zip(v.get(digits..)).and_then(|(d, m)| Some((d.parse::<f64>().ok()?, m.parse::<f64>().ok()?)));
    let Some((d, m)) = parts.filter(|_| v.len() >= digits + 2) else { return f64::NAN };
    let x = d + m / 60.0;
    if side == "S" || side == "W" {
        -x
    } else {
        x
    }
}

/// İzlenen yol çizgi, her epok nokta: kotu elipsoit yüksekliğidir.
pub fn collection(bytes: &[u8]) -> Result<Collection, Error> {
    let log = read(bytes);
    if log.fixes.is_empty() {
        return Err(Error::Empty);
    }
    let at = |f: &Fix| [f.lon, f.lat, f.ellipsoidal()];
    let mut features = vec![];
    if log.fixes.len() > 1 {
        features.push(Feature::new("NMEA", "", Geometry::Line(log.fixes.iter().map(at).collect())));
    }
    for (k, f) in log.fixes.iter().enumerate() {
        let mut x = Feature::new("NMEA", (k + 1).to_string(), Geometry::Point(at(f)));
        x.data = vec![("KOD".into(), f.solution().into()), ("UTC".into(), f.utc.clone()), ("UYDU".into(), f.sats.to_string())];
        if f.sigma[0].is_finite() {
            x.data.push(("SIGMA_H".into(), format!("{:.3}", f.sigma[0])));
        }
        features.push(x);
    }
    Ok(Collection { features, epsg: Some(GEOGRAPHIC), skipped: log.bad + log.unsolved })
}
