//! LandXML 1.2 yazma: üçgen yüzey (şartname `LandXml.write`; satır satır aynı) ve güzergâh.

use crate::{Network, Size};
use pegax_calc::alignment::{clothoid, Alignment, Curve, Station};
use pegax_calc::earthwork::CrossSection;
use pegax_calc::profile::Profile;
use pegax_calc::road::Banking;
use pegax_calc::station::{regions, Equation};
use pegax_geom::math::{sin, tan};
use pegax_tin::TinModel;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Result, Write};

pub struct Route<'a> {
    pub name: &'a str,
    /// başlangıç istasyonu; `axis` ve `profile` yolun başından ölçülür
    pub start: f64,
    /// yeri yolun başından ölçülen istasyon eşitlikleri
    pub equations: &'a [Equation],
    pub axis: &'a Alignment,
    pub profile: &'a Profile,
    pub banking: &'a [Banking],
    /// sırayla istenir ve hemen yazılır: uzun yolun kesitleri birlikte bellekte durmaz
    pub sections: &'a mut dyn Iterator<Item = CrossSection>,
}

/// Nokta listesi: ad, [sağa, yukarı, kot], kod.
pub fn write_points(out: &mut impl Write, stamp: [&str; 2], points: &[(&str, [f64; 3], &str)]) -> Result<usize> {
    header(out, stamp, "")?;
    out.write_all(b"  <CgPoints>\n")?;
    for (name, [x, y, z], code) in points {
        let mut s = format!("    <CgPoint name=\"{}\"", escape(name));
        if !code.is_empty() {
            let _ = write!(s, " code=\"{}\"", escape(code));
        }
        let _ = write!(s, ">{y} {x}");
        if z.is_finite() {
            let _ = write!(s, " {z}");
        }
        s.push_str("</CgPoint>\n");
        out.write_all(s.as_bytes())?;
    }
    out.write_all(b"  </CgPoints>\n</LandXML>\n")?;
    Ok(points.len())
}

/// `date`, `time`: "2026-01-31", "13:05:00". Yazılan üçgen ve güzergâh elemanı sayısını verir.
pub fn write(out: &mut impl Write, [date, time]: [&str; 2], surfaces: &[(&str, &TinModel)], routes: &mut [Route]) -> Result<usize> {
    header(out, [date, time], "")?;
    let mut count = surfaces.iter().map(|s| s.1.triangle_count()).sum();
    if !surfaces.is_empty() {
        out.write_all(b"  <Surfaces>\n")?;
        surfaces.iter().try_for_each(|(name, t)| surface(out, name, t))?;
        out.write_all(b"  </Surfaces>\n")?;
    }
    if !routes.is_empty() {
        out.write_all(b"  <Alignments>\n")?;
        for r in routes {
            count += route(out, r)?;
        }
        out.write_all(b"  </Alignments>\n")?;
    }
    out.write_all(b"</LandXML>\n")?;
    Ok(count)
}

fn header(out: &mut impl Write, [date, time]: [&str; 2], units: &str) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    write!(
        out,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <LandXML xmlns=\"http://www.landxml.org/schema/LandXML-1.2\" version=\"1.2\" date=\"{date}\" time=\"{time}\">\n  \
         <Units><Metric areaUnit=\"squareMeter\" linearUnit=\"meter\" volumeUnit=\"cubicMeter\" temperatureUnit=\"celsius\" \
         pressureUnit=\"milliBars\" angularUnit=\"decimal degrees\" directionUnit=\"decimal degrees\"{units}/></Units>\n  \
         <Application name=\"PegaXCad+\" manufacturer=\"PEGAX G.E\" version=\"{version}\"/>\n"
    )
}

