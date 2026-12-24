//! LandXML 1.2 yazma: üçgen yüzey (şartname `LandXml.write`; satır satır aynı) ve güzergâh.

use pegax_calc::alignment::{clothoid, Alignment, Curve, Station};
use pegax_calc::profile::Profile;
use pegax_geom::math::{sin, tan};
use pegax_tin::TinModel;
use std::fmt::Write as _;
use std::io::{Result, Write};

pub struct Route<'a> {
    pub name: &'a str,
    pub axis: &'a Alignment,
    pub profile: &'a Profile,
}

/// `date`, `time`: "2026-01-31", "13:05:00". Yazılan üçgen ve güzergâh elemanı sayısını verir.
pub fn write(out: &mut impl Write, [date, time]: [&str; 2], surfaces: &[(&str, &TinModel)], routes: &[Route]) -> Result<usize> {
    let version = env!("CARGO_PKG_VERSION");
    write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <LandXML xmlns=\"http://www.landxml.org/schema/LandXML-1.2\" version=\"1.2\" date=\"{date}\" time=\"{time}\">\n  \
         <Units><Metric areaUnit=\"squareMeter\" linearUnit=\"meter\" volumeUnit=\"cubicMeter\" temperatureUnit=\"celsius\" \
         pressureUnit=\"milliBars\" angularUnit=\"decimal degrees\" directionUnit=\"decimal degrees\"/></Units>\n  \
         <Application name=\"PegaXCad+\" manufacturer=\"PEGAX G.E\" version=\"{version}\"/>\n"
    )?;
    let mut count = surfaces.iter().map(|s| s.1.triangle_count()).sum();
    if !surfaces.is_empty() {
        out.write_all(b"  <Surfaces>\n")?;
        surfaces.iter().try_for_each(|(name, t)| surface(out, name, t))?;
        out.write_all(b"  </Surfaces>\n")?;
    }
    if !routes.is_empty() {
        let mut s = String::from("  <Alignments>\n");
        routes.iter().for_each(|r| count += route(&mut s, r));
        s.push_str("  </Alignments>\n");
        out.write_all(s.as_bytes())?;
    }
    out.write_all(b"</LandXML>\n")?;
    Ok(count)
}

/// Şimdiki gün ve saat (UTC).
pub fn now() -> [String; 2] {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    stamp(t)
}
fn stamp(t: u64) -> [String; 2] {
    let (days, t) = (t / 86_400, t % 86_400);
    // 1 Mart 0000'dan sayılan Gregoryen gün
    let z = days + 719_468;
    let era = z / 146_097;
    let d = z - era * 146_097;
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let d = d - (365 * y + y / 4 - y / 100);
    let m = (5 * d + 2) / 153;
    let (day, month) = (d - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = y + era * 400 + (month <= 2) as u64;
    [format!("{year:04}-{month:02}-{day:02}"), format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)]
}

