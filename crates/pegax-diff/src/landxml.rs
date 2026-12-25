//! LandXML hakemi (`referans/src/LandXmlHakem.kt`): okunan yüzey ve noktalar, yazılan yüzey.
//!
//! Yazılan dosyada üst bilgi (tarih, program adı) dışındaki her satır aynı olmalıdır.

use crate::koordinat::Check;
use pegax_landxml::LandXml;
use std::io::Error;
use std::path::Path;

/// Yazılan yüzeyin üst bilgisi: XML bildirimi, kök, birimler, program.
const HEADER: usize = 4;

/// Hakemin sırasıyla satırları; üçgenler saat yönünün tersine (hakemin `Surf`'ü çevirir).
fn lines(x: &LandXml) -> Vec<Vec<String>> {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let mut out = vec![];
    let mut warnings = vec![];
    for s in &x.surfaces {
        if s.missing > 0 {
            warnings.push(format!("{}: {} üçgenin noktası bulunamadı", s.name, s.missing));
        }
        if s.faces.is_empty() {
            if !s.points.is_empty() {
                warnings.push(format!("{}: üçgen yok ({} nokta)", s.name, s.points.len()));
            }
            continue;
        }
        out.push(vec!["yuzey".into(), clean(&s.name), s.points.len().to_string(), s.faces.len().to_string()]);
        out.extend(s.points.iter().map(|p| std::iter::once("kose".to_owned()).chain(p.iter().map(f64::to_string)).collect()));
        for f in &s.faces {
            let [a, mut b, mut c] = [f[0], f[1], f[2]];
            let [p, q, r] = [a, b, c].map(|v| s.points[v as usize]);
            if (q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1]) < 0.0 {
                (b, c) = (c, b);
            }
            out.push(["ucgen".into(), a.to_string(), b.to_string(), c.to_string()].into());
        }
    }
    for p in &x.points {
        let head = ["nokta".to_owned(), clean(&p.name), clean(&p.code)];
        out.push(head.into_iter().chain(p.p.iter().map(f64::to_string)).collect());
    }
    out.extend(warnings.into_iter().map(|w| vec!["uyari".into(), clean(&w)]));
    out
}

fn written(c: &mut Check, source: &str, file: &Path) -> std::io::Result<()> {
    let mut doc = pegax_io::read_file(source.as_ref()).map_err(Error::other)?;
    // donuk katmandaki blok içeriğini hakem de okur
    doc.reduce();
    let tin = pegax_model::tessellate(&doc, Default::default()).tin.ok_or_else(|| Error::other(format!("{source}: yüzey yok")))?;
    let mut out = vec![];
    pegax_landxml::write::write(&mut out, ["2026-01-01", "00:00:00"], &[("Yüzey \"1\" <a&b>", &tin)], &mut [])?;
    let (want, got) = (std::fs::read_to_string(file)?, String::from_utf8(out).map_err(Error::other)?);
    let line = file.display().to_string();
    c.num(&line, "satır sayısı", &want.lines().count().to_string(), got.lines().count() as f64);
    for (w, g) in want.lines().zip(got.lines()).skip(HEADER) {
        c.text(&line, "yazılan satır", w, &g);
    }
    Ok(())
}

pub fn compare(file: &Path) -> std::io::Result<bool> {
    let text = std::fs::read_to_string(file)?;
    let mut c = Check::default();
    let mut rust: std::vec::IntoIter<Vec<String>> = vec![].into_iter();
    let mut name = String::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if matches!(f[0], "dosya" | "yaz") {
            let left = rust.len();
            c.num(&name, "fazla satır", "0", left as f64);
            name = f[1].to_owned();
        }
        match f[0] {
            "yaz" => written(&mut c, f[1], &file.with_file_name(f[2]))?,
            "dosya" => {
                let x = pegax_landxml::read(&std::fs::read(f[1])?).map_err(Error::other)?;
                rust = lines(&x).into_iter();
            }
            _ => {
                let got = rust.next().unwrap_or_default();
                for (i, w) in f.iter().enumerate() {
                    let g = got.get(i).map_or("", String::as_str);
                    // sayılar yazımdan bağımsız: bit bit
                    match g.parse::<f64>() {
                        Ok(v) if f[0] != "yuzey" && !(f[0] == "nokta" && i < 3) => c.num(line, "sayı", w, v),
                        _ => c.text(line, "alan", w, &g),
                    }
                }
            }
        }
    }
    c.num(&name, "fazla satır", "0", rust.len() as f64);
    println!("LandXML: {} değer, {} fark", c.values, c.differences);
    Ok(c.differences == 0)
}