fn mm(v: f64) -> f64 {
    (v * 1e6).round() / 1e3
}
/// Boru ağları; `kind` LandXML'in ağ türüdür (`sanitary`, `storm`, `water`), uçlar akış yönündedir. Yazılan boru sayısını verir.
pub fn write_networks(out: &mut impl Write, stamp: [&str; 2], networks: &[(&str, &Network)]) -> Result<usize> {
    header(out, stamp, " diameterUnit=\"millimeter\"")?;
    out.write_all(b"  <PipeNetworks>\n")?;
    let mut count = 0;
    for (kind, n) in networks {
        let mut s = format!("    <PipeNetwork name=\"{}\" pipeNetType=\"{}\">\n      <Structs>\n", escape(&n.name), escape(kind));
        let ends: HashMap<&str, [&str; 2]> = n.pipes.iter().map(|p| (&p.name[..], [&p.ends[0][..], &p.ends[1][..]])).collect();
        for t in &n.structures {
            let Some([x, y, z]) = t.p else { continue };
            let _ = write!(s, "        <Struct name=\"{}\"", escape(&t.name));
            for (key, v) in [("elevRim", Some(z).filter(|z| z.is_finite())), ("elevSump", t.sump)] {
                if let Some(v) = v {
                    let _ = write!(s, " {key}=\"");
                    fixed(&mut s, v, 4);
                    s.push('"');
                }
            }
            s.push_str(">\n          <Center>");
            fixed(&mut s, y, 4);
            s.push(' ');
            fixed(&mut s, x, 4);
            s.push_str("</Center>\n          <CircStruct diameter=\"1000\"/>\n");
            for (pipe, z) in &t.inverts {
                let flow = if ends.get(&pipe[..]).is_some_and(|e| e[0] == t.name) { "out" } else { "in" };
                s.push_str("          <Invert elev=\"");
                fixed(&mut s, *z, 4);
                let _ = writeln!(s, "\" flowDir=\"{flow}\" refPipe=\"{}\"/>", escape(pipe));
            }
            s.push_str("        </Struct>\n");
        }
        s.push_str("      </Structs>\n      <Pipes>\n");
        for p in &n.pipes {
            let [a, b] = &p.ends;
            let _ = write!(s, "        <Pipe name=\"{}\" refStart=\"{}\" refEnd=\"{}\">", escape(&p.name), escape(a), escape(b));
            match p.size {
                Size::Circle(d) => drop(write!(s, "<CircPipe diameter=\"{}\"/>", mm(d))),
                Size::Box(w, h) => drop(write!(s, "<RectPipe width=\"{}\" height=\"{}\"/>", mm(w), mm(h))),
                // birimi bilinmeyen ölçü milimetre diye yazılmaz
                Size::Raw(_) | Size::Unknown => {}
            }
            if let Some([x, y, _]) = p.through {
                s.push_str("<Center>");
                fixed(&mut s, y, 4);
                s.push(' ');
                fixed(&mut s, x, 4);
                s.push_str("</Center>");
            }
            s.push_str("</Pipe>\n");
        }
        s.push_str("      </Pipes>\n    </PipeNetwork>\n");
        out.write_all(s.as_bytes())?;
        count += n.pipes.len();
    }
    out.write_all(b"  </PipeNetworks>\n</LandXML>\n")?;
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
fn route(out: &mut impl Write, r: &mut Route) -> Result<usize> {
    let s = &mut String::new();
    let mut count = 0;
    let (a, name, start) = (r.axis, escape(r.name), r.start);
    let _ = writeln!(s, "    <Alignment name=\"{name}\" length=\"{}\" staStart=\"{}\">\n      <CoordGeom>", a.length, r.start);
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
            let _ = writeln!(
                s,
                "        <Line staStart=\"{}\" length=\"{}\">{}{}</Line>",
                r.start + sta,
                at - sta,
                point("Start", from),
                point("End", to)
            );
        }
        (from, sta) = (to, at);
        if let Some(c) = curve {
            bend(s, a, c, r.start);
            count += [c.ls, c.m1 - c.sc, c.lm, c.cs - c.m2, c.ls2].iter().filter(|l| **l > 1e-6).count();
            (from, sta) = (a.at(c.st).p, c.st);
        }
    }
    s.push_str("      </CoordGeom>\n");
    for q in regions(r.equations, 0.0, a.length, r.start).windows(2) {
        let (at, back, ahead) = (start + q[1].from, q[0].shown(q[0].to), q[1].shown(q[1].from));
        let increment = if q[1].dir < 0.0 { "decreasing" } else { "increasing" };
        let _ =
            writeln!(s, "      <StaEquation staAhead=\"{ahead}\" staBack=\"{back}\" staInternal=\"{at}\" staIncrement=\"{increment}\"/>");
    }
    let _ = writeln!(s, "      <Profile name=\"{name}\">\n        <ProfAlign name=\"{name}\">");
    for v in &r.profile.pvis {
        let _ = match v.l.filter(|l| *l > 0.0) {
            Some(l) => writeln!(s, "          <ParaCurve length=\"{l}\">{} {}</ParaCurve>", r.start + v.s, v.z),
            None => writeln!(s, "          <PVI>{} {}</PVI>", r.start + v.s, v.z),
        };
    }
    s.push_str("        </ProfAlign>\n      </Profile>\n");
    out.write_all(s.as_bytes())?;
    let mut any = false;
    for q in &mut *r.sections {
        s.clear();
        if !any {
            s.push_str("      <CrossSects>\n");
        }
        any = true;
        cross_section(s, start + q.s, &q);
        out.write_all(s.as_bytes())?;
    }
    s.clear();
    if any {
        s.push_str("      </CrossSects>\n");
    }
    for b in r.banking {
        s.push_str("      <Superelevation>\n");
        banking(s, start, b);
        s.push_str("      </Superelevation>\n");
    }
    s.push_str("    </Alignment>\n");
    out.write_all(s.as_bytes())?;
    Ok(count)
}