fn escape(s: &str) -> String {
    // XML 1.0'da denetim karakteri yazılamaz
    let s: String = s.chars().map(|c| if c < ' ' { ' ' } else { c }).collect();
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Java'nın `%.<d>f` yazımı: en kısa ondalık karşılık yarımda yukarı yuvarlanır.
fn fixed(out: &mut String, v: f64, d: usize) {
    let from = out.len();
    let _ = write!(out, "{v}");
    let point = out[from..].find('.').map(|i| from + i);
    let decimals = point.map_or(0, |i| out.len() - i - 1);
    if decimals <= d {
        if point.is_none() {
            out.push('.');
        }
        out.extend(std::iter::repeat_n('0', d - decimals));
        return;
    }
    let end = out.len() - (decimals - d);
    let up = out.as_bytes()[end] >= b'5';
    out.truncate(end);
    if !up {
        return;
    }
    let mut digits = out.split_off(from).into_bytes();
    let mut carry = true;
    for b in digits.iter_mut().rev().filter(|b| b.is_ascii_digit()) {
        carry = *b == b'9';
        *b = if carry { b'0' } else { *b + 1 };
        if !carry {
            break;
        }
    }
    let digits = String::from_utf8(digits).unwrap_or_default();
    let (sign, digits) = digits.strip_prefix('-').map_or(("", &digits[..]), |d| ("-", d));
    let _ = write!(out, "{sign}{}{digits}", if carry { "1" } else { "" });
}

fn surface(out: &mut impl Write, name: &str, t: &TinModel) -> Result<()> {
    let area2 = |k: usize| {
        let [a, b, c] = t.corners(k).map(|v| t.world(v));
        (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
    };
    let n = t.triangle_count();
    // köşeler ilk kullanıldıkları sırayla; kullanılmayan yazılmaz
    let (mut number, mut used) = (vec![0u32; t.x.len()], vec![]);
    for v in (0..n).flat_map(|k| t.corners(k)) {
        if number[v] == 0 {
            used.push(v);
            number[v] = used.len() as u32;
        }
    }
    let area: f64 = (0..n).map(|k| area2(k).abs() / 2.0).fold(0.0, |s, a| s + a);
    let (lo, hi) = used.iter().map(|v| t.z[*v]).fold((f64::MAX, -f64::MAX), |(a, b), z| (a.min(z), b.max(z)));
    let mut s = format!("    <Surface name=\"{}\">\n      <Definition surfType=\"TIN\" area2DSurf=\"", escape(name));
    fixed(&mut s, area, 3);
    s.push_str("\" elevMax=\"");
    fixed(&mut s, hi, 3);
    s.push_str("\" elevMin=\"");
    fixed(&mut s, lo, 3);
    s.push_str("\">\n        <Pnts>\n");
    const CHUNK: usize = 1 << 16;
    for (i, v) in used.iter().enumerate() {
        let [x, y, z] = t.world(*v);
        let _ = write!(s, "          <P id=\"{}\">", i + 1);
        fixed(&mut s, y, 4);
        s.push(' ');
        fixed(&mut s, x, 4);
        s.push(' ');
        fixed(&mut s, z, 4);
        s.push_str("</P>\n");
        if s.len() > CHUNK {
            out.write_all(s.as_bytes())?;
            s.clear();
        }
    }
    s.push_str("        </Pnts>\n        <Faces>\n");
    for k in 0..n {
        // LandXML üçgenleri saat yönünde (Civil 3D düzeni)
        let [a, mut b, mut c] = t.corners(k).map(|v| number[v]);
        if area2(k) > 0.0 {
            (b, c) = (c, b);
        }
        let _ = writeln!(s, "          <F>{a} {b} {c}</F>");
        if s.len() > CHUNK {
            out.write_all(s.as_bytes())?;
            s.clear();
        }
    }
    s.push_str("        </Faces>\n      </Definition>\n    </Surface>\n");
    out.write_all(s.as_bytes())
}

/// Bundan kısa aliyman yazılmaz.
const SHORT: f64 = 1e-3;

/// Yazılan eleman sayısını verir.
fn route(s: &mut String, r: &Route) -> usize {
    let mut count = 0;
    let (a, name) = (r.axis, escape(r.name));
    let _ = writeln!(s, "    <Alignment name=\"{name}\" length=\"{}\" staStart=\"0\">\n      <CoordGeom>", a.length);
    // aliymanın başı: yeri ve istasyonu
    let (mut from, mut sta) = (a.at(0.0).p, 0.0);
    for i in 1..a.pis.len() {
        let curve = a.curves.iter().find(|c| c.at == i);
        let (to, at) = match curve {
            Some(c) => (a.at(c.ts).p, c.ts),
            None => (a.pis[i], sta + pegax_geom::math::hypot(a.pis[i][0] - from[0], a.pis[i][1] - from[1])),
        };
        if at - sta > SHORT {
            count += 1;
            let _ =
                writeln!(s, "        <Line staStart=\"{sta}\" length=\"{}\">{}{}</Line>", at - sta, point("Start", from), point("End", to));
        }
        (from, sta) = (to, at);
        if let Some(c) = curve {
            bend(s, a, c);
            count += [c.ls, c.cs - c.sc, c.ls2].iter().filter(|l| **l > 1e-6).count();
            (from, sta) = (a.at(c.st).p, c.st);
        }
    }
    s.push_str("      </CoordGeom>\n");
    let _ = writeln!(s, "      <Profile name=\"{name}\">\n        <ProfAlign name=\"{name}\">");
    for v in &r.profile.pvis {
        let _ = match v.l.filter(|l| *l > 0.0) {
            Some(l) => writeln!(s, "          <ParaCurve length=\"{l}\">{} {}</ParaCurve>", v.s, v.z),
            None => writeln!(s, "          <PVI>{} {}</PVI>", v.s, v.z),
        };
    }
    s.push_str("        </ProfAlign>\n      </Profile>\n    </Alignment>\n");
    count
}

/// "kuzey doğu"
fn point(tag: &str, p: [f64; 2]) -> String {
    format!("<{tag}>{} {}</{tag}>", p[1], p[0])
}

fn bend(s: &mut String, a: &Alignment, c: &Curve) {
    let rot = if c.dir > 0.0 { "ccw" } else { "cw" };
    let along = |q: &Station, d: f64| [q.p[0] + q.u[0] * d, q.p[1] + q.u[1] * d];
    // eğri üzerindeki uçlar: bitişik elemanın doğrultusu karışmasın
    let [ts, sc, cs, st] = [c.ts, c.sc, c.cs, c.st].map(|s| a.on(c, s));
    let spiral = |s: &mut String, l: f64, entry: bool| {
        if l <= 0.0 {
            return;
        }
        let ([x, y], th) = (clothoid(l, c.r * l), l / (2.0 * c.r));
        let (long, short) = (x - y / tan(th), y / sin(th));
        let (from, to, pi, sta, r) = if entry {
            (ts.p, sc.p, along(&ts, long), c.ts, ["INF".into(), c.r.to_string()])
        } else {
            (cs.p, st.p, along(&st, -long), c.cs, [c.r.to_string(), "INF".into()])
        };
        let _ = writeln!(
            s,
            "        <Spiral length=\"{l}\" radiusStart=\"{}\" radiusEnd=\"{}\" rot=\"{rot}\" spiType=\"clothoid\" constant=\"{}\" theta=\"{}\" \
             totalX=\"{x}\" totalY=\"{y}\" tanLong=\"{long}\" tanShort=\"{short}\" staStart=\"{sta}\">{}{}{}</Spiral>",
            r[0],
            r[1],
            (c.r * l).sqrt(),
            th.to_degrees(),
            point("Start", from),
            point("PI", pi),
            point("End", to)
        );
    };
    spiral(s, c.ls, true);
    let l = c.cs - c.sc;
    if l > 1e-6 {
        let center = [sc.p[0] - sc.u[1] * c.dir * c.r, sc.p[1] + sc.u[0] * c.dir * c.r];
        let _ = writeln!(
            s,
            "        <Curve rot=\"{rot}\" crvType=\"arc\" radius=\"{}\" length=\"{l}\" delta=\"{}\" staStart=\"{}\">{}{}{}{}</Curve>",
            c.r,
            (l / c.r).to_degrees(),
            c.sc,
            point("Start", sc.p),
            point("Center", center),
            point("End", cs.p),
            point("PI", along(&sc, c.r * tan(l / (2.0 * c.r))))
        );
    }
    spiral(s, c.ls2, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_round_like_java() {
        let f = |v: f64, d: usize| {
            let mut s = String::from("x");
            fixed(&mut s, v, d);
            s[1..].to_owned()
        };
        // 1.00005 ikilide 1.000049999…'dur; Java en kısa ondalığa bakıp yukarı yuvarlar
        for (v, d, want) in [
            (1.00005, 4, "1.0001"),
            (2.5, 4, "2.5000"),
            (-0.00001, 4, "-0.0000"),
            (9.99996, 4, "10.0000"),
            (-999.9999999, 3, "-1000.000"),
            (7.0, 3, "7.000"),
            (4205123.12344999, 4, "4205123.1234"),
        ] {
            assert_eq!(f(v, d), want);
        }
    }

    #[test]
    fn date_from_seconds() {
        assert_eq!(stamp(0), ["1970-01-01", "00:00:00"]);
        assert_eq!(stamp(951_827_696), ["2000-02-29", "12:34:56"]);
        assert_eq!(stamp(1_798_761_599), ["2026-12-31", "23:59:59"]);
    }
}