/// Zemin ve toprak işi yüzeyi: "uzaklık kot" (sağ artı; kot deniz seviyesinden, Civil 3D'deki gibi).
fn cross_section(s: &mut String, sta: f64, q: &CrossSection) {
    let _ = writeln!(s, "        <CrossSect sta=\"{sta}\" areaCut=\"{}\" areaFill=\"{}\">", q.area.cut, q.area.fill);
    let known = q.ground.split(|p| p[1].is_nan()).filter(|l| l.len() > 1);
    let mut lines = known.peekable();
    if lines.peek().is_some() {
        s.push_str("          <CrossSectSurf name=\"Zemin\" state=\"existing\">\n");
        for l in lines {
            let v: Vec<String> = l.iter().map(|p| format!("{} {}", p[0], p[1])).collect();
            let _ = writeln!(s, "            <PntList2D>{}</PntList2D>", v.join(" "));
        }
        s.push_str("          </CrossSectSurf>\n");
    }
    s.push_str("          <DesignCrossSectSurf name=\"Tasarım\" state=\"proposed\">\n");
    for p in &q.design {
        let _ = writeln!(s, "            <CrossSectPnt>{} {}</CrossSectPnt>", p[0], p[1]);
    }
    s.push_str("          </DesignCrossSectSurf>\n        </CrossSect>\n");
}

fn banking(s: &mut String, start: f64, b: &Banking) {
    let mut add = |tag: &str, v: f64| {
        let _ = writeln!(s, "        <{tag}>{v}</{tag}>");
    };
    if let Some([crown, level]) = b.entry {
        add("BeginRunoutSta", start + crown);
        add("BeginRunoffSta", start + level);
    }
    add("FullSuperSta", start + b.full[0]);
    add("FullSuperelev", b.e);
    add("RunoffSta", start + b.full[1]);
    if let Some([level, crown]) = b.exit {
        add("StartofRunoutSta", start + level);
        add("EndofRunoutSta", start + crown);
    }
}

/// "kuzey doğu"
fn point(tag: &str, p: [f64; 2]) -> String {
    format!("<{tag}>{} {}</{tag}>", p[1], p[0])
}

fn bend(s: &mut String, a: &Alignment, c: &Curve, start: f64) {
    let rot = if c.dir > 0.0 { "ccw" } else { "cw" };
    let along = |q: &Station, d: f64| [q.p[0] + q.u[0] * d, q.p[1] + q.u[1] * d];
    // eğri üzerindeki uçlar: bitişik elemanın doğrultusu karışmasın
    let [ts, sc, m1, m2, cs, st] = [c.ts, c.sc, c.m1, c.m2, c.cs, c.st].map(|s| a.on(c, s));
    let spiral = |s: &mut String, r: f64, l: f64, entry: bool| {
        if l <= 0.0 {
            return;
        }
        let ([x, y], th) = (clothoid(l, r * l), l / (2.0 * r));
        let (long, short) = (x - y / tan(th), y / sin(th));
        let (from, to, pi, sta, ends) = if entry {
            (ts.p, sc.p, along(&ts, long), c.ts, ["INF".into(), r.to_string()])
        } else {
            (cs.p, st.p, along(&st, -long), c.cs, [r.to_string(), "INF".into()])
        };
        let _ = writeln!(
            s,
            "        <Spiral length=\"{l}\" radiusStart=\"{}\" radiusEnd=\"{}\" rot=\"{rot}\" spiType=\"clothoid\" constant=\"{}\" theta=\"{}\" \
             totalX=\"{x}\" totalY=\"{y}\" tanLong=\"{long}\" tanShort=\"{short}\" staStart=\"{}\">{}{}{}</Spiral>",
            ends[0],
            ends[1],
            (r * l).sqrt(),
            th.to_degrees(),
            start + sta,
            point("Start", from),
            point("PI", pi),
            point("End", to)
        );
    };
    let arc = |s: &mut String, r: f64, l: f64, sta: f64, from: &Station, to: &Station| {
        if l <= 1e-6 {
            return;
        }
        let center = [from.p[0] - from.u[1] * c.dir * r, from.p[1] + from.u[0] * c.dir * r];
        let _ = writeln!(
            s,
            "        <Curve rot=\"{rot}\" crvType=\"arc\" radius=\"{r}\" length=\"{l}\" delta=\"{}\" staStart=\"{}\">{}{}{}{}</Curve>",
            (l / r).to_degrees(),
            start + sta,
            point("Start", from.p),
            point("Center", center),
            point("End", to.p),
            point("PI", along(from, r * tan(l / (2.0 * r))))
        );
    };
    spiral(s, c.r, c.ls, true);
    arc(s, c.r, c.m1 - c.sc, c.sc, &sc, &m1);
    if c.lm > 0.0 {
        // teğetlerin kesişimi
        let (d, u, v) = ([m2.p[0] - m1.p[0], m2.p[1] - m1.p[1]], m1.u, m2.u);
        let k = (d[0] * v[1] - d[1] * v[0]) / (u[0] * v[1] - u[1] * v[0]);
        let _ = writeln!(
            s,
            "        <Spiral length=\"{}\" radiusStart=\"{}\" radiusEnd=\"{}\" rot=\"{rot}\" spiType=\"clothoid\" constant=\"{}\" \
             staStart=\"{}\">{}{}{}</Spiral>",
            c.lm,
            c.r,
            c.r2,
            // A² = L / |1/R₂ − 1/R₁|
            (c.lm * c.r * c.r2 / (c.r - c.r2).abs().max(1e-9)).sqrt(),
            start + c.m1,
            point("Start", m1.p),
            point("PI", along(&m1, k)),
            point("End", m2.p)
        );
    }
    arc(s, c.r2, c.cs - c.m2, c.m2, &m2, &cs);
    spiral(s, c.r2, c.ls2, false);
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
